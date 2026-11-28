use super::*;
use egui::Ui;

#[derive(Default)]
pub(super) struct CheckpointPanel {
    label: String,
    files: String,
    selected: Option<i64>,
}

impl Studio {
    pub(super) fn refresh_checkpoints(&mut self) {
        self.send("checkpoints", "/v1/checkpoints", None);
        if let Some(id) = self.checkpoints.selected {
            self.send("checkpoint_files", &format!("/v1/checkpoints/{id}"), None);
        }
    }

    pub(super) fn checkpoint_reply(&mut self, tag: &str, value: &Value) -> bool {
        match tag {
            "checkpoint_saved" => {
                self.checkpoints.selected = value["checkpoint"].as_i64();
                self.notice = "Project checkpoint saved".into();
                self.cache.remove("checkpoint_compare");
                self.refresh_checkpoints();
                true
            }
            "checkpoint_restored" => {
                self.notice = "Restored the selected checkpoint file".into();
                self.cache.remove("checkpoint_compare");
                true
            }
            _ => false,
        }
    }

    pub(super) fn checkpoints_page(&mut self, ui: &mut Ui) {
        let list = self.data("checkpoints");
        let paths = self.data("checkpoint_files");
        let comparison = self.data("checkpoint_compare");
        let lab = self.data("checkpoint_lab");
        let checks = self.data("lab_checks");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Shield, "Project checkpoints");
            ui.collapsing("Save selected files", |ui| {
                ui.label("Checkpoint label");
                ui.add(egui::TextEdit::singleline(&mut self.checkpoints.label).char_limit(100));
                ui.label("Project-relative text paths, one per line");
                ui.add(
                    egui::TextEdit::multiline(&mut self.checkpoints.files)
                        .hint_text("src/Inventory.luau")
                        .char_limit(5000)
                        .desired_rows(3),
                );
                let ready = !self.checkpoints.label.trim().is_empty()
                    && !self.checkpoints.files.trim().is_empty();
                if ui
                    .add_enabled_ui(ready && self.pending == 0, |ui| {
                        skin::button(ui, Icon::Plus, "Save checkpoint", true)
                    })
                    .inner
                    .clicked()
                {
                    let selected: Vec<_> = self
                        .checkpoints
                        .files
                        .lines()
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .collect();
                    self.send(
                        "checkpoint_saved",
                        "/v1/checkpoints",
                        Some(json!({
                            "label":self.checkpoints.label, "paths":selected
                        })),
                    );
                }
            });
            let mut selected = self.checkpoints.selected;
            egui::ComboBox::from_id_salt("checkpoint_selection")
                .selected_text(
                    selected
                        .map(|i| format!("Checkpoint #{i}"))
                        .unwrap_or_else(|| "Choose a checkpoint".into()),
                )
                .show_ui(ui, |ui| {
                    for entry in list.as_array().into_iter().flatten() {
                        let id = entry["id"].as_i64().unwrap_or_default();
                        ui.selectable_value(
                            &mut selected,
                            Some(id),
                            format!("{} · {} files", txt(entry, "label"), entry["files"]),
                        );
                    }
                });
            if selected != self.checkpoints.selected {
                self.checkpoints.selected = selected;
                self.cache.remove("checkpoint_compare");
                self.cache.remove("checkpoint_lab");
                self.refresh_checkpoints();
            }
            if let Some(id) = selected.filter(|&id| paths["checkpoint"] == id) {
                let prefix = format!("/v1/checkpoints/{id}");
                ui.horizontal_wrapped(|ui| {
                    for path in paths["paths"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        if skin::button(ui, Icon::Code, path, comparison["path"] == path).clicked()
                        {
                            self.send(
                                "checkpoint_compare",
                                &format!("{prefix}/compare"),
                                Some(json!({"path":path})),
                            );
                        }
                    }
                });
                if comparison["checkpoint"] == id {
                    ui.label(skin::heading(txt(&comparison, "path"), 16.0));
                    ui.columns(2, |columns| {
                        for (column, (title, key)) in columns
                            .iter_mut()
                            .zip([("Checkpoint", "before"), ("Current file", "current")])
                        {
                            column.label(skin::subtle(title));
                            let content = comparison[key].as_str().unwrap_or("File missing");
                            egui::ScrollArea::vertical()
                                .id_salt(("checkpoint_text", key))
                                .max_height(290.0)
                                .show(column, |ui| {
                                    ui.monospace(content);
                                });
                        }
                    });
                    if comparison["changed"] == true
                        && ui
                            .add_enabled_ui(self.pending == 0, |ui| {
                                skin::button(ui, Icon::Shield, "Restore checkpoint file", false)
                            })
                            .inner
                            .clicked()
                    {
                        self.send("checkpoint_restored",&format!("{prefix}/restore"),
                            Some(json!({"path":comparison["path"],"current_hash":comparison["current_hash"]})));
                    }
                }
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Cube, "Experimental Laboratory");
            ui.label(skin::subtle(
                "Copies the chosen checkpoint into a separate project and vault.",
            ));
            if let Some(id) = self.checkpoints.selected {
                if ui
                    .add_enabled_ui(self.pending == 0, |ui| {
                        skin::button(ui, Icon::Plus, "Create isolated workspace", true)
                    })
                    .inner
                    .clicked()
                {
                    self.send(
                        "checkpoint_lab",
                        &format!("/v1/checkpoints/{id}/lab"),
                        Some(json!({})),
                    );
                }
                if lab["checkpoint"] == id {
                    ui.label(txt(&lab, "project"));
                    if ui
                        .add_enabled_ui(self.pending == 0, |ui| {
                            skin::button(ui, Icon::Check, "Run lab syntax checks", true)
                        })
                        .inner
                        .clicked()
                    {
                        self.send(
                            "lab_checks",
                            &format!("/v1/checkpoints/{id}/lab/check"),
                            Some(json!({"lab_id":lab["lab_id"]})),
                        );
                    }
                    if lab["lab_id"] == checks["lab_id"] && lab["lab_id"].is_string() {
                        for item in checks["results"].as_array().into_iter().flatten() {
                            ui.label(format!("{} · {}", txt(item, "path"), txt(item, "status")));
                            ui.label(skin::subtle(txt(item, "detail")));
                        }
                    }
                    if lab["mock"] == false
                        && skin::button(ui, Icon::Arrow, "Open lab workspace", false).clicked()
                    {
                        self.open_lab(&lab);
                    }
                }
            }
        });
    }

    fn open_lab(&mut self, lab: &Value) {
        let path = PathBuf::from(txt(lab, "workspace"));
        let base = PathBuf::from(txt(&self.data("project"), "data")).join("laboratory");
        let result = (|| -> std::io::Result<()> {
            let path = path.canonicalize()?;
            if !path.starts_with(base.canonicalize()?)
                || !path.join("Workspace/workspace.json").is_file()
            {
                return Err(std::io::Error::other("Lab workspace path is unavailable"));
            }
            let here = std::env::current_exe()?;
            let launcher = here.with_file_name(format!("AeStudio{}", std::env::consts::EXE_SUFFIX));
            let mut command = std::process::Command::new(launcher);
            command.env("AE_LAUNCHER_DATA", path);
            for name in [
                "AE_LOCAL_API_KEY",
                "NEXUS_ENABLE_CLI",
                "GROQ_API_KEY",
                "GEMINI_API_KEY",
                "OPENROUTER_API_KEY",
                "FREELLMAPI_API_KEY",
                "OPENAI_API_KEY",
                "ANTHROPIC_API_KEY",
                "ROBLOX_API_KEY",
                "TAVILY_API_KEY",
                "AE_ROBLOX_USER_ID",
                "AE_ROBLOX_UNIVERSE_ID",
                "AE_MCP_CONFIG",
                "GH_TOKEN",
                "GITHUB_TOKEN",
            ] {
                command.env_remove(name);
            }
            let mut child = command.spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(())
        })();
        self.notice = match result {
            Ok(()) => "Opening the isolated lab workspace".into(),
            Err(error) => format!("Lab launch failed: {error}"),
        };
    }
}
