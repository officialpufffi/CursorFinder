use eframe::egui::{self, Color32, Stroke};

const ACCENT: Color32 = Color32::from_rgb(80, 153, 241);

#[cfg(debug_assertions)]
pub fn default_debug_colors(ctx: &egui::Context) -> [Color32; 4] {
    if ctx.theme() == egui::Theme::Dark {
        [
            Color32::from_rgb(14, 23, 40),
            Color32::from_rgb(21, 35, 57),
            Color32::from_rgb(228, 237, 250),
            ACCENT,
        ]
    } else {
        [
            Color32::from_rgb(245, 248, 253),
            Color32::WHITE,
            Color32::from_rgb(32, 47, 69),
            ACCENT,
        ]
    }
}

fn style_tint(ctx: &egui::Context, color: Color32) -> Color32 {
    #[cfg(debug_assertions)]
    {
        crate::debug::style_tint(ctx, color)
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = ctx;
        color
    }
}
fn accent(ctx: &egui::Context) -> Color32 {
    #[cfg(debug_assertions)]
    if let Some(color) = crate::debug::accent(ctx) {
        return color;
    }
    #[cfg(not(debug_assertions))]
    let _ = ctx;
    ACCENT
}

pub fn configure(ctx: &egui::Context) {
    if let Some(windows) = std::env::var_os("WINDIR") {
        let path = std::path::PathBuf::from(windows)
            .join("Fonts")
            .join("segoeui.ttf");
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("Segoe UI".into(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "Segoe UI".into());
            ctx.set_fonts(fonts);
        }
    }
    let accent_color = accent(ctx);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(10.0, 7.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 5.0;
        style.spacing.scroll.bar_inner_margin = 12.0;
        style.spacing.interact_size = egui::vec2(36.0, 28.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(12.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(24.0));
        let dark = style.visuals.dark_mode;
        style.visuals.panel_fill = if dark {
            Color32::from_rgb(14, 23, 40)
        } else {
            Color32::from_rgb(245, 248, 253)
        };
        style.visuals.window_fill = style.visuals.panel_fill;
        style.visuals.override_text_color = Some(if dark {
            Color32::from_rgb(228, 237, 250)
        } else {
            Color32::from_rgb(32, 47, 69)
        });
        style.visuals.hyperlink_color = accent_color;
        style.visuals.selection.bg_fill = accent_color;
    });
}

pub fn animate_palette(ctx: &egui::Context) -> f32 {
    let dark = ctx.theme() == egui::Theme::Dark;
    let t = ctx.animate_value_with_time(
        egui::Id::new("appearance-transition"),
        if dark { 1.0 } else { 0.0 },
        0.4,
    );
    let light = egui::Visuals::light();
    let night = egui::Visuals::dark();
    let mut visuals = light.clone();
    visuals.dark_mode = dark;
    visuals.panel_fill = mix(
        Color32::from_rgb(245, 248, 253),
        Color32::from_rgb(14, 23, 40),
        t,
    );
    visuals.window_fill = mix(Color32::WHITE, Color32::from_rgb(21, 35, 57), t);
    visuals.override_text_color = Some(mix(
        Color32::from_rgb(32, 47, 69),
        Color32::from_rgb(228, 237, 250),
        t,
    ));
    visuals.hyperlink_color = accent(ctx);
    visuals.faint_bg_color = mix(light.faint_bg_color, night.faint_bg_color, t);
    visuals.extreme_bg_color = mix(light.extreme_bg_color, night.extreme_bg_color, t);
    visuals.code_bg_color = mix(light.code_bg_color, night.code_bg_color, t);
    visuals.error_fg_color = mix(light.error_fg_color, night.error_fg_color, t);
    visuals.warn_fg_color = mix(light.warn_fg_color, night.warn_fg_color, t);
    visuals.selection.bg_fill = mix(light.selection.bg_fill, night.selection.bg_fill, t);
    visuals.selection.stroke.color = mix(
        light.selection.stroke.color,
        night.selection.stroke.color,
        t,
    );
    fn blend_widget(
        a: &egui::style::WidgetVisuals,
        b: &egui::style::WidgetVisuals,
        t: f32,
    ) -> egui::style::WidgetVisuals {
        let mut result = *a;
        result.bg_fill = mix(a.bg_fill, b.bg_fill, t);
        result.weak_bg_fill = mix(a.weak_bg_fill, b.weak_bg_fill, t);
        result.bg_stroke.color = mix(a.bg_stroke.color, b.bg_stroke.color, t);
        result.fg_stroke.color = mix(a.fg_stroke.color, b.fg_stroke.color, t);
        result
    }
    visuals.widgets.noninteractive = blend_widget(
        &light.widgets.noninteractive,
        &night.widgets.noninteractive,
        t,
    );
    visuals.widgets.inactive = blend_widget(&light.widgets.inactive, &night.widgets.inactive, t);
    visuals.widgets.hovered = blend_widget(&light.widgets.hovered, &night.widgets.hovered, t);
    visuals.widgets.active = blend_widget(&light.widgets.active, &night.widgets.active, t);
    visuals.widgets.open = blend_widget(&light.widgets.open, &night.widgets.open, t);
    visuals.widgets.noninteractive.bg_stroke.color = mix(
        Color32::from_rgb(216, 228, 245),
        Color32::from_rgb(43, 64, 94),
        t,
    );
    let idle = mix(
        Color32::from_rgb(224, 238, 255),
        Color32::from_rgb(27, 51, 84),
        t,
    );
    let hover = mix(
        Color32::from_rgb(203, 226, 255),
        Color32::from_rgb(39, 71, 113),
        t,
    );
    let outline = mix(
        Color32::from_rgb(172, 204, 245),
        Color32::from_rgb(65, 103, 154),
        t,
    );
    let foreground = mix(
        Color32::from_rgb(34, 83, 148),
        Color32::from_rgb(207, 230, 255),
        t,
    );
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, idle),
        (&mut visuals.widgets.hovered, hover),
        (&mut visuals.widgets.active, hover),
        (&mut visuals.widgets.open, idle),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0_f32, outline);
        widget.fg_stroke = Stroke::new(1.5_f32, foreground);
        widget.corner_radius = egui::CornerRadius::same(8);
        widget.expansion = 0.0;
    }
    visuals.selection.bg_fill = accent(ctx);
    visuals.slider_trailing_fill = true;
    visuals.menu_corner_radius = egui::CornerRadius::same(10);
    ctx.set_visuals(visuals);
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("appearance-progress"), t));
    t
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| egui::lerp((x as f32)..=(y as f32), t).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
        channel(a.a(), b.a()),
    )
}

fn gradient_pill(painter: &egui::Painter, rect: egui::Rect, top: Color32, bottom: Color32) {
    let radius = rect.height() / 2.0;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), mix(top, bottom, 0.5));
    let corners = [
        (
            egui::pos2(rect.right() - radius, rect.top() + radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (
            egui::pos2(rect.right() - radius, rect.bottom() - radius),
            0.0,
        ),
        (
            egui::pos2(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
        (
            egui::pos2(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
        ),
    ];
    for (center, start) in corners {
        for step in 0..=12 {
            let angle = start + step as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
            let point = center + radius * egui::vec2(angle.cos(), angle.sin());
            mesh.colored_vertex(
                point,
                mix(top, bottom, (point.y - rect.top()) / rect.height()),
            );
        }
    }
    let count = mesh.vertices.len() as u32 - 1;
    for index in 1..=count {
        mesh.add_triangle(0, index, if index == count { 1 } else { index + 1 });
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub fn theme_switch(ui: &mut egui::Ui, dark: &mut bool, t: f32) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(76.0, 30.0), egui::Sense::click());
    #[cfg(debug_assertions)]
    crate::debug::outline(ui.ctx(), rect, "Control");
    let keyboard = response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
        });
    if response.clicked() || keyboard {
        *dark = !*dark;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            *dark,
            "Dark appearance",
        )
    });
    let painter = ui.painter();
    let track = rect.shrink(2.0);
    gradient_pill(
        painter,
        track,
        mix(
            Color32::from_rgb(55, 163, 223),
            Color32::from_rgb(21, 29, 59),
            t,
        ),
        mix(
            Color32::from_rgb(147, 214, 240),
            Color32::from_rgb(54, 72, 122),
            t,
        ),
    );
    let cloud = Color32::from_white_alpha((175.0 * (1.0 - t)) as u8);
    let origin = track.right_bottom() + egui::vec2(-27.0, -6.5);
    for (dx, dy, radius) in [(0.0, 0.0, 3.8), (5.0, -2.0, 5.0), (11.0, 0.0, 3.8)] {
        painter.circle_filled(origin + egui::vec2(dx, dy), radius, cloud);
    }
    let stars = Color32::from_white_alpha((220.0 * t) as u8);
    for (x, y, radius) in [
        (12.0, 7.5, 0.9),
        (25.0, 19.0, 0.8),
        (33.0, 10.0, 1.0),
        (17.0, 21.0, 0.7),
    ] {
        painter.circle_filled(track.min + egui::vec2(x, y), radius, stars);
    }
    let center = egui::pos2(
        egui::lerp((track.left() + 13.0)..=(track.right() - 13.0), t),
        track.center().y,
    );
    painter.circle_filled(
        center + egui::vec2(0.0, 1.0),
        12.5,
        Color32::from_black_alpha(35),
    );
    painter.circle_filled(center, 12.0, Color32::from_rgb(244, 247, 251));
    let disc = mix(
        Color32::from_rgb(255, 195, 53),
        Color32::from_rgb(35, 46, 80),
        t,
    );
    painter.circle_filled(center, 9.0, disc);
    let travel = track.width() - 26.0;
    let angle = t * travel / 12.0;
    let rotation = egui::emath::Rot2::from_angle(angle);
    let moon_rotation = egui::emath::Rot2::from_angle(angle - travel / 12.0);
    let rotate = |offset: egui::Vec2| center + rotation * offset;
    let sun = Color32::from_white_alpha((255.0 * (1.0 - t)) as u8);
    painter.circle_filled(center, 3.0, sun);
    for index in 0..8 {
        let angle = index as f32 * std::f32::consts::TAU / 8.0;
        let dir = egui::vec2(angle.cos(), angle.sin());
        painter.line_segment(
            [rotate(dir * 4.5), rotate(dir * 6.2)],
            Stroke::new(1.1_f32, sun),
        );
    }
    let moon = Color32::from_white_alpha((255.0 * t) as u8);
    let mut mesh = egui::Mesh::default();
    let mut outline = Vec::new();
    for step in 0..=24 {
        let angle = (60.0 + step as f32 * 240.0 / 24.0).to_radians();
        outline.push(egui::vec2(angle.cos(), angle.sin()) * 6.0);
    }
    for step in 0..=24 {
        let y = -7.794 + step as f32 * 15.588 / 24.0;
        let x = 8.0 - (8.54_f32.powi(2) - y * y).max(0.0).sqrt();
        outline.push(egui::vec2(x, y) * (2.0 / 3.0));
    }
    for step in 0..24 {
        let base = mesh.vertices.len() as u32;
        for offset in [
            outline[step],
            outline[step + 1],
            outline[48 - step],
            outline[49 - step],
        ] {
            mesh.colored_vertex(center + moon_rotation * offset, moon);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            15.0,
            Stroke::new(2.0_f32, accent(ui.ctx())),
            egui::StrokeKind::Outside,
        );
    }
    response.on_hover_text(if *dark {
        "Switch to light mode"
    } else {
        "Switch to dark mode"
    })
}
pub fn github_link(ui: &mut egui::Ui) -> egui::Response {
    let (rect, allocation) = ui.allocate_exact_size(egui::vec2(72.0, 22.0), egui::Sense::hover());
    let response = ui.interact(rect, allocation.id.with("link"), egui::Sense::click());
    let painter = ui.painter();
    let color = if response.hovered() {
        accent(ui.ctx())
    } else {
        ui.visuals().text_color()
    };
    let background = ui.visuals().panel_fill;
    let center = rect.left_center() + egui::vec2(10.0, 0.0);
    painter.circle_filled(center, 8.5, color);
    painter.circle_filled(center + egui::vec2(0.0, -0.5), 4.8, background);
    for side in [-1.0, 1.0] {
        painter.add(egui::Shape::convex_polygon(
            vec![
                center + egui::vec2(side * 4.8, -5.8),
                center + egui::vec2(side * 4.3, -0.5),
                center + egui::vec2(side * 0.7, -3.0),
            ],
            background,
            Stroke::NONE,
        ));
    }
    painter.line_segment(
        [center + egui::vec2(0.0, 3.0), center + egui::vec2(0.0, 8.0)],
        Stroke::new(4.0_f32, background),
    );
    painter.add(egui::Shape::line(
        vec![
            center + egui::vec2(-1.0, 5.5),
            center + egui::vec2(-4.5, 5.5),
            center + egui::vec2(-6.0, 3.5),
        ],
        Stroke::new(1.7_f32, background),
    ));
    painter.text(
        rect.left_center() + egui::vec2(25.0, 0.0),
        egui::Align2::LEFT_CENTER,
        "GitHub",
        egui::FontId::proportional(14.0),
        color,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            5.0,
            Stroke::new(1.0_f32, accent(ui.ctx())),
            egui::StrokeKind::Outside,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Link, true, "GitHub"));
    #[cfg(debug_assertions)]
    crate::debug::outline(ui.ctx(), rect, "Control");
    let keyboard = response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });
    if response.clicked() || keyboard {
        ui.ctx()
            .open_url(egui::OpenUrl::new_tab("https://github.com/officialpufffi"));
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("github.com/officialpufffi")
}

pub fn action_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    draw_button(ui, label, 86.0, 34.0)
}
pub struct ThemedButton<'a> {
    label: &'a str,
}
impl<'a> ThemedButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label }
    }
}
impl egui::Widget for ThemedButton<'_> {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        draw_button(ui, self.label, 130.0, 30.0)
    }
}
pub fn button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(ThemedButton::new(label))
}
pub fn compact_reset(ui: &mut egui::Ui) -> egui::Response {
    draw_button(ui, "Reset", 68.0, 30.0)
}
fn draw_button(ui: &mut egui::Ui, label: &str, width: f32, height: f32) -> egui::Response {
    let (rect, allocated) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let mut response = ui.interact(rect, allocated.id.with("button"), egui::Sense::click());
    #[cfg(debug_assertions)]
    crate::debug::outline(ui.ctx(), rect, "Control");
    let keyboard = response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });
    if keyboard {
        response
            .flags
            .set(egui::response::Flags::FAKE_PRIMARY_CLICKED, true);
    }
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.14);
    let progress = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(egui::Id::new("appearance-progress")))
        .unwrap_or(0.0);
    let idle = mix(
        Color32::from_rgb(224, 238, 255),
        Color32::from_rgb(27, 51, 84),
        progress,
    );
    let hovered = mix(
        Color32::from_rgb(203, 226, 255),
        Color32::from_rgb(39, 71, 113),
        progress,
    );
    let fill = style_tint(ui.ctx(), mix(idle, hovered, hover));
    let pressed = response.is_pointer_button_down_on();
    let painted_rect = if pressed { rect.shrink(1.0) } else { rect };
    ui.painter().rect_filled(painted_rect, 10.0, fill);
    let outline = mix(
        Color32::from_rgb(172, 204, 245),
        Color32::from_rgb(65, 103, 154),
        progress,
    );
    ui.painter().rect_stroke(
        painted_rect,
        10.0,
        Stroke::new(1.0_f32, style_tint(ui.ctx(), outline)),
        egui::StrokeKind::Inside,
    );
    let text = mix(
        Color32::from_rgb(34, 83, 148),
        Color32::from_rgb(207, 230, 255),
        progress,
    );
    ui.painter().text(
        painted_rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.0),
        style_tint(ui.ctx(), text),
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            13.0,
            Stroke::new(1.5_f32, accent(ui.ctx())),
            egui::StrokeKind::Outside,
        );
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
