use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontFamily, FontId, Layout, Mesh, Pos2,
    Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2,
    WidgetInfo, WidgetType,
};
use std::sync::Arc;

pub const TEXT: Color32 = Color32::from_gray(244);
pub const MUTED: Color32 = Color32::from_rgb(223,203,223);
pub const LINE: Color32 = Color32::from_rgb(63,63,97);
pub const GREEN: Color32 = Color32::from_rgb(132, 212, 152);
pub const AMBER: Color32 = Color32::from_rgb(231, 197, 132);
pub const RED: Color32 = Color32::from_rgb(241, 147, 147);
pub const BLUE: Color32 = Color32::from_rgb(154, 191, 240);

#[derive(Clone, Copy)]
pub enum Icon {
    Home,
    Team,
    Layers,
    Cube,
    Game,
    Brain,
    Folder,
    Settings,
    Plus,
    Paperclip,
    Sparkle,
    Chevron,
    Send,
    Close,
    Play,
    Arrow,
    Refresh,
    Activity,
    Check,
    Shield,
    Key,
    Link,
    Monitor,
    Image,
    Search,
    Terminal,
    Book,
    Code,
    Sound,
    Clock,
}

pub fn configure(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            "jakarta",
            include_bytes!("desktop_assets/PlusJakartaSans-Regular.ttf").as_slice(),
        ),
        (
            "jakarta-medium",
            include_bytes!("desktop_assets/PlusJakartaSans-Medium.ttf").as_slice(),
        ),
        (
            "jakarta-semibold",
            include_bytes!("desktop_assets/PlusJakartaSans-Semibold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "jakarta".into());
    for name in ["jakarta-medium", "jakarta-semibold"] {
        let mut family = vec![name.into()];
        family.extend(fonts.families[&FontFamily::Proportional].iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    let v = &mut style.visuals;
    *v = egui::Visuals::dark();
    v.panel_fill = Color32::from_gray(13);
    v.window_fill = Color32::from_rgb(28,32,52);
    v.window_stroke = Stroke::new(1.0_f32, Color32::from_gray(82));
    v.window_corner_radius = 14.into();
    v.menu_corner_radius = 9.into();
    v.extreme_bg_color = Color32::from_rgb(17,20,37);
    v.faint_bg_color = Color32::from_gray(26);
    v.code_bg_color = Color32::from_gray(17);
    v.override_text_color = Some(TEXT);
    v.text_cursor.stroke = Stroke::new(1.3_f32, TEXT);
    v.selection.bg_fill = Color32::from_rgb(76,65,134);
    v.selection.stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.bg_fill = Color32::from_gray(24);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    for (widget, fill, border, text) in [
        (&mut v.widgets.inactive, 35, 66, 220),
        (&mut v.widgets.hovered, 53, 130, 251),
        (&mut v.widgets.active, 69, 190, 255),
        (&mut v.widgets.open, 46, 125, 247),
    ] {
        widget.bg_fill = Color32::from_rgb(fill,fill+1,fill+22);
        widget.weak_bg_fill = widget.bg_fill;
        widget.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(border));
        widget.fg_stroke = Stroke::new(1.2_f32, Color32::from_gray(text));
        widget.corner_radius = 7.into();
        widget.expansion = 0.0;
    }
    style.spacing.item_spacing = Vec2::new(9.0, 9.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 30.0);
    style.spacing.window_margin = 16.into();
    style.animation_time = 0.12;
    for (role, font) in [
        (egui::TextStyle::Heading, font(21.0, true)),
        (egui::TextStyle::Body, FontId::proportional(13.0)),
        (egui::TextStyle::Button, font(13.0, false)),
        (egui::TextStyle::Small, FontId::proportional(11.5)),
    ] {
        style.text_styles.insert(role, font);
    }
    ctx.set_style(style);
}

pub fn font(size: f32, bold: bool) -> FontId {
    FontId::new(
        size,
        FontFamily::Name(if bold { "jakarta-semibold" } else { "jakarta-medium" }.into()),
    )
}

pub fn heading(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(font(size, true)).color(TEXT)
}

pub fn subtle(text: impl Into<String>) -> RichText {
    RichText::new(text).size(12.0).color(MUTED)
}

pub fn line(p: &egui::Painter, a: Pos2, b: Pos2, color: Color32) {
    p.line_segment([a, b], Stroke::new(1.0_f32, color));
}

pub fn gradient(rect: Rect, radius: f32, color: impl Fn(Pos2) -> Color32) -> Mesh {
    let r = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color(rect.center()));
    for (corner, angle) in [
        (rect.right_bottom() + Vec2::splat(-r), 0.0),
        (rect.left_bottom() + Vec2::new(r, -r), 90.0),
        (rect.left_top() + Vec2::splat(r), 180.0),
        (rect.right_top() + Vec2::new(-r, r), 270.0),
    ] {
        for n in 0..=6 {
            let t = (angle + 90.0 * n as f32 / 6.0).to_radians();
            let p = corner + Vec2::angled(t) * r;
            mesh.colored_vertex(p, color(p));
        }
    }
    for idx in 1..mesh.vertices.len() as u32 {
        mesh.add_triangle(
            0,
            idx,
            if idx as usize + 1 == mesh.vertices.len() {
                1
            } else {
                idx + 1
            },
        );
    }
    mesh
}

fn panel_shapes(base: Color32, rect: Rect, radius: u8, level: f32, outline: u8) -> Shape {
    let tint = |strength: f32| {
        Color32::from_rgb(
            (base.r() as f32 + strength * 1.24).clamp(0., 255.) as u8,
            (base.g() as f32 + strength * 0.74).clamp(0., 255.) as u8,
            (base.b() as f32 + strength * 1.40).clamp(0., 255.) as u8,
        )
    };
    let surface = gradient(rect, radius as f32, |at| {
        let x = ((at.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let y = ((at.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        tint(level + 14.0 * (1.0 - y) + 8.0 * (1.0 - x) - 7.0)
    });
    let corner = CornerRadius::same(radius);
    Shape::Vec(vec![
        Shape::rect_filled(rect.translate(Vec2::new(0., 4.)), corner, Color32::from_black_alpha(45)),
        Shape::mesh(surface),
        Shape::rect_stroke(rect, corner, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(
            220, 177, 236, outline.saturating_sub(12))), StrokeKind::Inside),
        Shape::line_segment(
            [rect.left_top() + Vec2::new(radius as f32, 1.), rect.right_top() + Vec2::new(-(radius as f32), 1.)],
            Stroke::new(1.0_f32, Color32::from_white_alpha(22)),
        ),
    ])
}

pub fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    let paint = ui.painter().add(Shape::Noop);
    let mut frame = egui::Frame::new().inner_margin(14).begin(ui);
    frame.content_ui.set_width((width - 28.0).max(1.0));
    let value = contents(&mut frame.content_ui);
    let rect = frame.end(ui).rect;
    if ui.is_rect_visible(rect) {
        ui.painter().set(paint, panel_shapes(ui.visuals().window_fill, rect, 12, 2.0, 57));
    }
    value
}

pub fn card_title(ui: &mut Ui, glyph: Icon, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
        ui.painter().add(panel_shapes(ui.visuals().window_fill, r, 7, 18., 80));
        icon(ui.painter(), r.shrink(6.), glyph, Color32::from_rgb(240,203,255));
        ui.label(heading(label, 16.0));
    });
}

pub fn page_title(ui: &mut Ui, glyph: Icon, title: &str, description: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(39.0), Sense::hover());
        ui.painter().add(panel_shapes(ui.visuals().window_fill, r, 9, 15.0, 78));
        icon(ui.painter(), r.shrink(9.0), glyph, TEXT);
        ui.vertical(|ui| {
            ui.label(heading(title, 31.0));
            ui.label(subtle(description));
        });
    });
    ui.add_space(7.0);
}

pub fn empty(ui: &mut Ui, glyph: Icon, title: &str, detail: &str, min_height: f32) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), min_height),
        Layout::top_down(Align::Center),
        |ui| {
            ui.add_space((min_height - 66.0).max(0.0) * 0.4);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
            icon(ui.painter(), r, glyph, MUTED);
            ui.label(RichText::new(title).font(font(13.0, false)));
            if !detail.is_empty() {
                ui.label(subtle(detail));
            }
        },
    );
}

pub fn button(ui: &mut Ui, glyph: Icon, label: &str, primary: bool) -> Response {
    let width = ui.fonts(|f| {
        f.layout_no_wrap(label.into(), font(12.5, false), TEXT)
            .size()
            .x
    }) + 45.0;
    painted_button(ui, glyph, label, Vec2::new(width, 36.0), primary, false)
}

pub fn nav(ui: &mut Ui, glyph: Icon, label: &str, selected: bool, expanded: bool) -> Response {
    let response = painted_button(
        ui,
        glyph,
        label,
        Vec2::new(ui.available_width(), 43.0),
        selected,
        true,
    );
    if expanded {
        response
    } else {
        response.on_hover_text(label)
    }
}

fn painted_button(
    ui: &mut Ui,
    glyph: Icon,
    label: &str,
    size: Vec2,
    primary: bool,
    nav: bool,
) -> Response {
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    let hovered = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        0.14,
    );
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        let show_label = !nav || r.width() >= 85.0;
        let level = hovered * 16.0;
        if primary && nav {
            p.add(gradient(r, 9.0, |p| {
                let y = (p.y - r.top()) / r.height();
                let x = (p.x - r.left()) / r.width();
                let l=(12.0*y+20.0*(1.0-x)+level) as u8;
                Color32::from_rgb(77+l,48+l,99+l)

            }));
            p.rect_stroke(
                r,
                9,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(231,184,244,119)),
                StrokeKind::Inside,
            );
            p.rect_filled(Rect::from_min_size(r.left_top()+Vec2::new(0.,11.),
                Vec2::new(3.,r.height()-22.)),1.,Color32::from_rgb(235,181,250));
            if show_label {
                let light = Pos2::new(r.right()-15.,r.center().y);
                p.circle_filled(light,6.,Color32::from_rgba_unmultiplied(234,156,255,28));
                p.circle_filled(light,2.,Color32::from_rgb(242,193,250));
            }
        } else if primary {
            p.add(gradient(r, 8.0, |p| {
                let y = (p.y - r.top()) / r.height();
                let x = (p.x - r.left()) / r.width();
                { let l=(22.0*(1.0-y)+10.0*x+6.0*hovered)as u8; Color32::from_rgb(196+l,147+l,202+l) }
            }));
            p.rect_stroke(
                r,
                8,
                Stroke::new(1.0_f32, Color32::from_gray(222)),
                StrokeKind::Inside,
            );
        } else if !nav || hovered > 0.01 {
            p.add(panel_shapes(
                ui.visuals().window_fill, r,
                8,
                level,
                if nav {
                    (30.0 + level) as u8
                } else {
                    (60.0 + level) as u8
                },
            ));
        }
        let fg = if primary && !nav {
            Color32::from_gray(23)
        } else {
            TEXT
        };
        let icon_size = if nav { 21.0 } else { 15.0 };
        let center = if !show_label || label.is_empty() {
            r.center()
        } else {
            Pos2::new(r.left() + if nav { 23.0 } else { 17.0 }, r.center().y)
        };
        icon(
            p,
            Rect::from_center_size(center, Vec2::splat(icon_size)),
            glyph,
            fg,
        );
        if show_label && !label.is_empty() {
            p.text(
                Pos2::new(r.left() + if nav { 43.0 } else { 31.0 }, r.center().y),
                Align2::LEFT_CENTER,
                label,
                font(if nav { 13.0 } else { 12.5 }, primary),
                fg,
            );
        }
        focus_ring(p, r, &response);
    }
    response
}

pub fn tile(ui: &mut Ui, glyph: Icon, title: &str, detail: &str, height: f32) -> Response {
    let (r, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), title));
    let hover = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered() || response.has_focus(),
        0.14,
    );
    if ui.is_rect_visible(r) {
        let p = ui.painter();
        p.add(panel_shapes(
            ui.visuals().window_fill, r,
            9,
            9.0 + hover * 16.0,
            (68.0 + hover * 37.0) as u8,
        ));
        icon(
            p,
            Rect::from_min_size(r.min + Vec2::new(12.0, 10.0), Vec2::splat(20.0)),
            glyph,
            TEXT,
        );
        p.text(
            r.min + Vec2::new(12.0, 36.0),
            Align2::LEFT_TOP,
            title,
            font(13.0, false),
            TEXT,
        );
        if r.width() >= 117.0 {
            p.text(
                r.min + Vec2::new(12.0, 55.0),
                Align2::LEFT_TOP,
                detail,
                FontId::proportional(11.0),
                MUTED,
            );
        }
        focus_ring(p, r, &response);
    }
    response
}

pub fn status(ui: &mut Ui, color: Color32, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.0, color);
        ui.label(RichText::new(label).size(12.0).color(color));
    });
}

pub fn meter(ui: &mut Ui, fraction: f32, height: f32) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter()
        .rect_filled(r, height / 2.0, Color32::from_gray(45));
    if fraction > 0.0 {
        let fill = Rect::from_min_size(
            r.min,
            Vec2::new((r.width() * fraction.clamp(0.0, 1.0)).max(height), height),
        );
        ui.painter().add(gradient(fill, height / 2.0, |p| {
            Color32::from_gray(if p.y < r.center().y { 240 } else { 113 })
        }));
    }
}

pub fn switch(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let (r, mut response) = ui.allocate_exact_size(Vec2::new(37.0, 25.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *value, label));
    let time = ui.ctx().animate_bool_with_time(response.id, *value, 0.14);
    ui.painter().rect(
        r,
        11,
        Color32::from_gray((29.0 + 61.0 * time) as u8),
        Stroke::new(
            1.0_f32,
            Color32::from_gray(if response.hovered() { 166 } else { 85 }),
        ),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        Pos2::new(r.left() + 10.0 + 17.0 * time, r.center().y),
        7.3,
        TEXT,
    );
    focus_ring(ui.painter(), r, &response);
    response
}

fn focus_ring(p: &egui::Painter, rect: Rect, response: &Response) {
    if response.has_focus() {
        p.rect_stroke(
            rect.shrink(1.0),
            8,
            Stroke::new(1.4_f32, TEXT),
            StrokeKind::Inside,
        );
    }
}

pub fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(48 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().ok()?.into_rgba8();
    let pixels = egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    );
    Some(ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR))
}

pub fn cover(p: &egui::Painter, rect: Rect, radius: f32, texture: &TextureHandle) {
    cover_blend(p, rect, radius, texture, 1.0);
}

pub fn cover_blend(p: &egui::Painter, rect: Rect, radius: f32, texture: &TextureHandle, opacity: f32) {
    let aspect = rect.width() / rect.height();
    let image_aspect = texture.aspect_ratio();
    let w = (aspect / image_aspect).min(1.0);
    let h = (image_aspect / aspect).min(1.0);
    let mut mesh = gradient(rect, radius, |_| Color32::from_white_alpha((255.0 * opacity) as u8));
    mesh.texture_id = texture.id();
    for vertex in &mut mesh.vertices {
        let t = (vertex.pos - rect.min) / rect.size();
        vertex.uv = Pos2::new((1.0 - w) * 0.5 + w * t.x, (1.0 - h) * 0.5 + h * t.y);
    }
    p.add(mesh);
}

pub fn metal_texture(ctx: &egui::Context) -> TextureHandle {
    let [w, h] = [512, 320];
    let mut pixels = Vec::with_capacity(w * h);
    for yi in 0..h {
        for xi in 0..w {
            let x = xi as f32 / w as f32;
            let y = yi as f32 / h as f32;
            let glow=(1.0-(x*0.95+y*0.65)).max(0.0);
            pixels.push(Color32::from_rgb((12.+11.*glow) as u8,(16.+9.*glow) as u8,(31.+22.*glow) as u8));
        }
    }
    ctx.load_texture(
        "brushed-metal",
        egui::ColorImage {
            size: [w, h],
            pixels,
        },
        egui::TextureOptions::LINEAR,
    )
}

pub fn icon(p: &egui::Painter, r: Rect, glyph: Icon, color: Color32) {
    use Icon::*;
    let point = |x: f32, y: f32| r.min + Vec2::new(x * r.width() / 24.0, y * r.height() / 24.0);
    let stroke = Stroke::new((r.width() * 0.075).clamp(1.2, 2.5), color);
    let path = |xy: &[(f32, f32)]| {
        p.add(Shape::line(
            xy.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    let circle = |x, y, rad| {
        p.circle_stroke(point(x, y), rad * r.width() / 24.0, stroke);
    };
    match glyph {
        Home => {
            path(&[(2., 12.), (12., 3.), (22., 12.)]);
            path(&[
                (5., 10.),
                (5., 21.),
                (10., 21.),
                (10., 15.),
                (14., 15.),
                (14., 21.),
                (19., 21.),
                (19., 10.),
            ]);
        }
        Team => {
            circle(9., 7., 3.4);
            circle(17.5, 8., 2.3);
            path(&[
                (2., 20.),
                (2., 17.),
                (4., 14.),
                (7., 13.),
                (11., 13.),
                (14., 15.),
                (16., 18.),
                (16., 20.),
            ]);
            path(&[(16., 13.), (19., 13.), (22., 16.), (22., 19.)]);
        }
        Layers => {
            path(&[(2., 8.), (12., 3.), (22., 8.), (12., 13.), (2., 8.)]);
            path(&[(2., 12.), (12., 17.), (22., 12.)]);
            path(&[(2., 16.), (12., 21.), (22., 16.)]);
        }
        Cube => {
            path(&[
                (12., 2.),
                (21., 7.),
                (21., 17.),
                (12., 22.),
                (3., 17.),
                (3., 7.),
                (12., 2.),
            ]);
            path(&[(3., 7.), (12., 12.), (21., 7.)]);
            path(&[(12., 12.), (12., 22.)]);
        }
        Game => {
            path(&[
                (8., 7.),
                (16., 7.),
                (20., 8.),
                (22., 15.),
                (21., 19.),
                (18., 19.),
                (14., 15.),
                (10., 15.),
                (6., 19.),
                (3., 19.),
                (2., 15.),
                (4., 8.),
                (8., 7.),
            ]);
            path(&[(5.5, 11.), (10., 11.)]);
            path(&[(7.75, 8.75), (7.75, 13.25)]);
            circle(16., 10., 0.65);
            circle(18.5, 12.5, 0.65);
        }
        Brain => {
            path(&[
                (12., 5.),
                (9., 2.),
                (5., 4.),
                (4., 7.),
                (2., 9.),
                (2., 14.),
                (4., 16.),
                (5., 20.),
                (9., 22.),
                (12., 19.),
                (15., 22.),
                (19., 20.),
                (20., 16.),
                (22., 14.),
                (22., 9.),
                (20., 7.),
                (19., 4.),
                (15., 2.),
                (12., 5.),
                (12., 19.),
            ]);
            path(&[(5., 9.), (8., 10.), (8., 13.), (6., 15.)]);
            path(&[(19., 9.), (16., 10.), (16., 13.), (18., 15.)]);
        }
        Folder => path(&[
            (2., 19.),
            (2., 5.),
            (9., 5.),
            (11., 8.),
            (22., 8.),
            (22., 19.),
            (2., 19.),
        ]),
        Settings => {
            let mut xy = Vec::new();
            for i in 0..32 {
                let a = i as f32 * std::f32::consts::TAU / 32.;
                let rad = if i % 4 == 0 || i % 4 == 3 { 10.0 } else { 7.7 };
                xy.push((12. + rad * a.cos(), 12. + rad * a.sin()));
            }
            xy.push(xy[0]);
            path(&xy);
            circle(12., 12., 3.1);
        }
        Plus => {
            circle(12., 12., 9.);
            path(&[(7., 12.), (17., 12.)]);
            path(&[(12., 7.), (12., 17.)]);
        }
        Paperclip => path(&[
            (8., 13.), (14., 7.), (16., 7.), (17., 9.), (16., 11.), (9., 18.),
            (6., 18.), (4., 16.), (4., 13.), (13., 4.), (17., 3.), (20., 5.),
            (21., 8.), (20., 11.), (11., 20.),
        ]),
        Sparkle => path(&[(12., 2.), (15., 9.), (22., 12.), (15., 15.), (12., 22.),
            (9., 15.), (2., 12.), (9., 9.), (12., 2.)]),
        Chevron => path(&[(6., 9.), (12., 15.), (18., 9.)]),
        Send => {
            path(&[(12., 20.), (12., 4.)]);
            path(&[(5., 11.), (12., 4.), (19., 11.)]);
        }
        Close => {
            path(&[(6., 6.), (18., 18.)]);
            path(&[(18., 6.), (6., 18.)]);
        }
        Play => path(&[(7., 4.), (20., 12.), (7., 20.), (7., 4.)]),
        Arrow => {
            path(&[(4., 12.), (20., 12.)]);
            path(&[(14., 6.), (20., 12.), (14., 18.)]);
        }
        Refresh => {
            path(&[(20., 8.), (17., 4.), (11., 3.), (6., 5.), (3., 9.)]);
            path(&[(20., 3.), (20., 8.), (15., 8.)]);
            path(&[(4., 16.), (7., 20.), (13., 21.), (18., 19.), (21., 15.)]);
            path(&[(4., 21.), (4., 16.), (9., 16.)]);
        }
        Activity => path(&[
            (2., 12.),
            (7., 12.),
            (10., 5.),
            (14., 19.),
            (17., 12.),
            (22., 12.),
        ]),
        Check => path(&[(4., 12.), (9., 17.), (20., 6.)]),
        Shield => {
            path(&[
                (12., 2.),
                (21., 6.),
                (20., 14.),
                (17., 19.),
                (12., 22.),
                (7., 19.),
                (4., 14.),
                (3., 6.),
                (12., 2.),
            ]);
            path(&[(7., 12.), (10., 15.), (17., 8.)]);
        }
        Key => {
            circle(8., 8., 4.8);
            path(&[(11.5, 11.5), (21., 21.), (21., 17.)]);
            path(&[(17., 17.), (19.5, 14.5)]);
        }
        Link => {
            path(&[
                (7., 14.),
                (4., 14.),
                (2., 11.),
                (3., 7.),
                (9., 4.),
                (13., 6.),
                (13., 9.),
            ]);
            path(&[
                (11., 15.),
                (11., 18.),
                (15., 20.),
                (21., 17.),
                (22., 13.),
                (20., 10.),
                (17., 10.),
            ]);
            path(&[(8., 13.), (16., 11.)]);
        }
        Monitor => {
            path(&[(2., 4.), (22., 4.), (22., 17.), (2., 17.), (2., 4.)]);
            path(&[(12., 17.), (12., 21.)]);
            path(&[(7., 21.), (17., 21.)]);
        }
        Image => {
            path(&[(2., 3.), (22., 3.), (22., 21.), (2., 21.), (2., 3.)]);
            path(&[(2., 17.), (8., 11.), (13., 16.), (17., 11.), (22., 16.)]);
            circle(15., 8., 1.4);
        }
        Search => {
            circle(10.3, 10.3, 6.5);
            path(&[(15., 15.), (21., 21.)]);
        }
        Terminal => {
            path(&[(3., 4.), (21., 4.), (21., 20.), (3., 20.), (3., 4.)]);
            path(&[(7., 8.), (11., 12.), (7., 16.)]);
            path(&[(13., 16.), (18., 16.)]);
        }
        Book => {
            path(&[
                (12., 5.),
                (7., 3.),
                (2., 4.),
                (2., 19.),
                (7., 18.),
                (12., 21.),
                (17., 18.),
                (22., 19.),
                (22., 4.),
                (17., 3.),
                (12., 5.),
                (12., 21.),
            ]);
        }
        Code => {
            path(&[(7., 6.), (2., 12.), (7., 18.)]);
            path(&[(17., 6.), (22., 12.), (17., 18.)]);
            path(&[(14., 4.), (10., 20.)]);
        }
        Sound => {
            for (x, height) in [(3., 3.), (7.5, 6.), (12., 9.), (16.5, 6.), (21., 3.)] {
                path(&[(x, 12. - height), (x, 12. + height)]);
            }
        }
        Clock => {
            circle(12., 12., 9.);
            path(&[(12., 6.), (12., 12.), (16., 14.)]);
        }
    }
}

pub fn sprites(ctx: &egui::Context) -> [TextureHandle; 3] {
    std::array::from_fn(|index| {
        let [w, h] = [48, 38];
        let mut pixels = vec![Color32::TRANSPARENT; w * h];
        let mut rect = |x: usize, y: usize, width: usize, height: usize, color: Color32| {
            for dy in y..(y + height).min(h) {
                for dx in x..(x + width).min(w) {
                    pixels[dy * w + dx] = color;
                }
            }
        };
        let gray = Color32::from_gray;
        if index == 0 {
            let orange = Color32::from_rgb(245, 126, 76);
            let side = Color32::from_rgb(174, 73, 48);
            let rim = Color32::from_rgb(214, 93, 56);
            rect(10, 7, 27, 24, side);
            rect(12, 5, 24, 1, rim);
            rect(11, 6, 27, 1, rim);
            rect(13, 7, 26, 18, orange);
            rect(14, 5, 23, 2, Color32::from_rgb(255, 147, 94));
            rect(12, 26, 25, 3, orange);
            rect(13, 29, 23, 2, rim);
            rect(14, 31, 6, 3, orange);
            rect(24, 31, 5, 2, rim);
            rect(8, 21, 5, 5, rim);
            rect(38, 20, 3, 4, orange);
            for x in [18, 30] {
                rect(x, 14, 3, 2, gray(18));
                rect(x - 1, 16, 1, 2, gray(18));
                rect(x + 3, 16, 1, 2, gray(18));
            }
            rect(3, 20, 8, 8, Color32::from_rgb(174, 136, 99));
            rect(4, 20, 6, 7, Color32::from_rgb(251, 228, 184));
            rect(4, 20, 6, 2, Color32::from_rgb(86, 47, 31));
            rect(1, 22, 2, 4, Color32::from_rgb(228, 192, 147));
            rect(6, 16, 2, 2, Color32::from_rgb(239, 197, 151));
            rect(7, 12, 2, 2, Color32::from_rgb(211, 173, 128));
            rect(24, 32, 21, 2, gray(10));
            rect(27, 22, 20, 2, gray(80));
            for y in 24..33 {
                let x = 27 - (y - 24) / 4;
                rect(x, y, 46 - x - (y - 24) / 3, 1, gray(28));
            }
            rect(34, 26, 2, 2, gray(231));
            rect(37, 28, 2, 2, gray(180));
        } else if index == 1 {
            let circles = [
                (14.0_f32, 19.0_f32, 9.0_f32),
                (21.0, 12.0, 9.0),
                (30.0, 13.0, 8.0),
                (35.0, 20.0, 8.0),
                (28.0, 25.0, 9.0),
                (18.0, 25.0, 8.0),
            ];
            for y in 1..h - 1 {
                for x in 1..w - 1 {
                    let d = circles
                        .iter()
                        .map(|&(a, b, r)| {
                            ((x as f32 - a).powi(2) + (y as f32 - b).powi(2)).sqrt() - r
                        })
                        .fold(f32::INFINITY, f32::min);
                    if d < 0.0 {
                        rect(
                            x,
                            y,
                            1,
                            1,
                            if d < -2.0 {
                                gray(21 + ((x + y) % 5) as u8)
                            } else {
                                gray(if y < 15 { 246 } else { 218 })
                            },
                        );
                    }
                }
            }
            for n in 0..5 {
                rect(17 + n, 14 + n, 3, 2, gray(246));
                rect(21 - n, 19 + n, 3, 2, gray(246));
            }
            rect(26, 22, 8, 3, gray(246));
        } else {
            for y in 3..34 {
                for x in 4..44 {
                    let dx = (x as f32 - 23.5).abs() / 18.0;
                    let dy = (y as f32 - 18.0).abs() / 15.0;
                    if dx + dy < 1.03 + 0.11 * (x / 3 % 2) as f32 {
                        let t = dy * 0.4 + (x as f32 / w as f32) * 0.4 + y as f32 / h as f32 * 0.25;
                        rect(
                            x,
                            y,
                            1,
                            1,
                            Color32::from_rgb(
                                (97.0 + 54.0 * t) as u8,
                                (66.0 + 116.0 * t) as u8,
                                249,
                            ),
                        );
                    }
                }
            }
            rect(18, 16, 3, 5, gray(246));
            rect(27, 16, 3, 5, gray(246));
            for (x, y) in [(6, 10), (39, 24)] {
                rect(x, y, 5, 1, Color32::from_rgb(178, 216, 255));
                rect(x + 2, y - 2, 1, 5, Color32::from_rgb(178, 216, 255));
            }
        }
        ctx.load_texture(
            format!("agent-pixel-{index}"),
            egui::ColorImage {
                size: [w, h],
                pixels,
            },
            egui::TextureOptions::NEAREST,
        )
    })
}

pub fn sprite(p: &egui::Painter, rect: Rect, sprite: &TextureHandle) {
    let w = rect.width().min(rect.height() * sprite.aspect_ratio());
    let target = Rect::from_center_size(rect.center(), Vec2::new(w, w / sprite.aspect_ratio()));
    p.image(
        sprite.id(),
        target,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn fit(p: &egui::Painter, rect: Rect, texture: &TextureHandle) {
    let width = rect.width().min(rect.height() * texture.aspect_ratio());
    let target = Rect::from_center_size(
        rect.center(),
        Vec2::new(width, width / texture.aspect_ratio()),
    );
    p.rect_filled(rect, 9, Color32::from_gray(10));
    cover(p, target, 6.0, texture);
}

pub fn evening_color(sunset: [u8;3], night: [u8;3], blend:f32)->Color32 {
    let [r,g,b] = std::array::from_fn(|i| (sunset[i] as f32 + (night[i] as f32-sunset[i] as f32)*blend).round() as u8);
    Color32::from_rgb(r,g,b)
}

pub fn evening_style(ctx:&egui::Context, blend:f32){
    ctx.style_mut(|style| {
        let v=&mut style.visuals;
        v.window_fill=evening_color([66,44,72],[38,29,53],blend);
        v.panel_fill=evening_color([54,37,62],[22,17,36],blend);
        v.extreme_bg_color=evening_color([45,29,51],[24,18,39],blend);
        v.faint_bg_color=evening_color([74,51,80],[45,33,62],blend);
        v.selection.bg_fill=evening_color([114,68,132],[84,58,113],blend);
        v.widgets.inactive.bg_fill=evening_color([80,53,88],[54,41,72],blend);
        v.widgets.inactive.weak_bg_fill=v.widgets.inactive.bg_fill;
    });
}
