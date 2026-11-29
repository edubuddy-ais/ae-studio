use super::*;
use egui::Ui;

#[derive(Default)]
pub(super) struct Collaboration {
    research_query: String,
    art_brief: String,
    av_brief: String,
    pub art_task: Option<i64>,
    art_preview: Option<(i64,String,egui::TextureHandle)>,
    pub av_workflow: Option<i64>,
    source: String,
    kind: usize,
    upload_name: String,
    upload_description: String,
    rights: bool,
    selected_upload: Option<i64>,
    upload_preview: Option<(i64, String, egui::TextureHandle)>,
    placement: String,
    pass_id: String,
    confirm_upload: bool,
    confirm_grant: bool,
    confirm_pass_icon: bool,
}

fn field(ui: &mut Ui, label: &str, value: &mut String, max: usize) {
    ui.label(label);
    ui.add(
        egui::TextEdit::singleline(value)
            .char_limit(max)
            .desired_width(ui.available_width()),
    );
}

impl Studio {
    pub(super) fn open_art_review(&mut self, id:i64) {
        self.collaboration.art_task=Some(id);
        self.studio_tab=3;
        self.navigate(3);
    }

    pub(super) fn refresh_collaboration(&mut self) {
        self.send("tool_status", "/v1/tools/status", None);
        match self.studio_tab {
            3 => {
                self.send("av_plans", "/v1/audiovisual", None);
                if let Some(id) = self.collaboration.art_task {
                    self.send("art_review", &format!("/v1/artist/{id}/review"), None);
                }
                if let Some(id) = self.collaboration.av_workflow {
                    self.send("av_review", &format!("/v1/audiovisual/{id}"), None);
                }
            }
            4 => {
                self.send("roblox_status", "/v1/roblox/status", None);
                self.send("uploads", "/v1/roblox/uploads", None);
            }
            _ => {}
        }
    }

    pub(super) fn collaboration_reply(&mut self, tag: &str, value: &Value) -> bool {
        match tag {
            "artist_started" => {
                self.collaboration.art_task = value["task"].as_i64();
                self.notice = "Art brief queued".into();
            }
            "av_started" => {
                self.collaboration.av_workflow = value["workflow"].as_i64();
                self.notice = "VFX and SFX discussion queued".into();
            }
            "asset_staged" => {
                self.collaboration.selected_upload = value["id"].as_i64();
                self.collaboration.rights = false;
                self.collaboration.confirm_upload = false;
                self.collaboration.upload_preview = None;
                self.notice = "Asset staged for CEO review".into();
            }
            "art_thumb" => {
                if let (Some(id),Some(rev),Some(png))=(value["task"].as_i64(),value["result_hash"].as_str(),value["png"].as_str()){
                    if self.collaboration.art_task==Some(id) && png.len()<=220_000 {
                        self.collaboration.art_preview=hex::decode(png).ok()
                            .and_then(|bytes|skin::texture(&self.ctx,"artist-recipe-preview",&bytes))
                            .map(|texture|(id,rev.into(),texture));
                    }
                }
                return true;
            }
            "upload_thumb" => {
                if let (Some(id), Some(hash), Some(png)) = (
                    value["id"].as_i64(),
                    value["review_hash"].as_str(),
                    value["png"].as_str(),
                ) {
                    if self.collaboration.selected_upload == Some(id) && png.len() <= 650_000 {
                        self.collaboration.upload_preview = hex::decode(png)
                            .ok()
                            .and_then(|bytes| skin::texture(&self.ctx, "staged-roblox-png", &bytes))
                            .map(|texture| (id, hash.to_owned(), texture));
                    }
                }
                return true;
            }
            _ => return false,
        }
        self.refresh_collaboration();
        true
    }

    pub(super) fn research_panel(&mut self, ui: &mut Ui) {
        let status = self.data("research_status");
        let tasks = self.data("tasks");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Search, "Researcher");
            ui.collapsing("Public references and source evidence", |ui| {
                if status["configured"] == true && status["mock"] == false {
                    ui.label(skin::subtle(format!(
                        "{} / {} search attempts today",
                        status["daily_attempts"], status["daily_limit"]
                    )));
                } else {
                    ui.label(skin::subtle(
                        "Live research requires a local Tavily connection.",
                    ));
                }
                field(
                    ui,
                    "Public query",
                    &mut self.collaboration.research_query,
                    300,
                );
                let enabled = status["configured"] == true
                    && status["mock"] == false
                    && self.pending == 0
                    && !self.collaboration.research_query.trim().is_empty();
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        skin::button(ui, Icon::Search, "Queue public research", true)
                    })
                    .inner
                    .clicked()
                {
                    self.mutate(
                        "/v1/research/requests",
                        json!({"query":self.collaboration.research_query}),
                    );
                }
                for task in tasks
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|t| t["agent"] == "researcher")
                    .take(8)
                {
                    let id = task["id"].as_i64().unwrap_or_default();
                    ui.collapsing(
                        format!("#{id} · {}", status_label(&txt(task, "status"))),
                        |ui| {
                            ui.label(txt(task, "prompt"));
                            if let Some(report) = task["result"].as_str() {
                                ui.label(report);
                            }
                        },
                    );
                }
            });
        });
    }

    pub(super) fn creative_collaboration(&mut self, ui: &mut Ui) {
        let live = self.data("project")["mock"] == false;
        let tasks = self.data("tasks");
        let art = self.data("art_review");
        let plans = self.data("av_plans");
        let av = self.data("av_review");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Image, "Artist");
            field(ui, "Art brief", &mut self.collaboration.art_brief, 3000);
            if ui
                .add_enabled_ui(
                    live && self.pending == 0 && !self.collaboration.art_brief.trim().is_empty(),
                    |ui| skin::button(ui, Icon::Plus, "Queue art design", true),
                )
                .inner
                .clicked()
            {
                self.send(
                    "artist_started",
                    "/v1/artist/plan",
                    Some(json!({"brief":self.collaboration.art_brief})),
                );
            }
            let mut selected = self.collaboration.art_task;
            egui::ComboBox::from_id_salt("artist_task")
                .selected_text(
                    selected
                        .map(|id| format!("Artist task #{id}"))
                        .unwrap_or_else(|| "Choose an Artist task".into()),
                )
                .show_ui(ui, |ui| {
                    for task in tasks
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|t| t["agent"] == "artist")
                    {
                        if let Some(id) = task["id"].as_i64() {
                            ui.selectable_value(
                                &mut selected,
                                Some(id),
                                format!("#{id} · {}", status_label(&txt(task, "status"))),
                            );
                        }
                    }
                });
            if selected != self.collaboration.art_task {
                self.collaboration.art_task = selected;
                if let Some(id) = selected {
                    self.send("art_review", &format!("/v1/artist/{id}/review"), None);
                }
            }
            if art["task"].as_i64().is_some() && art["task"].as_i64() == selected {
                ui.label(skin::subtle(status_label(&txt(&art, "status"))));
                if let Some(detail) = art["detail"].as_str() {
                    ui.label(skin::subtle(detail));
                }
                if let Some(handoff) = art["handoff"].as_str() {
                    ui.label(handoff);
                    ui.collapsing("Review shape recipe", |ui| {
                        for shape in art["shapes"].as_array().into_iter().flatten() {
                            ui.label(format!(
                                "{} at {}, {} · {} × {}",
                                txt(shape, "kind"),
                                shape["x"],
                                shape["y"],
                                shape["w"],
                                shape["h"]
                            ));
                        }
                    });
                }
                if let Some(id)=selected.filter(|_| art["result_hash"].is_string()) {
                    match &self.collaboration.art_preview {
                        Some((task,revision,texture)) if *task==id && art["result_hash"]==*revision => {
                            ui.image((texture.id(),Vec2::splat(160.)));
                        }
                        _ => {
                            if ui.add_enabled(self.pending==0,egui::Button::new("Preview artwork")).clicked(){
                                self.send("art_thumb",&format!("/v1/artist/{id}/thumbnail"),None);
                            }
                        }
                    }
                }
                if art["ready"] == true
                    && ui
                        .add_enabled_ui(self.pending == 0, |ui| {
                            skin::button(ui, Icon::Check, "Approve and render PNG", true)
                        })
                        .inner
                        .clicked()
                {
                    self.send("art_output", "/v1/artist/render", Some(json!({"task_id":art["task"],"approved":true,"result_hash":art["result_hash"]})));
                }
            }
            self.produced_asset(ui, "art_output");
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Sound, "VFX and SFX collaboration");
            field(
                ui,
                "Effect and timing brief",
                &mut self.collaboration.av_brief,
                4000,
            );
            if ui
                .add_enabled_ui(
                    live && self.pending == 0 && !self.collaboration.av_brief.trim().is_empty(),
                    |ui| skin::button(ui, Icon::Plus, "Start VFX/SFX discussion", true),
                )
                .inner
                .clicked()
            {
                self.send(
                    "av_started",
                    "/v1/audiovisual/plan",
                    Some(json!({"brief":self.collaboration.av_brief})),
                );
            }
            let mut selected = self.collaboration.av_workflow;
            egui::ComboBox::from_id_salt("av_workflow")
                .selected_text(
                    selected
                        .map(|id| format!("Discussion #{id}"))
                        .unwrap_or_else(|| "Choose a discussion".into()),
                )
                .show_ui(ui, |ui| {
                    for plan in plans.as_array().into_iter().flatten() {
                        if let Some(id) = plan["workflow"].as_i64() {
                            ui.selectable_value(
                                &mut selected,
                                Some(id),
                                format!("#{id} · {}", txt(plan, "title")),
                            );
                        }
                    }
                });
            if selected != self.collaboration.av_workflow {
                self.collaboration.av_workflow = selected;
                if let Some(id) = selected {
                    self.send("av_review", &format!("/v1/audiovisual/{id}"), None);
                }
            }
            if av["workflow"].as_i64().is_some() && av["workflow"].as_i64() == selected {
                for (i, turn) in av["turns"].as_array().into_iter().flatten().enumerate() {
                    let agent = txt(turn, "agent");
                    ui.collapsing(
                        format!(
                            "{} · {} · {}",
                            i + 1,
                            agent_label(&agent),
                            status_label(&txt(turn, "status"))
                        ),
                        |ui| {
                            if i == 3 && av["ready_for_owner_review"] == true {
                                for cue in av["cues"].as_array().into_iter().flatten() {
                                    ui.label(format!(
                                        "{} · {} s start · {} s duration · {} gain",
                                        txt(cue, "kind"),
                                        cue["start"],
                                        cue["duration"],
                                        cue["gain"]
                                    ));
                                }
                                ui.label(txt(&av, "handoff"));
                            } else if let Some(text) = turn["result"].as_str() {
                                ui.label(text);
                            }
                        },
                    );
                }
                if let Some(id) = selected.filter(|_| av["ready_for_owner_review"] == true) {
                    if ui
                        .add_enabled_ui(self.pending == 0, |ui| {
                            skin::button(ui, Icon::Check, "Approve and render WAV", true)
                        })
                        .inner
                        .clicked()
                    {
                        self.send(
                            "av_output",
                            &format!("/v1/audiovisual/{id}/render"),
                            Some(json!({"approved":true,"plan_hash":av["plan_hash"]})),
                        );
                    }
                }
            }
            self.produced_asset(ui, "av_output");
        });
    }

    fn produced_asset(&mut self, ui: &mut Ui, result: &str) {
        let output = self.data(result);
        if let Some(source) = output["upload_source"].as_str() {
            ui.label(skin::subtle(file_label(&txt(&output, "path"))));
            if skin::button(ui, Icon::Arrow, "Open upload staging", false).clicked() {
                self.collaboration.source = source.into();
                self.collaboration.kind = if result == "av_output" { 2 } else { 0 };
                self.collaboration.rights = false;
                self.studio_tab = 4;
                self.refresh_collaboration();
            }
        }
    }

    pub(super) fn upload_review(&mut self, ui: &mut Ui) {
        let status = self.data("roblox_status");
        let uploads = self.data("uploads");
        let connected = status["configured"] == true && status["mock"] == false;
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Shield, "Roblox upload review");
            if connected {
                ui.label(skin::subtle(format!(
                    "Creator {} · Universe {}",
                    txt(&status, "creator"),
                    txt(&status, "universe")
                )));
            } else {
                ui.label(skin::subtle(
                    "A live Roblox Open Cloud configuration is required to stage and submit.",
                ));
            }
            ui.collapsing("Stage an image or audio file", |ui| {
                let draft = &mut self.collaboration;
                field(ui, "Relative source", &mut draft.source, 240);
                ui.label(skin::subtle("Use project/, art/ or sfx/ followed by the relative path."));
                field(ui, "Asset name", &mut draft.upload_name, 50);
                field(ui, "Description", &mut draft.upload_description, 500);
                let kinds = ["Image","Decal","Audio"];
                egui::ComboBox::from_id_salt("upload_type").selected_text(kinds[draft.kind])
                    .show_ui(ui, |ui| {
                        for (i, kind) in kinds.iter().enumerate() { ui.selectable_value(&mut draft.kind,i,*kind); }
                    });
                ui.checkbox(&mut draft.rights, "I own or have permission to upload this asset");
                let valid = draft.rights && [&draft.source,&draft.upload_name,&draft.upload_description].iter().all(|s| !s.trim().is_empty());
                if ui.add_enabled_ui(connected && valid && self.pending == 0, |ui| skin::button(ui, Icon::Plus, "Stage for review", false)).inner.clicked() {
                    let body = json!({"source":draft.source,"kind":(kinds[draft.kind]),"name":draft.upload_name,
                        "description":draft.upload_description,"rights_confirmed":draft.rights});
                    self.send("asset_staged","/v1/roblox/uploads",Some(body));
                }
            });
            let mut selected = self.collaboration.selected_upload;
            egui::ComboBox::from_id_salt("upload_queue")
                .selected_text(
                    selected
                        .map(|id| format!("Upload #{id}"))
                        .unwrap_or_else(|| "Select a staged upload".into()),
                )
                .show_ui(ui, |ui| {
                    for asset in uploads.as_array().into_iter().flatten() {
                        if let Some(id) = asset["id"].as_i64() {
                            ui.selectable_value(
                                &mut selected,
                                Some(id),
                                format!("#{id} · {} · {}", txt(asset, "name"), txt(asset, "state")),
                            );
                        }
                    }
                });
            if selected != self.collaboration.selected_upload {
                self.collaboration.selected_upload = selected;
                self.collaboration.upload_preview = None;
                self.collaboration.confirm_upload = false;
                self.collaboration.confirm_grant = false;
                self.collaboration.confirm_pass_icon = false;
                self.collaboration.pass_id.clear();
                self.collaboration.placement.clear();
            }
            if let Some(asset) = uploads
                .as_array()
                .into_iter()
                .flatten()
                .find(|asset| selected.is_some_and(|id| asset["id"] == id))
            {
                self.upload_decisions(ui, asset, connected);
            }
        });
    }

    fn upload_decisions(&mut self, ui: &mut Ui, asset: &Value, connected: bool) {
        let id = asset["id"].as_i64().unwrap_or_default();
        let prefix = format!("/v1/roblox/uploads/{id}");
        let state = txt(asset, "state");
        ui.label(skin::heading(txt(asset, "name"), 16.0));
        ui.label(txt(asset, "description"));
        ui.label(skin::subtle(format!(
            "{} · {} bytes · Creator {} · Universe {}",
            txt(asset, "kind"),
            asset["byte_count"],
            txt(asset, "creator"),
            txt(asset, "universe")
        )));
        ui.label(skin::subtle(format!(
            "Review hash {}",
            txt(asset, "review_hash")
        )));
        if let Some(asset_id) = asset["asset_id"].as_str() {
            ui.label(format!("Roblox asset {asset_id}"));
        }
        let png = asset["mime"] == "image/png";
        let has_preview = self
            .collaboration
            .upload_preview
            .as_ref()
            .is_some_and(|(n, hash, _)| *n == id && asset["review_hash"] == *hash);
        if png
            && asset["byte_count"].as_i64().is_some_and(|n| n > 0)
            && !has_preview
            && ui
                .add_enabled_ui(self.pending == 0, |ui| {
                    skin::button(ui, Icon::Image, "Load exact staged image", false)
                })
                .inner
                .clicked()
        {
            self.send("upload_thumb", &format!("{prefix}/thumbnail"), None);
        }
        if let Some((_, _, image)) = self
            .collaboration
            .upload_preview
            .as_ref()
            .filter(|_| has_preview)
        {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(220.0, 168.0), egui::Sense::hover());
            skin::fit(ui.painter(), rect, image);
        }
        if state == "pending" {
            ui.checkbox(
                &mut self.collaboration.confirm_upload,
                "Confirm permanent upload with zero expected Robux price",
            );
            if ui
                .add_enabled_ui(
                    connected
                        && self.pending == 0
                        && self.collaboration.confirm_upload
                        && (!png || has_preview),
                    |ui| skin::button(ui, Icon::Shield, "Approve private upload", true),
                )
                .inner
                .clicked()
            {
                self.collaboration.confirm_upload = false;
                self.mutate(
                    &format!("{prefix}/decision"),
                    json!({"decision":"approve","review_hash":asset["review_hash"]}),
                );
            }
            if ui
                .add_enabled_ui(self.pending == 0, |ui| {
                    skin::button(ui, Icon::Shield, "Reject staged upload", false)
                })
                .inner
                .clicked()
            {
                self.mutate(
                    &format!("{prefix}/decision"),
                    json!({"decision":"reject","review_hash":asset["review_hash"]}),
                );
            }
        }
        if matches!(state.as_str(), "processing" | "reviewing" | "uploaded")
            && ui
                .add_enabled_ui(connected && self.pending == 0, |ui| {
                    skin::button(ui, Icon::Refresh, "Refresh Roblox receipt", false)
                })
                .inner
                .clicked()
        {
            self.mutate(&format!("{prefix}/refresh"), json!({}));
        }
        if state == "uploaded" && asset["grant_state"] == "not_granted" {
            ui.checkbox(
                &mut self.collaboration.confirm_grant,
                "Grant the specified universe ongoing use of this asset",
            );
            if ui
                .add_enabled_ui(
                    connected && self.pending == 0 && self.collaboration.confirm_grant,
                    |ui| skin::button(ui, Icon::Shield, "Grant universe access", true),
                )
                .inner
                .clicked()
            {
                self.collaboration.confirm_grant = false;
                self.mutate(&format!("{prefix}/grant"),json!({"approved":true,"universe":asset["universe"],"asset_id":asset["asset_id"]}));
            }
        }
        if matches!(state.as_str(), "pending" | "uploaded") && asset["kind"] == "Image" {
            ui.collapsing("Public pass icon", |ui| {
                field(ui, "Existing pass ID", &mut self.collaboration.pass_id, 20);
                ui.checkbox(
                    &mut self.collaboration.confirm_pass_icon,
                    "Authorize this exact image as public artwork",
                );
                if ui
                    .add_enabled_ui(
                        connected
                            && self.pending == 0
                            && has_preview
                            && self.collaboration.confirm_pass_icon
                            && !self.collaboration.pass_id.is_empty(),
                        |ui| skin::button(ui, Icon::Shield, "Approve public icon change", true),
                    )
                    .inner
                    .clicked()
                {
                    self.collaboration.confirm_pass_icon = false;
                    self.mutate(
                        &format!("{prefix}/pass-icon"),
                        json!({"approved_public_icon":true,"review_hash":asset["review_hash"],
                        "universe":asset["universe"],"pass_id":self.collaboration.pass_id}),
                    );
                }
            });
        }
        if state == "uploaded" && asset["grant_state"] == "granted" && asset["kind"] != "Decal" {
            field(
                ui,
                "Placement brief for Codex",
                &mut self.collaboration.placement,
                2000,
            );
            if ui
                .add_enabled_ui(
                    connected
                        && self.pending == 0
                        && !self.collaboration.placement.trim().is_empty(),
                    |ui| skin::button(ui, Icon::Code, "Queue integration proposal", true),
                )
                .inner
                .clicked()
            {
                self.mutate(
                    &format!("{prefix}/integrate"),
                    json!({"approved":true,"placement":self.collaboration.placement}),
                );
            }
        }
    }
}
