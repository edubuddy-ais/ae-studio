use super::*;
use egui::Ui;

#[derive(Default)]
pub(super) struct CompanyPanel {
    pub selected: Option<i64>,
    title: String,
    brief: String,
    research: String,
    difficulty: usize,
    full_team: bool,
    qa: usize,
    concepts: bool,
    max_tasks: usize,
    start: String,
    due: String,
    preview_input: Option<Value>,
}

impl CompanyPanel {
    fn draft(&self) -> Value {
        let optional = |value: &str| (!value.trim().is_empty()).then(|| value.trim().to_string());
        json!({
            "title": self.title.trim(), "brief": self.brief.trim(),
            "full_team": self.full_team, "research_query": optional(&self.research),
            "difficulty": (["standard", "routine", "complex"][self.difficulty]),
            "qa": (["none", "pair", "all"][self.qa]), "parallel_concepts": self.concepts,
            "max_tasks": (self.max_tasks != 0).then_some(self.max_tasks),
            "due_utc": optional(&self.due), "start_utc": optional(&self.start)
        })
    }

    pub(super) fn created(&mut self, result: &Value) {
        self.selected = result["workflow"].as_i64();
        self.preview_input = None;
    }
}

fn mission_state(state: &str) -> &str {
    match state {
        "planning" => "Planning",
        "approved" => "Delivery approved",
        "accepted" => "Delivery accepted",
        "delivery_rejected" => "Delivery rejected",
        state => status_label(state),
    }
}

impl Studio {
    pub(super) fn refresh_company(&mut self) {
        self.send("missions", "/v1/studio/missions", None);
        self.send("research_status", "/v1/research/status", None);
        self.refresh_mission();
    }

    pub(super) fn refresh_mission(&mut self) {
        if let Some(id) = self.company.selected {
            self.send("mission", &format!("/v1/studio/missions/{id}"), None);
        }
    }

    pub(super) fn company_page(&mut self, ui: &mut Ui) {
        self.company_form(ui);
        let missions = self.data("missions");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Clock, "Mission roadmap");
            if let Some(missions) = missions.as_array() {
                let selected = self.company.selected;
                for mission in missions {
                    let Some(id) = mission["workflow"].as_i64() else {
                        continue;
                    };
                    let label = format!(
                        "{} · {}",
                        txt(mission, "title"),
                        mission_state(&txt(mission, "state"))
                    );
                    ui.horizontal_wrapped(|ui| {
                        if skin::button(ui, Icon::Book, &label, selected == Some(id)).clicked() {
                            self.company.selected = Some(id);
                            self.cache.remove("mission");
                            self.refresh_mission();
                        }
                        if let Some(due) = mission["due_utc"].as_str() {
                            ui.label(skin::subtle(format!("Due {due} UTC")));
                        }
                        if mission["overdue"] == true {
                            skin::status(ui, skin::AMBER, "Overdue");
                        }
                        if mission["scheduled"] == true {
                            ui.label(skin::subtle(format!(
                                "Starts {} UTC",
                                txt(mission, "start_utc")
                            )));
                        }
                    });
                }
                if missions.is_empty() {
                    ui.label(skin::subtle(
                        "No milestones yet. Create one from a reviewed mission preview.",
                    ));
                }
            }
        });
        let mission = self.data("mission");
        if mission["workflow"].as_i64().is_some()
            && mission["workflow"].as_i64() == self.company.selected
        {
            self.mission_room(ui, &mission);
        }
        self.research_panel(ui);
        self.evidence_board(ui);
    }

    fn evidence_board(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            ui.collapsing("Agent evidence leaderboard", |ui| {
                if ui
                    .add_enabled_ui(self.pending == 0, |ui| {
                        skin::button(ui, Icon::Refresh, "Load evidence", false)
                    })
                    .inner
                    .clicked()
                {
                    self.send("agency_evidence", "/v1/studio/evidence-board", None);
                }
                let evidence = self.data("agency_evidence");
                if evidence["mock"] == true {
                    ui.label(skin::subtle(
                        "Mock tasks are excluded from the evidence board.",
                    ));
                }
                if let Some(rows) = evidence["agents"]
                    .as_array()
                    .filter(|rows| !rows.is_empty())
                {
                    ui.label(skin::subtle(
                        "Ranked by applied file receipts, then CEO-accepted deliverables.",
                    ));
                    egui::Grid::new("company_evidence_grid")
                        .striped(true)
                        .show(ui, |ui| {
                            for title in ["Agent", "Applied file receipts", "Accepted deliverables"]
                            {
                                ui.label(title);
                            }
                            ui.end_row();
                            for row in rows {
                                let id = txt(row, "agent");
                                ui.label(agent_label(&id));
                                ui.label(row["applied_receipts"].to_string());
                                ui.label(row["accepted_deliverables"].to_string());
                                ui.end_row();
                            }
                        });
                }
            });
        });
    }

    fn company_form(&mut self, ui: &mut Ui) {
        let preview = self.data("mission_preview");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Team, "Company Mode");
            ui.collapsing("Draft a mission", |ui| {
                let draft = &mut self.company;
                ui.label("Milestone name");
                ui.add(egui::TextEdit::singleline(&mut draft.title).char_limit(120));
                ui.label("Roblox brief and acceptance criteria");
                ui.add(
                    egui::TextEdit::multiline(&mut draft.brief)
                        .desired_rows(3)
                        .desired_width(ui.available_width())
                        .char_limit(2400),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut draft.full_team, "All departments");
                    ui.checkbox(&mut draft.concepts, "Compare two independent concepts");
                });
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("mission_difficulty")
                        .selected_text(["Standard", "Routine", "Complex"][draft.difficulty])
                        .show_ui(ui, |ui| {
                            for (i, value) in ["Standard", "Routine", "Complex"].iter().enumerate()
                            {
                                ui.selectable_value(&mut draft.difficulty, i, *value);
                            }
                        });
                    egui::ComboBox::from_id_salt("mission_reviewers")
                        .selected_text(
                            [
                                "No advisory reviewers",
                                "PC and mobile pair",
                                "All six profiles",
                            ][draft.qa],
                        )
                        .show_ui(ui, |ui| {
                            for (i, value) in [
                                "No advisory reviewers",
                                "PC and mobile pair",
                                "All six profiles",
                            ]
                            .iter()
                            .enumerate()
                            {
                                ui.selectable_value(&mut draft.qa, i, *value);
                            }
                        });
                    ui.label("Task cap");
                    ui.add(egui::DragValue::new(&mut draft.max_tasks).range(0..=36));
                    ui.label(skin::subtle("0 uses the default"));
                });
                ui.label("Optional public query for Researcher");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.research)
                        .char_limit(300)
                        .hint_text("Shared with the public search provider"),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label("Start UTC");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.start)
                            .char_limit(16)
                            .hint_text("YYYY-MM-DD HH:MM"),
                    );
                    ui.label("Deadline UTC");
                    ui.add(
                        egui::TextEdit::singleline(&mut draft.due)
                            .char_limit(16)
                            .hint_text("YYYY-MM-DD HH:MM"),
                    );
                });
                let body = draft.draft();
                let current = draft.preview_input.as_ref() == Some(&body);
                if ui
                    .add_enabled_ui(self.pending == 0 && !draft.brief.trim().is_empty(), |ui| {
                        skin::button(ui, Icon::Search, "Preview assignments", false)
                    })
                    .inner
                    .clicked()
                {
                    draft.preview_input = Some(body.clone());
                    self.cache.remove("mission_preview");
                    self.send(
                        "mission_preview",
                        "/v1/studio/missions/preview",
                        Some(body.clone()),
                    );
                }
                if let Some(hash) = preview["preview_hash"].as_str().filter(|_| current) {
                    ui.label(format!(
                        "{} planned tasks · One active worker · Account limits apply",
                        preview["planned_tasks"]
                    ));
                    ui.collapsing("Assignments and dependencies", |ui| {
                        for (i, turn) in preview["turns"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            let phase = turn["concept"]
                                .as_str()
                                .unwrap_or_else(|| turn["phase"].as_str().unwrap_or(""));
                            let agent = txt(turn, "agent");
                            let dependencies = turn["depends_on"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_u64)
                                .map(|n| (n + 1).to_string())
                                .collect::<Vec<_>>();
                            let wait = if dependencies.is_empty() {
                                String::new()
                            } else {
                                format!(" · after {}", dependencies.join(", "))
                            };
                            ui.label(format!(
                                "{}. {} · {}{}",
                                i + 1,
                                agent_label(&agent),
                                phase,
                                wait
                            ));
                        }
                    });
                    if ui
                        .add_enabled_ui(self.pending == 0, |ui| {
                            skin::button(ui, Icon::Check, "Create mission", true)
                        })
                        .inner
                        .clicked()
                    {
                        let mut approved = body;
                        approved["preview_hash"] = json!(hash);
                        self.send("mission_created", "/v1/studio/missions", Some(approved));
                    }
                }
            });
        });
    }

    fn mission_room(&mut self, ui: &mut Ui, mission: &Value) {
        let id = mission["workflow"].as_i64().unwrap_or_default();
        let state = txt(mission, "state");
        let turns = mission["tasks"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Team, "Meeting Room");
            ui.label(skin::subtle(mission_state(&state)));
            if mission["mock"] == true {
                skin::status(ui, skin::AMBER, "Mock workspace");
            }
            ui.label(skin::subtle("Planning handoffs and proposal reviews. Game changes require separate approval and evidence."));
            let concepts: Vec<_> = turns.iter().filter(|t| t["concept"].is_string()).collect();
            if concepts.len() == 2 {
                ui.collapsing("Compare design concepts", |ui| {
                    ui.columns(2, |columns| {
                        for (column, turn) in columns.iter_mut().zip(concepts) {
                            column.label(skin::heading(txt(turn, "concept"), 17.0));
                            let agent = txt(turn, "agent");
                            column.label(agent_label(&agent));
                            column.label(skin::subtle(status_label(&txt(turn, "status"))));
                            if let Some(result) = turn["result"].as_str() {
                                column.label(result);
                            }
                        }
                    });
                });
            }
            for (phase, caption) in [
                ("planning", "Department discussion"),
                ("delivery", "Deliverables"),
            ] {
                ui.collapsing(caption, |ui| {
                    for turn in turns.iter().filter(|t| t["phase"] == phase) {
                        let task = turn["id"].as_i64().unwrap_or_default();
                        let agent = txt(turn, "agent");
                        let current = txt(turn, "status");
                        ui.collapsing(
                            format!(
                                "#{task} · {} · {}",
                                agent_label(&agent),
                                status_label(&current)
                            ),
                            |ui| {
                                if let Some(deps) =
                                    turn["depends_on"].as_array().filter(|d| !d.is_empty())
                                {
                                    let ids = deps
                                        .iter()
                                        .filter_map(Value::as_i64)
                                        .map(|n| format!("#{n}"))
                                        .collect::<Vec<_>>();
                                    ui.label(skin::subtle(format!(
                                        "Uses handoffs from {}",
                                        ids.join(", ")
                                    )));
                                }
                                ui.label(txt(turn, "prompt"));
                                if let Some(outcome) = turn["result"].as_str() {
                                    ui.separator();
                                    ui.label(outcome);
                                }
                                if current == "failed"
                                    && (state == "planning" && phase == "planning"
                                        || state == "approved" && phase == "delivery")
                                    && ui
                                        .add_enabled_ui(self.pending == 0, |ui| {
                                            skin::button(ui, Icon::Refresh, "Retry task", false)
                                        })
                                        .inner
                                        .clicked()
                                {
                                    self.mutate(&format!("/v1/tasks/{task}/retry"), json!({}));
                                }
                            },
                        );
                    }
                });
            }
            let review = match state.as_str() {
                "planning" => Some((
                    "plan",
                    "plan_hash",
                    "plan_ready",
                    "Approve plan",
                    "Reject plan",
                )),
                "approved" => Some((
                    "delivery",
                    "delivery_hash",
                    "delivery_ready",
                    "Accept deliverables",
                    "Reject delivery",
                )),
                _ => None,
            };
            if let Some((phase, hash, ready, approve, reject)) = review {
                ui.horizontal_wrapped(|ui| {
                    for (label, decision) in [(approve, "approve"), (reject, "reject")] {
                        let permitted = decision == "reject" || mission[ready] == true;
                        if ui
                            .add_enabled_ui(self.pending == 0 && permitted, |ui| {
                                skin::button(ui, Icon::Shield, label, decision == "approve")
                            })
                            .inner
                            .clicked()
                        {
                            self.mutate(&format!("/v1/studio/missions/{id}/decision"), json!({
                                "phase": phase, "decision": decision, "snapshot_hash": mission[hash]
                            }));
                        }
                    }
                });
            }
        });
    }

    pub(super) fn academy_panel(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Book, "DRZ Collective Academy");
            ui.collapsing("Agent handbooks", |ui| {
                let handbook = self.data("handbook");
                let agents = self.data("agents");
                let mut selected = txt(&handbook, "agent");
                egui::ComboBox::from_id_salt("academy_agent")
                    .selected_text(if selected.is_empty() {
                        "Choose an agent"
                    } else {
                        agent_label(&selected)
                    })
                    .show_ui(ui, |ui| {
                        for agent in agents.as_array().into_iter().flatten() {
                            let id = txt(agent, "id");
                            ui.selectable_value(&mut selected, id.clone(), agent_label(&id));
                        }
                    });
                if !selected.is_empty() && handbook["agent"] != selected {
                    self.send("handbook", &format!("/v1/academy/{selected}"), None);
                }
                if let Some(text) = handbook["text"].as_str() {
                    let handbook_agent = txt(&handbook, "handbook");
                    ui.label(skin::heading(agent_label(&handbook_agent), 16.0));
                    ui.label(skin::subtle(txt(&handbook, "source")));
                    ui.label(text);
                }
            });
        });
    }
}
