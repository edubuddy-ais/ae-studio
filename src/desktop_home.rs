use super::*;
use egui::{Align, Align2, Layout, Sense, StrokeKind, Ui};

pub(super) fn file_label(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|s| !s.is_empty())
        .unwrap_or(path)
}

pub(super) fn status_label(state: &str) -> &str {
    match state {
        "queued" => "Queued",
        "running" | "external_running" => "In progress",
        "cancelling" | "external_cancelling" => "Stopping",
        "completed" => "Completed",
        "awaiting_approval" | "deferred" => "Needs review",
        "approved" => "Approved",
        "rejected" => "Rejected",
        "failed" => "Failed",
        "cancelled" => "Cancelled",
        "pending" => "Pending",
        "applied" => "Applied",
        "applying" => "Applying",
        "rolled_back" => "Rolled back",
        _ => "Unknown",
    }
}

pub(super) fn agent_label(agent: &str) -> &str {
    match agent {
        "claude" => "Claude",
        "codex" => "Codex",
        "gemini" => "Gemini",
        "freellmapi-light" => "Light Worker",
        "vfx-designer" => "VFX Designer",
        "sfx-designer" => "SFX Designer",
        "researcher" => "Researcher",
        "artist" => "Artist",
        "game-designer" => "Game Designer",
        "qa-engineer" => "QA Engineer",
        "performance-engineer" => "Performance Engineer",
        "level-designer" => "Level Designer",
        "security-engineer" => "Security Engineer",
        "technical-artist" => "Technical Artist",
        "economy-designer" => "Economy Designer",
        "creative-director" => "Creative Director",
        "narrative-designer" => "Narrative Designer",
        "release-manager" => "Release Manager",
        "pc-8-10" => "PC · Ages 8–10",
        "pc-13-16" => "PC · Ages 13–16",
        "pc-18-plus" => "PC · Adult",
        "mobile-8-10" => "Mobile · Ages 8–10",
        "mobile-13-16" => "Mobile · Ages 13–16",
        "mobile-18-plus" => "Mobile · Adult",
        _ => agent,
    }
}

pub(super) fn state_color(state: &str) -> Color32 {
    match state {
        "approved" | "applied" | "completed" => skin::GREEN,
        "running" | "external_running" => skin::BLUE,
        "failed" | "rejected" => skin::RED,
        "awaiting_approval" | "deferred" | "cancelling" => skin::AMBER,
        _ => MUTED,
    }
}

pub(super) fn column(ui: &mut Ui, width: f32, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        contents(ui);
    });
}

pub(super) fn row_heading(ui: &mut Ui, icon: Icon, title: &str, detail: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
        skin::icon(ui.painter(), r, icon, skin::TEXT);
        ui.vertical(|ui| {
            ui.label(RichText::new(title).font(skin::font(13.0, false)));
            if !detail.is_empty() {
                ui.label(skin::subtle(detail));
            }
        });
    });
}

impl Studio {
    fn mode(&self) -> (Color32, &'static str) {
        match self
            .cache
            .get("project")
            .and_then(|project| project["mock"].as_bool())
        {
            Some(true) => (skin::AMBER, "Mock session"),
            Some(false) => (skin::GREEN, "Local workspace"),
            None if self.pending > 0 => (MUTED, "Connecting"),
            None => (skin::RED, "Disconnected"),
        }
    }

    pub(super) fn project_name(&self) -> String {
        let project = self.data("project");
        if project["mock"] == true {
            return "Mock workspace".into();
        }
        let path = txt(&project, "project");
        if path.is_empty() {
            "Local workspace".into()
        } else {
            file_label(&path).to_string()
        }
    }

    pub(super) fn navigate(&mut self, page: usize) {
        if self.page != page {
            self.page = page;
            self.page_transition = Some(Instant::now());
            match page {
                0 => self.refresh_chat(),
                2 if self.workflow_tab == 3 => self.refresh_company(),
                2 if self.workflow_tab == 4 => self.refresh_checkpoints(),
                2 => {
                    self.send("workflows", "/v1/workflows", None);
                    self.send("proposals", "/v1/proposals", None);
                }
                3 => self.refresh_collaboration(),
                6 => {self.send("reusable", "/v1/library/reusable", None);self.send("generated","/v1/library/generated",None);},
                5 => {
                    self.send("memory_events", "/v1/memory/events", None);
                    self.send("skills", "/v1/skills", None);
                }
                _ => {}
            }
        }
    }

    pub(super) fn shell(&mut self, ctx: &egui::Context) {
        let size = ctx.screen_rect();
        self.evening = ctx.animate_bool_with_time(egui::Id::new("drz-theme"),self.night_theme,if self.animate{0.25}else{0.0});
        skin::evening_style(ctx,self.evening);
        let backdrop=ctx.layer_painter(egui::LayerId::background());
        self.paint_sky(&backdrop,size,0.0);
        backdrop.add(skin::gradient(size,0.0,|at|{
            let fade=((at.y-size.top())/size.height()).clamp(0.0,1.0);
            Color32::from_rgba_unmultiplied(24,13,38,(215.0-62.0*fade) as u8)
        }));
        if ctx.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::K,
            ))
        }) {
            self.search_open = true;
            self.search_needs_focus = true;
        }
        let expanded = size.width() >= 1010.0;
        let nav_width = if expanded { 207.0 } else { 65.0 };
        egui::SidePanel::left("app-navigation")
            .resizable(false)
            .exact_width(nav_width)
            .frame(egui::Frame::new().fill(skin::evening_color([54,37,62],[22,17,36],self.evening)).inner_margin(10))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let (logo, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 63.0), Sense::hover());
                self.wordmark(ui.painter(), logo, expanded);
                ui.separator();
                ui.add_space(5.0);
                for (idx, icon, title) in PAGES {
                    if idx == 7 {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(2.0);
                    }
                    if skin::nav(ui, icon, title, self.page == idx || idx == 7 && matches!(self.page, 2..=4), expanded).clicked() {
                        self.navigate(idx);
                    }
                }
                if expanded && ui.available_height() > 139.0 {
                    let lower = Rect::from_min_max(
                        Pos2::new(ui.min_rect().left()-10.,ui.cursor().min.y+8.),
                        Pos2::new(ui.min_rect().right()+10.,ui.max_rect().bottom()));
                    let art=ui.painter().with_clip_rect(lower);
                    self.paint_sky(&art, lower, 0.0);
                    art.add(skin::gradient(lower,0.,|at|{
                        let y=(at.y-lower.top())/lower.height();
                        Color32::from_rgba_unmultiplied(44,22,54,(242.0-90.0*y) as u8)
                    }));
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.add_space(3.0);
                        skin::card(ui, |ui| {
                            let (color, mode) = self.mode();
                            skin::status(ui, color, mode);
                            row_heading(ui, Icon::Cube, &self.project_name(), "Local project");
                        });
                        let (r, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 54.0),
                            Sense::hover(),
                        );
                        let center = r.center();
                        for (idx, dx) in [(0, -50.0), (1, 0.0), (2, 50.0)] {
                            let r = Rect::from_center_size(
                                center + Vec2::new(dx, 0.0),
                                Vec2::new(54.0, 50.0),
                            );
                            skin::sprite(ui.painter(), r, &self.sprites[idx]);
                        }
                    });
                }
                let r = ui.max_rect();
                skin::line(
                    ui.painter(),
                    Pos2::new(r.right() + 9.0, r.top()),
                    Pos2::new(r.right() + 9.0, r.bottom()),
                    skin::LINE,
                );
            });
        egui::TopBottomPanel::top("session-bar")
            .frame(
                egui::Frame::new()
                    .fill(skin::evening_color([64,42,69],[30,23,43],self.evening))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if skin::button(ui, Icon::Cube, &self.project_name(), false)
                        .on_hover_text("Open project")
                        .clicked()
                    {
                        self.navigate(9);
                    }
                    let (color, mode) = self.mode();
                    if ui.available_width() > 290.0 {
                        skin::status(ui, color, mode);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let theme=if self.night_theme { "☾ Night" } else { "☀ Sunset" };
                        if ui.button(theme).on_hover_text("Switch studio lighting").clicked(){
                            self.night_theme=!self.night_theme;
                            self.save_appearance();
                        }
                        if skin::button(ui, Icon::Refresh, "Refresh", false).clicked()
                            && self.pending == 0
                        {
                            self.refresh();
                        }
                        let search_text = if size.width() >= 1150.0 {
                            "Search workspace   Ctrl+K"
                        } else {
                            "Search"
                        };
                        if skin::button(ui, Icon::Search, search_text, false).clicked() {
                            self.search_open = true;
                            self.search_needs_focus = true;
                        }
                        if self.tool_busy || self.pending > 0 {
                            ui.spinner();
                        }
                    });
                });
            });
        egui::TopBottomPanel::bottom("status-bar")
            .frame(
                egui::Frame::new()
                    .fill(skin::evening_color([52,34,57],[23,18,36],self.evening))
                    .inner_margin(egui::Margin::symmetric(14, 5)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(skin::subtle(
                            self.notice.chars().take(160).collect::<String>(),
                        ))
                        .truncate(),
                    );
                    if ui.available_width() > 125.0 {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(skin::subtle("DRZ Collective"));
                        });
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(15, 13)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(start) = self.page_transition.filter(|_|self.animate) {
                            let t = (start.elapsed().as_secs_f32() / 0.20).clamp(0.0, 1.0);
                            ui.set_opacity(0.76 + 0.24 * t);
                            if t < 1.0 {
                                ctx.request_repaint_after(Duration::from_millis(16));
                            }
                        }
                        match self.page {
                            0 => self.overview(ui),
                            1 => self.agents(ui),
                            8 => self.office_page(ui),
                            9 => self.projects_page(ui),
                            2 => self.workflow(ui),
                            3 => self.studio(ui),
                            4 => self.playtesting(ui),
                            5 => self.brain(ui),
                            6 => self.library(ui),
                            _ => self.settings(ui),
                        }
                    });
            });
    }

    fn wordmark(&self, p: &egui::Painter, rect: Rect, expanded: bool) {
        let mark=Rect::from_center_size(Pos2::new(rect.left()+26.,rect.center().y),Vec2::splat(48.0));
        p.image(self.mark.id(),mark,Rect::from_min_max(Pos2::ZERO,egui::pos2(1.,1.)),Color32::WHITE);
        if expanded {
            p.text(Pos2::new(rect.left()+53.,rect.center().y-8.),Align2::LEFT_CENTER,
                "DRZ Collective",skin::font(17.0,true),skin::TEXT);
            p.text(Pos2::new(rect.left()+53.,rect.center().y+12.),Align2::LEFT_CENTER,
                "Roblox development",skin::font(11.0,false),MUTED);
        }
    }

    fn save_appearance(&mut self) {
        if let Some(file)=&self.appearance_file {
            let theme=if self.night_theme{"night"}else{"sunset"};
            let value=if self.animate{theme.to_owned()}else{format!("{theme}\nreduced")};
            if std::fs::write(file,value).is_err(){
                self.notice="Could not save the appearance preference".into();
            }
        }
    }

    fn paint_sky(&self,p:&egui::Painter,rect:Rect,radius:f32){
        skin::cover(p,rect,radius,&self.skies[0]);
        if self.evening>0.0{skin::cover_blend(p,rect,radius,&self.skies[1],self.evening);}
    }

    pub(super) fn overview(&mut self, ui: &mut Ui) {
        let compact = ui.ctx().screen_rect().height() < 680.;
        let height = if self.chat.has_thread() {
            100.
        } else if compact {
            150.
        } else {
            (ui.available_width() * 0.27).clamp(186., 290.)
        };
        let (r,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),height),Sense::hover());
        skin::cover(ui.painter(),r,16.,&self.studio_views[0]);
        if self.evening>0.0 {skin::cover_blend(ui.painter(),r,16.,&self.studio_views[1],self.evening);}
        if self.animate && self.evening>0.5{
            let time=ui.input(|i|i.time) as f32;
            for i in 0..18{
                let x=r.left()+r.width()*(0.04+((i*31)%90) as f32/200.);
                let y=r.top()+r.height()*(0.03+((i*47)%110) as f32/260.);
                let alpha=((time*1.2+i as f32).sin()+1.0)*45.;
                ui.painter().rect_filled(Rect::from_min_size(egui::pos2(x,y),Vec2::splat(2.)),0.0,Color32::from_white_alpha(alpha as u8));
            }
        }
        let shadow=skin::gradient(r,16.,|at| Color32::from_black_alpha((((at.y-r.top())/r.height()).clamp(0.0,1.0)*175.0) as u8));
        ui.painter().add(shadow);
        if height > 150.0 && r.width() > 580.0 {
            for (index,id) in ["gemini","codex","claude"].into_iter().enumerate(){
                let center = r.right_bottom()+Vec2::new(-55.-index as f32*82.,-60.);
                let desk = Rect::from_center_size(center,Vec2::new(73.,90.));
                let response = ui.interact(desk,ui.id().with(("featured",id)),Sense::click())
                    .on_hover_text(format!("Find {} in Company",agent_label(id)));
                let p=ui.painter();
                let alpha=if response.hovered(){220}else{172};
                p.rect_filled(desk.translate(Vec2::new(0.,3.)),12,Color32::from_black_alpha(65));
                p.rect_filled(desk,12,Color32::from_rgba_unmultiplied(43,23,55,alpha));
                p.rect_stroke(desk,12,Stroke::new(1.0_f32,Color32::from_rgba_unmultiplied(227,175,241,115)),StrokeKind::Inside);
                let frame=if self.animate{
                    ((ui.input(|input|input.time)*2.0) as usize+index)%4
                }else{0};
                self.office.portrait(p,Rect::from_center_size(center-Vec2::new(0.,10.),Vec2::splat(62.)),id,0,frame);
                p.text(desk.center_bottom()-Vec2::new(0.,8.),Align2::CENTER_BOTTOM,agent_label(id),skin::font(11.,true),skin::TEXT);
                if response.clicked() {
                    self.office.selected=id.into();
                    self.office.follow=true;
                    self.navigate(8);
                }
            }
        }
        if self.animate {ui.ctx().request_repaint_after(Duration::from_millis(400));}
        let padding=22.;
        ui.painter().text(r.left_bottom()+Vec2::new(padding,-padding),Align2::LEFT_BOTTOM,if self.chat.has_thread(){"Company chat"}else{"What are we building?"},skin::font(30.,true),Color32::WHITE);
        ui.painter().rect_stroke(r,16,Stroke::new(1.0_f32,Color32::from_rgba_unmultiplied(237,190,238,125)),StrokeKind::Inside);
        ui.add_space(8.);
        let width=ui.available_width();
        if width>=930.0 {
            ui.horizontal_top(|ui|{
                column(ui,width-280.0,|ui|self.company_chat(ui));
                column(ui,270.0,|ui|self.overview_side(ui,&items(&self.data("tasks"))));
            });
        }else{
            self.company_chat(ui);
        }
    }

    fn projects_page(&mut self, ui: &mut Ui) {
        skin::page_title(ui, Icon::Folder, "Projects", &self.project_name());
        let tasks = items(&self.data("tasks"));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Development history").clicked(){self.workflow_tab=0;self.navigate(2);}
            if ui.button("Checkpoints").clicked(){self.workflow_tab=4;self.navigate(2);}
            if ui.button("Connect Studio").clicked(){self.studio_tab=4;self.navigate(3);}
            if ui.button("Open development tools").clicked(){self.studio_tab=0;self.navigate(3);}
            if ui.button("Playtest evidence").clicked(){self.navigate(4);}
        });
        let workspace=self.data("project");
        if workspace["can_select_workspace"]==true {
            ui.collapsing("Open another project",|ui|{
                if self.next_vault.is_empty(){self.next_vault=txt(&workspace,"vault");}
                ui.label("Roblox project folder");
                ui.text_edit_singleline(&mut self.next_project);
                ui.label("Obsidian vault folder");
                ui.text_edit_singleline(&mut self.next_vault);
                if ui.add_enabled(!self.next_project.trim().is_empty() && !self.next_vault.trim().is_empty() && self.pending==0,egui::Button::new("Use on next launch")).clicked(){
                    self.send("workspace_saved","/v1/projects/next",Some(json!({"project":self.next_project,"vault":self.next_vault})));
                }
            });
        }
        self.overview_main(ui, &tasks);
        self.overview_side(ui, &tasks);
    }

    fn overview_main(&mut self, ui: &mut Ui, tasks: &[Value]) {
        let width = ui.available_width();
        if width >= 655.0 {
            let quick_width = (width * 0.34).clamp(224.0, 275.0);
            ui.horizontal_top(|ui| {
                column(ui, width - quick_width - 9.0, |ui| {
                    self.project_hero(ui, 237.0)
                });
                column(ui, quick_width, |ui| self.quick_actions(ui));
            });
        } else {
            self.project_hero(ui, 220.0);
            self.quick_actions(ui);
        }
        skin::card(ui, |ui| {
            ui.horizontal(|ui| {
                skin::card_title(ui, Icon::Team, "Development team");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if skin::button(ui, Icon::Arrow, "View agents", false).clicked() {
                        self.navigate(1);
                    }
                });
            });
            let cell = (ui.available_width() - 18.0) / 3.0;
            ui.horizontal_top(|ui| {
                for (i, (agent, detail)) in LEADS
                    .into_iter()
                    .zip(["Assets & worlds", "Systems & scripting", "Design & UI"])
                    .enumerate()
                {
                    column(ui, cell, |ui| {
                        self.agent_card(ui, i, agent, detail, tasks, false)
                    });
                }
            });
        });
        skin::card(ui, |ui| {
            ui.horizontal(|ui| {
                skin::card_title(ui, Icon::Folder, "Project assets");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if skin::button(ui, Icon::Arrow, "View library", false).clicked() {
                        self.navigate(6);
                    }
                });
            });
            let files = items(&self.data("inventory"));
            if files.is_empty() {
                let scanned = self.cache.contains_key("inventory");
                skin::empty(
                    ui,
                    Icon::Image,
                    if scanned {
                        "No assets in this project yet"
                    } else {
                        "Project inventory"
                    },
                    if scanned {
                        "Models, textures and scripts appear here after a scan."
                    } else {
                        "Open the Library to scan the workspace."
                    },
                    89.0,
                );
            } else {
                for file in files.iter().take(4) {
                    let path = txt(file, "path");
                    ui.horizontal(|ui| {
                        row_heading(
                            ui,
                            Icon::Cube,
                            file_label(&path),
                            &txt(file, "kind").to_uppercase(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if skin::button(ui, Icon::Arrow, "View", false).clicked() {
                                self.filter = path;
                                self.navigate(6);
                            }
                        });
                    });
                }
            }
        });
    }

    fn project_hero(&mut self, ui: &mut Ui, height: f32) {
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let painter = ui.painter();
        if let Some(concept) = &self.concept {
            skin::cover(painter, rect, 13.0, concept);
        } else {
            skin::cover(painter, rect, 13.0, &self.metal);
        }
        painter.add(skin::gradient(rect, 13.0, |p| {
            let u = (p.x - rect.left()) / rect.width();
            let v = (p.y - rect.top()) / rect.height();
            Color32::from_black_alpha((166.0 * (1.0 - u).powf(1.5) + 68.0 * v.powi(4)) as u8)
        }));
        painter.rect_stroke(
            rect,
            13,
            Stroke::new(1.0_f32, Color32::from_white_alpha(87)),
            StrokeKind::Inside,
        );
        let mut content = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("project-hero")
                .max_rect(rect.shrink(19.0))
                .layout(Layout::top_down(Align::Min)),
        );
        content.add_space(25.0);
        content.label(
            RichText::new("Current project")
                .font(skin::font(12.0, false))
                .color(Color32::WHITE),
        );
        content.label(skin::heading(
            self.project_name(),
            if rect.width() >= 440.0 { 33.0 } else { 27.0 },
        ));
        content.label(
            RichText::new(if self.data("project")["mock"] == true {
                "Isolated development project"
            } else {
                "Local Roblox development"
            })
            .color(skin::TEXT),
        );
        content.add_space(14.0);
        content.horizontal_wrapped(|ui| {
            if skin::button(ui, Icon::Play, "Open Studio", true).clicked() {
                self.navigate(3);
            }
            if skin::button(ui, Icon::Settings, "Project settings", false).clicked() {
                self.navigate(7);
            }
        });
        ui.painter().text(
            rect.right_bottom() - Vec2::new(12.0, 10.0),
            Align2::RIGHT_BOTTOM,
            "Concept artwork",
            egui::FontId::proportional(10.0),
            skin::TEXT,
        );
    }

    fn quick_actions(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Plus, "Quick actions");
            let w = (ui.available_width() - 9.0) / 2.0;
            for row in [
                [
                    (Icon::Team, "Company chat", "Brief the director", 0),
                    (Icon::Cube, "Assets", "Browse project", 6),
                ],
                [
                    (Icon::Code, "Blender", "Modeling tools", 3),
                    (Icon::Game, "Playtest", "PC and mobile", 4),
                ],
            ] {
                ui.horizontal_top(|ui| {
                    for (icon, title, detail, dest) in row {
                        column(ui, w, |ui| {
                            if skin::tile(ui, icon, title, detail, 82.0).clicked() {
                                if dest == 3 {self.studio_tab=1;}
                                self.navigate(dest);
                            }
                        });
                    }
                });
            }
        });
    }

    fn overview_side(&mut self, ui: &mut Ui, tasks: &[Value]) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Layers, "Task progress");
            let done = tasks
                .iter()
                .filter(|t| matches!(t["status"].as_str(), Some("completed" | "approved")))
                .count();
            ui.horizontal(|ui| {
                ui.label(skin::heading(format!("{done} / {}", tasks.len()), 28.0));
                ui.label(skin::subtle("completed"));
            });
            skin::meter(
                ui,
                if tasks.is_empty() {
                    0.0
                } else {
                    done as f32 / tasks.len() as f32
                },
                7.0,
            );
            ui.add_space(2.0);
            for (label, color, statuses) in [
                ("In progress", skin::BLUE, ["running", "external_running"]),
                ("Queued", MUTED, ["queued", "queued"]),
                (
                    "Needs review",
                    skin::AMBER,
                    ["awaiting_approval", "deferred"],
                ),
            ] {
                ui.horizontal(|ui| {
                    skin::status(ui, color, label);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            tasks
                                .iter()
                                .filter(|t| {
                                    t["status"].as_str().is_some_and(|s| statuses.contains(&s))
                                })
                                .count()
                                .to_string(),
                        );
                    });
                });
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Clock, "Recent activity");
            if tasks.is_empty() {
                skin::empty(
                    ui,
                    Icon::Activity,
                    "No activity yet",
                    "Queue a task to get started.",
                    91.0,
                );
            }
            for task in tasks.iter().take(4) {
                let id = task["id"].as_i64().unwrap_or_default();
                let owner = txt(task, "agent");
                let state = txt(task, "status");
                let prompt = txt(task, "prompt");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(agent_label(&owner)).font(skin::font(13.0, false)),
                            )
                            .truncate(),
                        );
                        skin::status(ui, state_color(&state), status_label(&state));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button(format!("#{id}"))
                            .on_hover_text(&prompt)
                            .clicked()
                        {
                            self.selected = id;
                            self.workflow_tab = 0;
                            self.navigate(2);
                        }
                    });
                });
            }
            if skin::button(ui, Icon::Arrow, "View workflow", false).clicked() {
                self.navigate(2);
            }
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Monitor, "System status");
            skin::status(ui, self.mode().0, self.mode().1);
            let r = self.data("resources");
            let total = r["system_ram_bytes"].as_u64().unwrap_or(0);
            if total > 0 {
                let used = total.saturating_sub(r["available_ram_bytes"].as_u64().unwrap_or(0));
                ui.label(skin::subtle(format!(
                    "RAM  {:.1} / {:.1} GiB",
                    used as f64 / 1073741824.0,
                    total as f64 / 1073741824.0
                )));
                skin::meter(ui, used as f32 / total as f32, 5.0);
            }
            if let Some(cpu) = r["cpu_percent"].as_f64() {
                ui.label(skin::subtle(format!("System CPU  {cpu:.1}%")));
            }
            let gpu = &r["nvidia_gpu"];
            if let (Some(load), Some(used), Some(total)) = (gpu["utilization_percent"].as_u64(),
                gpu["used_mib"].as_u64(), gpu["total_mib"].as_u64()) {
                ui.label(skin::subtle(format!("NVIDIA GPU 0  {load}% · {used} / {total} MiB VRAM")));
            }
            if r["new_work_paused_for_ram"] == true {
                skin::status(ui, skin::AMBER, "Work paused for available memory");
            } else if let (Some(effective), Some(max)) =
                (r["effective_workers"].as_u64(), r["max_workers"].as_u64())
            {
                ui.label(skin::subtle(format!("Worker capacity  {effective} / {max}")));
            }
        });
    }

    pub(super) fn agent_card(
        &mut self,
        ui: &mut Ui,
        i: usize,
        agent: &str,
        detail: &str,
        tasks: &[Value],
        assign: bool,
    ) {
        let active = tasks
            .iter()
            .any(|t| t["agent"] == agent && t["status"] == "running");
        let shift = if active && self.animate {
            (ui.input(|inp| inp.time) as f32 * 5.0).sin() * 3.0
        } else {
            0.0
        };
        skin::card(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), if assign { 102.0 } else { 63.0 }),
                Sense::hover(),
            );
            let paint = ui.painter();
            paint.add(skin::gradient(r, 8.0, |p| {
                Color32::from_gray(if p.y < r.center().y { 46 } else { 20 })
            }));
            let sprite_rect = Rect::from_center_size(
                r.center() + Vec2::new(0.0, shift),
                Vec2::new(r.width(), r.height() - 4.0),
            );
            skin::sprite(paint, sprite_rect, &self.sprites[i]);
            ui.label(skin::heading(agent_label(agent), 16.0));
            ui.label(skin::subtle(detail));
            skin::status(
                ui,
                if active { skin::GREEN } else { MUTED },
                if active { "Working" } else { "Idle" },
            );
            if assign && skin::button(ui, Icon::Plus, "Assign task", false).clicked() {
                self.agent = agent.into();
                self.new_task_open = true;
            }
        });
    }

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Settings,
            "Settings",
            "Manage provider connections and your local workspace",
        );
        ui.collapsing("Advanced models and operating limits", |ui|self.ai_model_settings(ui));
        ui.collapsing("Advanced workflow tools", |ui|{
            if ui.button("Manual assignment and approvals").clicked(){self.workflow_tab=0;self.navigate(2);}
            if ui.button("Development tools").clicked(){self.navigate(3);}
            if ui.button("Playtesting").clicked(){self.navigate(4);}
        });
        ui.collapsing("Advanced specialist configuration", |ui| self.specialists(ui));
        ui.collapsing("Employee mascots", |ui|{
            let roster=self.data("agents");
            for agent in roster.as_array().into_iter().flatten(){
                let id=txt(agent,"id");
                let current=agent["mascot"].as_str().unwrap_or("default");
                ui.horizontal(|ui|{
                    ui.label(agent["name"].as_str().unwrap_or(agent_label(&id)));
                    egui::ComboBox::from_id_salt(("mascot",&id)).selected_text(current).show_ui(ui,|ui|{
                        for f in std::iter::once("default").chain(office::FAMILIES){
                            if ui.selectable_label(current==f,f).clicked(){self.mutate(&format!("/v1/agents/{id}/mascot"),json!({"family":f}));}
                        }
                    });
                });
            }
        });
        let width = ui.available_width();
        if width >= 760.0 {
            let left = (width * 0.59).max(425.0);
            ui.horizontal_top(|ui| {
                column(ui, left, |ui| self.settings_connections(ui));
                column(ui, width - left - 9.0, |ui| self.settings_workspace(ui));
            });
        } else {
            self.settings_connections(ui);
            self.settings_workspace(ui);
        }
    }

    fn ai_model_settings(&mut self, ui: &mut Ui) {
        let actual=self.data("ai_settings");
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Settings, "AI models and usage budgets");
            if actual["policy"].is_null() {
                if ui.button("Load AI settings").clicked(){self.send("ai_settings","/v1/settings/ai",None);}
                return;
            }
            let draft=self.ai_settings_draft.get_or_insert_with(||actual["policy"].clone());
            let mut shared=draft["specialist_cli"].as_str().unwrap_or("").to_owned();
            egui::ComboBox::from_label("Director and specialist text requests").selected_text(if shared.is_empty(){"Configured free reviewer"}else if shared=="auto"{"Automatic"}else{agent_label(&shared)}).show_ui(ui,|ui|{
                for (id,label) in [("auto","Automatic"),("","Configured free reviewer"),("codex","Use connected Codex account"),("claude","Use connected Claude account")]{
                    ui.selectable_value(&mut shared,id.to_owned(),label);
                }
            });
            draft["specialist_cli"]=if shared.is_empty(){Value::Null}else{json!(shared)};
            for (id,name,efforts) in [
                ("claude","Claude Code", &["default","low","medium","high","max"][..]),
                ("codex","Codex", &["default","minimal","low","medium","high","xhigh"][..]),
            ] {
                ui.separator();ui.label(skin::heading(name,14.0));
                let mut model=draft[id]["model"].as_str().unwrap_or("").to_owned();
                ui.horizontal(|ui|{
                    ui.label("Model ID");
                    ui.add(egui::TextEdit::singleline(&mut model).hint_text("CLI default (blank)"));
                });
                if id=="claude" {
                    ui.horizontal(|ui|{for alias in ["sonnet","opus","haiku"]{if ui.button(alias).clicked(){model=alias.into();}}});
                }
                draft[id]["model"]=json!(model);
                let mut effort=draft[id]["effort"].as_str().unwrap_or("default").to_owned();
                egui::ComboBox::from_id_salt(format!("effort-{id}")).selected_text(&effort).show_ui(ui,|ui|{
                    for e in efforts {ui.selectable_value(&mut effort,(*e).to_owned(),*e);}
                });
                draft[id]["effort"]=json!(effort);
            }
            ui.label(skin::subtle("Model access and supported thinking levels depend on the installed CLI and account. Blank/default preserves CLI settings."));
            ui.separator();
            let mut global=draft["global_daily"].as_i64().unwrap_or(20);
            ui.horizontal(|ui|{ui.label("Total inference attempts/day");ui.add(egui::DragValue::new(&mut global).range(0..=2000));});
            draft["global_daily"]=json!(global);
            ui.label(skin::subtle("Local request caps, not provider quota or token estimates. Zero disables new requests."));
            egui::Grid::new("ai-budget-grid").striped(true).show(ui,|ui|{
                ui.label("Provider");ui.label("Daily cap");ui.label("Monthly cap");ui.label("Today / month");ui.end_row();
                for (id,name) in [("claude","Claude"),("codex","Codex"),("gemini","Gemini"),("openrouter","OpenRouter"),("freellmapi","FreeLLMAPI"),("tavily","Tavily"),("roblox","Roblox")] {
                    let mut daily=draft["caps"][id]["daily"].as_i64().unwrap_or(0);
                    let mut monthly=draft["caps"][id]["monthly"].as_i64().unwrap_or(0);
                    ui.label(name);ui.add(egui::DragValue::new(&mut daily).range(0..=2000));ui.add(egui::DragValue::new(&mut monthly).range(0..=60000));
                    ui.label(format!("{} / {}",actual["used"][id]["daily"].as_i64().unwrap_or(0),actual["used"][id]["monthly"].as_i64().unwrap_or(0)));ui.end_row();
                    draft["caps"][id]=json!({"daily":daily,"monthly":monthly});
                }
            });
            let save=ui.button("Save models and limits").clicked();
            let reset=ui.button("Reload saved settings").clicked();
            let body=draft.clone();
            if save{self.send("ai_settings_saved","/v1/settings/ai",Some(body));}
            if reset{self.ai_settings_draft=None;self.send("ai_settings","/v1/settings/ai",None);}
        });
    }

    fn settings_connections(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Link, "Connected accounts");
            self.account_cards(ui);
        });
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Key, "API connections");
            ui.label(skin::subtle(
                "Verify a key and list available models without sending an inference request.",
            ));
            let live = self.data("project")["mock"] == false;
            ui.add_enabled_ui(live && !self.provider_check_pending, |ui| {
                ui.label(RichText::new("Provider").font(skin::font(12.0, false)));
                let choices = [
                    ("auto", "Detect from key"),
                    ("gemini", "Gemini"),
                    ("openrouter", "OpenRouter"),
                    ("freellmapi", "FreeLLMAPI"),
                ];
                let label = choices
                    .iter()
                    .find(|(id, _)| *id == self.provider_choice)
                    .map_or(choices[0].1, |(_, label)| *label);
                egui::ComboBox::from_id_salt("provider-check")
                    .width(210.0)
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        for (id, label) in choices {
                            ui.selectable_value(&mut self.provider_choice, id.into(), label);
                        }
                    });
                ui.label(RichText::new("API key").font(skin::font(12.0, false)));
                let key_field = egui::TextEdit::singleline(&mut self.provider_key)
                    .password(true)
                    .margin(egui::Margin::symmetric(11, 9))
                    .desired_width(ui.available_width())
                    .hint_text("Paste key or use the configured key")
                    .show(ui)
                    .response;
                let can_check =
                    self.provider_choice != "auto" || !self.provider_key.trim().is_empty();
                if ui
                    .add_enabled_ui(can_check, |ui| {
                        skin::button(ui, Icon::Check, "List models", true)
                    })
                    .inner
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
                        Some(json!({"provider":provider,"key":key,"authorize_configuration":true})),
                    );
                    self.provider_check_pending = self.pending > pending;
                }
            });
            if !live {
                skin::status(ui, skin::AMBER, "Use a live session to verify API keys");
            }
            if self.provider_check_pending {
                ui.spinner();
            }
            if let Some(result) = self.cache.get("provider_check").cloned() {
                let models = result["models"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                skin::status(
                    ui,
                    skin::GREEN,
                    &format!(
                        "{} returned {} model IDs",
                        agent_label(&txt(&result, "provider")),
                        models.len()
                    ),
                );
                if result["partial"] == true {
                    ui.label(skin::subtle("Additional models are available."));
                }
                let provider = txt(&result, "provider");
                let reviewer = provider != "gemini";
                egui::ComboBox::from_id_salt("activate-model")
                    .selected_text(if self.provider_model.is_empty() {
                        "Choose a model"
                    } else {
                        &self.provider_model
                    })
                    .show_ui(ui, |ui| {
                        for model in models.iter().filter_map(Value::as_str) {
                            ui.selectable_value(&mut self.provider_model, model.to_string(), model);
                        }
                    });
                if reviewer {
                    ui.checkbox(
                        &mut self.provider_free,
                        "I have confirmed free-only billing for this route",
                    );
                }
                if ui
                    .add_enabled_ui(
                        !self.provider_model.is_empty()
                            && (!reviewer || self.provider_free)
                            && result["discovery"].is_string()
                            && self.pending == 0,
                        |ui| skin::button(ui, Icon::Check, "Use selected model", true),
                    )
                    .inner
                    .clicked()
                {
                    self.send("connection_saved", "/v1/providers/activate", Some(json!({
                        "provider":provider,"model":self.provider_model,"discovery":result["discovery"],
                        "confirm_free":self.provider_free
                    })));
                }
                ui.label(skin::subtle(if cfg!(windows) {
                    "Saved credentials are protected by Windows."
                } else {
                    "This connection lasts until the backend exits."
                }));
            }
            ui.separator();
            let p = self.data("providers");
            for (id, name) in [
                ("gemini", "Gemini"),
                ("openrouter", "OpenRouter"),
                ("freellmapi", "FreeLLMAPI"),
            ] {
                ui.horizontal(|ui| {
                    ui.label(name);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if p[id]["managed"] == true
                            && skin::button(ui, Icon::Link, "Disconnect", false).clicked()
                        {
                            self.mutate(&format!("/v1/providers/{id}/disconnect"), json!({}));
                        }
                        let configured = p[id]["configured"] == true;
                        ui.label(skin::subtle(if configured {
                            "Configured"
                        } else {
                            "Not configured"
                        }));
                    });
                });
            }
            ui.label(skin::subtle("Select a verified model to enable inference."));
        });
    }

    fn settings_workspace(&mut self, ui: &mut Ui) {
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Cube, "Workspace");
            let project = self.data("project");
            row_heading(ui, Icon::Folder, &self.project_name(), "Project");
            ui.add(egui::Label::new(skin::subtle(txt(&project, "project"))).truncate())
                .on_hover_text(txt(&project, "project"));
            ui.separator();
            let vault = txt(&project, "vault");
            row_heading(ui, Icon::Book, "Obsidian vault", file_label(&vault));
            if skin::button(ui, Icon::Arrow, "Open Knowledge", false).clicked() {
                self.navigate(5);
            }
        });
        let previous_motion=self.animate;
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Settings, "Appearance and preferences");
            for (label, detail, glyph, value) in [
                (
                    "Automatic refresh",
                    "Refresh workspace status every four seconds",
                    Icon::Refresh,
                    &mut self.auto_refresh,
                ),
                (
                    "Interface motion",
                    "Animate mascots, scenery and lighting transitions",
                    Icon::Team,
                    &mut self.animate,
                ),
            ] {
                ui.separator();
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 50.0).max(85.0);
                    column(ui, w, |ui| row_heading(ui, glyph, label, detail));
                    skin::switch(ui, value, label);
                });
            }
        });
        if previous_motion!=self.animate {self.save_appearance();}
        skin::card(ui, |ui| {
            skin::card_title(ui, Icon::Monitor, "Runtime");
            skin::status(ui, self.mode().0, self.mode().1);
            self.stats(ui);
            ui.separator();
            self.diagnostics_open |=
                skin::button(ui, Icon::Terminal, "Advanced diagnostics", false).clicked();
        });
    }

    fn account_action(&mut self, id: &str, action: &str, confirmed: bool) {
        self.send("account_action", &format!("/v1/providers/{id}/account"),
            Some(json!({"action":action,"confirmed":confirmed})));
        self.send("providers", "/v1/providers", None);
    }

    fn account_cards(&mut self, ui: &mut Ui) {
        let providers = self.data("providers");
        let live = self.data("project")["mock"] == false;
        for (i, id, sign_in, docs) in [
            (0, "claude", "Sign in with Claude", "https://code.claude.com/docs/en/setup"),
            (1, "codex", "Sign in with ChatGPT", "https://developers.openai.com/codex/cli"),
        ] {
            let account = &providers[id]["account"];
            let state = account["state"].as_str().unwrap_or("checking");
            let busy = account["busy"] == true;
            let label = match state {
                "not_installed" => "Not installed",
                "installing" => "Installing",
                "not_signed_in" => "Not signed in",
                "awaiting_authentication" => "Awaiting authentication",
                "signed_in" => "Signed in",
                "testing_connection" => "Testing connection",
                "connected" => "Connected",
                "authentication_expired" => "Authentication expired",
                "usage_limit_reached" => "Usage limit reached",
                "connection_failed" => "Connection failed",
                "unavailable" => "Available in a live workspace",
                _ => "Checking account",
            };
            ui.separator();
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(43.0, 42.0), Sense::hover());
                skin::sprite(ui.painter(), rect, &self.sprites[i]);
                ui.vertical(|ui| {
                    ui.label(skin::heading(if id == "claude" { "Claude Code" } else { "OpenAI Codex" }, 14.0));
                    skin::status(ui, match state {
                        "connected" | "signed_in" => egui::Color32::from_rgb(119, 210, 157),
                        "connection_failed" | "usage_limit_reached" | "authentication_expired" => egui::Color32::from_rgb(240, 171, 144),
                        _ => egui::Color32::from_rgb(211, 191, 221),
                    }, label);
                });
            });
            if let Some(detail) = account["detail"].as_str() { ui.label(skin::subtle(detail)); }
            if let Some(version) = account["version"].as_str() {
                ui.collapsing(format!("{id} installation · {version}"), |ui| {
                    if let Some(path) = account["path"].as_str() { ui.label(path); }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if busy {
                    if self.animate { ui.spinner(); }
                    if ui.add_enabled(self.pending == 0, egui::Button::new("Cancel")).clicked() {
                        self.account_action(id, "cancel", false);
                    }
                    return;
                }
                if ui.link("Official setup").clicked() { self.ctx.open_url(egui::OpenUrl::new_tab(docs)); }
                ui.add_enabled_ui(live && self.pending == 0, |ui| {
                    if state == "not_installed" {
                        if let Some(method) = account["install_method"].as_str() {
                            if ui.button(method).clicked() {
                                let action = if method == "Install Node.js" { "install_node" } else { "install" };
                                self.account_confirmation = Some((id.into(), action.into()));
                            }
                        }
                    } else if state != "checking" {
                        let signed_in = providers[id]["enabled"] == true;
                        if !signed_in || state == "authentication_expired" {
                            if ui.button(sign_in).clicked() { self.account_action(id, "login", false); }
                            if account["device_auth"] == true && ui.button("Use device code").clicked() {
                                self.account_action(id, "device", false);
                            }
                        }
                        if signed_in {
                            for (label, action) in [("Test connection", "test"), ("Switch account", "switch"), ("Sign out", "logout")] {
                                if ui.button(label).clicked() { self.account_confirmation = Some((id.into(), action.into())); }
                            }
                        }
                    }
                    if ui.button("Refresh").clicked() { self.account_action(id, "probe", false); }
                });
            });
        }
    }

    pub(super) fn account_dialogs(&mut self, ctx: &egui::Context) {
        if self.account_setup_open && self.data("project")["mock"] == false {
            egui::Window::new("Connect your AI accounts")
                .collapsible(false).default_width(520.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(skin::subtle("Use your existing accounts to give My Team access to Claude Code and Codex. You can manage them anytime in Settings."));
                    self.account_cards(ui);
                    if ui.button("Continue to DRZ Collective").clicked() {
                        self.account_setup_open = false;
                        if let Some(file) = &self.account_setup_file {
                            if let Err(error) = std::fs::write(file, b"1") {
                                self.notice = format!("Could not save onboarding preference ({})", error.kind());
                            }
                        }
                    }
                });
        }
        if let Some((id, action)) = self.account_confirmation.clone() {
            let (title, detail) = match action.as_str() {
                "test" => ("Test inference?", "This sends one small request using the selected model and counts toward provider usage."),
                "install" if id == "claude" => ("Install Claude Code?", "Windows Package Manager will install the official Anthropic package and show its progress."),
                "install_node" =>
                    ("Install Node.js?", "Windows Package Manager will install the official Node.js LTS package with npm. Codex installation is a separate step."),
                "install" => ("Install Codex?", "npm will install the official OpenAI CLI for this Windows user and show its progress."),
                "switch" => ("Switch account?", "This signs out the existing CLI account before opening sign-in for another account."),
                _ => ("Sign out?", "This also signs out the official CLI outside DRZ Collective."),
            };
            egui::Window::new(title).collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, 55.0))
                .show(ctx, |ui| {
                    ui.label(detail);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() { self.account_confirmation = None; }
                        if ui.button("Confirm").clicked() {
                            self.account_confirmation = None;
                            self.account_action(&id, &action, true);
                        }
                    });
                });
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.new_task_open {
            let mut open = true;
            egui::Window::new("New task")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .default_width(460.0)
                .resizable(true)
                .show(ctx, |ui| {
                    ui.label(skin::subtle(
                        "Assign a lead or reviewer to a task in this workspace.",
                    ));
                    self.submit(ui);
                });
            self.new_task_open &= open;
        }
        if self.search_open {
            let mut open = true;
            egui::Window::new("Search workspace")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .default_width(415.0)
                .show(ctx, |ui| {
                    let search_field = ui.add(
                        egui::TextEdit::singleline(&mut self.search_input)
                            .hint_text("Search pages, tasks and assets")
                            .desired_width(ui.available_width()),
                    );
                    if self.search_needs_focus {
                        search_field.request_focus();
                        self.search_needs_focus = false;
                    }
                    let needle = self.search_input.trim().to_lowercase();
                    for (idx, icon, name) in PAGES.into_iter().filter(|(_, _, name)| name.to_lowercase().contains(&needle)) {
                        if skin::nav(ui, icon, name, false, true).clicked() {
                            self.navigate(idx);
                            self.search_open = false;
                        }
                    }
                    if !needle.is_empty() {
                        for task in items(&self.data("tasks"))
                            .iter()
                            .filter(|t| txt(t, "prompt").to_lowercase().contains(&needle))
                            .take(4)
                        {
                            let prompt = txt(task, "prompt");
                            if ui
                                .button(prompt.chars().take(52).collect::<String>())
                                .clicked()
                            {
                                self.selected = task["id"].as_i64().unwrap_or_default();
                                self.workflow_tab = 0;
                                self.navigate(2);
                                self.search_open = false;
                            }
                        }
                        for asset in items(&self.data("inventory"))
                            .iter()
                            .filter(|a| txt(a, "path").to_lowercase().contains(&needle))
                            .take(4)
                        {
                            let path = txt(asset, "path");
                            if ui.button(file_label(&path)).clicked() {
                                self.filter = path;
                                self.navigate(6);
                                self.search_open = false;
                            }
                        }
                    }
                });
            self.search_open &= open;
        }
        if self.diagnostics_open {
            let mut open = true;
            egui::Window::new("Advanced diagnostics")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .default_width(560.0)
                .default_height(440.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::both().show(ui, |ui| {
                        for (title, key) in [
                            ("Provider status", "providers"),
                            ("Request usage", "usage"),
                            ("Project configuration", "project"),
                            ("Last action", "last_action"),
                        ] {
                            ui.collapsing(title, |ui| {
                                ui.monospace(pretty(&self.data(key)));
                            });
                        }
                        if !self.tool_result.is_empty() {
                            ui.collapsing("Tool output", |ui| {
                                ui.monospace(&self.tool_result);
                            });
                        }
                        if self.selected != 0 {
                            ui.collapsing("Selected task response", |ui| {
                                if let Some(task) = items(&self.data("tasks"))
                                    .into_iter()
                                    .find(|task| task["id"].as_i64() == Some(self.selected))
                                {
                                    ui.monospace(txt(&task, "result"));
                                }
                            });
                        }
                        ui.collapsing("Import workflow JSON", |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut self.plan_source)
                                    .code_editor()
                                    .desired_width(490.0)
                                    .desired_rows(7)
                                    .hint_text("Paste a workflow"),
                            );
                            if skin::button(ui, Icon::Layers, "Open in plan builder", false)
                                .clicked()
                            {
                                match serde_json::from_str(&self.plan_source) {
                                    Ok(plan) => {
                                        self.plan = plan;
                                        self.workflow_tab = 1;
                                        self.navigate(2);
                                        self.diagnostics_open = false;
                                    }
                                    Err(error) => {
                                        self.notice = format!("Could not read workflow: {error}")
                                    }
                                }
                            }
                        });
                    });
                });
            self.diagnostics_open &= open;
        }
    }
}
