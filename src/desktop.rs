#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Shape, Stroke, Vec2};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
const PAGES: [&str; 8] = [
    "Overview",
    "Agents",
    "Workflow",
    "Studio",
    "Playtesting",
    "Second Brain",
    "Library",
    "Settings",
];
const LEADS: [&str; 3] = ["claude", "codex", "gemini"];
const TESTERS: [&str; 6] = [
    "pc-8-10",
    "pc-13-16",
    "pc-18-plus",
    "mobile-8-10",
    "mobile-13-16",
    "mobile-18-plus",
];
const MUTED: Color32 = Color32::from_rgb(156, 158, 162);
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
    plan: String,
    plan_agent: String,
    selected: i64,
    query: String,
    skill_id: String,
    skill_md: String,
    provider_key: String,
    provider_choice: String,
    provider_check_pending: bool,
    file: String,
    edit: String,
    base_hash: String,
    proposal_task: String,
    followup: String,
    followup_agent: String,
    filter: String,
    sound: String,
    duration: f32,
    scene: String,
    tool_server: String,
    tool_file: String,
    tool_result: String,
    tool_busy: bool,
    tool_tx: mpsc::Sender<String>,
    tool_rx: mpsc::Receiver<String>,
    mesh: Vec<Tri>,
    yaw: f32,
    animate: bool,
    auto_refresh: bool,
}
#[derive(Clone, serde::Deserialize)]
struct Tri {
    p: [[f32; 3]; 3],
    c: [f32; 3],
}
impl Studio {
    fn new(cc: &eframe::CreationContext<'_>, key: String, port: u16) -> Self {
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_gray(20);
        style.visuals.window_fill = Color32::from_gray(25);
        style.visuals.widgets.inactive.bg_fill = Color32::from_gray(40);
        style.visuals.selection.bg_fill = Color32::from_gray(62);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_gray(230));
        style.visuals.override_text_color = Some(Color32::from_gray(218));
        style.spacing.item_spacing = Vec2::new(8., 9.);
        style.spacing.button_padding = Vec2::new(12., 7.);
        cc.egui_ctx.set_style(style);
        let ctx = cc.egui_ctx.clone();
        let (tx, rx) = network(key, port, ctx.clone());
        let (tool_tx, tool_rx) = mpsc::channel();
        let mut s = Self {
            ctx,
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
            plan: include_str!("../templates/weapon-workflow.json").into(),
            plan_agent: "claude".into(),
            selected: 0,
            query: String::new(),
            skill_id: String::new(),
            skill_md: String::new(),
            provider_key: String::new(),
            provider_choice: "auto".into(),
            provider_check_pending: false,
            file: String::new(),
            edit: String::new(),
            base_hash: String::new(),
            proposal_task: String::new(),
            followup: String::new(),
            followup_agent: "codex".into(),
            filter: String::new(),
            sound: "slash".into(),
            duration: 1.0,
            scene: String::new(),
            tool_server: "Roblox_Studio".into(),
            tool_file: String::new(),
            tool_result: String::new(),
            tool_busy: false,
            tool_tx,
            tool_rx,
            mesh: vec![],
            yaw: 0.4,
            animate: true,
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
            ("tasks", "/v1/tasks"),
            ("project", "/v1/project"),
            ("resources", "/v1/resources"),
            ("providers", "/v1/providers"),
            ("usage", "/v1/usage"),
        ] {
            self.send(tag, path, None)
        }
        match self.page {
            2 => {
                self.send("workflows", "/v1/workflows", None);
                self.send("proposals", "/v1/proposals", None)
            }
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
            }
            match r.result {
                Ok(v) => {
                    if r.tag == "action" {
                        self.notice = pretty(&v);
                        if self.pending == 0 {
                            self.refresh();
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
                        self.cache.insert(r.tag, v);
                    }
                }
                Err(e) => {
                    self.cache.remove(&r.tag);
                    self.notice = e;
                }
            }
        }
        while let Ok(s) = self.tool_rx.try_recv() {
            self.tool_busy = false;
            self.tool_result = s;
            if self.pending == 0 {
                self.refresh();
            }
        }
    }
    fn agent_select(ui: &mut egui::Ui, id: &str, value: &mut String, all: bool) {
        egui::ComboBox::from_id_salt(id)
            .selected_text(value.as_str())
            .show_ui(ui, |ui| {
                for a in LEADS {
                    ui.selectable_value(value, a.into(), a);
                }
                if all {
                    for a in TESTERS {
                        ui.selectable_value(value, a.into(), a);
                    }
                }
            });
    }
    fn title(ui: &mut egui::Ui, a: &str, b: &str) {
        ui.heading(RichText::new(a).size(30.).strong());
        ui.label(RichText::new(b).color(MUTED));
        ui.add_space(12.);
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
            Self::agent_select(ui, "task-agent", &mut self.agent, true);
            ui.add(
                egui::TextEdit::singleline(&mut self.skill)
                    .hint_text("Shared skill IDs (optional)"),
            );
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.prompt)
                .hint_text("Describe the task, acceptance criteria and reference files…")
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled(
                !self.prompt.trim().is_empty(),
                egui::Button::new("Queue task"),
            )
            .clicked()
        {
            let skills: Vec<_> = self
                .skill
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect();
            self.mutate(
                "/v1/tasks",
                json!({"agent":self.agent,"prompt":self.prompt,"skills":skills}),
            );
        }
    }
    fn overview(&mut self, ui: &mut egui::Ui) {
        Self::title(ui, "Overview", "Project, task queue and recent activity");
        let p = self.data("project");
        ui.group(|ui| {
            ui.label(RichText::new("CURRENT PROJECT").small().color(MUTED));
            ui.heading(txt(&p, "project"));
            ui.label(format!("Vault: {}", txt(&p, "vault")));
            self.stats(ui);
        });
        let ts = items(&self.data("tasks"));
        ui.horizontal_wrapped(|ui| {
            for status in [
                "queued",
                "running",
                "completed",
                "awaiting_approval",
                "failed",
            ] {
                ui.group(|ui| {
                    ui.label(status);
                    ui.heading(
                        ts.iter()
                            .filter(|t| t["status"] == status)
                            .count()
                            .to_string(),
                    );
                });
            }
        });
        ui.separator();
        ui.heading("New instruction");
        self.submit(ui);
        ui.separator();
        ui.heading("Recent activity");
        for t in ts.iter().take(10) {
            ui.label(format!(
                "#{}  {}  ·  {}",
                t["id"],
                txt(t, "agent"),
                txt(t, "status")
            ));
        }
    }
    fn agents(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Agents",
            "Three lead developers. Six simulated reviewers. One active worker.",
        );
        let ts = items(&self.data("tasks"));
        let time = ui.ctx().input(|i| i.time) as f32;
        ui.horizontal_wrapped(|ui| {
            for (i, a) in LEADS.iter().enumerate() {
                let active = ts
                    .iter()
                    .any(|t| t["agent"] == *a && t["status"] == "running");
                ui.group(|ui| {
                    ui.set_min_width(145.);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(145., 100.), egui::Sense::hover());
                    mascot(ui.painter(), rect, i, active && self.animate, time);
                    ui.heading(*a);
                    ui.label(if active {
                        "Working"
                    } else {
                        "Available to queue"
                    });
                    if ui.button("Assign task").clicked() {
                        self.agent = (*a).into();
                    }
                });
            }
        });
        ui.checkbox(
            &mut self.animate,
            "Local mascot animation (zero additional AI requests)",
        );
        ui.separator();
        ui.heading("Player profiles");
        ui.horizontal_wrapped(|ui| {
            for a in TESTERS {
                ui.group(|ui| {
                    ui.label(a);
                    ui.label(
                        if ts
                            .iter()
                            .any(|t| t["agent"] == a && t["status"] == "running")
                        {
                            "Reviewing"
                        } else {
                            "Queued on demand"
                        },
                    );
                });
            }
        });
        ui.separator();
        self.submit(ui);
    }
    fn workflow(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Workflow",
            "One owner per task · explicit dependencies · recoverable changes",
        );
        ui.horizontal(|ui| {
            if ui.button("Pause queue").clicked() {
                self.mutate("/v1/queue/pause", json!({"paused":true}))
            }
            if ui
                .add_enabled(!self.tool_busy, egui::Button::new("Resume queue"))
                .clicked()
            {
                self.mutate("/v1/queue/pause", json!({"paused":false}))
            }
            if ui.button("Emergency stop").clicked() {
                self.mutate("/v1/emergency-stop", json!({}))
            }
        });
        ui.collapsing("Draft or import a workflow", |ui| {
            Self::agent_select(ui, "planner", &mut self.plan_agent, false);
            ui.add(
                egui::TextEdit::multiline(&mut self.prompt)
                    .desired_rows(3)
                    .hint_text("Describe the feature to plan"),
            );
            if ui.button("Ask lead to draft steps").clicked() {
                self.mutate(
                    "/v1/workflows/draft",
                    json!({"agent":self.plan_agent,"prompt":self.prompt}),
                );
            }
            ui.label("Review the returned JSON, paste or edit it below, then queue explicitly.");
            ui.add(
                egui::TextEdit::multiline(&mut self.plan)
                    .code_editor()
                    .desired_rows(9)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Queue reviewed workflow JSON").clicked() {
                match serde_json::from_str(&self.plan) {
                    Ok(v) => self.mutate("/v1/workflows", v),
                    Err(e) => self.notice = e.to_string(),
                }
            }
        });
        ui.separator();
        let ts = items(&self.data("tasks"));
        for t in ts.iter().take(100) {
            let id = t["id"].as_i64().unwrap_or(0);
            let status = txt(t, "status");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(self.selected == id, format!("#{id}  {}", txt(t, "agent")))
                    .clicked()
                {
                    self.selected = id
                }
                ui.label(&status);
                if status == "queued" && ui.small_button("Cancel").clicked() {
                    self.mutate(&format!("/v1/tasks/{id}/cancel"), json!({}))
                }
                if ["failed", "cancelled"].contains(&status.as_str())
                    && ui.small_button("Retry").clicked()
                {
                    self.mutate(&format!("/v1/tasks/{id}/retry"), json!({}))
                }
            });
        }
        if let Some(t) = ts.iter().find(|t| t["id"].as_i64() == Some(self.selected)) {
            ui.separator();
            ui.heading(format!("Task #{}", self.selected));
            ui.label(txt(t, "prompt"));
            ui.label(txt(t, "result"));
            if ui.button("Use result as workflow JSON").clicked() {
                self.plan = txt(t, "result")
            }
            if ui.button("Send result to code editor").clicked() {
                self.edit = txt(t, "result");
                self.proposal_task = self.selected.to_string();
                self.page = 3;
            }
        }
        ui.collapsing("Dependency records", |ui| {
            ui.monospace(pretty(&self.data("workflows")));
        });
        ui.separator();
        ui.heading("File proposals and rollback");
        for p in items(&self.data("proposals")) {
            let id = p["id"].as_i64().unwrap_or(0);
            ui.collapsing(
                format!("#{} • {} • {}", id, txt(&p, "path"), txt(&p, "state")),
                |ui| {
                    ui.monospace(txt(&p, "content"));
                    if p["state"] == "pending" && ui.button("Approve exact replacement").clicked() {
                        self.mutate(&format!("/v1/proposals/{id}/apply"), json!({}))
                    }
                    if ["applied", "applying"].iter().any(|x| p["state"] == *x)
                        && ui.button("Rollback").clicked()
                    {
                        self.mutate(&format!("/v1/proposals/{id}/rollback"), json!({}))
                    }
                },
            );
        }
    }
    fn studio(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Studio",
            "Local files, model snapshots and effects. No autonomous publishing.",
        );
        ui.collapsing("Code editor • approved file replacements",|ui|{ui.horizontal(|ui|{ui.label("Relative path");ui.text_edit_singleline(&mut self.file);if ui.button("Read & fingerprint").clicked(){self.send("file","/v1/project/file",Some(json!({"path":self.file})))}});ui.add(egui::TextEdit::multiline(&mut self.edit).code_editor().desired_rows(12).desired_width(f32::INFINITY));ui.horizontal(|ui|{ui.label("Completed lead task ID");ui.text_edit_singleline(&mut self.proposal_task);if ui.button("Stage replacement").clicked(){if let Ok(id)=self.proposal_task.parse::<i64>(){self.mutate("/v1/proposals",json!({"task_id":id,"path":self.file,"base_hash":self.base_hash,"content":self.edit}));}else{self.notice="Provide a completed lead task ID".into()}}});ui.label("Approve the exact replacement in Workflow. External edits must not race this operation.");});
        ui.group(|ui| {
            ui.heading("Blender • lightweight mesh snapshot");
            ui.label("Use an existing .blend scene. Background Blender runs only when requested.");
            ui.text_edit_singleline(&mut self.scene)
                .on_hover_text("Trusted .blend path (or model JSON for generate)");
            ui.horizontal_wrapped(|ui| {
                for mode in ["preview", "inspect", "glb", "fbx", "generate"] {
                    if ui
                        .add_enabled(!self.tool_busy, egui::Button::new(mode))
                        .clicked()
                    {
                        self.launch("blender", vec![self.scene.clone(), mode.into()]);
                    }
                }
                if ui.button("Load generated snapshot").clicked() {
                    let path = std::env::var_os("NEXUS_DATA")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("data"))
                        .join("desktop-preview.json");
                    match std::fs::read(&path)
                        .ok()
                        .filter(|b| b.len() < 5_000_000)
                        .and_then(|b| serde_json::from_slice::<Vec<Tri>>(&b).ok())
                    {
                        Some(v) => self.mesh = v.into_iter().take(3000).collect(),
                        None => self.notice = "No valid snapshot yet".into(),
                    }
                }
            });
            ui.add(egui::Slider::new(&mut self.yaw, -3.14..=3.14).text("Orbit"));
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 230.), egui::Sense::hover());
            draw_mesh(ui.painter(), r, &self.mesh, self.yaw);
        });
        ui.collapsing("VFX & SFX",|ui|{ui.label("Procedural WAV • offline • zero AI requests");egui::ComboBox::from_id_salt("sound").selected_text(&self.sound).show_ui(ui,|ui|{for k in ["impact","slash","laser","ui","rumble"]{ui.selectable_value(&mut self.sound,k.into(),k);}});ui.add(egui::Slider::new(&mut self.duration,0.05..=5.).text("seconds"));if ui.button("Generate WAV").clicked(){self.mutate("/v1/sfx",json!({"kind":self.sound,"duration":self.duration,"seed":42}))}ui.horizontal(|ui|{for k in ["ring","glow","streak"]{if ui.add_enabled(!self.tool_busy,egui::Button::new(format!("{k} PNG"))).clicked(){self.launch("vfx",vec![k.into(),"256".into()]);}}});ui.label("VFX template: templates/CustomAura.luau. Ask a lead to customize it and stage a file proposal; verify inside Studio.");});
        ui.collapsing("Roblox / ForgeGUI MCP tools", |ui| {
            ui.label("Owner-approved calls only. Configure config/mcp.json first.");
            ui.text_edit_singleline(&mut self.tool_server);
            ui.text_edit_singleline(&mut self.tool_file)
                .on_hover_text("JSON call or scenario file");
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.tool_busy, egui::Button::new("Discover tools"))
                    .clicked()
                {
                    self.launch("mcp-list", vec![self.tool_server.clone()]);
                }
                if ui
                    .add_enabled(
                        !self.tool_busy,
                        egui::Button::new("Execute approved call file"),
                    )
                    .clicked()
                {
                    self.launch(
                        "mcp-call",
                        vec![self.tool_server.clone(), self.tool_file.clone()],
                    );
                }
            });
        });
        ui.collapsing("Roblox Open Cloud asset upload",|ui|{ui.label("Permanent upload; verify the file, creator, rights, hash and explicit confirmations in an upload JSON file. No place publishing.");ui.text_edit_singleline(&mut self.tool_file);if ui.add_enabled(!self.tool_busy,egui::Button::new("Upload approved asset file")).clicked(){self.launch("upload",vec![self.tool_file.clone()]);}});
        self.tool_output(ui);
    }
    fn playtesting(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Playtesting",
            "Six age/device perspectives; AI simulation is not human research.",
        );
        ui.label("Use a disposable Studio place. Configure the two session profiles and confirm actual device mode before each run.");
        ui.text_edit_singleline(&mut self.tool_file)
            .on_hover_text("Path to owner-approved playtest profile JSON");
        ui.horizontal_wrapped(|ui| {
            for d in ["pc", "mobile"] {
                if ui
                    .add_enabled(
                        !self.tool_busy,
                        egui::Button::new(format!("Run 3 {d} testers")),
                    )
                    .clicked()
                {
                    self.launch("playtest", vec![self.tool_file.clone(), d.into()]);
                }
            }
        });
        ui.label("This sends selected screenshots and logs to the configured free vision API. Use only authorized project content. Mobile device emulation is not a physical phone.");
        self.tool_output(ui);
        ui.separator();
        ui.heading("Reports requiring your approval");
        for t in items(&self.data("tasks")).iter().filter(|t| {
            txt(t, "agent").starts_with("pc-") || txt(t, "agent").starts_with("mobile-")
        }) {
            let id = t["id"].as_i64().unwrap_or(0);
            let status = txt(t, "status");
            ui.collapsing(format!("#{id} • {} • {status}", txt(t, "agent")), |ui| {
                ui.label(txt(t, "result"));
                if ["awaiting_approval", "deferred"].contains(&status.as_str()) {
                    ui.horizontal(|ui| {
                        for d in ["approved", "rejected", "deferred"] {
                            if ui.button(d).clicked() {
                                self.mutate(
                                    &format!("/v1/tasks/{id}/decision"),
                                    json!({"decision":d}),
                                )
                            }
                        }
                    });
                }
                if status == "approved" {
                    Self::agent_select(
                        ui,
                        &format!("follow-{id}"),
                        &mut self.followup_agent,
                        false,
                    );
                    ui.text_edit_multiline(&mut self.followup);
                    if ui.button("Queue approved developer follow-up").clicked() {
                        self.mutate(
                            &format!("/v1/tasks/{id}/followup"),
                            json!({"agent":self.followup_agent,"prompt":self.followup,"skills":[]}),
                        )
                    }
                }
            });
        }
    }
    fn brain(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Second Brain",
            "Actual Obsidian notes, retrieval records and shared skills.",
        );
        ui.label(txt(&self.data("project"), "vault"));
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.query);
            if ui.button("Search vault").clicked() {
                self.send(
                    "notes",
                    "/v1/memory/search",
                    Some(json!({"query":self.query})),
                )
            }
        });
        for n in items(&self.data("notes")) {
            ui.group(|ui| {
                ui.strong(txt(&n, "path"));
                ui.label(txt(&n, "excerpt"));
            });
        }
        ui.separator();
        ui.heading("Shared skills");
        for s in items(&self.data("skills")) {
            ui.label(txt(&s, "id"));
        }
        ui.collapsing("Install one skill for all leads", |ui| {
            ui.text_edit_singleline(&mut self.skill_id);
            ui.add(
                egui::TextEdit::multiline(&mut self.skill_md)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Install shared prompt skill").clicked() {
                self.mutate(
                    "/v1/skills",
                    json!({"id":self.skill_id,"markdown":self.skill_md}),
                );
            }
        });
        ui.separator();
        ui.heading("Real memory activity");
        for n in items(&self.data("memory_events")) {
            ui.label(format!(
                "#{} · {} · {}",
                n["task"],
                txt(&n, "kind"),
                txt(&n, "detail")
            ));
        }
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Library",
            "Bounded local asset inventory — no upload to a model by scanning.",
        );
        ui.horizontal(|ui| {
            if ui.button("Scan project").clicked() {
                self.send("inventory", "/v1/project/scan", None)
            }
            ui.text_edit_singleline(&mut self.filter);
        });
        for f in items(&self.data("inventory")) {
            let path = txt(&f, "path");
            if !path.to_lowercase().contains(&self.filter.to_lowercase()) {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}  ·  {} bytes", path, f["bytes"]));
                if ["lua", "luau", "json", "txt", "md"].contains(&f["kind"].as_str().unwrap_or(""))
                    && ui.small_button("Edit").clicked()
                {
                    self.file = path.clone();
                    self.send("file", "/v1/project/file", Some(json!({"path":self.file})));
                    self.page = 3;
                }
            });
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        Self::title(
            ui,
            "Settings",
            "Private configuration, usage and resource controls.",
        );
        ui.checkbox(
            &mut self.auto_refresh,
            "Refresh backend status every 4 seconds",
        );
        ui.checkbox(&mut self.animate, "Animate active mascots");
        self.stats(ui);
        ui.separator();
        ui.heading("Check an API connection");
        ui.label("List models using a pasted or configured key. This check sends no prompts.");
        let live = self.data("project")["mock"] == false;
        ui.add_enabled_ui(live && !self.provider_check_pending, |ui| {
            ui.horizontal_wrapped(|ui| {
                let choices = [
                    ("auto", "Detect from key"),
                    ("gemini", "Gemini"),
                    ("groq", "Groq"),
                    ("freellmapi", "FreeLLMAPI"),
                ];
                let label = choices
                    .iter()
                    .find(|(id, _)| *id == self.provider_choice)
                    .map_or(choices[0].1, |(_, label)| *label);
                egui::ComboBox::from_id_salt("provider-check")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (id, label) in choices {
                            ui.selectable_value(&mut self.provider_choice, id.into(), label);
                        }
                    });
                let key_field = egui::TextEdit::singleline(&mut self.provider_key)
                    .password(true)
                    .hint_text("API key (optional for configured provider)")
                    .show(ui)
                    .response;
                let can_check =
                    self.provider_choice != "auto" || !self.provider_key.trim().is_empty();
                if ui
                    .add_enabled(can_check, egui::Button::new("List models"))
                    .clicked()
                {
                    let provider =
                        (self.provider_choice != "auto").then_some(self.provider_choice.as_str());
                    let key = std::mem::take(&mut self.provider_key);
                    egui::TextEdit::store_state(ui.ctx(), key_field.id, Default::default());
                    self.cache.remove("provider_check");
                    let pending = self.pending;
                    self.send(
                        "provider_check",
                        "/v1/providers/check",
                        Some(json!({"provider":provider,"key":key})),
                    );
                    self.provider_check_pending = self.pending > pending;
                }
            });
        });
        if !live {
            ui.label("Connect a live session to check providers.");
        }
        if self.provider_check_pending {
            ui.spinner();
        }
        if let Some(result) = self.cache.get("provider_check") {
            let models = result["models"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            ui.label(format!(
                "{} returned {} model IDs",
                txt(result, "provider"),
                models.len()
            ));
            if result["partial"] == true {
                ui.label("The provider has additional models.");
            }
            ui.collapsing("Model IDs", |ui| {
                for model in models.iter().filter_map(Value::as_str) {
                    ui.monospace(model);
                }
            });
        }
        ui.label("Use the setup scripts to configure inference. Confirm free billing separately for reviewer routes.");
        ui.collapsing("Provider configuration", |ui| {
            ui.monospace(pretty(&self.data("providers")));
        });
        ui.collapsing("Request usage", |ui| {
            ui.monospace(pretty(&self.data("usage")));
        });
        ui.collapsing("Project configuration", |ui| {
            ui.monospace(pretty(&self.data("project")));
        });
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
        let mode = mode.to_string();
        let tx = self.tool_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let res = std::process::Command::new(if cfg!(windows) { "python" } else { "python3" })
                .arg("tools/desktop_tools.py")
                .arg(mode)
                .args(args)
                .output();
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
    fn tool_output(&self, ui: &mut egui::Ui) {
        if self.tool_busy {
            ui.spinner();
        }
        if !self.tool_result.is_empty() {
            ui.collapsing("Tool output", |ui| {
                ui.monospace(&self.tool_result);
            });
        }
    }
}
fn mascot(p: &egui::Painter, r: Rect, i: usize, active: bool, t: f32) {
    let c = r.center() + Vec2::new(0., if active { (t * 6.).sin() * 3. } else { 0. });
    let col = match i {
        0 => Color32::from_rgb(239, 126, 76),
        1 => Color32::from_rgb(232, 234, 236),
        _ => Color32::from_rgb(119, 153, 245),
    };
    match i {
        0 => {
            p.rect_filled(Rect::from_center_size(c, Vec2::new(62., 49.)), 4., col);
            for x in [-22., -7., 8., 23.] {
                p.rect_filled(
                    Rect::from_center_size(c + Vec2::new(x, 26.), Vec2::new(10., 12.)),
                    1.,
                    col,
                );
            }
            for x in [-14., 14.] {
                p.line_segment(
                    [c + Vec2::new(x - 4., -3.), c + Vec2::new(x, -7.)],
                    Stroke::new(3.0_f32, Color32::BLACK),
                );
                p.line_segment(
                    [c + Vec2::new(x, -7.), c + Vec2::new(x + 4., -3.)],
                    Stroke::new(3.0_f32, Color32::BLACK),
                );
            }
        }
        1 => {
            for (x, y, r) in [
                (-18., -6., 19.),
                (0., -16., 23.),
                (18., -5., 22.),
                (0., 13., 24.),
            ] {
                p.circle_filled(c + Vec2::new(x, y), r, col);
            }
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                ">_",
                egui::FontId::monospace(27.),
                Color32::BLACK,
            );
        }
        _ => {
            p.add(Shape::convex_polygon(
                vec![
                    c + Vec2::new(0., -36.),
                    c + Vec2::new(12., -10.),
                    c + Vec2::new(35., 0.),
                    c + Vec2::new(12., 10.),
                    c + Vec2::new(0., 36.),
                    c + Vec2::new(-12., 10.),
                    c + Vec2::new(-35., 0.),
                    c + Vec2::new(-12., -10.),
                ],
                col,
                Stroke::NONE,
            ));
            for x in [-7., 7.] {
                p.circle_filled(c + Vec2::new(x, 0.), 2.8, Color32::WHITE);
            }
        }
    }
    if active {
        let laptop = Rect::from_center_size(c + Vec2::new(16., 29.), Vec2::new(42., 19.));
        p.rect_filled(laptop, 2., Color32::from_gray(45));
        p.text(
            laptop.center(),
            egui::Align2::CENTER_CENTER,
            "···",
            egui::FontId::monospace(14.),
            Color32::WHITE,
        );
    }
}
fn draw_mesh(p: &egui::Painter, r: Rect, mesh: &[Tri], yaw: f32) {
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
            faces.push((depth, points, color));
        }
    }
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let painter = p.with_clip_rect(r);
    for (_, q, col) in faces {
        painter.add(Shape::convex_polygon(
            q,
            col,
            Stroke::new(0.35_f32, Color32::from_gray(60)),
        ));
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.collect();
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
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(RichText::new("Ae Studio").size(23.).strong());
                ui.separator();
                match self.cache.get("project").and_then(|p| p["mock"].as_bool()) {
                    Some(true) => {
                        ui.colored_label(Color32::from_rgb(235, 209, 155), "Mock session")
                            .on_hover_text(
                                "Tasks run without model calls or access to a live game.",
                            );
                    }
                    Some(false) => {
                        ui.label("Live session");
                    }
                    None => {
                        ui.label("Backend disconnected");
                    }
                }
                if ui.button("Refresh").clicked() && self.pending == 0 {
                    self.refresh()
                }
                if self.pending > 0 {
                    ui.spinner();
                }
                if self.tool_busy {
                    ui.label("External helper running");
                }
            });
        });
        egui::SidePanel::left("nav")
            .resizable(false)
            .default_width(150.)
            .show(ctx, |ui| {
                ui.add_space(14.);
                for (i, n) in PAGES.iter().enumerate() {
                    if ui.selectable_label(self.page == i, *n).clicked() {
                        self.page = i;
                        if self.pending == 0 {
                            self.refresh()
                        }
                    }
                }
                ui.separator();
                ui.label(RichText::new("Native Rust · v0.5").color(MUTED));
            });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(self.notice.chars().take(400).collect::<String>());
        });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(16))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let mut background = egui::Mesh::default();
                for (pos, gray) in [
                    (rect.left_top(), 33),
                    (rect.right_top(), 25),
                    (rect.right_bottom(), 15),
                    (rect.left_bottom(), 20),
                ] {
                    background.colored_vertex(pos, Color32::from_gray(gray));
                }
                background.add_triangle(0, 1, 2);
                background.add_triangle(0, 2, 3);
                ui.painter()
                    .with_clip_rect(rect.expand(16.0))
                    .add(background);
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    0 => self.overview(ui),
                    1 => self.agents(ui),
                    2 => self.workflow(ui),
                    3 => self.studio(ui),
                    4 => self.playtesting(ui),
                    5 => self.brain(ui),
                    6 => self.library(ui),
                    _ => self.settings(ui),
                });
            });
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200., 760.])
            .with_min_inner_size([850., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        "Ae Studio",
        options,
        Box::new(move |cc| Ok(Box::new(Studio::new(cc, key, port)))),
    )
}
