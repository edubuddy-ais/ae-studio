use super::*;

pub async fn project(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let paused = workflow::is_paused(&db).map_err(internal)?;
    Ok(Json(
        json!({"project":a.project,"vault":a.vault,"knowledge":a.knowledge,"data":root(),"can_select_workspace":!a.mock && env::var_os("AE_WORKSPACE_PROFILE").is_some(),"mock":a.mock,"paused":paused}),
    ))
}
// Bounded inventory; contents aren't sent to providers by the scan.
pub async fn scan(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let files=tokio::task::spawn_blocking(move||inventory(&a)).await.map_err(internal)?;
    Ok(Json(json!(files)))
}

pub(crate) fn inventory(a: &App) -> Vec<Value> {
        let mut result=Vec::new();
        for e in WalkDir::new(&a.project).follow_links(false).max_depth(10).sort_by_file_name().into_iter()
            .filter_entry(|e|{let n=e.file_name().to_string_lossy(); !n.starts_with('.') && !["node_modules","target","data"].contains(&n.as_ref())})
            .filter_map(Result::ok).take(10000) {
            if !e.file_type().is_file() || !within(e.path(),&a.project) {continue}
            let ext=e.path().extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();
            if !["lua","luau","json","md","txt","blend","fbx","glb","obj","png","jpg","jpeg","wav","ogg","mp3","rbxl","rbxlx","rbxm","rbxmx","mp4"].contains(&ext.as_str()){continue}
            if let Ok(m)=e.metadata(){result.push(json!({"path":e.path().strip_prefix(&a.project).unwrap_or(e.path()),"kind":ext,"bytes":m.len()}));}
            if result.len()>=500{break}
        }
        result
}
#[derive(Deserialize)]
pub struct Draft {
    prompt: String,
    agent: String,
}
pub async fn draft(
    State(a): State<App>,
    h: HeaderMap,
    Json(d): Json<Draft>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if !["claude", "codex", "gemini"].contains(&d.agent.as_str())
        || d.prompt.trim().is_empty()
        || d.prompt.len() > 16000
    {
        return Err(bad("Select a lead and describe the feature"));
    }
    let prompt=format!("Create a dependency-ordered workflow for this user request. Return ONLY a JSON object matching {{\"title\":\"...\",\"steps\":[{{\"agent\":\"claude\",\"prompt\":\"precise work and acceptance criteria\",\"skills\":[],\"depends_on\":[],\"resources\":[\"models/weapon.blend\"]}}]}}. Agents: claude for modeling, animation and effect implementation, codex for code, gemini for UX/UI layout and references, artist for original UI art, game-pass graphics and textures, vfx-designer for Roblox effect art direction and layered recipes before Claude implementation (when configured). sfx-designer owns synchronized Roblox audio design (when configured). For paired VFX/SFX, plan discussion first: VFX draft, SFX timing critique, VFX revision, SFX final recipe; each depends on earlier turns. Use /v1/audiovisual/plan for the dedicated four-turn discussion and approval-gated local render; never claim it already ran. Claude/Codex implement only after the owner reviews the agreed plan. Do not duplicate ownership. freellmapi-light for small text-only summaries, log triage, short snippet review and checklists (only when configured); use a lead for substantive implementation. The researcher searches public Roblox references only with a separate owner-approved public query via /v1/research/requests or the research_query field of studio missions; never send private project notes to public search. Additional specialist IDs: game-designer (gameplay), level-designer (maps), economy-designer (balance), narrative-designer (story), creative-director (style), technical-artist (asset constraints), security-engineer (defensive review), performance-engineer (profiling), qa-engineer (evidence/test plans), release-manager (readiness, never publishes). Use only relevant agents, minimize repeated context, pass compact handoffs, and never treat an agent decision as owner approval. For studio-wide coordinated work use the dedicated /v1/studio/missions endpoint. One owner per step, at most 12 steps, dependencies are earlier zero-based indexes. No edits; owner must review the plan before it runs. Keep steps distinct, include review and tests as appropriate, do not claim execution. Request:\n{}",d.prompt);
    let id = enqueue(
        &a,
        &NewTask {
            agent: d.agent,
            prompt,
            skills: vec![],
        },
    )?;
    Ok(Json(
        json!({"id":id,"status":"queued","note":"Review JSON result and submit to /v1/workflows explicitly"}),
    ))
}
pub async fn retry(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    // Requeue the same ID to preserve dependency edges. Only failed/cancelled tasks.
    studio_company::allow_retry(&db,id)?;
    let n: i64 = db
        .query_row(
            "SELECT count(*) FROM tasks WHERE status IN ('queued','running','cancelling')",
            [],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if n >= 40 {
        return Err(bad("Queue full"));
    }
    let n=db.execute("UPDATE tasks SET status='queued',result=NULL,decision=NULL WHERE id=?1 AND status IN ('failed','cancelled')",[id]).map_err(internal)?;
    if n == 0 {
        return Err(bad("Only failed or cancelled tasks may be retried"));
    }
    Ok(Json(json!({"id":id,"status":"queued"})))
}
pub async fn stop(State(a): State<App>, h: HeaderMap) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let mut db = a.db.lock().map_err(internal)?;
    let tx = db.transaction().map_err(internal)?;
    tx.execute("INSERT INTO settings(name,value) VALUES('paused','1') ON CONFLICT(name) DO UPDATE SET value='1'",[]).map_err(internal)?;
    let n = tx
        .execute(
            "UPDATE tasks SET status='cancelling' WHERE status='running'",
            [],
        )
        .map_err(internal)?;
    let external = tx
        .execute(
            "UPDATE tasks SET status='external_cancelling' WHERE status='external_running'",
            [],
        )
        .map_err(internal)?;
    tx.commit().map_err(internal)?;
    Ok(Json(
        json!({"paused":true,"cancelling":n,"external_cancelling":external,"note":"Stops local task future. Remote requests may already have consumed quota; external Studio jobs must be stopped independently."}),
    ))
}
pub(crate) fn cancelled(a: &App, id: i64) -> bool {
    a.db.lock()
        .ok()
        .and_then(|db| {
            db.query_row("SELECT status FROM tasks WHERE id=?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .ok()
        })
        .map(|s| s != "running")
        .unwrap_or(true)
}
pub async fn run_interruptible(
    a: &App,
    id: i64,
    t: &NewTask,
    prompt: String,
) -> Result<String, String> {
    if cancelled(a, id) {
        return Err("Cancelled by owner".into());
    }
    if let Some(profile) = studio_regression::task_profile(a, id)? {
        return studio_regression::run(a, id, profile).await;
    }
    let run = async {
        if !a.mock {
            if let Some(review) = company_chat::analyze_references(a, id, &prompt).await? {
                return Ok(review);
            }
        }
        if !a.mock && t.agent=="codex" {
            company_chat::checked_script_delivery(a,id,t,prompt).await
        } else {run_task(a,t,prompt).await}
    };
    tokio::pin!(run);
    loop {
        tokio::select! {r=&mut run=>{return if cancelled(a,id){Err("Cancelled by owner".into())}else{r}},_ = tokio::time::sleep(Duration::from_millis(300))=>{if cancelled(a,id){return Err("Cancelled by owner".into())}}}
    }
}

#[derive(Deserialize)]
pub struct ExternalBegin {
    agent: String,
    scenario: String,
    device: String,
    #[serde(default)]
    deterministic: bool,
}
pub async fn external_begin(
    State(a): State<App>,
    h: HeaderMap,
    Json(d): Json<ExternalBegin>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if a.mock
        || !tester(&d.agent)
        || !d.agent.starts_with(&format!("{}-", d.device))
        || !["pc", "mobile"].contains(&d.device.as_str())
        || d.scenario.trim().is_empty()
        || d.scenario.len() > 6000
    {
        return Err(bad("Invalid live tester profile"));
    }
    if !d.deterministic {
        providers::vision_route(&a).map_err(bad)?;
    }
    let t = NewTask {
        agent: d.agent,
        prompt: providers::redact(
            &a,
            format!(
                "Owner-authorized {} {}: {}",
                d.device,
                if d.deterministic { "Studio console regression" } else { "input simulation" },
                d.scenario
            ),
        ),
        skills: vec!["roblox-playtesting".into()],
    };
    let id = {
        let db = a.db.lock().map_err(internal)?;
        if !workflow::is_paused(&db).map_err(internal)? {
            return Err(bad("Pause the lead queue first"));
        }
        assets::require_idle(&db)?;
        db.execute(
            "INSERT INTO tasks(agent,prompt,skills,status) VALUES(?1,?2,?3,'external_running')",
            params![t.agent, t.prompt, json!(t.skills).to_string()],
        )
        .map_err(internal)?;
        db.last_insert_rowid()
    };
    match workflow::retrieve(&a, id, &t) {
        Ok(context) => Ok(Json(
            json!({"id":id,"context":providers::redact(&a, context)}),
        )),
        Err(e) => {
            if let Ok(db) = a.db.lock() {
                let _=db.execute("UPDATE tasks SET status='failed',result='External context retrieval failed' WHERE id=?1",[id]);
            }
            Err(bad(e))
        }
    }
}
#[derive(Deserialize)]
pub struct Reserve {
    provider: String,
}
pub async fn external_reserve(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(d): Json<Reserve>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if !["groq", "freellmapi"].contains(&d.provider.as_str()) || a.mock {
        return Err(bad("Free reviewer route required"));
    }
    {
        let db = a.db.lock().map_err(internal)?;
        let active: i64 = db
            .query_row(
                "SELECT count(*) FROM tasks WHERE id=?1 AND status='external_running'",
                [id],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if active != 1 {
            return Err(bad("External test not active"));
        }
    }
    budget(&a, &d.provider).map_err(bad)?;
    Ok(Json(json!({"reserved":true})))
}
#[derive(Deserialize)]
pub struct ExternalFinish {
    report: String,
    success: bool,
}
pub async fn external_finish(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
    Json(d): Json<ExternalFinish>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    if d.report.trim().is_empty() || d.report.len() > 48000 {
        return Err(bad("Invalid report"));
    }
    let t = {
        let db = a.db.lock().map_err(internal)?;
        db.query_row("SELECT agent,prompt FROM tasks WHERE id=?1 AND status IN ('external_running','external_cancelling')",[id],|r|Ok(NewTask{agent:r.get(0)?,prompt:r.get(1)?,skills:vec![]})).optional().map_err(internal)?.ok_or_else(||bad("External test not active"))?
    };
    let status = if d.success {
        "awaiting_approval"
    } else {
        "failed"
    };
    let status = workflow::finish(&a, id, &t, status, &d.report, true)?;
    Ok(Json(json!({"id":id,"status":status})))
}

pub async fn external_check(
    State(a): State<App>,
    h: HeaderMap,
    Path(id): Path<i64>,
) -> ResultApi<Json<Value>> {
    auth(&a, &h)?;
    let db = a.db.lock().map_err(internal)?;
    let active: i64 = db
        .query_row(
            "SELECT count(*) FROM tasks WHERE id=?1 AND status='external_running'",
            [id],
            |r| r.get(0),
        )
        .map_err(internal)?;
    if active != 1 {
        return Err(bad("External session stopped"));
    }
    Ok(Json(json!({"active":true})))
}

#[derive(Deserialize)]
pub struct VisionReview {
    instruction: String,
    context: String,
    screenshot: String,
    #[serde(default)]
    final_report: bool,
}

pub async fn external_vision(
    State(a): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<VisionReview>,
) -> ResultApi<Json<Value>> {
    auth(&a, &headers)?;
    if a.mock
        || input.instruction.trim().is_empty()
        || input.instruction.len() > 3500
        || input.context.len() > 40_000
        || input.screenshot.len() > 3_050_000
    {
        return Err(bad("Invalid live screenshot review"));
    }
    let image = input
        .screenshot
        .split_once(",")
        .is_some_and(|(mime, body)| {
            [
                "data:image/png;base64",
                "data:image/jpeg;base64",
                "data:image/webp;base64",
            ]
            .contains(&mime)
                && !body.is_empty()
                && body.len() % 4 == 0
                && body
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
        });
    if !image {
        return Err(bad("Pass a supported embedded screenshot"));
    }
    let (provider, url, config) = providers::vision_route(&a).map_err(bad)?;
    if !external_is_running(&a, id)? {
        return Err(bad("External session stopped"));
    }
    budget(&a, provider).map_err(bad)?;
    let content = json!([
        {"type":"text","text":providers::redact(&a, input.context)},
        {"type":"image_url","image_url":{"url":input.screenshot}}
    ]);
    let result = providers::request_vision(
        &a,
        provider,
        &url,
        config,
        providers::redact(&a, input.instruction),
        content,
        input.final_report,
    )
    .await
    .map_err(bad)?;
    if !external_is_running(&a, id)? {
        return Err(bad("External session stopped"));
    }
    Ok(Json(json!({"output": providers::redact(&a, result)})))
}

fn external_is_running(a: &App, id: i64) -> ResultApi<bool> {
    a.db.lock()
        .map_err(internal)?
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM tasks WHERE id=?1 AND status='external_running')",
            [id],
            |row| row.get(0),
        )
        .map_err(internal)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceSelection { project:String, vault:String }

/// Select the launcher's next isolated project. Never retarget a running queue.
pub async fn select_workspace(State(a):State<App>,headers:HeaderMap,Json(input):Json<WorkspaceSelection>)->ResultApi<Json<Value>>{
    auth(&a,&headers)?;
    if a.mock{return Err(bad("Choose a workspace from the live launcher"));}
    let profile=env::var_os("AE_WORKSPACE_PROFILE").map(PathBuf::from).ok_or_else(||bad("Open Ae Studio with the launcher to select a workspace"))?;
    let directory=|name:&str|{
        let path=PathBuf::from(name);
        if !path.is_absolute() || !path.is_dir(){return Err(bad("Choose an existing absolute directory"));}
        path.canonicalize().map_err(internal)
    };
    let project=directory(input.project.trim())?;
    let vault=directory(input.vault.trim())?;
    if project.starts_with(&vault) || vault.starts_with(&project){return Err(bad("Select separate project and vault folders"));}
    let settings=serde_json::to_string_pretty(&json!({"project":project,"vault":vault})).map_err(internal)?;
    assets::write_atomic(&profile,&settings)?;
    Ok(Json(json!({"state":"saved_for_next_launch","project":project,"vault":vault})))
}
