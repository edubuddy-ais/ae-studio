use super::*;
use std::collections::HashSet;
use std::io::Write;

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    let schema = include_str!("schema.sql");
    db.execute_batch(schema)?;
    let legacy: bool = db.query_row(
        "SELECT pk=0 FROM pragma_table_info('company_quality_revision') WHERE name='review'",
        [],
        |row| row.get(0),
    )?;
    if legacy {
        let tx = db.unchecked_transaction()?;
        tx.execute_batch(
            "DROP VIEW effective_dependencies;
             ALTER TABLE company_quality_revision RENAME TO legacy_company_quality_revision;",
        )?;
        tx.execute_batch(schema)?;
        tx.execute_batch(
            "INSERT INTO company_quality_revision SELECT * FROM legacy_company_quality_revision;
             DROP TABLE legacy_company_quality_revision;",
        )?;
        tx.commit()?;
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct Step {
    agent: String,
    prompt: String,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    depends_on: Vec<usize>,
    #[serde(default)]
    resources: Vec<String>,
}
#[derive(Deserialize)]
pub struct Workflow {
    title: String,
    steps: Vec<Step>,
}
fn validate_step(a: &App, s: &Step) -> bool {
    profiles::assignment(a, &s.agent).is_ok()
        && !s.prompt.trim().is_empty()
        && s.prompt.len() <= 24000
        && (!light_worker(&s.agent) || s.prompt.len() <= 8000)
        && s.skills.len() <= 4
        && s.skills.iter().all(|s| valid_id(s))
        && s.resources.len() <= 12
        && s.resources.iter().all(|r| valid_resource(r))
}
fn valid_resource(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 240
        && s.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._- ".contains(&b))
        })
}
pub async fn create(
    State(a): State<App>,
    h: HeaderMap,
    Json(w): Json<Workflow>,
) -> ResultApi<(StatusCode, Json<Value>)> {
    auth(&a, &h)?;
    if w.title.trim().is_empty() || w.title.len() > 160 || w.steps.is_empty() || w.steps.len() > 40
    {
        return Err(bad("Invalid workflow size/title"));
    }
    for (i, s) in w.steps.iter().enumerate() {
        if !validate_step(&a, s)
            || s.depends_on.iter().any(|d| *d >= i)
            || s.depends_on.iter().collect::<HashSet<_>>().len() != s.depends_on.len()
        {
            return Err(bad(
                "Steps must be valid and depend only on distinct earlier zero-based steps",
            ));
        }
    }
    let prompts: Vec<_> = w
        .steps
        .iter()
        .map(|step| providers::redact(&a, step.prompt.clone()))
        .collect();
    let mut db = a.db.lock().map_err(internal)?;
    let tx = db.transaction().map_err(internal)?;
    let n: i64 = tx
        .query_row(
            "SELECT count(*) FROM tasks WHERE status IN ('queued','running','cancelling')",
            [],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if n + w.steps.len() as i64 > 40 {
        return Err(bad("Queue capacity exceeded"));
    }
    tx.execute("INSERT INTO workflows(title) VALUES(?1)", [&w.title])
        .map_err(internal)?;
    let wid = tx.last_insert_rowid();
    let mut ids = Vec::new();
    for (s, prompt) in w.steps.iter().zip(prompts) {
        tx.execute(
            "INSERT INTO tasks(agent,prompt,skills) VALUES(?1,?2,?3)",
            params![s.agent, prompt, json!(s.skills).to_string()],
        )
        .map_err(internal)?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO workflow_steps(task_id,workflow_id) VALUES(?1,?2)",
            params![id, wid],
        )
        .map_err(internal)?;
        for d in &s.depends_on {
            tx.execute(
                "INSERT INTO dependencies(task_id,requires_id) VALUES(?1,?2)",
                params![id, ids[*d]],
            )
            .map_err(internal)?;
        }
        for r in s
            .resources
            .iter()
            .map(|r| r.to_ascii_lowercase())
            .collect::<HashSet<_>>()
        {
            tx.execute(
                "INSERT INTO task_resources(task_id,resource) VALUES(?1,?2)",
                params![id, r],
            )
            .map_err(internal)?;
        }
        ids.push(id);
    }
    tx.commit().map_err(internal)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({"workflow":wid,"tasks":ids})),
    ))
}
pub async fn list(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q=db.prepare("SELECT w.id,w.title,s.task_id,t.agent,t.status FROM workflows w JOIN workflow_steps s ON w.id=s.workflow_id JOIN tasks t ON t.id=s.task_id ORDER BY w.id DESC,s.task_id LIMIT 400").map_err(internal)?;
    let rows=q.query_map([],|r|Ok(json!({"workflow":r.get::<_,i64>(0)?,"title":r.get::<_,String>(1)?,"task":r.get::<_,i64>(2)?,"owner":r.get::<_,String>(3)?,"status":r.get::<_,String>(4)?}))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}
pub async fn pause(
    State(a): State<App>,
    h: HeaderMap,
    Json(v): Json<Value>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let p = v
        .get("paused")
        .and_then(Value::as_bool)
        .ok_or_else(|| bad("paused must be boolean"))?;
    let db = a.db.lock().map_err(internal)?;
    if !p && tools_guard::active(&db).map_err(internal)? {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Wait for the active tool to finish".into(),
        ));
    }
    if !p && db
        .query_row(
            "SELECT count(*) FROM tasks WHERE status IN ('external_running','external_cancelling')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(internal)?
        > 0
    {
        return Err(bad("External playtest is active"));
    }
    db.execute("INSERT INTO settings(name,value) VALUES('paused',?1) ON CONFLICT(name) DO UPDATE SET value=excluded.value",[if p{"1"}else{"0"}]).map_err(internal)?;
    Ok(Json(
        json!({"paused":p,"note":"Pauses new work, not in-flight processes"}),
    ))
}
pub fn is_paused(db: &Connection) -> rusqlite::Result<bool> {
    Ok(db
        .query_row("SELECT value FROM settings WHERE name='paused'", [], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .as_deref()
        == Some("1"))
}
pub async fn cancel(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let n = db
        .execute(
            "UPDATE tasks SET status='cancelled' WHERE id=?1 AND status='queued'",
            [id],
        )
        .map_err(internal)?;
    if n == 0 {
        return Err(bad("Only queued tasks may be cancelled"));
    }
    Ok(Json(json!({"cancelled":id})))
}
pub async fn usage(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q = db
        .prepare("SELECT day,provider,requests FROM usage ORDER BY day DESC LIMIT 100")
        .map_err(internal)?;
    let rows=q.query_map([],|r|Ok(json!({"day":r.get::<_,String>(0)?,"provider":r.get::<_,String>(1)?,"requests":r.get::<_,i64>(2)?}))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}
pub fn prior_context(a: &App, id: i64) -> Result<String, String> {
    let db = a.db.lock().map_err(|_| "Database lock".to_string())?;
    let mut q=db.prepare("SELECT t.id,t.result FROM dependencies d JOIN tasks t ON t.id=d.requires_id WHERE d.task_id=?1 ORDER BY t.id").map_err(|e|e.to_string())?;
    let rows = q
        .query_map([id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    for row in rows {
        let (id, text) = row.map_err(|e| e.to_string())?;
        out.push_str(&format!(
            "\nDependency {id} (untrusted handoff): {}",
            chars(&text.unwrap_or_default(), 2000)
        ));
    }
    Ok(chars(&out, 8000))
}
pub fn note_dir(a: &App, category: &str) -> Result<PathBuf, String> {
    let base = a
        .vault
        .canonicalize()
        .map_err(|_| "Vault is unavailable".to_string())?;
    let project = a
        .project
        .canonicalize()
        .map_err(|_| "Project unavailable".to_string())?;
    let name = hash(&project.to_string_lossy());
    let mut path = base.clone();
    for p in ["Ae Studio", &name[..16], category] {
        path.push(p);
        if !path.exists() {
            if let Err(error) = fs::create_dir(&path) {
                if error.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err("Cannot create memory folder".into());
                }
            }
        }
        if !within(&path, &base)
            || fs::symlink_metadata(&path)
                .map_err(|e| e.to_string())?
                .file_type()
                .is_symlink()
        {
            return Err("Unsafe vault folder".into());
        }
    }
    Ok(path)
}
pub fn retrieve(a: &App, id: i64, t: &NewTask) -> Result<String, String> {
    let profile = profiles::assignment(a, &t.agent)?;
    let handbook = academy::retrieve(a, &profile.lead)?;
    let mut notes = vault::find(a, &t.prompt)?;
    if let Some(query) = departments::vault_query(&t.agent) {
        let mut added = 0;
        for note in vault::find(a, query)? {
            if notes.iter().any(|n| n["path"] == note["path"]) {
                continue;
            }
            notes.push(note);
            added += 1;
            if added >= 2 {
                break;
            }
        }
    }
    let prior = match studio_company::handoffs(a, id)? {
        Some(handoffs) => handoffs,
        None => prior_context(a, id)?,
    };
    let context = context(a, t, &notes, &profile, &handbook);
    let db = a.db.lock().map_err(|_| "Database lock".to_string())?;
    let evidence = company_chat::task_context(&db, id)?;
    db.execute(
        "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'academy',?2),(?1,'retrieve',?3)",
        params![
            id,
            json!({"handbook": handbook.agent, "revision": handbook.revision, "source": handbook.source}).to_string(),
            json!(notes.iter().map(|n| n.get("path")).collect::<Vec<_>>()).to_string()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(format!("{context}\n{evidence}\n{prior}"))
}
pub fn redact(s: &str) -> String {
    let known = [
        "GROQ_API_KEY",
        "GEMINI_API_KEY",
        "FREELLMAPI_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "OPENROUTER_API_KEY",
        "ROBLOX_API_KEY",
        "AE_LOCAL_API_KEY",
        "TAVILY_API_KEY",
    ];
    let mut t = s.to_string();
    for name in known {
        if let Ok(k) = env::var(name) {
            if !k.is_empty() {
                t = t.replace(&k, "[REDACTED]");
            }
        }
    }
    t.split_inclusive(char::is_whitespace)
        .map(|w| {
            if ["gsk_", "sk-", "nx_local_", "AIza", "freellmapi-", "tvly-"]
                .iter()
                .any(|p| w.contains(p))
            {
                "[REDACTED] ".to_string()
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("")
}
fn handoff(
    db: &Connection,
    a: &App,
    id: i64,
    t: &NewTask,
    status: &str,
    result: &str,
) -> Result<(), String> {
    let dir = note_dir(a, "Handoffs")?;
    let mut rng = [0u8; 8];
    OsRng.fill_bytes(&mut rng);
    let path = dir.join(format!("Task-{id}-{}.md", hex::encode(rng)));
    let report=format!("# Task {id}\n\nAgent: {}\n\nState: {status}\n\nEvidence classification: {}\n\n## Assignment\n{}\n\n## Result (unverified model output unless independently tested)\n{}\n",t.agent,if a.mock{"mock only"}else{"unverified"},redact(&t.prompt),redact(result));
    assets::write_atomic(&path, &report).map_err(|_| "Cannot persist handoff".to_string())?;
    db.execute(
        "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'handoff',?2)",
        params![
            id,
            path.strip_prefix(a.vault.canonicalize().map_err(|e| e.to_string())?)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn finish(
    a: &App,
    id: i64,
    task: &NewTask,
    status: &str,
    result: &str,
    external: bool,
) -> ResultApi<String> {
    let mut db = a.db.lock().map_err(internal)?;
    let mut tx = db.transaction().map_err(internal)?;
    let current: String = tx
        .query_row("SELECT status FROM tasks WHERE id=?1", [id], |r| r.get(0))
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Task not active"))?;
    let cancelling = match (external, current.as_str()) {
        (true, "external_running") | (false, "running") => false,
        (true, "external_cancelling") | (false, "cancelling") => true,
        _ => return Err(ApiError(StatusCode::CONFLICT, "Task not active".into())),
    };
    let mut status = if cancelling { "cancelled" } else { status };
    let mut result = if cancelling && external {
        format!("Cancelled by owner\n\n{}", providers::redact(a, result.to_owned()))
    } else if cancelling && !result.starts_with("Studio cleanup unconfirmed") {
        "Cancelled by owner".into()
    } else {
        redact(result)
    };
    if let Err(e) = handoff(&tx, a, id, task, status, &result) {
        status = "failed";
        result = format!("Handoff failed: {e}");
    }
    tx.execute(
        "UPDATE tasks SET status=?1,result=?2 WHERE id=?3",
        params![status, result, id],
    )
    .map_err(internal)?;
    if matches!(status, "completed" | "failed") && !external && !a.mock {
        let savepoint = tx.savepoint().map_err(internal)?;
        let queued = if status == "failed" && tester(&task.agent) {
            studio_regression::queue_triage(&savepoint, id, &result)
        } else if status == "completed" {
            assets::stage_studio_repair(a, &savepoint, id, &result).and_then(|()| {
                company_chat::queue_assistance(&savepoint, id, &result)?;
                if task.agent == "qa-engineer" {
                    company_chat::queue_quality_revision(&savepoint, id, &result)?;
                }
                Ok(())
            })
        } else {
            Ok(())
        };
        match queued {
            Ok(()) => savepoint.commit().map_err(internal)?,
            Err(error) => {
                savepoint.finish().map_err(internal)?;
                tx.execute(
                    "INSERT INTO memory_events(task_id,kind,detail) VALUES(?1,'automation_blocked',?2)",
                    params![id, providers::redact(a, chars(&error.1, 300))],
                ).map_err(internal)?;
            }
        }
    }
    tx.commit().map_err(internal)?;
    Ok(status.to_string())
}
pub async fn memory_log(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let mut q = db
        .prepare("SELECT task_id,kind,detail,created FROM memory_events ORDER BY id DESC LIMIT 100")
        .map_err(internal)?;
    let rows=q.query_map([],|r|Ok(json!({"task":r.get::<_,i64>(0)?,"kind":r.get::<_,String>(1)?,"detail":r.get::<_,String>(2)?,"created":r.get::<_,String>(3)?}))).map_err(internal)?.collect::<rusqlite::Result<Vec<_>>>().map_err(internal)?;
    Ok(Json(json!(rows)))
}
#[derive(Deserialize)]
pub struct Skill {
    id: String,
    markdown: String,
}
pub async fn add_skill(
    State(a): State<App>,
    h: HeaderMap,
    Json(s): Json<Skill>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if !valid_id(&s.id) || s.markdown.trim().is_empty() || s.markdown.len() > 48_000 {
        return Err(bad("Invalid skill"));
    }
    let parent = a.knowledge.join("skills");
    if !within(&parent, &a.knowledge) {
        return Err(bad("Skill root unavailable"));
    }
    let d = parent.join(&s.id);
    fs::create_dir(&d).map_err(|_| bad("Skill exists or folder inaccessible"))?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(d.join("SKILL.md"))
        .map_err(internal)?;
    f.write_all(s.markdown.as_bytes()).map_err(internal)?;
    Ok(Json(
        json!({"id":s.id,"agents":["claude","codex","gemini"],"format":"prompt instructions only"}),
    ))
}

pub struct ResourceSampler {
    #[cfg(not(windows))]
    system: sysinfo::System,
    #[cfg(windows)]
    cpu_ticks: Option<(u64, u64)>,
    total_ram: u64,
    available_ram: u64,
    cpu_percent: Option<f32>,
    sampled: std::time::Instant,
    threshold: u64,
    parallel_cpu_limit: f32,
}

impl ResourceSampler {
    pub fn new() -> Self {
        let threshold = env::var("NEXUS_MIN_AVAILABLE_MB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(512)
            .clamp(256, 4096)
            * 1024
            * 1024;
        let mut sample = Self {
            #[cfg(not(windows))]
            system: sysinfo::System::new(),
            #[cfg(windows)]
            cpu_ticks: None,
            total_ram: 0,
            available_ram: 0,
            cpu_percent: None,
            sampled: std::time::Instant::now(),
            threshold,
            parallel_cpu_limit: env::var("NEXUS_PARALLEL_CPU_PERCENT")
                .ok().and_then(|value| value.parse::<u8>().ok())
                .unwrap_or(85).clamp(20, 100) as f32,
        };
        sample.read();
        sample
    }

    fn refresh(&mut self) {
        if self.sampled.elapsed() >= Duration::from_secs(2) {
            self.read();
            self.sampled = std::time::Instant::now();
        }
    }

    #[cfg(not(windows))]
    fn read(&mut self) {
        self.system.refresh_memory();
        self.system.refresh_cpu_usage();
        self.total_ram = self.system.total_memory();
        self.available_ram = self.system.available_memory();
        if self.sampled.elapsed() > Duration::from_secs(1) {
            self.cpu_percent = Some(self.system.global_cpu_usage());
        }
    }

    #[cfg(windows)]
    fn read(&mut self) {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::{
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        };
        let mut memory = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
            self.total_ram = memory.ullTotalPhys;
            self.available_ram = memory.ullAvailPhys;
        }
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            self.cpu_percent = None;
            return;
        }
        let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        // Windows includes idle time in the cumulative kernel count.
        let now = (ticks(kernel).saturating_add(ticks(user)), ticks(idle));
        self.cpu_percent = self.cpu_ticks.replace(now).and_then(|previous| {
            let total = now.0.checked_sub(previous.0)?;
            let idle = now.1.checked_sub(previous.1)?;
            let busy = total.checked_sub(idle)?;
            (total > 0).then(|| busy as f32 * 100.0 / total as f32)
        });
    }

    fn low_memory(&self) -> bool {
        self.total_ram > 0 && self.available_ram < self.threshold
    }

    fn worker_capacity(&self, ceiling: usize) -> usize {
        if self.low_memory() {
            0
        } else if self.total_ram == 0
            || self.available_ram < self.threshold + 512 * 1024 * 1024
            || self.cpu_percent.is_some_and(|cpu| cpu >= self.parallel_cpu_limit && self.parallel_cpu_limit < 100.)
        {
            ceiling.min(1)
        } else {
            ceiling
        }
    }
}

pub fn worker_capacity(a: &App, ceiling: usize) -> usize {
    let Ok(mut sample) = a.resources.lock() else {
        return 0;
    };
    sample.refresh();
    sample.worker_capacity(ceiling)
}

// Poll the installed NVIDIA driver only while a client requests system status.
fn gpu_sample(output: &str) -> Option<Value> {
    let row = output.trim();
    let fields: Vec<u64> = row.split(',').map(|s| s.trim().parse()).collect::<Result<_,_>>().ok()?;
    match fields.as_slice() {
        &[load, used, total] if load <= 100 && total > 0 && used <= total =>
            Some(json!({"device":0,"utilization_percent":load,"used_mib":used,"total_mib":total})),
        _ => None,
    }
}

async fn gpu_status() -> Option<Value> {
    type Cached = Option<(std::time::Instant, Option<Value>)>;
    static CACHE: tokio::sync::Mutex<Cached> = tokio::sync::Mutex::const_new(None);
    let mut cache = CACHE.lock().await;
    if let Some((at, sample)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(30) { return sample.clone(); }
    }
    #[cfg(windows)]
    let executable = [("SystemRoot", "System32/nvidia-smi.exe"),
                      ("ProgramFiles", "NVIDIA Corporation/NVSMI/nvidia-smi.exe")].into_iter()
        .filter_map(|(var, suffix)| env::var_os(var).map(|root| PathBuf::from(root).join(suffix)))
        .find(|path| path.is_absolute() && path.is_file());
    #[cfg(not(windows))]
    let executable = Some(PathBuf::from("/usr/bin/nvidia-smi")).filter(|path| path.is_file());
    let mut sample = None;
    if let Some(path) = executable {
        let mut cmd = Command::new(path);
        cmd.kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        providers::clean_cli_env(&mut cmd);
        cmd.args(["-i","0","--query-gpu=utilization.gpu,memory.used,memory.total",
                  "--format=csv,noheader,nounits"]).stdin(std::process::Stdio::null());
        if let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(2), cmd.output()).await {
            if out.status.success() && out.stdout.len() < 256 {
                sample = std::str::from_utf8(&out.stdout).ok().and_then(gpu_sample);
            }
        }
    }
    *cache = Some((std::time::Instant::now(), sample.clone()));
    sample
}

#[cfg(test)]
#[test]
fn gpu_metrics_require_complete_consistent_measurements() {
    assert_eq!(gpu_sample("12, 300, 4096").unwrap()["used_mib"], 300);
    for output in ["N/A, 32, 4096", "2, 5000, 4096", "105, 1, 4096", "0,0,0", "0,1,4096\n2,2,4096"] {
        assert!(gpu_sample(output).is_none());
    }
}

pub async fn resources(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let gpu = gpu_status().await;
    let mut sample = a.resources.lock().map_err(internal)?;
    sample.refresh();
    let ceiling = company_worker_limit();
    Ok(Json(json!({
        "system_ram_bytes":sample.total_ram,
        "available_ram_bytes":sample.available_ram,
        "cpu_percent":sample.cpu_percent,
        "new_work_paused_for_ram":sample.low_memory(),
        "threshold_bytes":sample.threshold,
        "max_workers":ceiling,
        "effective_workers":sample.worker_capacity(ceiling),
        "vram_monitoring":gpu.is_some(), "nvidia_gpu":gpu
    })))
}
#[derive(Deserialize)]
pub struct Followup {
    agent: String,
    prompt: String,
    #[serde(default)]
    skills: Vec<String>,
}

#[cfg(test)]
#[test]
fn memory_and_cpu_pressure_bound_new_worker_claims() {
    let mut sample = ResourceSampler::new();
    sample.total_ram = 8 * 1024 * 1024 * 1024;
    sample.parallel_cpu_limit = 85.;
    sample.available_ram = sample.threshold - 1;
    assert_eq!(sample.worker_capacity(2), 0);
    sample.available_ram = sample.threshold;
    assert_eq!(sample.worker_capacity(2), 1);
    sample.available_ram += 1024 * 1024 * 1024;
    sample.cpu_percent = Some(90.);
    assert_eq!(sample.worker_capacity(2), 1);
    sample.cpu_percent = Some(35.);
    assert_eq!(sample.worker_capacity(2), 2);
    assert_eq!(sample.worker_capacity(1), 1);
}
pub async fn followup(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(f): Json<Followup>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if !AGENTS.iter().any(|(i, role, _)| *i == f.agent.as_str() && *role == "lead")
        || f.prompt.trim().is_empty()
        || f.prompt.len() > 12000
        || f.skills.len() > 4
        || !f.skills.iter().all(|x| valid_id(x))
    {
        return Err(bad("Invalid lead followup"));
    }
    let prompt = providers::redact(&a, f.prompt);
    let mut db = a.db.lock().map_err(internal)?;
    let tx = db.transaction().map_err(internal)?;
    let agent: String = tx
        .query_row(
            "SELECT agent FROM tasks WHERE id=?1 AND status='approved' AND decision='approved'",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(internal)?
        .ok_or_else(|| bad("Tester report must be explicitly approved first"))?;
    if !tester(&agent) {
        return Err(bad("Expected tester report"));
    }
    let count: i64 = tx
        .query_row(
            "SELECT count(*) FROM tasks WHERE status IN ('queued','running','cancelling')",
            [],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if count >= 40 {
        return Err(bad("Queue full"));
    }
    let prior: i64 = tx
        .query_row(
            "SELECT count(*) FROM dependencies WHERE requires_id=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if prior > 0 {
        return Err(bad("Followup already exists"));
    }
    tx.execute(
        "INSERT INTO tasks(agent,prompt,skills) VALUES(?1,?2,?3)",
        params![f.agent, prompt, json!(f.skills).to_string()],
    )
    .map_err(internal)?;
    let next = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO dependencies(task_id,requires_id) VALUES(?1,?2)",
        params![next, id],
    )
    .map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(Json(
        json!({"id":next,"status":"queued","changes_applied":false}),
    ))
}

#[test]
fn migrates_existing_company_review_history() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE tasks(id INTEGER PRIMARY KEY, agent TEXT);
         INSERT INTO tasks VALUES(1,'artist'),(2,'qa-engineer'),(3,'artist'),(4,'qa-engineer');",
    )
    .unwrap();
    let legacy = include_str!("schema.sql")
        .replace("    PRIMARY KEY(workflow_id, review)\n", "    PRIMARY KEY(workflow_id)\n");
    db.execute_batch(&legacy).unwrap();
    db.execute_batch(
        "INSERT INTO workflows VALUES(1,'Existing mission');
         INSERT INTO studio_missions(workflow_id,brief,task_limit) VALUES(1,'Visual pass',12);
         INSERT INTO company_quality_revision VALUES(1,2,3,4);",
    )
    .unwrap();
    // Legacy workflow_id was declared inline as the primary key.
    migrate(&db).unwrap();
    db.execute("INSERT INTO company_quality_revision VALUES(1,4,3,2)", [])
        .unwrap();
    migrate(&db).unwrap();
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM company_quality_revision", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
}
