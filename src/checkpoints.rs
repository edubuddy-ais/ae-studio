use super::*;

const MAX_FILES: usize = 20;
const MAX_BYTES: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    label: String,
    paths: Vec<String>,
}

pub async fn save(
    State(a): State<App>,
    h: HeaderMap,
    Json(request): Json<Save>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let label = providers::redact(&a, request.label.trim().to_owned());
    if label.is_empty()
        || label.len() > 100
        || request.paths.is_empty()
        || request.paths.len() > MAX_FILES
    {
        return Err(bad(
            "Choose a checkpoint name and 1–20 explicit project text files",
        ));
    }
    let mut db = a.db.lock().map_err(internal)?;
    assets::require_idle(&db)?;
    let tx = db.transaction().map_err(internal)?;
    tx.execute(
        "INSERT INTO project_checkpoints(label) VALUES(?1)",
        [&label],
    )
    .map_err(internal)?;
    let id = tx.last_insert_rowid();
    let mut bytes = 0;
    let mut seen = std::collections::HashSet::new();
    for name in &request.paths {
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(bad("Checkpoint paths must be unique"));
        }
        let path = assets::target(&a, name)?;
        let content = assets::current(&path)?
            .ok_or_else(|| bad("Every checkpoint file must already exist"))?;
        bytes += content.len();
        if bytes > MAX_BYTES {
            return Err(bad("Checkpoint exceeds 2 MiB"));
        }
        if workflow::redact(&content) != content {
            return Err(bad("Remove credentials before saving this checkpoint"));
        }
        tx.execute(
            "INSERT INTO checkpoint_files(checkpoint_id,name,content) VALUES(?1,?2,?3)",
            params![id, name, content],
        )
        .map_err(internal)?;
    }
    tx.commit().map_err(internal)?;
    Ok(Json(
        json!({"checkpoint":id,"label":label,"files":request.paths.len()}),
    ))
}

pub async fn list(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut query = db
        .prepare(
            "SELECT p.id,p.label,p.created,COUNT(f.name) FROM project_checkpoints p
        JOIN checkpoint_files f ON p.id=f.checkpoint_id GROUP BY p.id ORDER BY p.id DESC LIMIT 50",
        )
        .map_err(internal)?;
    let checkpoints = query.query_map([], |r| Ok(json!({
        "id":r.get::<_,i64>(0)?,"label":r.get::<_,String>(1)?,"created":r.get::<_,String>(2)?,"files":r.get::<_,i64>(3)?
    }))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(checkpoints)))
}

pub async fn files(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q = db
        .prepare("SELECT name FROM checkpoint_files WHERE checkpoint_id=?1 ORDER BY name")
        .map_err(internal)?;
    let paths = q
        .query_map([id], |r| r.get::<_, String>(0))
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    if paths.is_empty() {
        return Err(bad("Checkpoint not found"));
    }
    Ok(Json(json!({"checkpoint":id,"paths":paths})))
}

fn original(db: &Connection, id: i64, path: &str) -> ResultApi<String> {
    db.query_row(
        "SELECT content FROM checkpoint_files WHERE checkpoint_id=?1 AND name=?2",
        params![id, path],
        |r| r.get(0),
    )
    .optional()
    .map_err(internal)?
    .ok_or_else(|| bad("File is outside this checkpoint"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compare {
    path: String,
}

pub async fn compare(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(request): Json<Compare>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let prior = original(&db, id, &request.path)?;
    let current = assets::current(&assets::target(&a, &request.path)?)?;
    let current_hash = assets::digest(&current);
    let checkpoint_hash = hash(&prior);
    Ok(Json(
        json!({"checkpoint":id,"path":request.path,"before":prior,"current":current,
        "current_hash":current_hash,"changed":current_hash!=checkpoint_hash}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restore {
    path: String,
    current_hash: String,
}

pub async fn restore(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(request): Json<Restore>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    assets::require_idle(&db)?;
    let prior = original(&db, id, &request.path)?;
    let target = assets::target(&a, &request.path)?;
    if assets::digest(&assets::current(&target)?) != request.current_hash {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "File changed after comparison. Review the latest version.".into(),
        ));
    }
    assets::write_atomic(&target, &prior)?;
    Ok(Json(
        json!({"checkpoint":id,"path":request.path,"state":"restored","hash":hash(&prior)}),
    ))
}

pub async fn lab(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q = db
        .prepare("SELECT name,content FROM checkpoint_files WHERE checkpoint_id=?1 ORDER BY name")
        .map_err(internal)?;
    let files = q
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(internal)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(internal)?;
    drop(q);
    drop(db);
    if files.is_empty() {
        return Err(bad("Checkpoint not found"));
    }
    let data = root().canonicalize().map_err(internal)?;
    let base = data.join("laboratory");
    if within(&data, &a.project) {
        return Err(bad(
            "The lab data folder must be outside the active project",
        ));
    }
    fs::create_dir_all(&base).map_err(internal)?;
    if fs::symlink_metadata(&base)
        .map_err(internal)?
        .file_type()
        .is_symlink()
        || !within(&base, &data)
    {
        return Err(bad("Unsafe lab data folder"));
    }
    let mut random = [0u8; 8];
    OsRng.fill_bytes(&mut random);
    let workspace = base.join(format!("checkpoint-{id}-{}", hex::encode(random)));
    fs::create_dir(&workspace).map_err(internal)?;
    let project = workspace.join("Project");
    let vault = workspace.join("Vault");
    let profile = workspace.join(if a.mock { "Mock" } else { "Workspace" });
    let setup = || -> ResultApi<()> {
        fs::create_dir(&project).map_err(internal)?;
        fs::create_dir(&vault).map_err(internal)?;
        fs::create_dir(&profile).map_err(internal)?;
        for (name, content) in &files {
            let target = project.join(name);
            fs::create_dir_all(
                target
                    .parent()
                    .ok_or_else(|| bad("Malformed project path"))?,
            )
            .map_err(internal)?;
            assets::write_atomic(&target, content)?;
        }
        let settings = json!({"project":project,"vault":vault}).to_string();
        assets::write_atomic(&profile.join("workspace.json"), &settings)?;
        Ok(())
    };
    if let Err(error) = setup() {
        let _ = fs::remove_dir_all(&workspace);
        return Err(error);
    }
    let lab_id = workspace.file_name().unwrap_or_default().to_string_lossy();
    Ok(Json(
        json!({"checkpoint":id,"lab_id":lab_id,"workspace":workspace,"project":project,"vault":vault,"files":files.len(),"mock":a.mock}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabCheck {
    lab_id: String,
}

pub async fn check_lab(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(request): Json<LabCheck>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let prefix = format!("checkpoint-{id}-");
    if !request
        .lab_id
        .strip_prefix(&prefix)
        .is_some_and(|suffix| suffix.len() == 16 && suffix.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(bad(
            "Choose the isolated workspace created for this checkpoint",
        ));
    }
    static LAB_CHECK: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let _permit = LAB_CHECK
        .try_acquire()
        .map_err(|_| bad("A lab check is already running"))?;
    let data = root().canonicalize().map_err(internal)?;
    let base = data.join("laboratory").canonicalize().map_err(internal)?;
    if !base.starts_with(&data) {
        return Err(bad("Unsafe laboratory directory"));
    }
    let workspace = base.join(&request.lab_id);
    let project = workspace.join("Project").canonicalize().map_err(internal)?;
    if !project.starts_with(&workspace)
        || within(&project, &a.project)
        || within(&a.project, &project)
    {
        return Err(bad(
            "Regression checks are limited to separate lab projects",
        ));
    }
    let files = {
        let db = a.db.lock().map_err(internal)?;
        let mut q = db
            .prepare("SELECT name FROM checkpoint_files WHERE checkpoint_id=?1 ORDER BY name")
            .map_err(internal)?;
        let rows = q
            .query_map([id], |r| r.get::<_, String>(0))
            .map_err(internal)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(internal)?;
        rows
    };
    let results = tokio::time::timeout(Duration::from_secs(9), async {
        let mut checked = Vec::new();
        for name in files {
            let path = project.join(&name);
            let content = if within(&path,&project) { assets::current(&path)? } else { None };
            let (status, detail) = match content.as_deref() {
                None => ("failed", "File is missing or outside the lab".into()),
                Some(text) => match path.extension().and_then(|suffix| suffix.to_str()) {
                    Some("json") => match serde_json::from_str::<Value>(text) {
                        Ok(_) => ("passed","JSON parsed".into()),
                        Err(error) => ("failed",error.to_string()),
                    },
                    Some("lua" | "luau") => compile_luau(&workspace, text).await,
                    _ => ("skipped","No syntax check for this file type".into()),
                },
            };
            checked.push(json!({"path":name,"hash":assets::digest(&content),"status":status,"detail":workflow::redact(&detail)}));
        }
        Ok::<_, ApiError>(checked)
    }).await.map_err(|_| bad("Lab checks exceeded the time limit"))??;
    Ok(Json(json!({"lab_id":request.lab_id,"results":results})))
}

pub(crate) async fn compile_luau(workspace: &FsPath, text: &str) -> (&'static str, String) {
    let Some(compiler) = env::var_os("AE_LUAU_COMPILE").filter(|path| !path.is_empty()) else {
        return (
            "skipped",
            "Set AE_LUAU_COMPILE to the official luau-compile executable".into(),
        );
    };
    let compiler = PathBuf::from(compiler);
    if !compiler.is_absolute() || !compiler.is_file() {
        return ("error", "Luau compiler executable is unavailable".into());
    }
    let mut nonce = [0u8; 8];
    OsRng.fill_bytes(&mut nonce);
    let source = workspace.join(format!(".check-{}.luau", hex::encode(nonce)));
    if assets::write_atomic(&source, text).is_err() {
        return (
            "error",
            "Could not write the isolated compiler input".into(),
        );
    }
    struct RemoveFile(PathBuf);
    impl Drop for RemoveFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _cleanup = RemoveFile(source.clone());
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, BufReader};
    let mut command = Command::new(compiler);
    command
        .arg("--null")
        .arg(&source)
        .current_dir(workspace)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    providers::clean_cli_env(&mut command);
    let Ok(mut child) = command.spawn() else {
        return ("error", "Could not launch luau-compile".into());
    };
    let mut diagnostic = Vec::new();
    if let Some(stderr) = child.stderr.take() {
        let _ = BufReader::new(stderr)
            .take(4000)
            .read_to_end(&mut diagnostic)
            .await;
    }
    match child.wait().await {
        Ok(exit) if exit.success() => ("passed", "Luau compiled successfully".into()),
        Ok(_) => {
            let prefix = source.to_string_lossy();
            let diagnostic =
                String::from_utf8_lossy(&diagnostic).replace(prefix.as_ref(), "source.luau");
            (
                "failed",
                if diagnostic.trim().is_empty() {
                    "Luau compilation failed".into()
                } else {
                    diagnostic
                },
            )
        }
        Err(_) => ("error", "Cannot read compiler exit status".into()),
    }
}
