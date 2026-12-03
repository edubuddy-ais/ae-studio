//! The office only reads roster and task snapshots. Rendering never dispatches work.
use super::*;
use egui::{Align2, Sense, Ui};
const FLOORS: [&str; 6] = [
    "Director & conference",
    "Research & QA",
    "Art, animation & VFX",
    "Game design & audio",
    "Engineering",
    "Reception & lounge",
];
pub(super) const FAMILIES: [&str; 9] = [
    "claude",
    "codex",
    "gemini",
    "chatgpt",
    "deepseek",
    "grok",
    "astra",
    "sol",
    "elevenlabs",
];
const FEET: [f32; 6] = [94., 159., 226., 291., 348., 421.];
const ELEVATOR_X: f32 = 725.;
const LANDING_X: f32 = 680.;
const LABEL_Y: [f32; 6] = [38., 114., 179., 246., 310., 369.];
const ART: [&[u8]; 9] = [
    include_bytes!("desktop_assets/employee-claude.png"),
    include_bytes!("desktop_assets/employee-codex.png"),
    include_bytes!("desktop_assets/employee-gemini.png"),
    include_bytes!("desktop_assets/employee-chatgpt.png"),
    include_bytes!("desktop_assets/employee-deepseek.png"),
    include_bytes!("desktop_assets/employee-grok.png"),
    include_bytes!("desktop_assets/employee-astra.png"),
    include_bytes!("desktop_assets/employee-sol.png"),
    include_bytes!("desktop_assets/employee-elevenlabs.png"),
];
fn load(ctx: &egui::Context, name: &str, bytes: &[u8]) -> egui::TextureHandle {
    let im = image::load_from_memory(bytes)
        .expect("bundled pixel artwork")
        .into_rgba8();
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], &im),
        egui::TextureOptions::NEAREST,
    )
}
pub(super) struct Office {
    scene: egui::TextureHandle,
    sunset_scene: egui::TextureHandle,
    atlases: Vec<egui::TextureHandle>,
    pub selected: String,
    pub families: HashMap<String, usize>,
    zoom: f32,
    pan: Vec2,
    floor: Option<usize>,
    pub(super) follow: bool,
    bubbles: bool,
    positions: HashMap<String, Pos2>,
    elevator: Option<String>,
    poses: HashMap<String, (usize, f64)>,
    observed: HashMap<String, (i64, String, Instant)>,
}
impl Office {
    pub fn new(ctx: &egui::Context) -> Self {
        Self {
            scene: load(
                ctx,
                "company-office",
                include_bytes!("desktop_assets/company-office.jpg"),
            ),
            sunset_scene:load(ctx,"office-sunset",include_bytes!("desktop_assets/office-sunset.jpg")),
            atlases: ART
                .iter()
                .enumerate()
                .map(|(i, b)| load(ctx, &format!("employee-{i}"), b))
                .collect(),
            selected: String::new(),
            families: HashMap::new(),
            zoom: 1.,
            pan: Vec2::ZERO,
            floor: None,
            follow: false,
            bubbles: false,
            positions: HashMap::new(),
            elevator: None,
            poses: HashMap::new(),
            observed: HashMap::new(),
        }
    }
    pub fn portrait(&self, p: &egui::Painter, r: Rect, id: &str, state: usize, frame: usize) {
        let (family, _, _) = desk(id);
        let uv = Rect::from_min_max(
            egui::pos2(frame as f32 / 4., state as f32 / 21.),
            egui::pos2((frame + 1) as f32 / 4., (state + 1) as f32 / 21.),
        );
        p.image(
            self.atlases[self.families.get(id).copied().unwrap_or(family)].id(),
            r,
            uv,
            Color32::WHITE,
        );
    }
}
// family, department floor, activity pose
fn desk(id: &str) -> (usize, usize, usize) {
    match id {
        "claude" => (0, 2, 13),
        "codex" => (1, 4, 8),
        "gemini" => (2, 3, 12),
        "artist" => (6, 2, 12),
        "sfx-designer" => (8, 3, 16),
        "vfx-designer" => (6, 2, 15),
        "technical-artist" => (6, 2, 13),
        "creative-director" => (6, 0, 10),
        "release-manager" => (3, 0, 10),
        "researcher" => (4, 1, 11),
        "qa-engineer" => (7, 1, 17),
        "performance-engineer" | "security-engineer" => (5, 4, 11),
        "freellmapi-light" => (7, 5, 11),
        id if TESTERS.contains(&id) => (7, 1, 17),
        id if id.ends_with("-designer") => (7, 3, 10),
        _ => (3, 5, 10),
    }
}
pub(super) fn department(id: &str) -> &'static str {
    FLOORS[desk(id).1]
}

fn recent<'a>(tasks: &'a [Value], id: &str) -> Option<&'a Value> {
    tasks.iter().filter(|t| t["agent"] == id).max_by_key(|t| {
        (
            matches!(t["status"].as_str(), Some("running" | "external_running")),
            t["id"].as_i64(),
        )
    })
}
impl Studio {
    pub(super) fn office_page(&mut self, ui: &mut Ui) {
        skin::page_title(
            ui,
            Icon::Cube,
            "Company",
            "Explore your studio and inspect employee activity",
        );
        let rows = |key: &str| {
            self.cache
                .get(key)
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[])
        };
        let roster = rows("agents");
        let tasks = rows("tasks");
        let live = self.data("project")["mock"] == false
            && self
                .office_sync
                .is_some_and(|t| t.elapsed() < Duration::from_secs(12));
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("office-floor")
                .selected_text(self.office.floor.map(|f| FLOORS[f]).unwrap_or("All floors"))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut self.office.floor, None, "All floors")
                        .clicked()
                    {
                        self.office.pan = Vec2::ZERO;
                        self.office.follow = false;
                    }
                    for (i, label) in FLOORS.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.office.floor, Some(i), *label)
                            .clicked()
                        {
                            self.office.pan = Vec2::ZERO;
                            self.office.follow = false;
                        }
                    }
                });
            ui.add(egui::Slider::new(&mut self.office.zoom, 1.0..=2.8).text("Zoom"));
            ui.checkbox(&mut self.animate, "Motion");
            ui.checkbox(&mut self.office.follow, "Follow employee");
            ui.checkbox(&mut self.office.bubbles, "Messages");
            if ui.button("Fit building").clicked() {
                self.office.zoom = 1.;
                self.office.pan = Vec2::ZERO;
                self.office.floor = None;
                self.office.follow = false;
            }
            if ui.button("Fullscreen").clicked() {
                let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
        });
        let w = ui.available_width();
        let h = (w * 456. / 800.).clamp(275., 555.);
        let (view, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::drag());
        let scale = (w / 800.).min(h / 456.)
            * self.office.zoom
            * if self.office.floor.is_some() {
                1.65
            } else {
                1.
            };
        let p = ui.painter_at(view);
        p.rect_filled(view, 6, Color32::from_rgb(18, 20, 42));
        if response.dragged() {
            self.office.follow = false;
            self.office.pan += response.drag_delta();
        }
        let mut slots = [0usize; 6];
        let mut landings = [0usize; 6];
        if self
            .office
            .elevator
            .as_ref()
            .is_some_and(|owner| !roster.iter().any(|a| a["id"] == *owner))
        {
            self.office.elevator = None;
        }
        let mut totals = [0usize; 6];
        for a in roster {
            totals[desk(&txt(a, "id")).1] += 1;
        }
        let mut seats = Vec::new();
        let time = ui.input(|i| i.time);
        let step = ui.input(|i| i.stable_dt.min(0.05)) * 145.;
        let meeting_count = roster
            .iter()
            .filter(|a| {
                live && recent(tasks, a["id"].as_str().unwrap_or(""))
                    .is_some_and(|t| t["status"] == "running" && t["phase"] == "planning")
            })
            .count();
        let mut meeting_slot = 0;
        let mut moving = false;
        for a in roster {
            let id = txt(a, "id");
            let (_, floor, work_pose) = desk(&id);
            let slot = slots[floor];
            slots[floor] += 1;
            let span = 530. / totals[floor].max(1) as f32;
            let task = recent(tasks, &id);
            let status = task.and_then(|t| t["status"].as_str());
            let working = live && matches!(status, Some("running" | "external_running"));
            let dest = 114. + (slot as f32 + 0.5) * span + if working { 7. } else { -7. };
            let home = egui::pos2(dest, FEET[floor]);
            let meeting = working && task.is_some_and(|t| t["phase"] == "planning");
            let goal = if meeting {
                meeting_slot += 1;
                egui::pos2(
                    240. + 340. * meeting_slot as f32 / (meeting_count + 1) as f32,
                    FEET[0],
                )
            } else {
                home
            };
            let pos = self.office.positions.entry(id.clone()).or_insert(home);
            let in_elevator = self.office.elevator.as_deref() == Some(&id);
            let waypoint = if in_elevator {
                if pos.x < ELEVATOR_X && pos.y != goal.y {
                    egui::pos2(ELEVATOR_X, pos.y)
                } else if pos.y != goal.y {
                    egui::pos2(ELEVATOR_X, goal.y)
                } else if pos.x > LANDING_X {
                    egui::pos2(LANDING_X, goal.y)
                } else {
                    self.office.elevator = None;
                    goal
                }
            } else if pos.y != goal.y {
                let floor_here = FEET.iter().position(|height| *height == pos.y);
                let queue_slot = floor_here.map_or(0, |floor_index| {
                    let slot = landings[floor_index];
                    landings[floor_index] += 1;
                    slot
                });
                // Reserve a separate landing spot for each employee on this
                // floor. Only the first can enter the shared lift.
                let landing = egui::pos2(LANDING_X - 32. * queue_slot as f32, pos.y);
                if pos.distance(landing) > 0.1 {
                    landing
                } else if queue_slot == 0 && self.office.elevator.is_none() {
                    self.office.elevator = Some(id.clone());
                    egui::pos2(ELEVATOR_X, pos.y)
                } else {
                    landing
                }
            } else {
                goal
            };
            let delta = waypoint - *pos;
            if !self.animate {
                *pos = goal;
                self.office.elevator = None;
            } else if delta.length() <= step {
                *pos = waypoint;
            } else {
                *pos += delta.normalized() * step;
                moving = true;
            }
            let recent_finish = if live {
                task.and_then(|t| t["id"].as_i64()).is_some_and(|task_id| {
                    let current = status.unwrap_or("");
                    let record = self.office.observed.entry(id.clone()).or_insert((
                        task_id,
                        current.to_owned(),
                        Instant::now() - Duration::from_secs(5),
                    ));
                    if record.0 != task_id || record.1 != current {
                        *record = (task_id, current.to_owned(), Instant::now());
                    }
                    current == "completed" && record.2.elapsed() < Duration::from_secs(3)
                })
            } else {
                false
            };
            let pose = if self.animate && delta.length() > 1. {
                if delta.y < 0. {
                    4
                } else if delta.y > 0. {
                    5
                } else if delta.x > 0. {
                    3
                } else {
                    2
                }
            } else if meeting {
                9
            } else if working && status == Some("external_running") {
                work_pose
            } else if working {
                match task.and_then(|t| t["prompt"].as_str()) {
                    Some(prompt) if id == "claude" && prompt.contains("AE_BLENDER_RECIPE") => 13,
                    Some(prompt) if id == "artist" && prompt.contains("procedural icon art") => 12,
                    _ if id == "researcher" => 11,
                    _ => 10,
                }
            } else if recent_finish {
                18
            } else if live && status == Some("failed") {
                19
            } else {
                0
            };
            let phase = self.office.poses.entry(id.clone()).or_insert((pose, time));
            if phase.0 != pose {
                *phase = (pose, time);
            }
            let speed = if (2..=5).contains(&pose) { 9. } else { 5. };
            let frame = if self.animate {
                ((time - phase.1) * speed) as usize % 4
            } else {
                0
            };
            seats.push((id, pos.x, pos.y, pose, frame));
        }
        seats.sort_by(|a, b| a.2.total_cmp(&b.2));
        let mut focus = egui::pos2(
            400.,
            self.office
                .floor
                .map(|i| 84. + 64. * i as f32)
                .unwrap_or(228.),
        );
        if self.office.follow {
            if let Some((_, x, y, _, _)) = seats.iter().find(|s| s.0 == self.office.selected) {
                focus = egui::pos2(*x, *y);
                self.office.pan = Vec2::ZERO;
            }
        }
        self.office.pan = self.office.pan.clamp(
            Vec2::new(-350., -210.) * scale,
            Vec2::new(350., 210.) * scale,
        );
        let origin = view.center() - focus.to_vec2() * scale + self.office.pan;
        let point = |x, y| origin + Vec2::new(x, y) * scale;
        p.image(
            self.office.sunset_scene.id(),
            Rect::from_min_max(origin, point(800., 456.)),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
            Color32::WHITE,
        );
        if self.evening > 0.0 {
            p.image(self.office.scene.id(),Rect::from_min_max(origin,point(800.,456.)),
                Rect::from_min_max(Pos2::ZERO,egui::pos2(1.,1.)),Color32::from_white_alpha((self.evening*255.0) as u8));
        }
        if self.evening > 0.01 {
            let alpha = (self.evening * 245.) as u8;
            p.circle_filled(point(671.,24.),13.*scale,Color32::from_rgba_unmultiplied(247,221,250,alpha));
            p.circle_filled(point(668.,21.),3.*scale,Color32::from_rgba_unmultiplied(210,176,225,alpha));
            p.circle_filled(point(675.,28.),2.*scale,Color32::from_rgba_unmultiplied(217,187,230,alpha));
        }
        p.text(
            point(53., 17.),
            Align2::LEFT_CENTER,
            "DRZ   /   COLLECTIVE",
            skin::font(15. * scale, true),
            Color32::WHITE,
        );
        for (idx, label) in FLOORS.iter().enumerate() {
            let anchor = point(53., LABEL_Y[idx]);
            let sign = Rect::from_min_size(anchor, Vec2::new(131., 14.) * scale);
            if !sign.intersects(view) {
                continue;
            }
            let selected = self.office.floor == Some(idx);
            let response = ui
                .interact(sign.intersect(view), ui.id().with(("floor-sign", idx)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(*label);
            let highlighted = selected || response.hovered();
            let accent = if highlighted {
                Color32::from_rgb(248, 165, 225)
            } else {
                Color32::from_rgb(145, 142, 220)
            };
            p.rect_filled(
                sign.translate(Vec2::new(0., 2. * scale)),
                2,
                Color32::from_black_alpha(120),
            );
            p.rect_filled(sign, 2, Color32::from_rgb(34, 29, 55));
            p.rect_stroke(sign, 2, Stroke::new(scale * 0.65, accent), egui::StrokeKind::Inside);
            p.circle_filled(anchor + Vec2::new(6., 7.) * scale, 1.6 * scale, accent);
            p.text(
                anchor + Vec2::new(11., 7.) * scale,
                Align2::LEFT_CENTER,
                *label,
                skin::font(9. * scale, true),
                Color32::from_rgb(227, 223, 251),
            );
            if response.clicked() {
                self.office.floor = if selected { None } else { Some(idx) };
                self.office.pan = Vec2::ZERO;
                self.office.follow = false;
            }
        }
        // Equipment sits between the building backdrop and characters.
        if let Some(cab) = self
            .office
            .elevator
            .as_ref()
            .and_then(|id| self.office.positions.get(id))
        {
            if cab.x == ELEVATOR_X {
                p.rect_filled(
                    Rect::from_min_max(point(709., cab.y - 29.), point(743., cab.y + 15.)),
                    2,
                    Color32::from_rgb(58, 57, 79),
                );
                p.line_segment(
                    [point(711., cab.y - 28.), point(741., cab.y - 28.)],
                    Stroke::new(scale, skin::BLUE),
                );
            }
        }
        for (id, x, y, pose, frame) in seats {
            if matches!(pose, 8 | 12..=17) {
                let size = if frame % 2 == 0 { 6. } else { 9. };
                p.rect_filled(
                    Rect::from_min_max(point(x - 10., y - 18.), point(x - 10. + size, y - 16.)),
                    1,
                    skin::BLUE,
                );
            }
            let rect = Rect::from_center_size(point(x, y), Vec2::splat(37. * scale));
            if !view.intersects(rect) {
                continue;
            }
            if id == self.office.selected {
                p.rect_stroke(
                    rect,
                    3,
                    Stroke::new(1.0_f32, skin::BLUE),
                    egui::StrokeKind::Inside,
                );
            }
            self.office.portrait(&p, rect, &id, pose, frame);
            if self.office.bubbles && id == self.office.selected && live {
                if let Some(result) = tasks
                    .iter()
                    .find(|t| t["agent"] == id)
                    .filter(|t| t["status"] == "completed")
                    .and_then(|t| t["result"].as_str())
                    .filter(|s| !s.trim_start().starts_with(['{', '[']))
                {
                    let snippet = result
                        .lines()
                        .find(|s| !s.trim().is_empty() && !s.starts_with("AE_"))
                        .unwrap_or("")
                        .chars()
                        .take(45)
                        .collect::<String>();
                    if !snippet.is_empty() {
                        let position = rect.center_top() - Vec2::new(0., 6.);
                        let galley = p.layout_no_wrap(snippet, skin::font(12., false), skin::TEXT);
                        let bounds =
                            egui::Align2::CENTER_BOTTOM.anchor_size(position, galley.size());
                        p.rect_filled(bounds.expand(4.), 4, Color32::from_rgb(33, 32, 57));
                        p.galley(bounds.min, galley, skin::TEXT);
                    }
                }
            }
            if ui
                .interact(
                    rect.intersect(view),
                    ui.id().with(("employee", &id)),
                    Sense::click(),
                )
                .on_hover_text(agent_label(&id))
                .clicked()
            {
                self.office.selected = id;
            }
        }
        p.rect_stroke(view, 6, Stroke::new(1.0_f32, Color32::from_white_alpha(48)), egui::StrokeKind::Inside);
        if self.animate
            && ui.is_rect_visible(view)
            && !ui.input(|i| i.viewport().minimized.unwrap_or(false))
        {
            ui.ctx()
                .request_repaint_after(Duration::from_millis(if moving { 17 } else { 100 }));
        }
        ui.collapsing("Recent activity", |ui| {
            for t in tasks.iter().take(8) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(skin::heading(
                        agent_label(t["agent"].as_str().unwrap_or("")),
                        13.,
                    ));
                    ui.label(status_label(t["status"].as_str().unwrap_or("")));
                    ui.label(skin::subtle(
                        t["prompt"]
                            .as_str()
                            .unwrap_or("")
                            .chars()
                            .take(95)
                            .collect::<String>(),
                    ));
                });
            }
            if tasks.is_empty() {
                ui.label("No assignments yet");
            }
        });
        if !live {
            ui.label(skin::subtle(
                "Live employee activity requires a current workspace connection.",
            ));
        }
        egui::ComboBox::from_id_salt("office-employee")
            .selected_text(if self.office.selected.is_empty() {
                "Inspect an employee"
            } else {
                agent_label(&self.office.selected)
            })
            .show_ui(ui, |ui| {
                for a in roster {
                    let id = txt(a, "id");
                    ui.selectable_value(
                        &mut self.office.selected,
                        id.clone(),
                        a["name"].as_str().unwrap_or(agent_label(&id)),
                    );
                }
            });
        if let Some(a) = roster.iter().find(|a| a["id"] == self.office.selected) {
            skin::card(ui, |ui| {
                ui.label(skin::heading(
                    a["name"]
                        .as_str()
                        .unwrap_or(agent_label(&self.office.selected)),
                    17.,
                ));
                ui.label(skin::subtle(format!(
                    "{} · {}",
                    department(&self.office.selected),
                    agent_label(a["route"].as_str().unwrap_or(""))
                )));
                ui.label(
                    a["description"]
                        .as_str()
                        .or(a["instructions"].as_str())
                        .unwrap_or(""),
                );
                let mut count = 0;
                for task in tasks
                    .iter()
                    .filter(|t| t["agent"] == self.office.selected)
                    .take(8)
                {
                    count += 1;
                    ui.collapsing(
                        format!(
                            "#{}  {} · {}",
                            task["id"],
                            status_label(task["status"].as_str().unwrap_or("")),
                            task["prompt"]
                                .as_str()
                                .unwrap_or("")
                                .chars()
                                .take(80)
                                .collect::<String>()
                        ),
                        |ui| {
                            ui.label(task["prompt"].as_str().unwrap_or(""));
                            if let Some(s) = task["result"].as_str() {
                                pages::result_text(ui, s);
                            }
                        },
                    );
                }
                if count == 0 {
                    ui.label(skin::subtle("No recent assignments"));
                }
            });
        }
    }
}


#[cfg(test)]
#[test]
fn office_roles_have_bundled_portraits() {
    for id in TESTERS.iter().copied().chain(["technical-artist", "qa-engineer"]) {
        assert!(desk(id).0 < ART.len(), "{id}");
    }
}
