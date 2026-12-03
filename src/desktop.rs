#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "desktop_office.rs"]
mod office;
mod desktop_gallery;
mod local_imports;
mod desktop_imports;
mod chat_limits;
#[path = "desktop_home.rs"]
mod home;
#[path = "desktop_company.rs"]
mod company_ui;
#[path = "desktop_chat.rs"]
mod chat_ui;
#[path = "desktop_collaboration.rs"]
mod collaboration_ui;
#[path = "desktop_checkpoints.rs"]
mod checkpoint_ui;
#[path = "desktop_pages.rs"]
mod pages;
#[path = "desktop_ui.rs"]
mod skin;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Shape, Stroke, Vec2};
use home::{agent_label, column, file_label, row_heading, state_color, status_label};
use serde_json::{json, Value};
use skin::{Icon, MUTED};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
// Existing tool views retain their route IDs for deep links and project history.
const PAGES: [(usize, Icon, &str); 7] = [
    (0, Icon::Home, "Home"), (9, Icon::Folder, "Projects"), (8, Icon::Cube, "Company"),
    (1, Icon::Team, "My Team"), (5, Icon::Brain, "Knowledge"), (6, Icon::Image, "Assets"),
    (7, Icon::Settings, "Settings"),
];
const LEADS: [&str; 3] = ["claude", "codex", "gemini"];
const SPECIALISTS: [&str;15] = ["freellmapi-light","vfx-designer","sfx-designer","researcher","artist","game-designer","qa-engineer","performance-engineer","level-designer","security-engineer","technical-artist","economy-designer","creative-director","narrative-designer","release-manager"];
const TESTERS: [&str; 6] = [
    "pc-8-10",
    "pc-13-16",
    "pc-18-plus",
    "mobile-8-10",
    "mobile-13-16",
    "mobile-18-plus",
];
const REFRESH_INTERVAL: Duration = Duration::from_secs(4);
struct Request {
    tag: String,
    path: String,
    body: Option<Value>,
}
struct Reply {
    tag: String,
    result: Result<Value, String>,
}
fn network(
    key: String,
    port: u16,
    ctx: egui::Context,
) -> (mpsc::Sender<Request>, mpsc::Receiver<Reply>) {
    let (tx, rx) = mpsc::channel::<Request>();
    let (out, back) = mpsc::channel();
    std::thread::spawn(move || {
        let client = match reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            .build()
        {
            Ok(c) => c,
            Err(_) => return,
        };
        while let Ok(r) = rx.recv() {
            let url = format!("http://127.0.0.1:{port}{}", r.path);
            let req = match r.body {
                Some(b) => client.post(url).json(&b),
                None => client.get(url),
            }
            .bearer_auth(&key);
            let req = if r.path.starts_with("/v1/roblox/uploads/") || matches!(r.tag.as_str(),"company_message"|"company_model_rendered") {
                req.timeout(Duration::from_secs(100))
            } else {
                req
            };
            let result = (|| {
                let resp = req.send().map_err(|_| {
                    "Backend unavailable. Check launcher and local key.".to_string()
                })?;
                let status = resp.status();
                let v: Value = resp
                    .json()
                    .map_err(|_| "Invalid backend response".to_string())?;
                if status.is_success() {
                    Ok(v)
                } else {
                    Err(format!(
                        "HTTP {status}: {}",
                        v["error"].as_str().unwrap_or("Request failed")
                    ))
                }
            })();
            if out.send(Reply { tag: r.tag, result }).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    (tx, back)
}
fn txt(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
fn items(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}
struct Studio {
    ctx: egui::Context,
    office: office::Office,
    office_sync: Option<Instant>,
    metal: egui::TextureHandle,
    skies: [egui::TextureHandle;2],
    studio_views: [egui::TextureHandle;2],
    mark: egui::TextureHandle,
    night_theme: bool,
    team_query: String,
    evening: f32,
    appearance_file: Option<PathBuf>,
    account_setup_file: Option<PathBuf>,
    account_setup_open: bool,
    account_confirmation: Option<(String, String)>,
    account_poll: Instant,
    concept: Option<egui::TextureHandle>,
    sprites: [egui::TextureHandle; 3],
    new_task_open: bool,
    new_task_pending: bool,
    search_open: bool,
    search_needs_focus: bool,
    search_input: String,
    diagnostics_open: bool,
    inventory_project: String,
    next_project:String,
    next_vault:String,
    studio_tab: usize,
    page_transition: Option<Instant>,
    tx: mpsc::Sender<Request>,
    rx: mpsc::Receiver<Reply>,
    cache: HashMap<String, Value>,
    pending: usize,
    last: Instant,
    page: usize,
    notice: String,
    agent: String,
    prompt: String,
    skill: String,
    plan: pages::WorkflowDraft,
    plan_source: String,
    workflow_tab: usize,
    company: company_ui::CompanyPanel,
    chat: chat_ui::CompanyChat,
    collaboration: collaboration_ui::Collaboration,
    checkpoints: checkpoint_ui::CheckpointPanel,
    brain_tab: usize,
    playtest_device: usize,
    gameplay_marker: String,
    gallery: desktop_gallery::Gallery,
    library_selection: Option<String>,
    library_preview: Option<egui::TextureHandle>,
    generated_selection:Option<i64>,
    generated_preview:Option<egui::TextureHandle>,
    generated_destination:String,
    reuse_selection: Option<i64>,
    reuse_destination: String,
    playtest_preview: Option<(String, i64, egui::TextureHandle)>,
    note_selection: usize,
    verified_id: String,
    verified_md: String,
    verified_revision: String,
    upload_file: String,
    mcp_file: String,
    plan_agent: String,
    selected: i64,
    query: String,
    skill_id: String,
    skill_md: String,
    provider_key: String,
    provider_choice: String,
    provider_check_pending: bool,
    ai_settings_draft: Option<Value>,
    provider_model: String,
    provider_free: bool,
    file: String,
    edit: String,
    base_hash: String,
    proposal_task: String,
    followup: String,
    followup_agent: String,
    profile_id: String,
    profile_name: String,
    profile_lead: String,
    profile_model: String,
    profile_instructions: String,
    profile_skills: String,
    filter: String,
    sound: String,
    duration: f32,
    scene: String,
    tool_server: String,
    tool_file: String,
    tool_result: String,
    tool_busy: bool,
    pending_tool: Option<(String, Vec<String>)>,
    tool_lease: Option<String>,
    tool_tx: mpsc::Sender<String>,
    tool_rx: mpsc::Receiver<String>,
    mesh: Vec<Tri>,
    mesh_textures: Vec<egui::TextureHandle>,
    yaw: f32,
    animate: bool,
    auto_refresh: bool,
}
#[derive(Clone, serde::Deserialize)]
struct Tri {
    p: [[f32; 3]; 3],
    c: [f32; 3],
    texture: Option<usize>,
    uv: Option<[[f32; 2]; 3]>,
}
#[derive(serde::Deserialize)]
struct PreviewTexture { width: usize, height: usize, rgba: String }

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum PreviewSnapshot {
    Materials(Vec<Tri>),
    Textured { faces: Vec<Tri>, textures: Vec<PreviewTexture> },
}

impl PreviewSnapshot {
    fn decode(self) -> Option<(Vec<Tri>, Vec<egui::ColorImage>)> {
        use base64::Engine;
        let (faces, textures) = match self {
            Self::Materials(faces) => (faces, Vec::new()),
            Self::Textured { faces, textures } => (faces, textures),
        };
        if faces.is_empty() || faces.len() > 3000 || textures.len() > 4 { return None; }
        let mut images = Vec::new();
        for t in textures {
            if !(1..=128).contains(&t.width) || !(1..=128).contains(&t.height) { return None; }
            let rgba = base64::engine::general_purpose::STANDARD.decode(t.rgba).ok()?;
            if rgba.len() != 4*t.width*t.height { return None; }
            images.push(egui::ColorImage::from_rgba_unmultiplied([t.width,t.height], &rgba));
        }
        if faces.iter().any(|tri| match (tri.texture, tri.uv) {
            (Some(i), Some(uv)) => i >= images.len() || !uv.iter().flatten().all(|x| x.is_finite()),
            (None, None) => false,
            _ => true,
        }) { return None; }
        Some((faces,images))
    }
}
impl Studio {
    fn new(cc: &eframe::CreationContext<'_>, key: String, port: u16) -> Self {
        let ctx = cc.egui_ctx.clone();
        skin::configure(&ctx);
        let appearance_file = std::env::var_os("DRZ_APPEARANCE_FILE").map(PathBuf::from)
            .or_else(||std::env::var_os("NEXUS_DATA").map(|dir|PathBuf::from(dir).join("appearance")));
        let appearance=appearance_file.as_ref().and_then(|path|std::fs::read_to_string(path).ok()).unwrap_or_default();
        let account_setup_file = appearance_file.as_ref().map(|file| file.with_file_name("account-setup-seen"));
        let account_setup_open = account_setup_file.as_ref().is_some_and(|file| !file.exists());
        let night_theme=appearance.lines().next()==Some("night");
        let animate=!appearance.lines().any(|line|line=="reduced");
        let metal = skin::metal_texture(&ctx);
        let sprites = skin::sprites(&ctx);
        let concept = skin::texture(
            &ctx,
            "project-concept",
            include_bytes!("desktop_assets/project-concept.jpg"),
        );
        let (tx, rx) = network(key, port, ctx.clone());
        let (tool_tx, tool_rx) = mpsc::channel();
        let mut s = Self {
            office: office::Office::new(&ctx),
            office_sync: None,
            ctx,
            metal,
            sprites,
            skies: [
                skin::texture(&cc.egui_ctx,"sunset",include_bytes!("desktop_assets/sky-sunset.png")).expect("bundled sunset artwork"),
                skin::texture(&cc.egui_ctx,"night",include_bytes!("desktop_assets/sky-night.png")).expect("bundled night artwork"),
            ],
            studio_views: [
                skin::texture(&cc.egui_ctx,"studio sunset",include_bytes!("desktop_assets/terrace-sunset.jpg")).expect("bundled studio artwork"),
                skin::texture(&cc.egui_ctx,"studio night",include_bytes!("desktop_assets/terrace-night.jpg")).expect("bundled studio artwork"),
            ],
            mark: skin::texture(&cc.egui_ctx,"DRZ Collective mark",include_bytes!("desktop_assets/drz-mark.png")).expect("bundled mark"),
            team_query:String::new(),
            night_theme, evening: if night_theme {1.0}else{0.0},appearance_file,
            account_setup_file, account_setup_open, account_confirmation: None,
            account_poll: Instant::now(),
            concept,
            new_task_open: false,
            new_task_pending: false,
            search_open: false,
            search_needs_focus: false,
            search_input: String::new(),
            diagnostics_open: false,
            inventory_project: String::new(),
            next_project:String::new(),next_vault:String::new(),
            studio_tab: 0,
            page_transition: None,
            tx,
            rx,
            cache: HashMap::new(),
            pending: 0,
            last: Instant::now(),
            page: 0,
            notice: "Connecting to local backend…".into(),
            agent: "claude".into(),
            prompt: String::new(),
            skill: String::new(),
            plan: serde_json::from_str(include_str!("../templates/weapon-workflow.json"))
                .unwrap_or_default(),
            plan_source: String::new(),
            workflow_tab: 0,
            company: company_ui::CompanyPanel::default(),
            chat: chat_ui::CompanyChat::load(),
            collaboration: collaboration_ui::Collaboration::default(),
            checkpoints: checkpoint_ui::CheckpointPanel::default(),
            brain_tab: 0,
            playtest_device: 0,
            gameplay_marker: String::new(),
            gallery: desktop_gallery::Gallery::new(cc.egui_ctx.clone()),
            library_selection: None,
            library_preview: None,
            generated_selection:None,generated_preview:None,generated_destination:String::new(),
            reuse_selection: None,
            reuse_destination: String::new(),
            playtest_preview: None,
            note_selection: 0,
            verified_id: String::new(),
            verified_md: String::new(),
            verified_revision: String::new(),
            upload_file: String::new(),
            mcp_file: String::new(),
            plan_agent: "claude".into(),
            selected: 0,
            query: String::new(),
            skill_id: String::new(),
            skill_md: String::new(),
            provider_key: String::new(),
            provider_choice: "auto".into(),
            provider_check_pending: false,
            ai_settings_draft: None,
            provider_model: String::new(),
            provider_free: false,
            file: String::new(),
            edit: String::new(),
            base_hash: String::new(),
            proposal_task: String::new(),
            followup: String::new(),
            followup_agent: "codex".into(),
            profile_id: String::new(),
            profile_name: String::new(),
            profile_lead: "codex".into(),
            profile_model: String::new(),
            profile_instructions: String::new(),
            profile_skills: String::new(),
            filter: String::new(),
            sound: "slash".into(),
            duration: 1.0,
            scene: String::new(),
            tool_server: "Roblox_Studio".into(),
            tool_file: String::new(),
            tool_result: String::new(),
            tool_busy: false,
            pending_tool: None,
            tool_lease: None,
            tool_tx,
            tool_rx,
            mesh: vec![],
            mesh_textures: Vec::new(),
            yaw: 0.4,
            animate,
            auto_refresh: true,
        };
        s.refresh();
        s
    }
    fn send(&mut self, tag: &str, path: &str, body: Option<Value>) {
        if self
            .tx
            .send(Request {
                tag: tag.into(),
                path: path.into(),
                body,
            })
            .is_ok()
        {
            self.pending += 1
        } else {
            self.notice = "Network worker closed".into()
        }
    }
    fn refresh(&mut self) {
        for (tag, path) in [
            ("health", "/health"),
            ("agents", "/v1/agents"),
            ("tasks", "/v1/tasks"),
            ("project", "/v1/project"),
            ("resources", "/v1/resources"),
            ("providers", "/v1/providers"),
            ("usage", "/v1/usage"),
        ] {
            self.send(tag, path, None)
        }
        match self.page {
            0 => self.refresh_chat(),
            2 if self.workflow_tab == 3 => self.refresh_company(),
            2 if self.workflow_tab == 4 => self.refresh_checkpoints(),
            2 => {
                self.send("workflows", "/v1/workflows", None);
                self.send("proposals", "/v1/proposals", None)
            }
            7 => self.send("ai_settings", "/v1/settings/ai", None),
            3 => self.refresh_collaboration(),
            5 => {
                self.send("memory_events", "/v1/memory/events", None);
                self.send("skills", "/v1/skills", None)
            }
            _ => {}
        }
        self.last = Instant::now()
    }
    fn data(&self, k: &str) -> Value {
        self.cache.get(k).cloned().unwrap_or(Value::Null)
    }
    fn mutate(&mut self, path: &str, body: Value) {
        self.send("action", path, Some(body))
    }
    fn collect(&mut self) {
        while let Ok(r) = self.rx.try_recv() {
            self.pending = self.pending.saturating_sub(1);
            if r.tag == "provider_check" {
                self.provider_check_pending = false;
                self.provider_model.clear();
                self.provider_free = false;
            }
            if r.tag == "submitted_task" {
                self.new_task_pending = false;
            }
            match r.result {
                Ok(v) => {
                    if r.tag == "submitted_task" || r.tag == "action" || r.tag == "connection_saved"
                    {
                        if r.tag == "connection_saved" {
                            self.cache.remove("provider_check");
                        }
                        if r.tag == "submitted_task" {
                            self.prompt.clear();
                            self.new_task_open = false;
                        }
                        self.notice = if let Some(path) = v["path"].as_str() {
                            format!("Created {}", file_label(path))
                        } else if v["status"] == "queued" {
                            "Task queued".into()
                        } else if let Some(state) = v["state"].as_str() {
                            format!("Change {}", status_label(state))
                        } else {
                            "Workspace updated".into()
                        };
                        self.cache.insert("last_action".into(), v);
                        if self.pending == 0 {
                            self.refresh();
                        }
                    } else if self.chat_reply(&r.tag, &v) || self.collaboration_reply(&r.tag, &v) {
                        continue;
                    } else if self.checkpoint_reply(&r.tag, &v) {
                        continue;
                    } else if r.tag == "reusable_saved" {
                        self.notice = "Saved the exact asset to the reusable library".into();
                        self.reuse_selection = v["id"].as_i64();
                        self.reuse_destination.clear();
                        self.send("reusable", "/v1/library/reusable", None);
                    } else if r.tag == "local_import_saved" {
                        self.notice = match v["destination"].as_str() {
                            Some("vault") => format!("Imported {} Markdown notes into the vault", v["notes"]),
                            Some("extract") => format!("Extracted {} files to {}", v["entries"], txt(&v, "path")),
                            _ => format!("Saved {}", txt(&v, "path")),
                        };
                        self.send("inventory", "/v1/project/scan", None);
                    } else if r.tag == "reusable_added" {
                        self.notice = format!("Added {}", txt(&v,"path"));
                        self.send("inventory", "/v1/project/scan", None);
                    } else if r.tag == "mission_created" {
                        self.company.created(&v);
                        self.cache.remove("mission_preview");
                        self.notice = "Mission added to the roadmap".into();
                        self.refresh_company();
                    } else if r.tag == "ai_settings_saved" {
                        self.ai_settings_draft = None;
                        self.cache.insert("ai_settings".into(), v);
                        self.notice = "AI models and request budgets saved".into();
                    } else if r.tag=="workspace_saved" {
                        self.notice="Workspace saved. Reopen DRZ Collective to switch projects.".into();
                    } else if r.tag == "verified_loaded" || r.tag=="verified_archived" {
                        if v["id"]==self.verified_id {
                            self.verified_md=txt(&v,"markdown");
                            self.verified_revision=if r.tag=="verified_loaded"{txt(&v,"revision")}else{String::new()};
                            self.notice=if r.tag=="verified_loaded"{"Verified note loaded"}else{"Archived the reviewed revision"}.into();
                        }
                    } else if r.tag == "verified_saved" {
                        if v["id"] == self.verified_id {
                            self.verified_revision = txt(&v, "revision");
                        }
                        self.notice = "Verified note saved to the project vault".into();
                    } else if r.tag == "tool_reserve" {
                        if let (Some(lease), Some((mode, args))) =
                            (v["lease"].as_str(), self.pending_tool.take())
                        {
                            self.tool_lease = Some(lease.to_owned());
                            self.spawn_tool(mode, args);
                        } else {
                            self.tool_busy = false;
                            self.tool_result = "Tool reservation failed".into();
                        }
                    } else if r.tag == "file" {
                        self.edit = txt(&v, "content");
                        self.base_hash = txt(&v, "base_hash");
                        self.notice =
                            "File read; edits are local until submitted and approved.".into();
                    } else {
                        if r.tag == "health" {
                            self.notice = if self.notice.starts_with("Connecting") {
                                "Backend connected".into()
                            } else {
                                self.notice.clone()
                            }
                        }
                        if r.tag == "inventory" {
                            self.gallery.invalidate();
                        }
                        if r.tag == "project" {
                            let project = txt(&v, "project");
                            if self.inventory_project != project && !project.is_empty() {
                                self.inventory_project = project;
                                self.cache.remove("inventory");
                                self.library_selection = None;
                                self.gallery.invalidate();
                                self.library_preview = None;
                                self.playtest_preview = None;
                                self.send("inventory", "/v1/project/scan", None);
                            }
                        }
                        if r.tag=="agents" {
                            self.office.families=v.as_array().into_iter().flatten().filter_map(|a|{
                                Some((a["id"].as_str()?.to_owned(),office::FAMILIES.iter().position(|f|Some(*f)==a["mascot"].as_str())?))
                            }).collect();
                        }
                        if r.tag == "tasks" { self.office_sync = Some(Instant::now()); }
                        self.cache.insert(r.tag, v);
                    }
                }
                Err(e) => {
                    self.cache.remove(&r.tag);
                    if r.tag == "tool_reserve" {
                        self.pending_tool = None;
                        self.tool_busy = false;
                    }
                    self.notice = e;
                }
            }
        }
        while let Ok(s) = self.tool_rx.try_recv() {
            self.tool_busy = false;
            self.tool_result = s;
            if let Some(lease) = self.tool_lease.take() {
                self.send(
                    "tool_release",
                    "/v1/tools/end",
                    Some(json!({"lease":lease})),
                );
            }
            if self.pending == 0 {
                self.refresh();
            }
        }
    }
    fn agent_select(ui: &mut egui::Ui, id: &str, value: &mut String, all: bool) {
        egui::ComboBox::from_id_salt(id)
            .selected_text(agent_label(value))
            .show_ui(ui, |ui| {
                for a in LEADS {
                    ui.selectable_value(value, a.into(), agent_label(a));
                }
                if all {
                    for a in SPECIALISTS { ui.selectable_value(value,a.into(),agent_label(a)); }
                    for a in TESTERS {
                        ui.selectable_value(value, a.into(), agent_label(a));
                    }
                }
            });
    }
    fn stats(&self, ui: &mut egui::Ui) {
        let r = self.data("resources");
        let total = r["system_ram_bytes"].as_u64().unwrap_or(0);
        let free = r["available_ram_bytes"].as_u64().unwrap_or(0);
        let used = total.saturating_sub(free);
        ui.horizontal_wrapped(|ui| {
            ui.label("Local • one worker");
            ui.separator();
            if total > 0 {
                ui.label(format!(
                    "System RAM {:.1}/{:.1} GiB",
                    used as f64 / 1073741824.,
                    total as f64 / 1073741824.
                ));
                ui.add(egui::ProgressBar::new(used as f32 / total as f32).desired_width(100.));
            } else {
                ui.label("RAM unavailable");
            }
            if r["new_work_paused_for_ram"] == true {
                ui.colored_label(Color32::YELLOW, "Memory gate active");
            }
        });
    }
    fn submit(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let agents = items(&self.data("agents"));
            if agents.is_empty() {
                Self::agent_select(ui, "task-agent", &mut self.agent, true);
            } else {
                let current = agents
                    .iter()
                    .find(|p| p["id"] == self.agent)
                    .and_then(|p| p["name"].as_str())
                    .unwrap_or_else(|| agent_label(&self.agent))
                    .to_owned();
                egui::ComboBox::from_id_salt("task-agent")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for profile in &agents {
                            let id = txt(profile, "id");
                            let label = profile["name"]
                                .as_str()
                                .unwrap_or_else(|| agent_label(&id))
                                .to_owned();
                            ui.selectable_value(&mut self.agent, id, label);
                        }
                    });
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.skill)
                    .hint_text("Shared skill IDs (optional)"),
            );
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.prompt)
                .margin(egui::Margin::same(8))
                .hint_text("Describe the task and what a successful result looks like…")
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled_ui(
                !self.prompt.trim().is_empty() && !self.new_task_pending,
                |ui| skin::button(ui, Icon::Plus, "Queue task", true),
            )
            .inner
            .clicked()
        {
            let skills: Vec<_> = self
                .skill
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            let pending = self.pending;
            self.send(
                "submitted_task",
                "/v1/tasks",
                Some(json!({"agent":self.agent,"prompt":self.prompt,"skills":skills})),
            );
            self.new_task_pending = self.pending > pending;
        }
    }
    fn launch(&mut self, mode: &str, args: Vec<String>) {
        if self.tool_busy {
            return;
        }
        if self.pending != 0 {
            self.notice = "Wait for the latest status refresh.".into();
            return;
        }
        let p = self.data("project");
        if p["mock"] != false {
            self.notice = "External tools disabled unless live backend is connected".into();
            return;
        }
        if p["paused"] != true
            || items(&self.data("tasks")).iter().any(|x| {
                [
                    "running",
                    "cancelling",
                    "external_running",
                    "external_cancelling",
                ]
                .contains(&x["status"].as_str().unwrap_or(""))
            })
        {
            self.notice =
                "Pause the queue in Workflow, wait for active task to stop, then refresh.".into();
            return;
        }
        self.tool_busy = true;
        self.tool_result = "Running owner-authorized helper…".into();
        if mode == "playtest" {
            self.spawn_tool(mode.to_string(), args);
        } else {
            self.pending_tool = Some((mode.to_string(), args));
            self.send(
                "tool_reserve",
                "/v1/tools/begin",
                Some(json!({"tool":mode})),
            );
            if self.pending == 0 {
                self.pending_tool = None;
                self.tool_busy = false;
            }
        }
    }

    fn spawn_tool(&self, mode: String, args: Vec<String>) {
        let tx = self.tool_tx.clone();
        let ctx = self.ctx.clone();
        let project = self.data("project")["project"].as_str().map(str::to_owned);
        std::thread::spawn(move || {
            let mut command = std::process::Command::new(std::env::var_os("AE_PYTHON_EXE").unwrap_or_else(
                || {
                    if cfg!(windows) {
                        "python".into()
                    } else {
                        "python3".into()
                    }
                },
            ));
            command.arg("tools/desktop_tools.py").arg(mode).args(args);
            if let Some(project) = project {
                command.env("NEXUS_PROJECT", project);
            }
            let res = command.output();
            let out = match res {
                Ok(o) => format!(
                    "Exit {}\n{}\n{}",
                    o.status,
                    String::from_utf8_lossy(&o.stdout)
                        .chars()
                        .take(24000)
                        .collect::<String>(),
                    String::from_utf8_lossy(&o.stderr)
                        .chars()
                        .take(3000)
                        .collect::<String>()
                ),
                Err(_) => "Cannot start Python helper".into(),
            };
            let _ = tx.send(out);
            ctx.request_repaint();
        });
    }
}
fn draw_mesh(p: &egui::Painter, r: Rect, mesh: &[Tri], textures: &[egui::TextureHandle], yaw: f32) {
    p.rect_filled(r, 4., Color32::from_gray(24));
    if mesh.is_empty() {
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            "No mesh loaded",
            egui::FontId::proportional(15.),
            MUTED,
        );
        return;
    }
    let (s, c) = yaw.sin_cos();
    let mut faces = vec![];
    for tri in mesh {
        let mut points = vec![];
        let mut depth = 0.;
        for [x, y, z] in tri.p {
            let a = x * c - y * s;
            let b = x * s + y * c;
            let k = r.height() * 0.39;
            points.push(Pos2::new(
                r.center().x + a * k,
                r.center().y - z * k + b * k * 0.30,
            ));
            depth += b;
        }
        if depth.is_finite() && points.iter().all(|q| q.x.is_finite() && q.y.is_finite()) {
            let color = Color32::from_rgb(
                (tri.c[0].clamp(0., 1.) * 255.) as u8,
                (tri.c[1].clamp(0., 1.) * 255.) as u8,
                (tri.c[2].clamp(0., 1.) * 255.) as u8,
            );
            faces.push((depth, points, color, tri));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let painter = p.with_clip_rect(r);
    for (_, q, col, tri) in faces {
        if let (Some(texture), Some(uv)) = (tri.texture.and_then(|i| textures.get(i)), tri.uv) {
            let mut face = egui::Mesh::with_texture(texture.id());
            for (pos, [u,v]) in q.into_iter().zip(uv) {
                face.vertices.push(egui::epaint::Vertex { pos, uv: Pos2::new(u,v), color: Color32::WHITE });
            }
            face.add_triangle(0,1,2);
            painter.add(Shape::mesh(face));
            continue;
        }
        painter.add(Shape::convex_polygon(
            q,
            col,
            Stroke::new(0.35_f32, Color32::from_gray(60)),
        ));
    }
}
impl eframe::App for Studio {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.chat.save_draft(true);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.collect();
        self.collect_imports();
        self.chat.save_draft(false);
        self.gallery.collect(ctx);
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.tool_busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notice="External operation is active. Wait for completion or use Workflow emergency stop for playtests.".into();
        }
        if self.auto_refresh
            && !minimized
            && !self.tool_busy
            && self.pending == 0
            && self.last.elapsed() >= REFRESH_INTERVAL
        {
            self.refresh()
        }
        if minimized { return; }
        let providers = self.data("providers");
        let account_active = ["claude", "codex"].iter().any(|id| providers[*id]["account"]["busy"] == true);
        if (self.account_setup_open || self.page == 7 || account_active)
            && self.pending == 0 && self.account_poll.elapsed() >= Duration::from_millis(850)
            && (account_active || providers.is_null())
        {
            self.account_poll = Instant::now();
            self.send("providers", "/v1/providers", None);
        }
        if account_active { ctx.request_repaint_after(Duration::from_millis(850)); }
        self.shell(ctx);
        self.dialogs(ctx);
        self.account_dialogs(ctx);
        let animated = self.page == 1
            && self.animate
            && items(&self.data("tasks"))
                .iter()
                .any(|t| t["status"] == "running");
        if !minimized {
            if animated {
                ctx.request_repaint_after(Duration::from_millis(40));
            } else if self.auto_refresh && self.pending == 0 && !self.tool_busy {
                ctx.request_repaint_after(REFRESH_INTERVAL.saturating_sub(self.last.elapsed()));
            }
        }
    }
}
fn main() -> eframe::Result<()> {
    let key = std::env::var("AE_LOCAL_API_KEY").unwrap_or_default();
    let port = std::env::var("NEXUS_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(47831);
    let mark = image::load_from_memory(include_bytes!("desktop_assets/drz-mark.png")).expect("bundled mark").into_rgba8();
    let icon=egui::IconData{width:mark.width(),height:mark.height(),rgba:mark.into_raw()};
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([1460., 870.])
            .with_min_inner_size([850., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        "DRZ Collective",
        options,
        Box::new(move |cc| Ok(Box::new(Studio::new(cc, key, port)))),
    )
}
