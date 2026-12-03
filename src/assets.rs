use super::*;
use std::io::Write;
#[derive(Deserialize)]
pub struct Proposal {
    task_id: i64,
    path: String,
    base_hash: String,
    content: String,
}
pub(crate) fn target(a: &App, name: &str) -> ResultApi<PathBuf> {
    let p = project_path(a, name)?;
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
    if !["lua", "luau", "json", "md", "txt"].iter().any(|kind| ext.eq_ignore_ascii_case(kind))
    {
        return Err(bad("Only project text files are supported"));
    }
    Ok(p)
}

pub(crate) fn project_path(a: &App, name: &str) -> ResultApi<PathBuf> {
    if name.len() > 240
        || name.split('/').any(|s| {
            s.is_empty()
                || s == "."
                || s == ".."
                || s.starts_with('.')
                || s.ends_with('.')
                || s.ends_with(' ')
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b))
        })
    {
        return Err(bad("Unsafe relative path"));
    }
    let mut p = a.project.canonicalize().map_err(internal)?;
    for part in name.split('/') {
        p.push(part);
        if p.exists()
            && fs::symlink_metadata(&p)
                .map_err(internal)?
                .file_type()
                .is_symlink()
        {
            return Err(bad("Symlinks forbidden"));
        }
    }
    if !within(p.parent().ok_or_else(|| bad("No parent"))?, &a.project) {
        return Err(bad("Parent must exist inside project"));
    }
    if p.exists() && !within(&p, &a.project) {
        return Err(bad("Path escapes project"));
    }
    Ok(p)
}
pub(crate) fn current(p: &FsPath) -> ResultApi<Option<String>> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_file() && m.len() <= 256 * 1024 => {
            Ok(Some(fs::read_to_string(p).map_err(internal)?))
        }
        Ok(_) => Err(bad("Not a small regular text file")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(internal(e)),
    }
}
pub(crate) fn digest(v: &Option<String>) -> String {
    v.as_ref()
        .map(|s| hash(s))
        .unwrap_or_else(|| "missing".into())
}
pub(crate) fn write_atomic(p: &FsPath, content: &str) -> ResultApi<()> {
    install_snapshot(p, content, true)
}

pub(crate) fn install_snapshot(p: &FsPath, content: &str, replace: bool) -> ResultApi<()> {
    let mut r = [0u8; 12];
    OsRng.fill_bytes(&mut r);
    let tmp = p.with_file_name(format!(".ae-{}.tmp", hex::encode(r)));
    let res = (|| -> std::io::Result<()> {
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        drop(f);
        if replace {
            fs::rename(&tmp, p)
        } else {
            // Link the completed snapshot only if the target still does not exist.
            fs::hard_link(&tmp, p)?;
            let _ = fs::remove_file(&tmp);
            Ok(())
        }
    })();
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res.map_err(internal)
}
pub async fn propose(
    State(a): State<App>,
    h: HeaderMap,
    Json(p): Json<Proposal>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let id = store_proposal(&a, &db, &p)?;
    Ok(Json(json!({"id":id,"state":"pending","changes_applied":false})))
}

fn store_proposal(a: &App, db: &Connection, p: &Proposal) -> ResultApi<i64> {
    if p.content.len() > 48000 {
        return Err(bad("Content too large"));
    }
    let dest = target(a, &p.path)?;
    if digest(&current(&dest)?) != p.base_hash {
        return Err(ApiError(StatusCode::CONFLICT, "Base file changed".into()));
    }
    let agent: String = db
        .query_row(
            "SELECT agent FROM tasks WHERE id=?1 AND status='completed'",
            [p.task_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Requires a completed lead task"))?;
    if !AGENTS
        .iter()
        .any(|(id, role, _)| *id == agent.as_str() && *role == "lead")
    {
        return Err(bad("Testers cannot propose file writes"));
    }
    studio_company::allow_proposal(db, p.task_id)?;
    let pending:Option<i64>=db.query_row("SELECT id FROM proposals WHERE task_id=?1 AND path=?2 AND base_hash=?3 AND content=?4 AND state='pending' LIMIT 1",
        params![p.task_id,p.path,p.base_hash,p.content],|r|r.get(0)).optional().map_err(internal)?;
    if let Some(id) = pending {
        return Ok(id);
    }
    db.execute(
        "INSERT INTO proposals(task_id,path,base_hash,content) VALUES(?1,?2,?3,?4)",
        params![p.task_id, p.path, p.base_hash, p.content],
    )
    .map_err(internal)?;
    Ok(db.last_insert_rowid())
}
pub async fn list(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q=db.prepare("SELECT id,task_id,path,base_hash,content,state FROM proposals ORDER BY id DESC LIMIT 30").map_err(internal)?;
    let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"task":r.get::<_,i64>(1)?,"path":r.get::<_,String>(2)?,"base_hash":r.get::<_,String>(3)?,"content":r.get::<_,String>(4)?,"state":r.get::<_,String>(5)?}))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}
pub(crate) fn require_idle(db: &Connection) -> ResultApi<()> {
    if tools_guard::active(db).map_err(internal)? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Another project tool is active".into(),
        ));
    }

    let n:i64=db.query_row("SELECT count(*) FROM tasks WHERE status IN ('running','cancelling','external_running','external_cancelling')",[],|r|r.get(0)).map_err(internal)?;
    if n > 0 {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Wait for active task to finish".into(),
        ));
    }
    Ok(())
}
pub async fn apply(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let (name, base, text, task, company) = {
        let db = a.db.lock().map_err(internal)?;
        require_idle(&db)?;
        db.query_row(
            "SELECT path,base_hash,content,task_id,EXISTS(
                SELECT 1 FROM studio_mission_tasks mt JOIN company_revisions r USING(workflow_id)
                WHERE mt.task_id=proposals.task_id
             ) FROM proposals WHERE id=?1 AND state='pending'",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, bool>(4)?,
                ))
            },
        )
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Proposal not pending"))?
    };
    let extension = FsPath::new(&name).extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let is_luau = ["lua", "luau"].iter().any(|kind| extension.eq_ignore_ascii_case(kind));
    let check = if company && !a.mock && is_luau {
        static COMPILER: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
        let _permit = COMPILER
            .try_acquire()
            .map_err(|_| bad("A company syntax check is already running"))?;
        Some(
            tokio::time::timeout(
                Duration::from_secs(9),
                checkpoints::compile_luau(&root(), &text),
            )
            .await
            .unwrap_or(("error", "Luau compilation timed out".into())),
        )
    } else {
        None
    };
    let suite = if company && !a.mock && is_luau {
        let db = a.db.lock().map_err(internal)?;
        let spec: Option<String> = db.query_row(
            "SELECT json_extract(r.context,'$.edit_reference.regression')
             FROM studio_mission_tasks mt JOIN company_revisions r USING(workflow_id)
             WHERE mt.task_id=?1 AND json_extract(r.context,'$.edit_reference.path')=?2",
            params![task,name], |row| row.get(0),
        ).optional().map_err(internal)?.flatten();
        spec.map(|raw| serde_json::from_str::<Value>(&raw)).transpose().map_err(internal)?
    } else {
        None
    };
    let runtime = if let Some(suite) = suite.as_ref().filter(|_| {
        check.as_ref().is_none_or(|(status, _)| matches!(*status, "passed" | "skipped"))
    }) {
        Some(regression::verify(&text, &suite).await)
    } else {
        None
    };
    let mut db = a.db.lock().map_err(internal)?;
    require_idle(&db)?;
    let pending: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM proposals WHERE id=?1 AND state='pending')",
            [id],
            |row| row.get(0),
        )
        .map_err(internal)?;
    if !pending {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Proposal is no longer pending".into(),
        ));
    }
    if company {
        let current: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM studio_mission_tasks t JOIN company_revisions r USING(workflow_id)
              JOIN company_threads c ON c.id=r.thread_id AND c.active_revision=r.revision
              JOIN studio_missions m ON m.workflow_id=r.workflow_id
              WHERE t.task_id=?1 AND m.state='accepted')",
            [task], |row| row.get(0)).map_err(internal)?;
        if !current {
            return Err(ApiError(
                StatusCode::CONFLICT,
                "Review the current mission revision".into(),
            ));
        }
    }
    if company {
        let mapping: Option<String> = db.query_row(
            "SELECT json_extract(r.context,'$.edit_reference.mapping_hash')
             FROM studio_mission_tasks mt JOIN company_revisions r USING(workflow_id)
             WHERE mt.task_id=?1 AND json_extract(r.context,'$.edit_reference.path')=?2",
            params![task,name], |row| row.get(0),
        ).optional().map_err(internal)?.flatten();
        if let Some(expected) = mapping {
            let mapping_path = target(&a, "default.project.json")?;
            if digest(&current(&mapping_path)?) != expected {
                return Err(ApiError(StatusCode::CONFLICT, "Rojo mapping changed. Review a new mission plan.".into()));
            }
        }
    }
    if let Some((status, detail)) = check {
        let detail = workflow::redact(&detail);
        db.execute(
            "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'luau_check',?2)",
            params![
                task,
                json!({"proposal":id,"content_hash":hash(&text),"status":status,"detail":detail})
                    .to_string()
            ],
        )
        .map_err(internal)?;
        if matches!(status, "failed" | "error") {
            return Err(bad(format!("Luau syntax check {status}: {detail}")));
        }
    }
    if let Some((status, detail)) = runtime {
        db.execute(
            "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'applied_regression',?2)",
            params![task, json!({"proposal":id,"content_hash":hash(&text),"status":status,"detail":detail}).to_string()],
        ).map_err(internal)?;
        if status != "passed" {
            return Err(bad(format!("Standalone Luau regression {status}: {detail}")));
        }
    }
    let path = target(&a, &name)?;
    let old = current(&path)?;
    if digest(&old) != base {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "File changed since proposal".into(),
        ));
    }
    let new_hash = hash(&text);
    let tx = db.transaction().map_err(internal)?;
    tx.execute(
        "UPDATE proposals SET state='applying',old_content=?1,applied_hash=?2 WHERE id=?3",
        params![old, new_hash, id],
    )
    .map_err(internal)?;
    let gameplay_tasks = if company && !a.mock && is_luau {
        studio_regression::queue_for_write(&tx, task, id, &name)?
    } else {
        Vec::new()
    };
    // Commit the recovery record before touching the file. The queued tests
    // cannot claim this write until its state is applied.
    tx.commit().map_err(internal)?;
    install_snapshot(&path, &text, old.is_some())?;
    db.execute("UPDATE proposals SET state='applied' WHERE id=?1", [id]).map_err(internal)?;
    let memory = if let Some(suite) = suite.as_ref() {
        // Verification and installation already succeeded. A vault I/O failure
        // is reported separately from the committed project change.
        match vault::record_regression(&a, &db, task, &name, &new_hash, suite) {
            Ok(receipt) => json!({"status":"recorded","receipt":receipt}),
            Err(reason) => json!({"status":"blocked","detail":reason}),
        }
    } else { Value::Null };
    Ok(Json(json!({"id":id,"state":"applied","hash":new_hash,"gameplay_tasks":gameplay_tasks,"test_memory":memory})))
}
pub async fn rollback(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let mut db = a.db.lock().map_err(internal)?;
    require_idle(&db)?;
    let (name,old,expected,base):(String,Option<String>,String,String)=db.query_row("SELECT path,old_content,applied_hash,base_hash FROM proposals WHERE id=?1 AND state IN ('applied','applying')",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(internal)?.ok_or_else(||bad("No recoverable proposal"))?;
    let p = target(&a, &name)?;
    let actual = digest(&current(&p)?);
    if actual == expected {
        if let Some(s) = old {
            write_atomic(&p, &s)?;
        } else {
            fs::remove_file(&p).map_err(internal)?;
        }
    } else if actual != base {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Later changes exist; rollback would overwrite them".into(),
        ));
    }
    let tx = db.transaction().map_err(internal)?;
    tx.execute("UPDATE proposals SET state='rolled_back' WHERE id=?1", [id]).map_err(internal)?;
    tx.execute("UPDATE tasks SET status='cancelled',result='Approved file write was rolled back'
                WHERE status='queued' AND id IN
                (SELECT task_id FROM studio_regression_writes WHERE proposal_id=?1
                  UNION SELECT triage_task_id FROM studio_regression_writes WHERE proposal_id=?1)", [id])
        .map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(Json(json!({"id":id,"state":"rolled_back"})))
}
#[derive(Deserialize)]
pub struct Sound {
    kind: String,
    duration: f32,
    #[serde(default = "default_seed")]
    seed: u32,
}
fn default_seed() -> u32 {
    42
}
pub(crate) fn wav(kind: &str, duration: f32, mut seed: u32) -> Vec<u8> {
    let rate = 22050u32;
    let n = (rate as f32 * duration) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    let mut low = 0.0f32;
    for i in 0..n {
        let t = i as f32 / rate as f32;
        let x = t / duration;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
        low = low * 0.94 + noise * 0.06;
        let sine = |f: f32| (std::f32::consts::TAU * f * t).sin();
        let v = match kind {
            "impact" => 0.5 * low + 0.4 * sine(82.0) * (1.0 - x).powi(5),
            "slash" => 0.6 * (noise - low) * (1.0 - x) * ((std::f32::consts::PI * x).sin()),
            "laser" => 0.6 * sine(1100.0 - 420.0 * x),
            "ui" => 0.3 * sine(660.0) + 0.2 * sine(990.0),
            _ => 0.65 * low + 0.15 * sine(47.0),
        };
        let env = (t / 0.008).min(1.0) * (1.0 - x).powi(2);
        let sample = (v * env * 24000.0).clamp(-32767.0, 32767.0) as i16;
        b.extend(sample.to_le_bytes());
    }
    b
}
pub async fn sfx(
    State(a): State<App>,
    h: HeaderMap,
    Json(s): Json<Sound>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if !["impact", "slash", "laser", "ui", "rumble"].contains(&s.kind.as_str())
        || !s.duration.is_finite()
        || s.duration < 0.05
        || s.duration > 5.0
    {
        return Err(bad("Invalid sound type or duration (0.05-5 seconds)"));
    }
    let dir = root().join("generated-sfx");
    fs::create_dir_all(&dir).map_err(internal)?;
    let mut r = [0u8; 8];
    OsRng.fill_bytes(&mut r);
    let p = dir.join(format!("{}-{}.wav", s.kind, hex::encode(r)));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&p)
        .map_err(internal)?;
    f.write_all(&wav(&s.kind, s.duration, s.seed))
        .map_err(internal)?;
    Ok(Json(
        json!({"path":p,"format":"WAV PCM mono 22050 Hz","ai_tokens":0}),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wav_header() {
        let w = wav("slash", 1.0, 42);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 44144);
        assert_eq!(w, wav("slash", 1.0, 42));
    }
}

#[derive(Deserialize)]
pub struct FileQuery {
    path: String,
}
pub async fn read_file(
    State(a): State<App>,
    h: HeaderMap,
    Json(q): Json<FileQuery>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let p = target(&a, &q.path)?;
    let t = current(&p)?;
    Ok(Json(
        json!({"path":q.path,"base_hash":digest(&t),"content":t}),
    ))
}

/// Stage the stored delivery against its original CEO-supplied script reference.
/// The browser/desktop cannot substitute a different source, path or base digest.
pub async fn stage_delivery(
    State(a): State<App>,
    headers: HeaderMap,
    Path(task): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock {
        return Err(bad("A live company delivery is required"));
    }
    let db = a.db.lock().map_err(internal)?;
    let proposal = delivery_proposal(&db, task)?;
    let id = store_proposal(&a, &db, &proposal)?;
    Ok(Json(json!({"id":id,"state":"pending","changes_applied":false})))
}

fn delivery_proposal(db: &Connection, task: i64) -> ResultApi<Proposal> {
    let (result, context): (String, String) = db.query_row(
        "SELECT t.result,r.context FROM tasks t JOIN studio_mission_tasks mt ON mt.task_id=t.id
        JOIN company_revisions r USING(workflow_id) JOIN company_threads c ON c.id=r.thread_id
        WHERE t.id=?1 AND t.agent='codex' AND mt.phase='delivery' AND t.status='completed'
        AND c.active_revision=r.revision",
        [task],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(internal)?
    .ok_or_else(|| bad("Current Codex delivery required"))?;
    let evidence: Value = serde_json::from_str(&context).map_err(internal)?;
    let script = &evidence["edit_reference"];
    let path = script["path"]
        .as_str()
        .ok_or_else(|| bad("This mission has no scoped script"))?;
    let replaced = result
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("AE_LUAU_REPLACEMENT "))
        .ok_or_else(|| bad("Delivery contains no script replacement"))?;
    let content: String =
        serde_json::from_str(replaced).map_err(|_| bad("Invalid replacement text"))?;
    if content.trim().is_empty() {
        return Err(bad("Empty replacement"));
    }
    let base_hash = if let Some((approved_path, digest, _)) = studio_regression::repair_base(db, task)? {
        if approved_path != path {
            return Err(bad("The Studio repair targets a different file"));
        }
        let checked: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM memory_events e WHERE e.task_id=?1
             AND e.kind=?2 AND json_extract(e.detail,'$.content_hash')=?3
             AND json_extract(e.detail,'$.status')='passed')",
            params![task, if script["regression"].is_object() { "delivery_regression" } else { "delivery_syntax" }, hash(&content)],
            |row| row.get(0),
        ).map_err(internal)?;
        if !checked {
            return Err(bad("The proposed Studio repair needs a passing local check"));
        }
        digest
    } else {
        script["digest"].as_str().unwrap_or("").into()
    };
    Ok(Proposal {
        task_id: task,
        path: path.into(),
        base_hash,
        content,
    })
}

pub(crate) fn stage_studio_repair(a: &App, db: &Connection, task: i64, result: &str) -> ResultApi<()> {
    if result.lines().any(|line| line.starts_with("AE_LUAU_REPLACEMENT "))
        && studio_regression::repair_base(db, task)?.is_some()
    {
        let proposal = delivery_proposal(db, task)?;
        store_proposal(a, db, &proposal)?;
    }
    Ok(())
}

/// Queue the newest scoped delivery for file review if its exact source
/// passed the local compiler. CEO acceptance alone never writes a file.
pub(crate) fn stage_checked_delivery(a: &App, db: &Connection, workflow: i64) -> ResultApi<Option<i64>> {
    if a.mock {
        return Ok(None);
    }
    let task: Option<i64> = db.query_row(
        "SELECT t.id FROM tasks t JOIN studio_mission_tasks mt ON mt.task_id=t.id
         JOIN company_revisions r USING(workflow_id) JOIN company_threads c ON c.id=r.thread_id
         WHERE mt.workflow_id=?1 AND mt.phase='delivery' AND t.agent='codex' AND t.status='completed'
           AND c.active_revision=r.revision AND json_type(r.context,'$.edit_reference')='object'
         ORDER BY t.id DESC LIMIT 1",
        [workflow], |row| row.get(0),
    ).optional().map_err(internal)?;
    let Some(task) = task else { return Ok(None) };
    let proposal = match delivery_proposal(db, task) {
        Ok(proposal) => proposal,
        Err(ApiError(StatusCode::BAD_REQUEST, _)) => return Ok(None),
        Err(error) => return Err(error),
    };
    let checked: bool = db.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM studio_mission_tasks mt JOIN company_revisions r USING(workflow_id)
            JOIN memory_events e ON e.task_id=mt.task_id
            WHERE mt.task_id=?1
              AND e.kind=CASE WHEN json_type(r.context,'$.edit_reference.regression')='object'
                              THEN 'delivery_regression' ELSE 'delivery_syntax' END
              AND json_extract(e.detail,'$.content_hash')=?2 AND json_extract(e.detail,'$.status')='passed'
         )",
        params![task, hash(&proposal.content)], |row| row.get(0),
    ).map_err(internal)?;
    if !checked {
        return Ok(None);
    }
    match store_proposal(a, db, &proposal) {
        Ok(id) => Ok(Some(id)),
        Err(ApiError(StatusCode::BAD_REQUEST | StatusCode::CONFLICT, reason)) => {
            db.execute(
                "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'delivery_stage_blocked',?2)",
                params![task, reason],
            ).map_err(internal)?;
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
