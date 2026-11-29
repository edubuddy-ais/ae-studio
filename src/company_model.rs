//! Converts one accepted Claude delivery into an approved, local Blender asset.
use super::*;
use std::io::Read;
use std::process::Stdio;

pub(crate) const FORMAT: &str = r#"For a model or rig assignment, emit a single line AE_BLENDER_RECIPE followed by a JSON object. Use only the installed procedural Blender recipe format: {"objects":[{"kind":"cube","name":"Part","location":[0,0,1],"scale":[1,1,1],"color":[0.4,0.6,0.8]}]}. Supported kinds: cube, sphere, cylinder, cone, mesh. For kind mesh include vertices (up to 2048 XYZ triples) and faces (up to 2048 triangles or quads with zero-based vertex indices). Set an object bone to bind it to that rig segment. For animation or rig assignments the recipe may also contain "rig":{"type":"R6","pose_keys":[{"bone":"Right Arm","frame":20,"rotation_degrees":[40,0,0]}]}. R15 uses named segments such as RightUpperArm. Supply a compact recipe when it can implement the approved brief. Do not include paths, external resources or executable instructions."#;

fn recipe(db: &Connection, task: i64) -> ResultApi<Value> {
    let result: String = db.query_row(
        "SELECT t.result FROM tasks t JOIN studio_mission_tasks mt ON mt.task_id=t.id
        JOIN studio_missions m USING(workflow_id) JOIN company_revisions r USING(workflow_id)
        JOIN company_threads c ON c.id=r.thread_id AND c.active_revision=r.revision
        WHERE t.id=?1 AND t.agent='claude' AND t.status='completed' AND mt.phase='delivery' AND m.state='accepted'",
        [task], |r|r.get(0)
    ).optional().map_err(internal)?.ok_or_else(||bad("Accept the current Claude delivery first"))?;
    let body = result
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("AE_BLENDER_RECIPE "))
        .filter(|body| body.len() <= 12000)
        .ok_or_else(|| bad("Claude did not provide a Blender recipe"))?;
    let value: Value =
        serde_json::from_str(body).map_err(|_| bad("Invalid Blender recipe JSON"))?;
    let object = value
        .as_object()
        .ok_or_else(|| bad("Invalid Blender recipe"))?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "objects" | "rig"))
    {
        return Err(bad("Unsupported Blender recipe fields"));
    }
    Ok(value)
}

pub async fn review(
    State(a): State<App>,
    headers: HeaderMap,
    Path(task): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    let db = a.db.lock().map_err(internal)?;
    let spec = recipe(&db, task)?;
    Ok(Json(
        json!({"task":task,"revision":hash(&spec.to_string()),"recipe":spec}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    revision: String,
}

fn exported_glb(a: &App, source: &str) -> ResultApi<Vec<u8>> {
    let path = roblox_upload::path(a, source)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(internal)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(internal)?;
    if bytes.len() < 20
        || bytes.len() > 8 * 1024 * 1024
        || &bytes[..8] != b"glTF\x02\x00\x00\x00"
        || bytes[8..12] != (bytes.len() as u32).to_le_bytes()
    {
        return Err(bad("Expected a complete Blender GLB under 8 MiB"));
    }
    Ok(bytes)
}

pub async fn render(
    State(a): State<App>,
    headers: HeaderMap,
    Path(task): Path<i64>,
    Json(approval): Json<Approval>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("Blender rendering requires a live workspace"));
    }
    let _lease = tools_guard::InternalLease::acquire(&a)?;
    let spec = {
        let db = a.db.lock().map_err(internal)?;
        recipe(&db, task)?.to_string()
    };
    if hash(&spec) != approval.revision {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Blender recipe changed. Review the current recipe.".into(),
        ));
    }
    // Accepted deliveries are immutable. Reuse a prior export only while
    // its file still matches the project-scoped receipt.
    let cached = {
        let db = a.db.lock().map_err(internal)?;
        db.query_row(
            "SELECT source,digest FROM generated_assets WHERE owner='claude' AND origin=?1
             AND source LIKE 'model/%' AND project=?2 ORDER BY id DESC LIMIT 1",
            params![task, generated_assets::workspace(&a)?],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(internal)?
    };
    if let Some((source, digest)) = cached {
        if let Ok(bytes) = exported_glb(&a, &source) {
            if hex::encode(Sha256::digest(&bytes)) == digest {
                return Ok(Json(json!({
                    "task":task,"source":source,"bytes":bytes.len(),"format":"GLB",
                    "runtime_verified":false,"reused":true
                })));
            }
        }
    }
    let data = root().canonicalize().map_err(internal)?;
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    let input = data.join(format!(".blender-{}.json", hex::encode(nonce)));
    assets::write_atomic(&input, &spec)?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(input.clone());
    let python = env::var_os("AE_PYTHON_EXE").unwrap_or_else(|| {
        if cfg!(windows) {
            "python".into()
        } else {
            "python3".into()
        }
    });
    let mut cmd = Command::new(python);
    cmd.args(["tools/desktop_tools.py", "company-model"])
        .arg(&input)
        .env("NEXUS_DATA", &data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    providers::clean_cli_env(&mut cmd);
    let result = tokio::time::timeout(Duration::from_secs(100), cmd.output())
        .await
        .map_err(|_| bad("Blender model generation timed out"))?
        .map_err(|_| bad("Cannot start the bundled Blender helper"))?;
    if !result.status.success() {
        return Err(bad(
            "Blender failed. Check the recipe and Blender installation.",
        ));
    }
    let receipt: Value = serde_json::from_slice(&result.stdout).map_err(internal)?;
    let source = receipt["source"]
        .as_str()
        .ok_or_else(|| bad("Missing Blender output"))?;
    let bytes = exported_glb(&a, source)?;
    generated_assets::record(&a, source, "claude", task, &bytes)?;
    Ok(Json(
        json!({"task":task,"source":source,"bytes":bytes.len(),"format":"GLB","runtime_verified":false,"reused":false}),
    ))
}
