use super::*;
use egui::{Align, Id, Layout, Response, Sense, StrokeKind, Ui};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Default)]
pub(super) struct CompanyChat {
    thread: Option<i64>,
    message: String,
    draft_due: Option<Instant>,
    submitted_message: Option<String>,
    mode: usize,
    pub(super) references: Vec<String>,
    pub(super) import_audio: Option<crate::desktop_imports::Playback>,
    pub(super) import_previews: std::collections::HashMap<String, String>,
    pub(super) local_files: Vec<crate::local_imports::Receipt>,
    pub(super) import_job: Option<crate::desktop_imports::Job>,
    pub(super) share_imports: bool,
    pub(super) artifacts: Vec<Value>,
    reference_draft: String,
    reference_error: Option<String>,
    inspect_studio: bool,
    analyze_images: bool,
    propose_script: bool,
    research: String,
    feedback: String,
    image: Option<(String, egui::TextureHandle)>,
}

impl CompanyChat {
    fn draft_path() -> Option<PathBuf> {
        std::env::var_os("NEXUS_DATA").map(|root| PathBuf::from(root).join("chat-draft.json"))
    }

    pub(super) fn load() -> Self {
        let (message, thread) = Self::draft_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            message,
            thread,
            ..Default::default()
        }
    }

    pub(super) fn save_draft(&mut self, force: bool) {
        if self
            .draft_due
            .is_none_or(|due| !force && due > Instant::now())
        {
            return;
        }
        let Some(path) = Self::draft_path() else {
            return;
        };
        let temp = path.with_extension("tmp");
        let Ok(bytes) = serde_json::to_vec(&(&self.message, self.thread)) else {
            return;
        };
        if std::fs::write(&temp, bytes)
            .and_then(|()| std::fs::rename(&temp, &path))
            .is_ok()
        {
            self.draft_due = None;
        }
    }

    fn draft_changed(&mut self, ctx: &egui::Context) {
        self.draft_due = Some(Instant::now() + Duration::from_millis(400));
        ctx.request_repaint_after(Duration::from_millis(400));
    }

    pub(super) fn has_thread(&self) -> bool {
        self.thread.is_some()
    }
}

const COMPOSER_MUTED: Color32 = Color32::from_rgb(205, 190, 218);

#[derive(Clone, Copy)]
enum ButtonStyle {
    Tool(bool),
    Selector,
    Send,
    Pill,
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), amount).into()
}

fn composer_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    text: Option<&str>,
    style: ButtonStyle,
    animate: bool,
) -> Response {
    let galley = text.map(|text| {
        ui.painter()
            .layout_no_wrap(text.into(), skin::font(12., false), skin::TEXT)
    });
    let width = galley
        .as_ref()
        .map_or(32., |text| text.size().x.ceil() + 48.);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    let hovered = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        if animate { 0.12 } else { 0. },
    );
    let painter = ui.painter();
    let (radius, fill, ink) = match style {
        ButtonStyle::Tool(active) => (
            8,
            mix(
                if active {
                    Color32::from_rgb(66, 44, 91)
                } else {
                    Color32::TRANSPARENT
                },
                Color32::from_rgb(79, 59, 99),
                hovered,
            ),
            if active {
                Color32::from_rgb(222, 181, 255)
            } else {
                mix(COMPOSER_MUTED, Color32::WHITE, hovered)
            },
        ),
        ButtonStyle::Selector => (
            8,
            mix(Color32::TRANSPARENT, Color32::from_rgb(69, 53, 86), hovered),
            COMPOSER_MUTED,
        ),
        ButtonStyle::Send if !ui.is_enabled() => (
            8,
            Color32::from_rgb(65, 46, 83),
            Color32::from_rgb(178, 154, 196),
        ),
        ButtonStyle::Send => (
            8,
            mix(
                Color32::from_rgb(122, 68, 193),
                Color32::from_rgb(149, 88, 214),
                hovered,
            ),
            Color32::WHITE,
        ),
        ButtonStyle::Pill => (
            16,
            mix(
                Color32::from_rgb(51, 37, 64),
                Color32::from_rgb(72, 52, 92),
                hovered,
            ),
            Color32::from_rgb(217, 178, 250),
        ),
    };
    painter.rect_filled(rect, radius, fill);
    if matches!(style, ButtonStyle::Pill) || response.has_focus() {
        let border = if response.has_focus() {
            Color32::from_rgb(190, 145, 242)
        } else {
            Color32::from_rgb(90, 69, 106)
        };
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
    }
    let icon_center = match style {
        ButtonStyle::Pill => rect.left_center() + Vec2::new(19., 0.),
        ButtonStyle::Selector => rect.right_center() - Vec2::new(17., 0.),
        _ => rect.center(),
    };
    skin::icon(
        painter,
        Rect::from_center_size(icon_center, Vec2::splat(16.)),
        icon,
        ink,
    );
    if let Some(galley) = galley {
        let x = rect.left()
            + if matches!(style, ButtonStyle::Pill) {
                32.
            } else {
                12.
            };
        let y = rect.center().y - galley.size().y / 2.;
        painter.galley(Pos2::new(x, y), galley, skin::TEXT);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

fn composer_popup(ui: &Ui, anchor: &Response, name: &str, content: impl FnOnce(&mut Ui)) {
    let id = Id::new(("chat-composer-popup", name));
    if anchor.clicked() {
        ui.memory_mut(|mem| mem.toggle_popup(id));
    }
    egui::popup::popup_above_or_below_widget(
        ui,
        id,
        anchor,
        egui::AboveOrBelow::Above,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            let width = if name == "mode" {
                152.
            } else {
                ui.ctx().screen_rect().width().min(368.) - 16.
            };
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::splat(8.);
            content(ui);
        },
    );
}

fn reference_extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn valid_reference(path: &str) -> bool {
    path.len() <= 240
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with(['.', ' '])
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._- ".contains(&byte))
        })
        && matches!(
            reference_extension(path).as_str(),
            "png"
                | "jpeg"
                | "jpg"
                | "gif"
                | "mp4"
                | "webm"
                | "txt"
                | "md"
                | "json"
                | "lua"
                | "luau"
        )
}

fn show_instruction(ui: &mut Ui, text: &str) {
    if text.len() <= 2400 {
        ui.label(text);
        return;
    }
    ui.collapsing(
        format!("Full instruction · {} characters", text.chars().count()),
        |ui| {
            let mut rest = text;
            let mut index = 1;
            while !rest.is_empty() {
                let (section, next) = rest.split_at(rest.floor_char_boundary(rest.len().min(8000)));
                ui.collapsing(format!("Section {index}"), |ui| {
                    ui.label(section);
                });
                index += 1;
                rest = next;
            }
        },
    );
}

fn stage_label(value: &str) -> &str {
    match value {
        "department_discussion" => "Department discussion",
        "awaiting_approval" => "Plan needs CEO approval",
        "development" => "Department deliverables in progress",
        "awaiting_final_acceptance" => "Deliverables need CEO acceptance",
        "accepted_advisory" => "Advisory delivery accepted",
        "gameplay_validation" => "Studio gameplay validation",
        "awaiting_repair_approval" => "Studio repair awaiting approval",
        "paused" => "Paused",
        "blocked" => "Blocked",
        _ => status_label(value),
    }
}

impl Studio {
    pub(super) fn attach_generated_asset(&mut self, asset: &Value) {
        if self
            .chat
            .artifacts
            .iter()
            .any(|item| item["id"] == asset["id"])
        {
            self.navigate(0);
            return;
        }
        if self.chat.artifacts.len() >= 4 {
            self.notice = "Attach at most four generated assets".into();
            return;
        }
        self.chat
            .artifacts
            .push(json!({"id":asset["id"],"source":asset["source"],"digest":asset["digest"]}));
        self.navigate(0);
    }

    pub(super) fn prepare_health_review(&mut self, finding: &Value) {
        if !self.chat.message.trim().is_empty() || self.chat.thread.is_some()
            || !self.chat.references.is_empty() || !self.chat.local_files.is_empty() || !self.chat.artifacts.is_empty() {
            self.notice = "Finish or clear the current Director conversation before starting a health review.".into();
            return;
        }
        let path = txt(finding, "path");
        if let Err(error) = self.add_chat_references(vec![path.clone()]) {
            self.notice = error;
            return;
        }
        self.chat.message = format!("Review the static finding in {} with {}. {} Source digest at inspection: {}. Confirm it applies to the current source and propose a scoped repair and regression test if needed.",
            path, txt(finding,"employee"), txt(finding,"finding"), txt(finding,"hash"));
        self.chat.mode = 5;
        self.chat.draft_changed(&self.ctx);
        self.navigate(0);
    }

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
            self.notice = if value["reused"] == true {
                "The existing Blender export is in Assets".into()
            } else {
                "Blender exported the GLB to Assets".into()
            };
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
            self.notice = match value["proposal"].as_i64() {
                Some(id) => format!("Script proposal #{id} is ready for file review"),
                None => "CEO decision saved".into(),
            };
            self.refresh_chat();
            return true;
        }
        if tag != "company_message" {
            return false;
        }
        self.chat.thread = value["thread"].as_i64();
        if self.chat.submitted_message.take().as_deref() == Some(self.chat.message.as_str()) {
            self.chat.message.clear();
        }
        self.chat.draft_due = Some(Instant::now());
        self.chat.save_draft(true);
        self.chat.references.clear();
        self.clear_local_imports();
        self.chat.artifacts.clear();
        self.chat.reference_draft.clear();
        self.chat.reference_error = None;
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
        let current =
            detail["thread"].as_i64().is_some() && detail["thread"].as_i64() == self.chat.thread;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Project Director").font(skin::font(16., true)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut selected = self.chat.thread;
                    let selected_title = threads
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|row| row["id"].as_i64().is_some() && row["id"].as_i64() == selected)
                        .and_then(|row| row["title"].as_str())
                        .unwrap_or("New conversation");
                    ui.scope(|ui| {
                        let widgets = &mut ui.visuals_mut().widgets;
                        widgets.inactive.bg_stroke = Stroke::NONE;
                        widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                        egui::ComboBox::from_id_salt("ceo_conversation")
                            .width(ui.available_width().clamp(100., 216.))
                            .truncate()
                            .selected_text(
                                RichText::new(selected_title).font(skin::font(12., false)),
                            )
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut selected, None, "New conversation");
                                for entry in threads.as_array().into_iter().flatten() {
                                    if let Some(id) = entry["id"].as_i64() {
                                        ui.selectable_value(
                                            &mut selected,
                                            Some(id),
                                            txt(entry, "title"),
                                        );
                                    }
                                }
                            });
                    });
                    if selected != self.chat.thread {
                        self.clear_local_imports();
                        self.chat.thread = selected;
                        self.chat.draft_changed(ui.ctx());
                        self.chat.image = None;
                        self.cache.remove("company_thread");
                        self.refresh_chat();
                    }
                });
            });
            if current {
                self.chat_transcript(ui, &detail);
            }
            self.chat_composer(ui, &detail, current);
        });
    }

    fn chat_composer(&mut self, ui: &mut Ui, detail: &Value, current: bool) {
        let paint = ui.painter().add(Shape::Noop);
        let prompt_id = ui.id().with("company-prompt");
        let mut surface = egui::Frame::new().inner_margin(16).begin(ui);
        let body = &mut surface.content_ui;
        let has_focus = body.memory(|mem| mem.has_focus(prompt_id));
        let shortcut = has_focus
            && body
                .input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        if has_focus && body.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::I)) {
            self.start_import(crate::desktop_imports::Source::Clipboard);
        }
        let prompt = if self.chat.thread.is_some() {
            "Send a follow-up to the company…"
        } else {
            "What should we build together?"
        };
        let max_prompt_height = if body.ctx().screen_rect().height() < 680. {
            112.
        } else {
            152.
        };
        let edit = egui::ScrollArea::vertical()
            .id_salt("composer-growth")
            .max_height(max_prompt_height)
            .min_scrolled_height(max_prompt_height)
            .auto_shrink([false, true])
            .show(body, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.chat.message)
                        .id(prompt_id)
                        .hint_text(RichText::new(prompt).color(COMPOSER_MUTED))
                        .font(egui::FontId::proportional(16.))
                        .margin(egui::Margin::ZERO)
                        .frame(false)
                        .desired_width(ui.available_width())
                        .desired_rows(2),
                )
            })
            .inner;
        if edit.changed() {
            self.chat.draft_changed(body.ctx());
        }
        let count = self.chat.message.chars().count();
        if count >= 18_000 {
            body.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let color = if count > chat_limits::MAX_CHAT_CHARS {
                    skin::RED
                } else {
                    COMPOSER_MUTED
                };
                ui.label(
                    RichText::new(format!("{count} / 20,000 characters"))
                        .size(11.)
                        .color(color),
                );
            });
        }
        if self.chat.message.len() > 2_400 {
            body.label(skin::subtle(
                "Long prompts run in sections. A smaller-context model may need shorter tasks.",
            ));
        }
        self.composer_references(body);
        self.import_chips(body);
        if !self.chat.artifacts.is_empty() {
            let mut remove = None;
            body.horizontal_wrapped(|ui| {
                for (index, artifact) in self.chat.artifacts.iter().enumerate() {
                    if ui
                        .small_button(format!(
                            "{} ×",
                            file_label(artifact["source"].as_str().unwrap_or_default())
                        ))
                        .on_hover_text("Remove generated asset attachment")
                        .clicked()
                    {
                        remove = Some(index);
                    }
                }
            });
            if let Some(index) = remove {
                self.chat.artifacts.remove(index);
            }
        }
        let ready = self.chat.import_job.is_none() && count <= chat_limits::MAX_CHAT_CHARS
            && !self.chat.message.trim().is_empty()
            && self.pending == 0
            && (self.chat.thread.is_none() || current);
        let mut send = false;
        if body.available_width() < 248. {
            self.composer_tools(body);
            body.with_layout(Layout::right_to_left(Align::Center), |ui| {
                send = self.composer_send(ui, ready, current);
            });
        } else {
            body.horizontal(|ui| {
                self.composer_tools(ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    send = self.composer_send(ui, ready, current);
                });
            });
        }
        let rect = surface.end(ui).rect;
        if (ui.rect_contains_pointer(rect) || (has_focus && ui.input(|input| input.pointer.hover_pos().is_none()))) && self.chat.import_job.is_none() {
            let files = ui.input(|input| input.raw.dropped_files.iter().filter_map(|file| file.path.clone()).collect::<Vec<_>>());
            if !files.is_empty() { self.start_import(crate::desktop_imports::Source::Paths(files)); }
        }
        let focus = ui.ctx().animate_bool_with_time(
            prompt_id.with("focus-ring"),
            edit.has_focus(),
            if self.animate { 0.16 } else { 0. },
        );
        let base = mix(
            Color32::from_rgb(42, 30, 48),
            Color32::from_rgb(29, 25, 44),
            self.evening,
        );
        ui.painter().set(
            paint,
            Shape::Vec(vec![
                Shape::rect_filled(
                    rect.translate(Vec2::new(0., 4.)),
                    18,
                    Color32::from_black_alpha(65),
                ),
                Shape::rect_filled(
                    rect.expand(2.),
                    20,
                    Color32::from_rgba_unmultiplied(174, 122, 250, (focus * 30.) as u8),
                ),
                Shape::mesh(skin::gradient(rect, 18., |pos| {
                    let y = ((pos.y - rect.top()) / rect.height()).clamp(0., 1.);
                    mix(base, Color32::from_rgb(24, 20, 36), y * 0.48)
                })),
                Shape::rect_stroke(
                    rect,
                    18,
                    Stroke::new(
                        1.0_f32,
                        mix(
                            Color32::from_rgb(101, 76, 112),
                            Color32::from_rgb(190, 145, 242),
                            focus,
                        ),
                    ),
                    StrokeKind::Inside,
                ),
            ]),
        );

        if ready && (send || shortcut) {
            self.chat.submitted_message = Some(self.chat.message.clone());
            let mode = [
                "auto", "economy", "team", "quality", "creative", "debug", "review",
            ][self.chat.mode];
            let query = self.chat.research.trim();
            self.send("company_message", "/v1/company/chat", Some(json!({
                "instruction":self.chat.message,"mode":mode,
                "thread":self.chat.thread,"expected_revision":current.then(|| detail["revision"].as_i64()).flatten(),
                "references":self.chat.references,"imports":self.chat.local_files,"share_imports":self.chat.share_imports,"artifact_refs":self.chat.artifacts.iter().map(|a| json!({"id":a["id"],"digest":a["digest"]})).collect::<Vec<_>>(),"research_query":(!query.is_empty()).then_some(query),
                "inspect_studio":self.chat.inspect_studio,"analyze_images":self.chat.analyze_images,"propose_script":self.chat.propose_script
            })));
        }
        if self.chat.message.is_empty() && self.chat.thread.is_none() {
            ui.horizontal_wrapped(|ui| {
                for (icon, label, brief) in [
                    (Icon::Sparkle, "Improve visuals", "Inspect my game and propose improvements to its visuals."),
                    (Icon::Game, "Review combat", "Review the combat system and coordinate animation, VFX and audio improvements."),
                    (Icon::Activity, "Investigate a bug", "Help me diagnose a bug in my Roblox project. "),
                ] {
                    if composer_button(ui, icon, label, Some(label), ButtonStyle::Pill, self.animate).clicked() {
                        self.chat.message = brief.into();
                        self.chat.draft_changed(ui.ctx());
                        edit.request_focus();
                    }
                }
            });
        }
    }

    fn composer_tools(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let attachment = composer_button(
                ui,
                Icon::Paperclip,
                "Attach files",
                None,
                ButtonStyle::Tool(!self.chat.references.is_empty() || !self.chat.local_files.is_empty()),
                self.animate,
            );
            composer_popup(ui, &attachment, "references", |ui| {
                if ui.button("Choose local files").clicked() {
                    self.start_import(crate::desktop_imports::Source::Picker { folder: false });
                    ui.close_menu();
                }
                if ui.button("Choose Obsidian folder").clicked() {
                    self.start_import(crate::desktop_imports::Source::Picker { folder: true });
                    ui.close_menu();
                }
                if ui.button("Paste clipboard image").on_hover_text("Ctrl+Shift+I while composing").clicked() {
                    self.start_import(crate::desktop_imports::Source::Clipboard);
                    ui.close_menu();
                }
                self.reference_picker(ui, false);
                ui.checkbox(
                    &mut self.chat.propose_script,
                    "Propose an edit to one attached Luau script",
                );
            });
            let image = composer_button(
                ui,
                Icon::Image,
                "Image and video references",
                None,
                ButtonStyle::Tool(self.chat.analyze_images),
                self.animate,
            );
            composer_popup(ui, &image, "media", |ui| {
                ui.label(RichText::new("Image and video references").font(skin::font(14., true)));
                ui.checkbox(
                    &mut self.chat.analyze_images,
                    "Analyze images and video frames",
                )
                .on_hover_text("Local video imports are sampled across the clip. Existing project video references use opening frames.");
                self.reference_picker(ui, true);
            });
            let research = composer_button(
                ui,
                Icon::Search,
                "Research and Studio context",
                None,
                ButtonStyle::Tool(
                    !self.chat.research.trim().is_empty() || self.chat.inspect_studio,
                ),
                self.animate,
            );
            composer_popup(ui, &research, "research", |ui| {
                ui.label(RichText::new("Research and Studio").font(skin::font(14., true)));
                ui.label(RichText::new("Public research query").color(COMPOSER_MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut self.chat.research)
                        .desired_width(ui.available_width())
                        .char_limit(300)
                        .hint_text("Optional query for the Researcher"),
                );
                ui.checkbox(
                    &mut self.chat.inspect_studio,
                    "Inspect Studio and configured project files",
                );
            });
        });
    }

    fn composer_send(&mut self, ui: &mut Ui, ready: bool, current: bool) -> bool {
        let label = if current {
            "Send follow-up"
        } else {
            "Send to company"
        };
        let tooltip = format!("{label} · Ctrl/⌘+Enter");
        let response = ui
            .add_enabled_ui(ready, |ui| {
                composer_button(
                    ui,
                    Icon::Send,
                    &tooltip,
                    None,
                    ButtonStyle::Send,
                    self.animate,
                )
            })
            .inner;
        let modes = [
            "Auto", "Quick", "Studio", "Deep", "Creative", "Debug", "Review",
        ];
        let mode = composer_button(
            ui,
            Icon::Chevron,
            "Development mode",
            Some(modes[self.chat.mode]),
            ButtonStyle::Selector,
            self.animate,
        );
        composer_popup(ui, &mode, "mode", |ui| {
            ui.label(RichText::new("Development mode").font(skin::font(14., true)));
            for (id, name) in modes.into_iter().enumerate() {
                if ui.selectable_value(&mut self.chat.mode, id, name).clicked() {
                    ui.memory_mut(|mem| mem.close_popup());
                }
            }
        });
        response.clicked()
    }

    fn reference_picker(&mut self, ui: &mut Ui, media_only: bool) {
        if !media_only {
            ui.label(RichText::new("Attach from project").font(skin::font(14., true)));
        }
        let edit = ui.add(
            egui::TextEdit::multiline(&mut self.chat.reference_draft)
                .hint_text("Find files or paste project paths")
                .desired_width(ui.available_width())
                .desired_rows(2)
                .char_limit(1000),
        );
        if edit.changed() {
            self.chat.reference_error = None;
        }
        let query = self.chat.reference_draft.trim().replace('\\', "/");
        let listed = self.cache.get("inventory").and_then(Value::as_array);
        let mut selected = None;
        if let Some(files) = listed.filter(|_| !query.contains('\n')) {
            let filter = query.to_lowercase();
            let mut matches = files
                .iter()
                .filter_map(|file| {
                    let path = file["path"].as_str()?.replace('\\', "/");
                    let media = matches!(
                        reference_extension(&path).as_str(),
                        "png" | "jpeg" | "jpg" | "gif" | "mp4" | "webm"
                    );
                    (valid_reference(&path)
                        && (!media_only || media)
                        && !self.chat.references.contains(&path)
                        && path.to_lowercase().contains(&filter)
                        && file["bytes"]
                            .as_u64()
                            .is_some_and(|size| size <= 8 * 1024 * 1024))
                    .then_some(path)
                })
                .peekable();
            if matches.peek().is_some() {
                egui::ScrollArea::vertical()
                    .id_salt("reference-results")
                    .max_height(112.)
                    .show(ui, |ui| {
                        for path in matches {
                            if ui
                                .add(egui::Button::new(&path).frame(false).truncate())
                                .clicked()
                            {
                                selected = Some(path);
                            }
                        }
                    });
            }
        }
        ui.label(
            RichText::new(format!(
                "{} attached · Paths go on separate lines",
                self.chat.references.len()
            ))
            .color(COMPOSER_MUTED)
            .size(12.),
        );
        let add_paths = ui
            .add_enabled(!query.is_empty(), egui::Button::new("Add paths"))
            .clicked();
        let paths = match selected {
            Some(path) => vec![path],
            None if add_paths => query
                .lines()
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
                .collect(),
            None => Vec::new(),
        };
        if !paths.is_empty() {
            self.chat.reference_error = self.add_chat_references(paths).err();
            if self.chat.reference_error.is_none() {
                self.chat.reference_draft.clear();
                ui.memory_mut(|mem| mem.close_popup());
            }
        }
        if let Some(error) = &self.chat.reference_error {
            ui.colored_label(skin::RED, error);
        }
    }

    fn add_chat_references(&mut self, paths: Vec<String>) -> Result<(), String> {
        let mut references = self.chat.references.clone();
        for path in paths {
            if !valid_reference(&path) {
                return Err("Use a relative project path and a supported file type.".into());
            }
            if !references.contains(&path) {
                references.push(path);
            }
        }
        if references.len() + self.chat.local_files.len() + self.chat.artifacts.len() > crate::local_imports::attachment_limit() {
            return Err("This message has reached the attachment limit.".into());
        }
        self.chat.references = references;
        Ok(())
    }

    fn composer_references(&mut self, ui: &mut Ui) {
        if self.chat.references.is_empty() {
            return;
        }
        let project = self.data("project");
        let root = Path::new(project["project"].as_str().unwrap_or_default());
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            for (index, path) in self.chat.references.iter().enumerate() {
                let preview = matches!(reference_extension(path).as_str(), "png" | "jpg" | "jpeg");
                let thumbnail = preview.then(|| self.gallery.image(root, path)).flatten();
                egui::Frame::new()
                    .corner_radius(8)
                    .inner_margin(4)
                    .fill(Color32::from_rgb(53, 39, 67))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (tile, _) =
                                ui.allocate_exact_size(Vec2::splat(32.), Sense::hover());
                            if let Some(texture) = thumbnail {
                                skin::cover(ui.painter(), tile, 6., texture);
                            } else {
                                skin::icon(
                                    ui.painter(),
                                    tile.shrink(8.),
                                    if preview {
                                        Icon::Image
                                    } else {
                                        Icon::Paperclip
                                    },
                                    COMPOSER_MUTED,
                                );
                            }
                            let filename = path.rsplit('/').next().unwrap_or(path);
                            ui.allocate_ui(
                                Vec2::new(ui.available_width().clamp(48., 120.), 16.),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(RichText::new(filename).size(12.))
                                            .truncate(),
                                    )
                                    .on_hover_text(path);
                                },
                            );
                            if composer_button(
                                ui,
                                Icon::Close,
                                "Remove attachment",
                                None,
                                ButtonStyle::Tool(false),
                                self.animate,
                            )
                            .clicked()
                            {
                                remove = Some(index);
                            }
                        });
                    });
            }
        });
        if let Some(index) = remove {
            self.chat.references.remove(index);
        }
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
                show_instruction(ui, latest["instruction"].as_str().unwrap_or_default());
            }
            if messages.len() > 1 {
                ui.collapsing("Earlier CEO instructions", |ui| {
                    for message in messages.iter().skip(1) {
                        ui.label(format!(
                            "Revision {} · {}",
                            message["revision"],
                            txt(message, "state")
                        ));
                        ui.push_id(message["revision"].as_i64(), |ui| {
                            show_instruction(
                                ui,
                                message["instruction"].as_str().unwrap_or_default(),
                            )
                        });
                    }
                });
            }
        }
        let context = &detail["context"];
        if let Some(items) = context["local_imports"].as_array().filter(|items| !items.is_empty()) {
            ui.collapsing("Local attachments", |ui| {
                for item in items {
                    if let Ok(receipt) = serde_json::from_value::<crate::local_imports::Receipt>(item.clone()) {
                        ui.horizontal(|ui| {
                            ui.label(&receipt.name);
                            if ui.small_button("Attach to follow-up").clicked() {
                                self.start_import(crate::desktop_imports::Source::Saved(receipt));
                            }
                        });
                    }
                }
            });
        }
        if let Some(artifacts) = context["artifact_handoffs"].as_array() {
            ui.collapsing("Artifacts from accepted deliveries", |ui| {
                for artifact in artifacts {
                    let source = txt(artifact, "source");
                    ui.label(format!(
                        "{} · {}",
                        agent_label(artifact["owner"].as_str().unwrap_or("")),
                        file_label(&source)
                    ));
                    if let Some(id) = artifact["id"].as_i64() {
                        if ui.button(format!("Open asset #{id}")).clicked() {
                            self.generated_selection = Some(id);
                            self.generated_preview = None;
                            self.generated_destination = file_label(&source).into();
                            self.navigate(6);
                        }
                    }
                }
            });
        }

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
                                        let staged = detail["project_changes"]
                                            .as_array()
                                            .into_iter()
                                            .flatten()
                                            .any(|change| {
                                                change["task"] == id
                                                    && change["path"] == path
                                                    && change["state"] == "pending"
                                            });
                                        if !staged
                                            && ui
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
        if let Some(changes) = detail["project_changes"]
            .as_array()
            .filter(|items| !items.is_empty())
        {
            ui.collapsing("Project file changes", |ui| {
                for change in changes {
                    let state = match change["state"].as_str() {
                        Some("pending") => "Awaiting file approval",
                        Some("applying") => "Write recovery available",
                        Some("applied") => "Write recorded",
                        Some("rolled_back") => "Rolled back",
                        _ => "Review status",
                    };
                    ui.label(format!("{} · {state}", txt(change, "path")));
                }
                if ui.button("Review changes").clicked() {
                    self.workflow_tab = 2;
                    self.navigate(2);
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
                        Some("delivery_syntax") => "Delivery syntax check",
                        Some("delivery_regression" | "applied_regression") => {
                            "Standalone Luau regression"
                        }
                        Some("delivery_stage_blocked") => "Automatic staging blocked",
                        _ => continue,
                    };
                    ui.label(format!(
                        "#{} · {kind} · {}",
                        event["task"],
                        txt(event, "created")
                    ));
                    if matches!(
                        event["kind"].as_str(),
                        Some(
                            "luau_check"
                                | "delivery_syntax"
                                | "delivery_regression"
                                | "applied_regression"
                        )
                    ) {
                        if let Ok(receipt) = serde_json::from_str::<Value>(&txt(event, "detail")) {
                            ui.label(format!(
                                "{} · {}",
                                txt(&receipt, "status"),
                                txt(&receipt, "detail")
                            ));
                        }
                    } else if event["kind"] == "delivery_stage_blocked" {
                        ui.label(txt(event, "detail"));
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
            let reports = detail["studio_reports"].as_u64().unwrap_or(0);
            if reports > 0 {
                ui.label(skin::subtle(format!("Studio gameplay reports · {reports}")));
            } else {
                ui.label(skin::subtle("Gameplay test evidence · Not collected"));
            }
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
