use super::*;
use egui::Ui;
use sha2::{Digest, Sha256};

#[derive(Default)]
pub(super) struct CompanyChat {
    thread: Option<i64>,
    message: String,
    mode: usize,
    references: String,
    inspect_studio: bool,
    analyze_images: bool,
    propose_script: bool,
    research: String,
    feedback: String,
    image: Option<(String, egui::TextureHandle)>,
}

impl CompanyChat {
    pub(super) fn has_thread(&self) -> bool {
        self.thread.is_some()
    }
}

fn stage_label(value: &str) -> &str {
    match value {
        "department_discussion" => "Department discussion",
        "awaiting_approval" => "Plan needs CEO approval",
        "development" => "Department deliverables in progress",
        "awaiting_final_acceptance" => "Deliverables need CEO acceptance",
        "accepted_advisory" => "Advisory delivery accepted",
        "paused" => "Paused",
        "blocked" => "Blocked",
        _ => status_label(value),
    }
}

impl Studio {
    pub(super) fn refresh_chat(&mut self) {
        self.send("company_threads", "/v1/company/chat", None);
        if let Some(thread) = self.chat.thread {
            self.send(
                "company_thread",
                &format!("/v1/company/chat/{thread}"),
                None,
            );
        }
    }

    pub(super) fn chat_reply(&mut self, tag: &str, value: &Value) -> bool {
        if tag == "company_model_rendered" {
            self.notice = "Blender exported the GLB to Assets".into();
            return false;
        }
        if tag == "company_staged" {
            self.workflow_tab = 2;
            self.navigate(2);
            self.notice = format!("Review staged proposal #{}", value["id"]);
            return true;
        }
        if tag == "company_thread" {
            let old = self.cache.get(tag);
            if value["thread"].as_i64() == self.chat.thread
                && old.is_none_or(|item| {
                    item["thread"] != value["thread"] || item["revision"] != value["revision"]
                })
            {
                self.chat.mode = match value["mode"].as_str() {
                    Some("solo" | "economy") => 1,
                    Some("team") => 2,
                    Some("quality") => 3,
                    Some("creative") => 4,
                    Some("debug") => 5,
                    Some("review") => 6,
                    _ => 0,
                };
            }
            return false;
        }
        if tag == "company_reviewed" {
            self.chat.feedback.clear();
            self.notice = "CEO decision saved".into();
            self.refresh_chat();
            return true;
        }
        if tag != "company_message" {
            return false;
        }
        self.chat.thread = value["thread"].as_i64();
        self.chat.message.clear();
        self.chat.references.clear();
        self.chat.analyze_images = false;
        self.chat.propose_script = false;
        self.chat.research.clear();
        self.chat.feedback.clear();
        self.chat.image = None;
        self.notice = "Company mission queued".into();
        self.refresh_chat();
        true
    }

    pub(super) fn company_chat(&mut self, ui: &mut Ui) {
        let threads = self.data("company_threads");
        let detail = self.data("company_thread");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Team, "Project Director");
            ui.horizontal_wrapped(|ui| {
                ui.label(skin::subtle(format!("Project · {}", self.project_name())));
                let mut selected = self.chat.thread;
                let selected_title = threads
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|row| row["id"].as_i64().is_some() && row["id"].as_i64() == selected)
                    .and_then(|row| row["title"].as_str())
                    .unwrap_or("New conversation");
                egui::ComboBox::from_id_salt("ceo_conversation")
                    .selected_text(selected_title)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut selected, None, "New conversation");
                        for entry in threads.as_array().into_iter().flatten() {
                            if let Some(id) = entry["id"].as_i64() {
                                ui.selectable_value(&mut selected, Some(id), txt(entry, "title"));
                            }
                        }
                    });
                if selected != self.chat.thread {
                    self.chat.thread = selected;
                    self.chat.image = None;
                    self.cache.remove("company_thread");
                    self.refresh_chat();
                }
            });
            let current = detail["thread"].as_i64().is_some()
                && detail["thread"].as_i64() == self.chat.thread;
            if current {
                self.chat_transcript(ui, &detail);
            }

            ui.separator();
            let composer = if self.chat.thread.is_some() {
                "Send a correction or follow-up for this mission"
            } else {
                "What should DRZ Collective work on?"
            };
            ui.add(
                egui::TextEdit::multiline(&mut self.chat.message)
                    .hint_text(composer)
                    .desired_width(ui.available_width())
                    .desired_rows(4)
                    .char_limit(1400),
            );
            if self.chat.message.is_empty() && !current {
                ui.horizontal_wrapped(|ui|{
                    for (label,brief) in [("Improve visuals","Inspect my game and propose improvements to its visuals."),("Review combat","Review the combat system and coordinate animation, VFX and audio improvements."),("Investigate a bug","Help me diagnose a bug in my Roblox project. ")]{
                        if ui.button(label).clicked(){self.chat.message=brief.into();}
                    }
                });
            }
            ui.collapsing("Reference attachments and public research", |ui| {
                ui.checkbox(
                    &mut self.chat.propose_script,
                    "Request a proposed edit to one attached short Luau script",
                );
                ui.checkbox(
                    &mut self.chat.inspect_studio,
                    "Inspect Studio status and configured project reads",
                );
                ui.checkbox(
                    &mut self.chat.analyze_images,
                    "Analyze attached images or the opening frames of a GIF, MP4 or WebM",
                );
                ui.label("Project PNG, JPEG or text paths · One per line");
                ui.add(
                    egui::TextEdit::multiline(&mut self.chat.references)
                        .hint_text("references/lighting.png")
                        .desired_rows(2)
                        .char_limit(1000),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.chat.research)
                        .char_limit(300)
                        .hint_text("Optional public query sent to Researcher"),
                );
            });
            ui.horizontal_wrapped(|ui| {
                let modes = ["Auto","Quick","Studio","Deep","Creative","Debug","Review"];
                egui::ComboBox::from_id_salt("company_operating_mode")
                    .selected_text(modes[self.chat.mode]).show_ui(ui, |ui| {
                        for (id, name) in modes.into_iter().enumerate() {
                            ui.selectable_value(&mut self.chat.mode,id,name);
                        }
                    });
                let ready = !self.chat.message.trim().is_empty() && self.pending == 0
                    && (self.chat.thread.is_none() || current);
                if ui.add_enabled_ui(ready, |ui| {
                    skin::button(ui, Icon::Arrow, if current { "Send follow-up" } else { "Send to company" }, true)
                }).inner.clicked() {
                    let mode = ["auto","economy","team","quality","creative","debug","review"][self.chat.mode];
                    let paths: Vec<_> = self.chat.references.lines().map(str::trim).filter(|s| !s.is_empty())
                        .map(|s| s.replace('\\', "/")).collect();
                    let query = self.chat.research.trim();
                    self.send("company_message", "/v1/company/chat", Some(json!({
                        "instruction":self.chat.message,"mode":mode,
                        "thread":self.chat.thread,"expected_revision":current.then(|| detail["revision"].as_i64()).flatten(),
                        "references":paths,"research_query":(!query.is_empty()).then_some(query),
                        "inspect_studio":self.chat.inspect_studio,"analyze_images":self.chat.analyze_images,"propose_script":self.chat.propose_script
                    })));
                }
            });
        });
    }

    fn chat_transcript(&mut self, ui: &mut Ui, detail: &Value) {
        let revision = detail["revision"].as_i64().unwrap_or_default();
        let stage = txt(detail, "stage");
        let owner = txt(detail, "owner");
        ui.horizontal_wrapped(|ui| {
            ui.label(skin::heading(stage_label(&stage), 15.0));
            ui.label(skin::subtle(format!(
                "{owner} · Revision {revision} · {} task limit",
                detail["task_limit"]
            )));
            if detail["mock"] == true {
                skin::status(ui, skin::AMBER, "Mock workspace");
            }
        });
        if detail["global_paused"] == true {
            ui.label(skin::subtle("The workspace queue is paused in Workflow."));
        }
        if let Some(messages) = detail["messages"].as_array() {
            if let Some(latest) = messages.first() {
                ui.label(skin::heading("CEO", 13.0));
                ui.label(txt(latest, "instruction"));
            }
            if messages.len() > 1 {
                ui.collapsing("Earlier CEO instructions", |ui| {
                    for message in messages.iter().skip(1) {
                        ui.label(format!(
                            "Revision {} · {}",
                            message["revision"],
                            txt(message, "state")
                        ));
                        ui.label(txt(message, "instruction"));
                    }
                });
            }
        }
        let context = &detail["context"];
        match context["director"]["status"].as_str() {
            Some("model_plan") => {
                ui.label(skin::subtle("Project Director · Model plan validated"));
            }
            Some("local_routing") => {
                let reason = txt(&context["director"], "detail");
                ui.label(skin::subtle(if reason.is_empty() {
                    "Local delegation".into()
                } else {
                    format!("Local delegation · {reason}")
                }));
            }
            _ => {}
        }
        ui.collapsing("Project evidence and references", |ui| {
            ui.label(format!(
                "{} supported local files observed",
                context["observed_files"]
            ));
            match context["studio_inspection"].as_str() {
                Some("observed") => {
                    for event in context["studio_status"].as_array().into_iter().flatten() {
                        ui.label(skin::heading(txt(event, "tool"), 13.0));
                        ui.label(txt(event, "text"));
                    }
                }
                Some("blocked") => {
                    ui.label(skin::subtle(txt(context, "studio_status")));
                }
                _ => {
                    ui.label(skin::subtle("Live Studio inspection · Not run"));
                }
            }
            for observed in context["paths"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                ui.label(observed);
            }
            for reference in context["references"].as_array().into_iter().flatten() {
                let path = txt(reference, "path");
                ui.horizontal_wrapped(|ui| {
                    ui.label(&path);
                    if reference["image"] == true
                        && reference["media"].is_null()
                        && skin::button(ui, Icon::Image, "Preview reference", false).clicked()
                    {
                        self.preview_chat_image(&path, &txt(reference, "digest"));
                    }
                });
                if let Some((preview, image)) = self
                    .chat
                    .image
                    .as_ref()
                    .filter(|(preview, _)| preview == &path)
                {
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(256.0, 150.0), egui::Sense::hover());
                    skin::fit(ui.painter(), rect, image);
                    ui.label(skin::subtle(preview));
                }
            }
        });
        let tasks = detail["tasks"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        ui.collapsing(
            format!("Agent discussion and deliverables · {} tasks", tasks.len()),
            |ui| {
                for task in tasks {
                    let id = task["id"].as_i64().unwrap_or_default();
                    let agent = txt(task, "agent");
                    let state = txt(task, "status");
                    ui.collapsing(
                        format!(
                            "#{} · {} · {}",
                            id,
                            agent_label(&agent),
                            status_label(&state)
                        ),
                        |ui| {
                            ui.label(skin::subtle(txt(task, "phase")));
                            if let Some(deps) =
                                task["depends_on"].as_array().filter(|d| !d.is_empty())
                            {
                                let labels = deps
                                    .iter()
                                    .filter_map(Value::as_i64)
                                    .map(|n| format!("#{n}"))
                                    .collect::<Vec<_>>();
                                ui.label(skin::subtle(format!(
                                    "Uses handoffs from {}",
                                    labels.join(", ")
                                )));
                            }
                            if let Some(result) = task["result"].as_str() {
                                pages::result_text(
                                    ui,
                                    &result
                                        .lines()
                                        .filter(|line| {
                                            !line.starts_with("AE_ASSISTANCE ")
                                                && !line.starts_with("AE_QA_REVISION ")
                                                && !line.starts_with("AE_LUAU_REPLACEMENT ")
                                                && !line.starts_with("AE_BLENDER_RECIPE ")
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                );
                            } else {
                                ui.label(txt(task, "prompt"));
                            }
                            if agent == "codex"
                                && task["phase"] == "delivery"
                                && detail["state"] == "accepted"
                            {
                                if let Some(replacement) = task["result"]
                                    .as_str()
                                    .and_then(|s| {
                                        s.lines()
                                            .rev()
                                            .find_map(|l| l.strip_prefix("AE_LUAU_REPLACEMENT "))
                                    })
                                    .and_then(|s| serde_json::from_str::<String>(s).ok())
                                {
                                    if let Some(path) =
                                        detail["context"]["edit_reference"]["path"].as_str()
                                    {
                                        ui.label(format!("Proposed replacement · {path}"));
                                        ui.monospace(replacement);
                                        if ui
                                            .add_enabled(
                                                self.pending == 0,
                                                egui::Button::new("Stage for approval"),
                                            )
                                            .clicked()
                                        {
                                            self.send(
                                                "company_staged",
                                                &format!("/v1/company/deliveries/{id}/stage"),
                                                Some(json!({})),
                                            );
                                        }
                                    }
                                }
                            }
                            if agent == "claude"
                                && task["phase"] == "delivery"
                                && detail["state"] == "accepted"
                                && task["result"].as_str().is_some_and(|s| {
                                    s.lines().any(|line| line.starts_with("AE_BLENDER_RECIPE "))
                                })
                            {
                                let plan = self.data("company_model");
                                let path = format!("/v1/company/models/{id}");
                                if plan["task"] != id
                                    && ui
                                        .add_enabled(
                                            self.pending == 0,
                                            egui::Button::new("Review model recipe"),
                                        )
                                        .clicked()
                                {
                                    self.send("company_model", &path, None);
                                }
                                if plan["task"] == id {
                                    ui.label(skin::subtle(format!(
                                        "{} objects",
                                        plan["recipe"]["objects"].as_array().map_or(0, Vec::len)
                                    )));
                                    for part in
                                        plan["recipe"]["objects"].as_array().into_iter().flatten()
                                    {
                                        ui.label(format!(
                                            "{} · {}",
                                            txt(part, "name"),
                                            txt(part, "kind")
                                        ));
                                    }
                                    if let Some(rig) = plan["recipe"]["rig"]["type"].as_str() {
                                        ui.label(format!("{rig} armature"));
                                    }
                                    ui.collapsing("Exact geometry and animation settings", |ui| {
                                        ui.monospace(pretty(&plan["recipe"]));
                                    });
                                    if ui
                                        .add_enabled(
                                            self.pending == 0,
                                            egui::Button::new("Approve and generate GLB"),
                                        )
                                        .clicked()
                                    {
                                        self.send(
                                            "company_model_rendered",
                                            &path,
                                            Some(json!({"revision":plan["revision"]})),
                                        );
                                    }
                                }
                                if self.data("company_model_rendered")["task"] == id
                                    && ui.button("Open generated assets").clicked()
                                {
                                    self.navigate(6);
                                }
                            }
                            if agent == "artist"
                                && task["phase"] == "delivery"
                                && state == "completed"
                                && detail["state"] == "accepted"
                                && ui.button("Review artwork for rendering").clicked()
                            {
                                self.open_art_review(id);
                            }
                            if matches!(state.as_str(), "failed" | "cancelled")
                                && (detail["state"] == "planning" && task["phase"] == "planning"
                                    || detail["state"] == "approved" && task["phase"] == "delivery")
                                && ui
                                    .add_enabled_ui(self.pending == 0, |ui| {
                                        skin::button(ui, Icon::Refresh, "Retry task", false)
                                    })
                                    .inner
                                    .clicked()
                            {
                                self.mutate(&format!("/v1/tasks/{id}/retry"), json!({}));
                            }
                        },
                    );
                }
            },
        );
        if let Some(requests) = detail["assistance"]
            .as_array()
            .filter(|items| !items.is_empty())
        {
            ui.collapsing("Internal assistance", |ui| {
                for request in requests {
                    let agent = txt(request, "expertise");
                    ui.label(format!(
                        "Task #{} asked {} for help · Assigned #{}",
                        request["requester"],
                        agent_label(&agent),
                        request["task"]
                    ));
                    ui.label(txt(request, "reason"));
                    ui.label(skin::subtle(txt(request, "deliverable")));
                }
            });
        }
        if let Some(reviews) = detail["reviews"]
            .as_array()
            .filter(|items| !items.is_empty())
        {
            ui.collapsing("CEO decisions", |ui| {
                for review in reviews {
                    ui.label(format!(
                        "Revision {} · {} · {}",
                        review["revision"],
                        txt(review, "phase"),
                        txt(review, "decision")
                    ));
                    if let Some(note) = review["feedback"].as_str().filter(|s| !s.is_empty()) {
                        ui.label(note);
                    }
                }
            });
        }
        if let Some(trace) = detail["trace"].as_array().filter(|items| !items.is_empty()) {
            ui.collapsing("Execution log", |ui| {
                for event in trace {
                    let kind = match event["kind"].as_str() {
                        Some("retrieve") => "Project knowledge retrieved",
                        Some("academy") => "Academy handbook retrieved",
                        Some("handoff") => "Obsidian handoff saved",
                        Some("luau_check") => "Luau syntax check",
                        _ => continue,
                    };
                    ui.label(format!(
                        "#{} · {kind} · {}",
                        event["task"],
                        txt(event, "created")
                    ));
                    if event["kind"] == "luau_check" {
                        if let Ok(receipt) = serde_json::from_str::<Value>(&txt(event, "detail")) {
                            ui.label(format!(
                                "{} · {}",
                                txt(&receipt, "status"),
                                txt(&receipt, "detail")
                            ));
                        }
                    }
                }
            });
        }
        if stage == "accepted_advisory" {
            let completed = tasks
                .iter()
                .filter(|t| t["status"] == "completed" || t["status"] == "approved")
                .count();
            ui.label(format!(
                "{} recorded results · CEO accepted the advisory delivery",
                completed
            ));
            ui.label(skin::subtle("Gameplay test evidence · Not collected"));
        }
        self.chat_controls(ui, detail);
    }

    fn chat_controls(&mut self, ui: &mut Ui, detail: &Value) {
        let state = txt(detail, "state");
        let Some(thread) = detail["thread"].as_i64() else {
            return;
        };
        let Some(workflow) = detail["workflow"].as_i64() else {
            return;
        };
        let review = match state.as_str() {
            "planning" => Some(("plan", "plan_hash", "plan_ready", "Approve plan")),
            "approved" => Some((
                "delivery",
                "delivery_hash",
                "delivery_ready",
                "Accept delivery",
            )),
            _ => None,
        };
        let Some((phase, hash, ready, label)) = review else {
            return;
        };
        ui.add(
            egui::TextEdit::singleline(&mut self.chat.feedback)
                .char_limit(1000)
                .hint_text("Optional CEO decision or correction"),
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled_ui(self.pending == 0 && detail[ready] == true, |ui| {
                    skin::button(ui, Icon::Shield, label, true)
                })
                .inner
                .clicked()
            {
                self.send(
                    "company_reviewed",
                    &format!("/v1/studio/missions/{workflow}/decision"),
                    Some(json!({
                        "phase":phase,"decision":"approve","snapshot_hash":detail[hash],"feedback":self.chat.feedback
                    })),
                );
            }
            if ui
                .add_enabled_ui(self.pending == 0, |ui| {
                    skin::button(ui, Icon::Shield, "Reject", false)
                })
                .inner
                .clicked()
            {
                self.send(
                    "company_reviewed",
                    &format!("/v1/studio/missions/{workflow}/decision"),
                    Some(json!({
                        "phase":phase,"decision":"reject","snapshot_hash":detail[hash],"feedback":self.chat.feedback
                    })),
                );
            }
            let paused = detail["paused"] == true;
            for (name, command) in [
                (
                    if paused {
                        "Resume mission"
                    } else {
                        "Pause mission"
                    },
                    if paused { "resume" } else { "pause" },
                ),
                ("Stop mission", "stop"),
            ] {
                if ui
                    .add_enabled_ui(self.pending == 0, |ui| {
                        skin::button(ui, Icon::Clock, name, false)
                    })
                    .inner
                    .clicked()
                {
                    self.mutate(
                        &format!("/v1/company/chat/{thread}/control"),
                        json!({
                            "expected_revision":detail["revision"],"command":command
                        }),
                    );
                }
            }
        });
    }

    fn preview_chat_image(&mut self, name: &str, digest: &str) {
        let project = self.data("project");
        let result = (|| {
            let project = PathBuf::from(txt(&project, "project"))
                .canonicalize()
                .ok()?;
            let path = project.join(name).canonicalize().ok()?;
            if !path.starts_with(&project) || path.metadata().ok()?.len() > 8 * 1024 * 1024 {
                return None;
            }
            let bytes = std::fs::read(path).ok()?;
            if hex::encode(Sha256::digest(&bytes)) != digest {
                return None;
            }
            skin::texture(&self.ctx, "company_reference_image", &bytes)
        })();
        if let Some(texture) = result {
            self.chat.image = Some((name.into(), texture));
        } else {
            self.chat.image = None;
            self.notice = "Reference changed, is missing, or could not be decoded".into();
        }
    }
}
