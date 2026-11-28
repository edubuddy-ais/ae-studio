use super::*;
use egui::{Align, Align2, Layout, Sense, StrokeKind, Ui};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Default, Deserialize, Serialize)]
pub(super) struct WorkflowDraft {
    title: String,
    steps: Vec<WorkflowStep>,
}

#[derive(Default, Deserialize, Serialize)]
struct WorkflowStep {
    agent: String,
    prompt: String,
    #[serde(default)]
    depends_on: Vec<usize>,
    #[serde(default)]
    resources: Vec<String>,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(skip)]
    resources_input: Option<String>,
    #[serde(skip)]
    skills_input: Option<String>,
}

fn short(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let mut value = chars.by_ref().take(max).collect::<String>();
    if chars.next().is_some() {
        value.push('…');
    }
    value
}

fn tabs(ui: &mut Ui, active: &mut usize, items: &[(Icon, &str)]) -> bool {
    let before = *active;
    skin::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (idx, (icon, name)) in items.iter().enumerate() {
                if skin::button(ui, *icon, name, *active == idx).clicked() {
                    *active = idx;
                }
            }
        });
    });
    before != *active
}

fn input(ui: &mut Ui, value: &mut String, hint: &str) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .margin(egui::Margin::symmetric(9, 7))
            .desired_width(ui.available_width())
            .hint_text(hint),
    )
}

fn text_list(ui: &mut Ui, label: &str, values: &[String]) {
    if !values.is_empty() {
        ui.label(skin::subtle(label));
        for value in values {
            ui.label(value);
        }
    }
}

fn parse_value(text: &str) -> Option<Value> {
    let text = text.trim();
    let body = text
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
        .or_else(|| text.strip_prefix("```").and_then(|s| s.strip_suffix("```")))
        .unwrap_or(text);
    serde_json::from_str::<Value>(body.trim())
        .ok()
        .filter(|v| v.is_array() || v.is_object())
}

fn result_text(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        ui.label(skin::subtle("No result yet."));
    } else if let Some(value) = parse_value(text) {
        if let Some(report) = value["review"]
            .as_str()
            .or_else(|| value["report"].as_str())
        {
            ui.label(report);
        }
        if let Some(error) = value["failure"].as_str() {
            skin::status(ui, skin::RED, error);
        }
        if let Some(steps) = value["steps"].as_array() {
            ui.label(skin::heading(
                value["title"].as_str().unwrap_or("Proposed workflow"),
                15.0,
            ));
            for (idx, step) in steps.iter().enumerate() {
                let owner = txt(step, "agent");
                row_heading(
                    ui,
                    Icon::Layers,
                    &format!("{} · {}", idx + 1, agent_label(&owner)),
                    &txt(step, "prompt"),
                );
            }
        }
        if let Some(history) = value["history"].as_array() {
            ui.collapsing("Recorded steps", |ui| {
                for step in history {
                    row_heading(
                        ui,
                        Icon::Activity,
                        &txt(step, "choice"),
                        &txt(step, "observation"),
                    );
                }
            });
        }
        if let Some(dir) = value["evidence_dir"].as_str() {
            ui.label(skin::subtle(format!("Evidence saved to {dir}")));
        }
        if value["report"].is_null()
            && value["review"].is_null()
            && value["steps"].is_null()
            && value["failure"].is_null()
        {
            ui.label(skin::subtle("Structured result received."));
        }
    } else {
        ui.label(text);
    }
}

impl Studio {
    pub(super) fn agents(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Team,
            "Agents",
            "Assign development tasks and monitor the team",
        );
        self.academy_panel(ui);
        let tasks = items(&self.data("tasks"));
        let width = ui.available_width();
        if width >= 900.0 {
            ui.horizontal_top(|ui| {
                column(ui, width - 276.0 - 9.0, |ui| self.office(ui, &tasks));
                column(ui, 276.0, |ui| self.agents_activity(ui, &tasks));
            });
        } else {
            self.office(ui, &tasks);
        }
        let cell = (ui.available_width() - 18.0) / 3.0;
        ui.horizontal_top(|ui| {
            for (i, (agent, detail)) in LEADS
                .into_iter()
                .zip([
                    "Assets, modeling and worlds",
                    "Game systems and scripting",
                    "Visual design and interfaces",
                ])
                .enumerate()
            {
                column(ui, cell, |ui| {
                    self.agent_card(ui, i, agent, detail, &tasks, true)
                });
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Team, "Specialist departments");
            ui.label(skin::subtle("On-demand Roblox specialists · shared API budgets and Obsidian knowledge."));
            for (dept,members) in [
                ("Engineering", &["performance-engineer","security-engineer"][..]),
                ("Art & Production", &["artist","vfx-designer","sfx-designer","technical-artist","creative-director"][..]),
                ("Game Design", &["game-designer","level-designer","economy-designer","narrative-designer"][..]),
                ("Quality Assurance", &["qa-engineer","release-manager"][..]),
                ("Research & Support", &["researcher","freellmapi-light"][..]),
            ] {
                ui.separator();ui.label(skin::heading(dept,14.0));
                ui.horizontal_wrapped(|ui|{
                    for id in members {
                        if skin::button(ui,Icon::Team,agent_label(id),false).clicked(){self.agent=(*id).into();self.new_task_open=true;}
                    }
                });
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Game, "Playtester roster");
            ui.label(skin::subtle(
                "Simulated viewpoints for PC and mobile reviews.",
            ));
            ui.horizontal_wrapped(|ui| {
                for id in TESTERS {
                    if skin::button(ui, Icon::Game, agent_label(id), false).clicked() {
                        self.agent = id.into();
                        self.new_task_open = true;
                    }
                }
            });
        });
        self.specialists(ui);
    }

    fn specialists(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Team, "Specialist profiles");
            for profile in items(&self.data("agents"))
                .into_iter()
                .filter(|a| a["role"] == "specialist")
            {
                let id = txt(&profile, "id");
                let lead = txt(&profile, "lead");
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    row_heading(
                        ui,
                        Icon::Team,
                        &txt(&profile, "name"),
                        &format!("{} connection · Advisory", agent_label(&lead)),
                    );
                    if skin::button(ui, Icon::Plus, "Assign", false).clicked() {
                        self.agent = id.clone();
                        self.new_task_open = true;
                    }
                    if skin::button(ui, Icon::Settings, "Edit", false).clicked() {
                        self.profile_id = id.clone();
                        self.profile_name = txt(&profile, "name");
                        self.profile_instructions = txt(&profile, "instructions");
                        self.profile_lead = lead;
                        self.profile_skills = profile["skills"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ");
                    }
                    if skin::button(ui, Icon::Shield, "Remove", false).clicked() {
                        self.mutate(&format!("/v1/agents/profiles/{id}/remove"), json!({}));
                    }
                });
            }
            ui.collapsing("Create or update a specialist", |ui| {
                input(ui, &mut self.profile_id, "ID beginning with custom-");
                input(ui, &mut self.profile_name, "Display name");
                Self::agent_select(ui, "profile-lead", &mut self.profile_lead, false);
                ui.add(egui::TextEdit::multiline(&mut self.profile_instructions).hint_text("Owner-approved instructions").desired_rows(5).desired_width(ui.available_width()));
                input(ui, &mut self.profile_skills, "Shared skill IDs, comma separated");
                if skin::button(ui, Icon::Check, "Save specialist", true).clicked() {
                    let skills = self.profile_skills.split(',').map(str::trim).filter(|id| !id.is_empty()).collect::<Vec<_>>();
                    self.mutate("/v1/agents/profiles", json!({"id":self.profile_id,"name":self.profile_name,"lead":self.profile_lead,"instructions":self.profile_instructions,"skills":skills}));
                }
            });
        });
    }

    fn office(&self, ui: &mut Ui, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Monitor, "Agent office");
            let (scene, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 209.0), Sense::hover());
            let p = ui.painter();
            skin::cover(p, scene, 9.0, &self.metal);
            p.rect_stroke(
                scene,
                9,
                Stroke::new(1.0_f32, skin::LINE),
                StrokeKind::Inside,
            );
            p.text(
                scene.center_top() + Vec2::new(0.0, 18.0),
                Align2::CENTER_TOP,
                "Ae Studio",
                skin::font(25.0, true),
                skin::TEXT,
            );
            let time = ui.input(|i| i.time) as f32;
            let width = scene.width() / 3.0;
            for (idx, agent) in LEADS.iter().enumerate() {
                let center = Pos2::new(
                    scene.left() + width * (idx as f32 + 0.5),
                    scene.top() + 117.0,
                );
                let active = tasks
                    .iter()
                    .any(|t| t["agent"] == *agent && t["status"] == "running");
                let shift = if active && self.animate {
                    (time * 5.0).sin() * 4.0
                } else {
                    0.0
                };
                let monitor = Rect::from_center_size(
                    center + Vec2::new(0.0, -13.0),
                    Vec2::new((width * 0.75).min(154.0), 76.0),
                );
                p.rect(
                    monitor,
                    7,
                    Color32::from_gray(14),
                    Stroke::new(2.0_f32, Color32::from_gray(59)),
                    StrokeKind::Inside,
                );
                for (offset, length) in
                    [(-20.0, 32.0_f32), (-11.0, 53.0), (-2.0, 41.0), (7.0, 58.0)]
                {
                    let start = Pos2::new(monitor.left() + 11.0, monitor.center().y + offset);
                    skin::line(
                        p,
                        start,
                        start + Vec2::new(length.min(monitor.width() - 20.0), 0.0),
                        Color32::from_gray(if active { 91 } else { 40 }),
                    );
                }
                let desk = Rect::from_center_size(
                    center + Vec2::new(0.0, 48.0),
                    Vec2::new(width * 0.88, 14.0),
                );
                p.add(skin::gradient(desk, 5.0, |pt| {
                    Color32::from_gray(if pt.y < desk.center().y { 102 } else { 30 })
                }));
                skin::sprite(
                    p,
                    Rect::from_center_size(
                        center + Vec2::new(0.0, 19.0 + shift),
                        Vec2::new(width, 87.0),
                    ),
                    &self.sprites[idx],
                );
                p.text(
                    center + Vec2::new(0.0, 65.0),
                    Align2::CENTER_TOP,
                    if active { "Working" } else { "Idle" },
                    skin::font(11.5, false),
                    if active { skin::GREEN } else { MUTED },
                );
            }
        });
    }

    fn agents_activity(&mut self, ui: &mut Ui, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Activity, "Team activity");
            if tasks.is_empty() {
                skin::empty(
                    ui,
                    Icon::Clock,
                    "No team activity yet",
                    "Assign a task to a lead to start.",
                    114.0,
                );
            } else {
                for task in tasks.iter().take(3) {
                    let owner = txt(task, "agent");
                    let status = txt(task, "status");
                    row_heading(
                        ui,
                        Icon::Team,
                        agent_label(&owner),
                        &short(&txt(task, "prompt"), 35),
                    );
                    skin::status(ui, state_color(&status), status_label(&status));
                }
            }
            if skin::button(ui, Icon::Plus, "Assign a task", true).clicked() {
                self.new_task_open = true;
            }
        });
    }

    pub(super) fn workflow(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Layers,
            "Workflow",
            "Track dependencies, task owners and approved changes",
        );
        let tasks = items(&self.data("tasks"));
        skin::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let paused = self.data("project")["paused"] == true;
                skin::status(
                    ui,
                    if paused { skin::AMBER } else { skin::GREEN },
                    if paused { "Queue paused" } else { "Queue open" },
                );
                if ui
                    .add_enabled_ui(!self.tool_busy || !paused, |ui| {
                        skin::button(
                            ui,
                            Icon::Play,
                            if paused {
                                "Resume queue"
                            } else {
                                "Pause queue"
                            },
                            false,
                        )
                    })
                    .inner
                    .clicked()
                {
                    self.mutate("/v1/queue/pause", json!({"paused":!paused}));
                }
                if skin::button(ui, Icon::Shield, "Emergency stop", false).clicked() {
                    self.mutate("/v1/emergency-stop", json!({}));
                }
                if skin::button(ui, Icon::Plus, "New task", true).clicked() {
                    self.new_task_open = true;
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for (title, statuses) in [
                    ("Queued", ["queued", "queued"]),
                    ("In progress", ["running", "external_running"]),
                    ("Needs review", ["awaiting_approval", "deferred"]),
                    ("Completed", ["completed", "approved"]),
                ] {
                    let count = tasks
                        .iter()
                        .filter(|t| t["status"].as_str().is_some_and(|s| statuses.contains(&s)))
                        .count();
                    ui.label(skin::heading(count.to_string(), 20.0));
                    ui.label(skin::subtle(title));
                    ui.separator();
                }
            });
        });
        let changed = tabs(
            ui,
            &mut self.workflow_tab,
            &[
                (Icon::Layers, "Tasks"),
                (Icon::Plus, "Plan workflow"),
                (Icon::Shield, "File approvals"),
                (Icon::Team, "Company"),
                (Icon::Shield, "Checkpoints"),
            ],
        );
        if changed && self.workflow_tab == 3 {
            self.refresh_company();
        }
        if changed && self.workflow_tab == 4 {
            self.refresh_checkpoints();
        }
        match self.workflow_tab {
            1 => self.workflow_builder(ui),
            2 => self.file_approvals(ui),
            3 => self.company_page(ui),
            4 => self.checkpoints_page(ui),
            _ => {
                let width = ui.available_width();
                if width >= 735.0 {
                    let center = width * 0.61;
                    ui.horizontal_top(|ui| {
                        column(ui, center, |ui| self.task_list(ui, &tasks));
                        column(ui, width - center - 9.0, |ui| self.task_details(ui, &tasks));
                    });
                } else {
                    self.task_list(ui, &tasks);
                    self.task_details(ui, &tasks);
                }
            }
        }
    }

    fn task_list(&mut self, ui: &mut Ui, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Layers, "Task queue");
            if tasks.is_empty() {
                skin::empty(
                    ui,
                    Icon::Layers,
                    "No tasks queued",
                    "Start a task or build a dependency plan.",
                    135.0,
                );
            }
            let rows = self.data("workflows");
            for task in tasks {
                let id = task["id"].as_i64().unwrap_or(0);
                let status = txt(task, "status");
                let agent = txt(task, "agent");
                let title = short(txt(task, "prompt").lines().next().unwrap_or("Task"), 52);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(self.selected == id, format!("#{id}  {title}"))
                        .clicked()
                    {
                        self.selected = id;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        skin::status(ui, state_color(&status), status_label(&status));
                    });
                });
                let workflow = rows
                    .as_array()
                    .and_then(|list| list.iter().find(|r| r["task"] == task["id"]));
                ui.label(skin::subtle(
                    workflow
                        .map(|v| format!("{}  ·  {}", agent_label(&agent), txt(v, "title")))
                        .unwrap_or_else(|| agent_label(&agent).into()),
                ));
            }
        });
    }

    fn task_details(&mut self, ui: &mut Ui, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Book, "Task details");
            let Some(task) = tasks
                .iter()
                .find(|t| t["id"].as_i64() == Some(self.selected))
            else {
                skin::empty(
                    ui,
                    Icon::Book,
                    "Select a task",
                    "Its owner, result and actions will appear here.",
                    145.0,
                );
                return;
            };
            let status = txt(task, "status");
            let owner = txt(task, "agent");
            row_heading(
                ui,
                Icon::Team,
                agent_label(&owner),
                &format!("Task #{}", self.selected),
            );
            skin::status(ui, state_color(&status), status_label(&status));
            ui.separator();
            ui.label(txt(task, "prompt"));
            ui.separator();
            let result = txt(task, "result");
            result_text(ui, &result);
            ui.horizontal_wrapped(|ui| {
                if status == "queued"
                    && skin::button(ui, Icon::Shield, "Cancel task", false).clicked()
                {
                    self.mutate(&format!("/v1/tasks/{}/cancel", self.selected), json!({}));
                }
                if ["cancelled", "failed"].contains(&status.as_str())
                    && skin::button(ui, Icon::Refresh, "Retry", false).clicked()
                {
                    self.mutate(&format!("/v1/tasks/{}/retry", self.selected), json!({}));
                }
                if let Some(draft) = parse_value(&result)
                    .and_then(|v| serde_json::from_value::<WorkflowDraft>(v).ok())
                {
                    if skin::button(ui, Icon::Layers, "Review proposed plan", true).clicked() {
                        self.plan = draft;
                        self.workflow_tab = 1;
                    }
                }
                if !result.is_empty()
                    && skin::button(ui, Icon::Code, "Open result in editor", false).clicked()
                {
                    self.edit = result;
                    self.proposal_task = self.selected.to_string();
                    self.studio_tab = 2;
                    self.navigate(3);
                }
            });
        });
    }

    fn workflow_builder(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Plus, "Draft a workflow");
            ui.horizontal(|ui| {
                ui.label("Planning lead");
                Self::agent_select(ui, "planner", &mut self.plan_agent, false);
            });
            input(ui, &mut self.prompt, "Describe the feature to plan");
            if skin::button(ui, Icon::Plus, "Request plan", false).clicked() {
                self.mutate(
                    "/v1/workflows/draft",
                    json!({"agent":self.plan_agent,"prompt":self.prompt}),
                );
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Layers, "Review steps");
            input(ui, &mut self.plan.title, "Workflow title");
            let mut remove = None;
            let total = self.plan.steps.len();
            for (i, step) in self.plan.steps.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(skin::heading(format!("Step {}", i + 1), 14.0));
                        Self::agent_select(ui, "step-agent", &mut step.agent, true);
                        if i + 1 == total && ui.small_button("Remove last step").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut step.prompt)
                            .hint_text("Description and acceptance criteria")
                            .desired_rows(2)
                            .desired_width(ui.available_width()),
                    );
                    if i > 0 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(skin::subtle("Depends on"));
                            for previous in 0..i {
                                let mut enabled = step.depends_on.contains(&previous);
                                if ui
                                    .checkbox(&mut enabled, format!("Step {}", previous + 1))
                                    .changed()
                                {
                                    step.depends_on.retain(|v| *v != previous);
                                    if enabled {
                                        step.depends_on.push(previous);
                                    }
                                }
                            }
                        });
                    }
                    ui.label(skin::subtle(
                        "Resource paths and skill IDs (comma separated)",
                    ));
                    for (value, editor, hint) in [
                        (&mut step.resources, &mut step.resources_input, "Resources"),
                        (&mut step.skills, &mut step.skills_input, "Skills"),
                    ] {
                        let field = editor.get_or_insert_with(|| value.join(", "));
                        if input(ui, field, hint).changed() {
                            *value = field
                                .split(',')
                                .map(str::trim)
                                .filter(|p| !p.is_empty())
                                .map(str::to_string)
                                .collect();
                        }
                    }
                });
            }
            if let Some(i) = remove {
                self.plan.steps.remove(i);
            }
            ui.horizontal_wrapped(|ui| {
                if skin::button(ui, Icon::Plus, "Add step", false).clicked() {
                    self.plan.steps.push(WorkflowStep {
                        agent: "codex".into(),
                        ..Default::default()
                    });
                }
                if ui
                    .add_enabled_ui(
                        !self.plan.title.trim().is_empty() && !self.plan.steps.is_empty(),
                        |ui| skin::button(ui, Icon::Check, "Queue reviewed plan", true),
                    )
                    .inner
                    .clicked()
                {
                    if let Ok(plan) = serde_json::to_value(&self.plan) {
                        self.mutate("/v1/workflows", plan);
                    }
                }
                if skin::button(ui, Icon::Terminal, "Import plan", false).clicked() {
                    self.diagnostics_open = true;
                }
            });
        });
    }

    fn file_approvals(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Shield, "File approvals and rollback");
            let proposals = items(&self.data("proposals"));
            if proposals.is_empty() {
                skin::empty(
                    ui,
                    Icon::Shield,
                    "No proposals waiting",
                    "Stage a replacement file from the Studio code editor.",
                    150.0,
                );
            }
            for proposal in proposals {
                let id = proposal["id"].as_i64().unwrap_or_default();
                let state = txt(&proposal, "state");
                ui.separator();
                ui.collapsing(
                    format!("{}   ·   {}", txt(&proposal, "path"), status_label(&state)),
                    |ui| {
                        ui.label(skin::subtle(format!(
                            "Proposal #{id} · Lead task #{}",
                            proposal["task"].as_i64().unwrap_or_default()
                        )));
                        ui.monospace(txt(&proposal, "content"));
                        if state == "pending"
                            && skin::button(ui, Icon::Check, "Approve exact replacement", true)
                                .clicked()
                        {
                            self.mutate(&format!("/v1/proposals/{id}/apply"), json!({}));
                        }
                        if ["applied", "applying"].contains(&state.as_str())
                            && skin::button(ui, Icon::Refresh, "Rollback", false).clicked()
                        {
                            self.mutate(&format!("/v1/proposals/{id}/rollback"), json!({}));
                        }
                    },
                );
            }
        });
    }

    pub(super) fn studio(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Cube,
            "Studio",
            "Inspect, create and prepare Roblox project assets",
        );
        let changed = tabs(
            ui,
            &mut self.studio_tab,
            &[
                (Icon::Cube, "Project"),
                (Icon::Cube, "Blender"),
                (Icon::Code, "Code"),
                (Icon::Sound, "Effects & audio"),
                (Icon::Link, "Integrations"),
            ],
        );
        if changed {
            self.refresh_collaboration();
        }
        match self.studio_tab {
            1 => self.blender_panel(ui),
            2 => self.code_panel(ui),
            3 => {
                self.creative_collaboration(ui);
                self.effects_panel(ui);
            }
            4 => {
                self.studio_connections(ui);
                self.upload_review(ui);
            }
            _ => self.studio_project(ui),
        }
        self.tool_panel(ui);
    }

    fn studio_project(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        if width >= 735.0 {
            ui.horizontal_top(|ui| {
                column(ui, width - 281.0 - 9.0, |ui| self.studio_viewport(ui));
                column(ui, 281.0, |ui| self.studio_inspector(ui));
            });
        } else {
            self.studio_viewport(ui);
            self.studio_inspector(ui);
        }
    }

    fn studio_viewport(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Monitor, "Project preview");
            if let Some(image) = &self.library_preview {
                let height = (ui.available_width() / 1.9).clamp(235.0, 435.0);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
                skin::fit(ui.painter(), rect, image);
            } else if self.mesh.is_empty() {
                skin::empty(
                    ui,
                    Icon::Cube,
                    "No project preview loaded",
                    "Load a Blender snapshot or select a project image in the Library.",
                    310.0,
                );
            } else {
                self.model_preview(ui, 310.0);
            }
        });
    }

    fn studio_inspector(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Layers, "Inspector");
            if let (Some(image), Some(path)) = (&self.library_preview, &self.library_selection) {
                row_heading(ui, Icon::Image, file_label(path), "Project image");
                ui.label(skin::subtle(format!(
                    "{} × {} pixels",
                    image.size()[0],
                    image.size()[1]
                )));
            } else if !self.mesh.is_empty() {
                row_heading(
                    ui,
                    Icon::Cube,
                    "Blender snapshot",
                    &format!("{} triangles · Drag to orbit", self.mesh.len()),
                );
            } else {
                ui.label(skin::subtle(
                    "Preview properties appear here when an asset is loaded.",
                ));
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Folder, "Project tools");
            if skin::button(ui, Icon::Folder, "Browse library", false).clicked() {
                self.navigate(6);
            }
            if skin::button(ui, Icon::Cube, "Open Blender tools", false).clicked() {
                self.studio_tab = 1;
            }
            if skin::button(ui, Icon::Code, "Open code editor", false).clicked() {
                self.studio_tab = 2;
            }
        });
    }

    fn model_preview(&mut self, ui: &mut Ui, height: f32) {
        let (r, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::drag());
        if response.dragged() {
            self.yaw += response.drag_delta().x * 0.009;
        }
        skin::cover(ui.painter(), r, 9.0, &self.metal);
        draw_mesh(&ui.painter().with_clip_rect(r), r, &self.mesh, self.yaw);
    }

    fn blender_panel(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Cube, "Blender workspace");
            ui.label(skin::subtle(
                "Process a trusted Blender scene or a declarative model file.",
            ));
            input(
                ui,
                &mut self.scene,
                "Path to .blend scene or model specification",
            );
            ui.horizontal_wrapped(|ui| {
                for (mode, name) in [
                    ("preview", "Create snapshot"),
                    ("inspect", "Inspect"),
                    ("glb", "Export GLB"),
                    ("fbx", "Export FBX"),
                    ("generate", "Generate scene"),
                ] {
                    if ui
                        .add_enabled_ui(!self.tool_busy, |ui| {
                            skin::button(ui, Icon::Cube, name, mode == "preview")
                        })
                        .inner
                        .clicked()
                    {
                        self.launch("blender", vec![self.scene.clone(), mode.into()]);
                    }
                }
                if skin::button(ui, Icon::Image, "Load snapshot", false).clicked() {
                    let path = PathBuf::from(txt(&self.data("project"), "data"))
                        .join("desktop-preview.json");
                    let snapshot = std::fs::metadata(&path)
                        .ok()
                        .filter(|m| m.len() < 5_000_000)
                        .and_then(|_| std::fs::read(path).ok())
                        .and_then(|b| serde_json::from_slice::<Vec<Tri>>(&b).ok());
                    match snapshot {
                        Some(v) => {
                            self.mesh = v.into_iter().take(3000).collect();
                            self.library_preview = None;
                        }
                        None => self.notice = "No valid Blender snapshot available".into(),
                    }
                }
            });
            if self.mesh.is_empty() {
                skin::empty(
                    ui,
                    Icon::Cube,
                    "No model loaded",
                    "Create a snapshot, then load it to inspect its geometry.",
                    270.0,
                );
            } else {
                self.model_preview(ui, 270.0);
                ui.label(skin::subtle(format!(
                    "{} triangles · Drag to orbit",
                    self.mesh.len()
                )));
            }
        });
    }

    fn code_panel(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Code, "Project code editor");
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 165.0).max(160.0);
                column(ui, w, |ui| {
                    input(ui, &mut self.file, "Relative project path");
                });
                if skin::button(ui, Icon::Folder, "Read file", false).clicked() {
                    self.send("file", "/v1/project/file", Some(json!({"path":self.file})));
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut self.edit)
                    .code_editor()
                    .margin(egui::Margin::same(10))
                    .desired_rows(15)
                    .desired_width(ui.available_width()),
            );
            ui.label(skin::subtle(
                "A staged replacement requires your approval in Workflow.",
            ));
            input(ui, &mut self.proposal_task, "Completed lead task ID");
            if skin::button(ui, Icon::Shield, "Stage replacement", true).clicked() {
                if let Ok(id) = self.proposal_task.parse::<i64>() {
                    self.mutate("/v1/proposals", json!({"task_id":id,"path":self.file,"base_hash":self.base_hash,"content":self.edit}));
                } else {
                    self.notice = "Enter a completed lead task ID".into();
                }
            }
        });
    }

    fn effects_panel(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Sound, "Procedural audio");
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("sound")
                    .selected_text(&self.sound)
                    .show_ui(ui, |ui| {
                        for name in ["impact", "slash", "laser", "ui", "rumble"] {
                            ui.selectable_value(&mut self.sound, name.into(), name);
                        }
                    });
                ui.add(egui::Slider::new(&mut self.duration, 0.05..=5.0).text("seconds"));
                if skin::button(ui, Icon::Sound, "Generate WAV", true).clicked() {
                    self.mutate(
                        "/v1/sfx",
                        json!({"kind":self.sound,"duration":self.duration,"seed":42}),
                    );
                }
            });
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Image, "Effects textures");
            ui.label(skin::subtle("Create an original 256 × 256 RGBA texture."));
            ui.horizontal_wrapped(|ui| {
                for (mode, name) in [("ring", "Ring"), ("glow", "Glow"), ("streak", "Streak")] {
                    if ui
                        .add_enabled_ui(!self.tool_busy, |ui| {
                            skin::button(ui, Icon::Image, name, false)
                        })
                        .inner
                        .clicked()
                    {
                        self.launch("vfx", vec![mode.into(), "256".into()]);
                    }
                }
            });
        });
    }

    fn studio_connections(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Link, "Roblox and ForgeGUI");
            ui.label(skin::subtle(
                "Use a server from your MCP configuration and an owner-approved tool call.",
            ));
            input(ui, &mut self.tool_server, "MCP server name");
            input(ui, &mut self.mcp_file, "Approved call file path");
            ui.horizontal_wrapped(|ui| {
                if skin::button(ui, Icon::Search, "Discover tools", false).clicked() {
                    self.launch("mcp-list", vec![self.tool_server.clone()]);
                }
                if skin::button(ui, Icon::Monitor, "Inspect live Studio", false).clicked() {
                    self.launch("mcp-status", vec![self.tool_server.clone()]);
                }
                if skin::button(ui, Icon::Play, "Execute approved call", false).clicked() {
                    self.launch(
                        "mcp-call",
                        vec![self.tool_server.clone(), self.mcp_file.clone()],
                    );
                }
            });
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Shield, "Roblox Open Cloud upload");
            ui.label(skin::subtle(
                "Permanent asset upload. Confirm ownership, creator and file fingerprint first.",
            ));
            input(
                ui,
                &mut self.upload_file,
                "Owner-approved asset specification path",
            );
            if skin::button(ui, Icon::Shield, "Upload approved asset", false).clicked() {
                self.launch("upload", vec![self.upload_file.clone()]);
            }
        });
    }

    fn tool_panel(&mut self, ui: &mut Ui) {
        if self.tool_busy || !self.tool_result.is_empty() {
            skin::card(ui, |ui| {
                skin::card_title(ui, Icon::Terminal, "Tool activity");
                if self.tool_busy {
                    ui.spinner();
                    ui.label("External operation in progress…");
                } else {
                    let first = self.tool_result.lines().next().unwrap_or("");
                    let succeeded =
                        first.contains("exit status: 0") || first.contains("exit code: 0");
                    skin::status(
                        ui,
                        if succeeded { skin::GREEN } else { skin::AMBER },
                        if succeeded {
                            "Operation completed"
                        } else {
                            "Check operation details"
                        },
                    );
                    let output = self
                        .tool_result
                        .split_once('\n')
                        .map(|(_, rest)| rest.trim())
                        .and_then(parse_value);
                    if let Some(value) = output {
                        for observation in value["studio_status"].as_array().into_iter().flatten() {
                            ui.label(skin::heading(txt(observation, "tool"), 13.0));
                            ui.label(txt(observation, "text"));
                        }
                        for label in ["path", "receipt"] {
                            if let Some(path) = value[label].as_str() {
                                ui.label(path);
                            }
                        }
                        if let Some(tools) = value.as_array() {
                            for tool in tools.iter().take(24) {
                                if let Some(name) = tool["name"].as_str() {
                                    row_heading(
                                        ui,
                                        Icon::Terminal,
                                        name,
                                        &short(tool["description"].as_str().unwrap_or(""), 100),
                                    );
                                }
                            }
                        }
                    }
                }
                if skin::button(ui, Icon::Terminal, "Advanced diagnostics", false).clicked() {
                    self.diagnostics_open = true;
                }
            });
        }
    }

    pub(super) fn playtesting(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Game,
            "Playtesting",
            "Run evidence-based PC and mobile reviews",
        );
        tabs(
            ui,
            &mut self.playtest_device,
            &[(Icon::Monitor, "PC"), (Icon::Game, "Mobile")],
        );
        let device = if self.playtest_device == 0 {
            "pc"
        } else {
            "mobile"
        };
        let tasks = items(&self.data("tasks"));
        let width = ui.available_width();
        if width >= 720.0 {
            let preview = width * 0.64;
            ui.horizontal_top(|ui| {
                column(ui, preview, |ui| self.playtest_viewport(ui, device));
                column(ui, width - preview - 9.0, |ui| {
                    self.playtest_controls(ui, device, &tasks)
                });
            });
        } else {
            self.playtest_controls(ui, device, &tasks);
            self.playtest_viewport(ui, device);
        }
        self.tool_panel(ui);
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Shield, "Review reports");
            let reports: Vec<_> = tasks
                .iter()
                .filter(|t| txt(t, "agent").starts_with(&format!("{device}-")))
                .collect();
            if reports.is_empty() {
                skin::empty(
                    ui,
                    Icon::Book,
                    "No session reports",
                    "Reports and approval actions appear after a session.",
                    145.0,
                );
            }
            for report in reports {
                let id = report["id"].as_i64().unwrap_or_default();
                let status = txt(report, "status");
                let agent = txt(report, "agent");
                ui.separator();
                ui.collapsing(format!("{}  ·  {}", agent_label(&agent), status_label(&status)), |ui| {
                    let result = txt(report, "result");
                    result_text(ui, &result);
                    if parse_value(&result).is_some_and(|v| v["evidence_dir"].is_string())
                        && skin::button(ui, Icon::Image, "View captured frame", false).clicked() {
                        self.load_playtest_preview(id, device);
                    }
                    if ["awaiting_approval","deferred"].contains(&status.as_str()) {
                        ui.horizontal_wrapped(|ui| {
                            for (decision, label) in [("approved","Approve"),("rejected","Reject"),("deferred","Defer")] {
                                if skin::button(ui, Icon::Shield, label, decision == "approved").clicked() {
                                    self.mutate(&format!("/v1/tasks/{id}/decision"), json!({"decision":decision}));
                                }
                            }
                        });
                    }
                    if status == "approved" {
                        Self::agent_select(ui, &format!("follow-{id}"), &mut self.followup_agent, false);
                        input(ui, &mut self.followup, "Approved follow-up task");
                        if skin::button(ui, Icon::Plus, "Queue follow-up", true).clicked() {
                            self.mutate(&format!("/v1/tasks/{id}/followup"), json!({"agent":self.followup_agent,"prompt":self.followup,"skills":[]}));
                        }
                    }
                });
            }
        });
    }

    fn playtest_controls(&mut self, ui: &mut Ui, device: &str, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(
                ui,
                Icon::Game,
                if self.playtest_device == 0 {
                    "PC testing session"
                } else {
                    "Mobile testing session"
                },
            );
            ui.label(skin::subtle("Choose a disposable Studio place and an approved session profile. The three reviewers run sequentially."));
            input(
                ui,
                &mut self.tool_file,
                "Path to the approved playtest profile",
            );
            ui.horizontal_wrapped(|ui| {
                for suffix in ["8-10", "13-16", "18-plus"] {
                    let id = format!("{device}-{suffix}");
                    let active = tasks
                        .iter()
                        .any(|t| t["agent"] == id && t["status"] == "external_running");
                    skin::status(
                        ui,
                        if active { skin::GREEN } else { MUTED },
                        agent_label(&id),
                    );
                }
            });
            if ui
                .add_enabled_ui(!self.tool_busy, |ui| {
                    skin::button(ui, Icon::Play, "Run 3 reviewers", true)
                })
                .inner
                .clicked()
            {
                self.launch("playtest", vec![self.tool_file.clone(), device.into()]);
            }
        });
    }

    fn playtest_viewport(&self, ui: &mut Ui, device: &str) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Image, "Session preview");
            if let Some((preview_device, task, image)) = &self.playtest_preview {
                if preview_device == device {
                    let (r, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 270.0),
                        Sense::hover(),
                    );
                    skin::fit(ui.painter(), r, image);
                    ui.label(skin::subtle(format!("First captured frame · Task #{task}")));
                    return;
                }
            }
            skin::empty(
                ui,
                Icon::Game,
                "No captured session selected",
                "Open a report with captured evidence to inspect its first frame.",
                245.0,
            );
        });
    }

    fn load_playtest_preview(&mut self, id: i64, device: &str) {
        let data = txt(&self.data("project"), "data");
        let root = PathBuf::from(data).join("playtests");
        for file in ["00.png", "00.jpg"] {
            if let Some(image) =
                self.load_local_image(&root, &PathBuf::from(id.to_string()).join(file))
            {
                self.playtest_preview = Some((device.to_string(), id, image));
                return;
            }
        }
        self.notice = "No supported first frame was saved for this report".into();
    }

    pub(super) fn brain(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Brain,
            "Second Brain",
            "Search the project vault, review handoffs and share skills",
        );
        tabs(
            ui,
            &mut self.brain_tab,
            &[
                (Icon::Book, "Vault"),
                (Icon::Activity, "Memory history"),
                (Icon::Layers, "Shared skills"),
            ],
        );
        match self.brain_tab {
            1 => self.memory_history(ui),
            2 => self.shared_skills(ui),
            _ => self.vault(ui),
        }
    }

    fn vault(&mut self, ui: &mut Ui) {
        let vault = txt(&self.data("project"), "vault");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Search, "Search the vault");
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 137.0).max(150.0);
                let mut submitted = false;
                column(ui, w, |ui| {
                    let field = input(ui, &mut self.query, "Search project knowledge");
                    submitted = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                if skin::button(ui, Icon::Search, "Search", true).clicked() || submitted {
                    self.note_selection = 0;
                    self.send(
                        "notes",
                        "/v1/memory/search",
                        Some(json!({"query":self.query})),
                    );
                }
            });
        });
        let notes = items(&self.data("notes"));
        let width = ui.available_width();
        if width >= 730.0 {
            ui.horizontal_top(|ui| {
                let main = width * 0.64;
                column(ui, main, |ui| self.note_map(ui, &vault, &notes));
                column(ui, width - main - 9.0, |ui| {
                    self.note_detail(ui, &vault, &notes)
                });
            });
        } else {
            self.note_map(ui, &vault, &notes);
            self.note_detail(ui, &vault, &notes);
        }
        skin::card(ui, |ui| {
            ui.collapsing("Save owner-verified knowledge", |ui| {
                ui.label(skin::subtle("Write a project note with the observation and evidence you verified."));
                if input(ui, &mut self.verified_id, "Note ID").changed() {
                    self.verified_revision.clear();
                }
                ui.add(egui::TextEdit::multiline(&mut self.verified_md).hint_text("Verified finding and evidence").desired_rows(5).desired_width(ui.available_width()));
                if skin::button(ui, Icon::Check, "Save verified note", true).clicked() {
                    let expected = (!self.verified_revision.is_empty()).then_some(&self.verified_revision);
                    self.send("verified_saved", "/v1/memory/verified", Some(json!({"id":self.verified_id,"markdown":self.verified_md,"expected":expected})));
                }
            });
        });
    }

    fn note_map(&mut self, ui: &mut Ui, vault: &str, notes: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Brain, "Vault results");
            if notes.is_empty() {
                skin::empty(
                    ui,
                    Icon::Book,
                    if self.cache.contains_key("notes") {
                        "No matching notes"
                    } else {
                        "Search to explore your vault"
                    },
                    if self.cache.contains_key("notes") {
                        "Try a shorter term or a different topic."
                    } else {
                        "Matching notes will appear around the project vault."
                    },
                    230.0,
                );
                return;
            }
            let (area, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 254.0), Sense::hover());
            let p = ui.painter().clone();
            p.rect_filled(area, 8, Color32::from_gray(15));
            for x in (12..area.width() as i32).step_by(19) {
                for y in (12..area.height() as i32).step_by(19) {
                    p.circle_filled(
                        area.min + Vec2::new(x as f32, y as f32),
                        0.65,
                        Color32::from_gray(55),
                    );
                }
            }
            let center = area.center();
            let node_width = (area.width() * 0.38).min(205.0);
            let offsets = [(-0.25, -64.0), (0.25, -64.0), (-0.25, 64.0), (0.25, 64.0)];
            for (i, (value, (x, y))) in notes.iter().zip(offsets).enumerate() {
                let pos = center + Vec2::new(x * area.width(), y);
                let r = Rect::from_center_size(pos, Vec2::new(node_width, 37.0));
                p.line_segment([center, pos], Stroke::new(1.0_f32, Color32::from_gray(115)));
                let response = ui.interact(r, ui.id().with(("vault-result", i)), Sense::click());
                if response.clicked() {
                    self.note_selection = i;
                }
                let selected = self.note_selection == i || response.hovered();
                p.rect(
                    r,
                    7,
                    Color32::from_gray(if selected { 61 } else { 27 }),
                    Stroke::new(1.0_f32, Color32::from_gray(if selected { 148 } else { 69 })),
                    StrokeKind::Inside,
                );
                let path = txt(value, "path");
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    short(file_label(&path), (node_width / 7.0).max(8.0) as usize),
                    skin::font(11.5, false),
                    skin::TEXT,
                );
                response.on_hover_text(path);
            }
            let root = Rect::from_center_size(center, Vec2::new(node_width, 41.0));
            p.rect(
                root,
                8,
                Color32::from_gray(48),
                Stroke::new(1.0_f32, Color32::from_gray(151)),
                StrokeKind::Inside,
            );
            p.text(
                root.center(),
                Align2::CENTER_CENTER,
                if vault.is_empty() {
                    "Vault"
                } else {
                    file_label(vault)
                },
                skin::font(13.0, true),
                skin::TEXT,
            );
        });
    }

    fn note_detail(&self, ui: &mut Ui, vault: &str, notes: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Book, "Note details");
            if let Some(note) = notes.get(self.note_selection) {
                let path = txt(note, "path");
                ui.label(skin::heading(file_label(&path), 15.0));
                ui.label(skin::subtle(path));
                ui.separator();
                ui.label(txt(note, "excerpt"));
            } else {
                ui.label(skin::subtle("Project vault"));
                ui.label(vault);
                ui.separator();
                ui.label(skin::subtle("Select a search result to read its excerpt."));
            }
        });
    }

    fn memory_history(&self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Activity, "Vault activity");
            let events = items(&self.data("memory_events"));
            if events.is_empty() {
                skin::empty(
                    ui,
                    Icon::Activity,
                    "No memory activity",
                    "Task retrievals and handoffs appear here.",
                    155.0,
                );
            }
            for event in events {
                ui.separator();
                let detail = txt(&event, "detail");
                let kind = txt(&event, "kind");
                let task = event["task"].as_i64().unwrap_or_default();
                row_heading(
                    ui,
                    Icon::Book,
                    &format!(
                        "{} · Task #{task}",
                        match kind.as_str() {
                            "retrieve" => "Context retrieved",
                            "academy" => "Academy handbook retrieved",
                            _ => "Handoff saved",
                        }
                    ),
                    &txt(&event, "created"),
                );
                if kind == "retrieve" {
                    if let Ok(paths) = serde_json::from_str::<Vec<String>>(&detail) {
                        text_list(ui, "Notes", &paths);
                    }
                } else if kind == "academy" {
                    if let Ok(record) = serde_json::from_str::<Value>(&detail) {
                        let agent = txt(&record, "handbook");
                        let revision = txt(&record, "revision");
                        ui.label(skin::subtle(txt(&record, "source")));
                        ui.label(skin::subtle(format!(
                            "{} · Revision {}", agent_label(&agent), revision.chars().take(12).collect::<String>()
                        )));
                    }
                } else {
                    ui.label(skin::subtle(detail));
                }
            }
        });
    }

    fn shared_skills(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Layers, "Shared skills");
            ui.horizontal_wrapped(|ui| {
                for skill in items(&self.data("skills")) {
                    let id = txt(&skill, "id");
                    if skin::button(ui, Icon::Layers, &id, false).clicked() {
                        self.skill = id;
                        self.new_task_open = true;
                    }
                }
            });
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Plus, "Install a prompt skill");
            input(ui, &mut self.skill_id, "Skill ID");
            ui.add(
                egui::TextEdit::multiline(&mut self.skill_md)
                    .hint_text("SKILL.md instructions")
                    .desired_rows(7)
                    .desired_width(ui.available_width()),
            );
            if skin::button(ui, Icon::Check, "Install shared skill", true).clicked() {
                self.mutate(
                    "/v1/skills",
                    json!({"id":self.skill_id,"markdown":self.skill_md}),
                );
            }
        });
    }

    pub(super) fn library(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Folder,
            "Library",
            "Browse the models, textures, scripts and references in your project",
        );
        skin::card(ui, |ui| {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 141.0).max(140.0);
                column(ui, w, |ui| {
                    input(ui, &mut self.filter, "Filter project assets");
                });
                if skin::button(ui, Icon::Refresh, "Scan project", true).clicked() {
                    self.send("inventory", "/v1/project/scan", None);
                }
            });
        });
        let files = items(&self.data("inventory"));
        self.reusable_library(ui, &files);
        let width = ui.available_width();
        if width >= 720.0 {
            let inventory = width * 0.58;
            ui.horizontal_top(|ui| {
                column(ui, inventory, |ui| self.asset_list(ui, &files));
                column(ui, width - inventory - 9.0, |ui| {
                    self.asset_detail(ui, &files)
                });
            });
        } else {
            self.asset_list(ui, &files);
            self.asset_detail(ui, &files);
        }
    }

    fn reusable_library(&mut self, ui: &mut Ui, files: &[Value]) {
        let catalog = self.data("reusable");
        skin::card(ui, |ui| {
            ui.collapsing("Reusable assets and scripts", |ui| {
                if ui.add_enabled_ui(self.pending == 0, |ui| skin::button(ui, Icon::Refresh, "Reload library", false)).inner.clicked() {
                    self.send("reusable", "/v1/library/reusable", None);
                }
                if let Some(source) = files.iter().find(|file| file["path"].as_str() == self.library_selection.as_deref()) {
                    let path = txt(source, "path").replace('\\', "/");
                    if ["lua","luau","json","md","txt","png","jpg","jpeg","wav","ogg","mp3","fbx","glb","obj","blend","rbxm","rbxmx"]
                        .contains(&source["kind"].as_str().unwrap_or_default()) {
                        ui.label(skin::subtle(&path));
                        if ui.add_enabled_ui(self.pending == 0, |ui| skin::button(ui, Icon::Plus, "Save selected file to library", true)).inner.clicked() {
                            self.send("reusable_saved", "/v1/library/reusable", Some(json!({"path":path})));
                        }
                    }
                }
                let mut selected = self.reuse_selection;
                egui::ComboBox::from_id_salt("reusable_asset")
                    .selected_text(selected.map(|id| format!("Library entry #{id}")).unwrap_or_else(|| "Choose a saved file".into()))
                    .show_ui(ui, |ui| {
                        for item in catalog.as_array().into_iter().flatten() {
                            let id = item["id"].as_i64().unwrap_or_default();
                            ui.selectable_value(&mut selected, Some(id), format!("{} · {} bytes", txt(item,"name"),item["bytes"]));
                        }
                    });
                if selected != self.reuse_selection {
                    self.reuse_selection = selected;
                    self.reuse_destination.clear();
                }
                if let Some(asset) = catalog.as_array().into_iter().flatten().find(|a| selected.is_some_and(|id| a["id"] == id)) {
                    ui.label(skin::heading(txt(asset,"name"), 15.0));
                    ui.label(skin::subtle(format!("SHA-256 {}", txt(asset,"digest"))));
                    input(ui,&mut self.reuse_destination,"New project-relative file path");
                    if ui.add_enabled_ui(self.pending == 0 && !self.reuse_destination.trim().is_empty(), |ui| {
                        skin::button(ui, Icon::Plus, "Copy into project", true)
                    }).inner.clicked() {
                        let id = asset["id"].as_i64().unwrap_or_default();
                        self.send("reusable_added", &format!("/v1/library/reusable/{id}/add"), Some(json!({
                            "destination": self.reuse_destination.trim().replace('\\', "/"), "digest": asset["digest"]
                        })));
                    }
                }
            });
        });
    }

    fn asset_list(&mut self, ui: &mut Ui, files: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Folder, "Project inventory");
            let filter = self.filter.to_lowercase();
            let mut count = 0;
            for file in files {
                let path = txt(file, "path");
                if !path.to_lowercase().contains(&filter) {
                    continue;
                }
                count += 1;
                let kind = txt(file, "kind");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            self.library_selection.as_deref() == Some(&path),
                            short(file_label(&path), 42),
                        )
                        .on_hover_text(&path)
                        .clicked()
                    {
                        self.select_asset(&path, &kind);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(skin::subtle(kind.to_uppercase()));
                    });
                });
            }
            if count == 0 {
                skin::empty(
                    ui,
                    Icon::Folder,
                    if files.is_empty() {
                        "No project assets found"
                    } else {
                        "No matching assets"
                    },
                    "Scan the project after adding files, or change the filter.",
                    160.0,
                );
            }
        });
    }

    fn select_asset(&mut self, path: &str, kind: &str) {
        self.library_selection = Some(path.into());
        self.library_preview = None;
        if !["png", "jpg", "jpeg"].contains(&kind) {
            return;
        }
        let root = PathBuf::from(txt(&self.data("project"), "project"));
        self.library_preview = self.load_local_image(&root, Path::new(path));
    }

    fn load_local_image(&self, root: &Path, path: &Path) -> Option<egui::TextureHandle> {
        let target = root.join(path).canonicalize().ok()?;
        if !target.starts_with(root.canonicalize().ok()?) {
            return None;
        }
        let metadata = target.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > 8_000_000 {
            return None;
        }
        let bytes = std::fs::read(target).ok()?;
        skin::texture(&self.ctx, "local-image-preview", &bytes)
    }

    fn asset_detail(&mut self, ui: &mut Ui, files: &[Value]) {
        let selected = files
            .iter()
            .find(|f| f["path"].as_str() == self.library_selection.as_deref());
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Image, "Asset preview");
            let Some(file) = selected else {
                skin::empty(
                    ui,
                    Icon::Image,
                    "Choose an asset",
                    "Details and supported image previews appear here.",
                    190.0,
                );
                return;
            };
            let kind = txt(file, "kind");
            let path = txt(file, "path");
            if let Some(preview) = &self.library_preview {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 205.0), Sense::hover());
                skin::fit(ui.painter(), rect, preview);
            } else {
                skin::empty(ui, Icon::Cube, &kind.to_uppercase(), "Project file", 115.0);
            }
            ui.label(skin::heading(file_label(&path), 17.0));
            ui.label(skin::subtle(&path));
            ui.label(skin::subtle(format!(
                "{} bytes",
                file["bytes"].as_u64().unwrap_or_default()
            )));
            if ["lua", "luau", "json", "txt", "md"].contains(&kind.as_str())
                && skin::button(ui, Icon::Code, "Open in editor", true).clicked()
            {
                self.file = path.clone();
                self.send("file", "/v1/project/file", Some(json!({"path":self.file})));
                self.studio_tab = 2;
                self.navigate(3);
            }
            if kind == "blend"
                && skin::button(ui, Icon::Cube, "Open in Blender tools", false).clicked()
            {
                self.scene = PathBuf::from(txt(&self.data("project"), "project"))
                    .join(Path::new(&path))
                    .to_string_lossy()
                    .into_owned();
                self.studio_tab = 1;
                self.navigate(3);
            }
            if self.library_preview.is_some()
                && skin::button(ui, Icon::Cube, "View in Studio", false).clicked()
            {
                self.studio_tab = 0;
                self.navigate(3);
            }
        });
    }
}
