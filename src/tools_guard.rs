use super::*;
use std::io::Read;

fn executable_exists(name: &str) -> bool {
    let usable = |path: &FsPath| {
        path.metadata().is_ok_and(|metadata| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            metadata.is_file()
        })
    };
    let path = FsPath::new(name);
    if path.components().count() > 1 {
        return path.is_absolute() && usable(path);
    }
    let executable = if name.to_ascii_lowercase().ends_with(env::consts::EXE_SUFFIX) {
        name.to_owned()
    } else {
        format!("{name}{}", env::consts::EXE_SUFFIX)
    };
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths)
            .any(|directory| directory.is_absolute() && usable(&directory.join(&executable)))
    })
}

pub(crate) fn official_studio_installed() -> bool {
    cfg!(windows) && env::var_os("LOCALAPPDATA")
        .map(|root| PathBuf::from(root).join("Roblox").join("mcp.bat"))
        .is_some_and(|path| path.is_absolute() && path.is_file())
}

pub async fn status(State(a): State<App>, headers: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let report = tokio::task::spawn_blocking(|| {
        let detected = |var, name| {
            let configured = env::var(var).ok();
            if executable_exists(configured.as_deref().unwrap_or(name)) {
                "detected"
            } else if configured.is_some() {
                "configured_path_missing"
            } else {
                "not_on_path"
            }
        };
        let config = env::var_os("AE_MCP_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("config/mcp.json"));
        let server =
            env::var("AE_COMPANY_STUDIO_SERVER").unwrap_or_else(|_| "Roblox_Studio".into());
        let studio = match fs::File::open(config) {
            Ok(file) => {
                let mut bytes = Vec::new();
                let config = file
                    .take(128 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .ok()
                    .filter(|&size| size <= 128 * 1024)
                    .and_then(|_| {
                        serde_json::from_slice::<Value>(
                            bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
                        )
                        .ok()
                    });
                match config
                    .as_ref()
                    .and_then(|value| value["mcpServers"].as_object())
                {
                    Some(servers)
                        if servers
                            .get(&server)
                            .and_then(|spec| spec["command"].as_str())
                            .is_some_and(|cmd| !cmd.trim().is_empty()) =>
                    {
                        "configured"
                    }
                    Some(_) => "selected_server_missing",
                    None => "invalid_configuration",
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if server == "Roblox_Studio" && official_studio_installed() {
                    "official_launcher_detected"
                } else { "not_configured" }
            }
            Err(_) => "unreadable_configuration",
        };
        json!({
            "blender":detected("AE_BLENDER_EXE","blender"),
            "luau":detected("AE_LUAU_COMPILE","luau-compile"),
            "rojo":detected("AE_ROJO_EXE","rojo"),
            "git":if executable_exists("git") { "detected" } else { "not_on_path" },
            "studio_mcp":studio
        })
    })
    .await
    .map_err(internal)?;
    Ok(Json(report))
}

pub fn active(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM settings WHERE name='external_tool')",
        [],
        |row| row.get(0),
    )
}

#[derive(Deserialize)]
pub struct Start {
    tool: String,
}

pub async fn begin(
    State(a): State<App>,
    headers: HeaderMap,
    Json(start): Json<Start>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock
        || ![
            "blender",
            "mcp-list",
            "studio-select",
            "configure-regression",
            "studio-sessions",
            "mcp-status",
            "mcp-call",
            "upload",
            "vfx",
        ]
        .contains(&start.tool.as_str())
    {
        return Err(bad("Choose an available tool in a live session"));
    }
    let db = a.db.lock().map_err(internal)?;
    if !workflow::is_paused(&db).map_err(internal)? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Pause the agent queue first".into(),
        ));
    }
    assets::require_idle(&db)?;
    let lease = new_key();
    db.execute(
        "INSERT INTO settings(name,value) VALUES('external_tool',?1)",
        [hash(&lease)],
    )
    .map_err(internal)?;
    Ok(Json(json!({"lease":lease})))
}

#[derive(Deserialize)]
pub struct Finish {
    lease: String,
}

pub async fn end(
    State(a): State<App>,
    headers: HeaderMap,
    Json(finish): Json<Finish>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let db = a.db.lock().map_err(internal)?;
    let changed = db
        .execute(
            "DELETE FROM settings WHERE name='external_tool' AND value=?1",
            [hash(&finish.lease)],
        )
        .map_err(internal)?;
    if changed != 1 {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Tool reservation not found".into(),
        ));
    }
    Ok(Json(json!({"released":true})))
}

pub(crate) struct InternalLease {
    db: Arc<Mutex<Connection>>,
    fingerprint: String,
}

impl InternalLease {
    pub(crate) fn acquire(a: &App) -> ResultApi<Self> {
        let db = a.db.lock().map_err(internal)?;
        assets::require_idle(&db)?;
        let fingerprint = hash(&new_key());
        db.execute(
            "INSERT INTO settings(name,value) VALUES('external_tool',?1)",
            [&fingerprint],
        )
        .map_err(internal)?;
        Ok(Self {
            db: a.db.clone(),
            fingerprint,
        })
    }
}

impl Drop for InternalLease {
    fn drop(&mut self) {
        if let Ok(db) = self.db.lock() {
            let _ = db.execute(
                "DELETE FROM settings WHERE name='external_tool' AND value=?1",
                [&self.fingerprint],
            );
        }
    }
}
