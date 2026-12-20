use eframe::egui::{self, Color32, Stroke};

#[derive(Clone)]
struct DebugOptions {
    size: [f32; 2],
    layout_bounds: bool,
    show_window_size: bool,
    size_window: bool,
    colors_window: bool,
    focus_size: bool,
    focus_colors: bool,
    custom_colors: bool,
    style_color: Color32,
    clipboard_error: Option<String>,
    background: Color32,
    surface: Color32,
    text: Color32,
    accent: Color32,
}

fn options(ctx: &egui::Context) -> DebugOptions {
    ctx.data(|data| data.get_temp::<DebugOptions>(egui::Id::new("debug-options")))
        .unwrap_or_else(|| {
            let size = ctx
                .input(|input| input.viewport().inner_rect.map(|rect| rect.size()))
                .unwrap_or(egui::vec2(
                    crate::DEFAULT_WINDOW_SIZE[0],
                    crate::DEFAULT_WINDOW_SIZE[1],
                ));
            DebugOptions {
                size: [size.x, size.y],
                layout_bounds: false,
                show_window_size: false,
                size_window: false,
                colors_window: false,
                focus_size: false,
                focus_colors: false,
                custom_colors: false,
                clipboard_error: None,
                style_color: Color32::from_rgb(80, 153, 241),
                background: ctx.style().visuals.panel_fill,
                surface: ctx.style().visuals.window_fill,
                text: ctx.style().visuals.text_color(),
                accent: Color32::from_rgb(80, 153, 241),
            }
        })
}

fn save(ctx: &egui::Context, state: DebugOptions) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("debug-options"), state));
}

pub fn accent(ctx: &egui::Context) -> Option<Color32> {
    let state = options(ctx);
    state.custom_colors.then_some(state.accent)
}

fn recolor(color: Color32, style: Color32) -> Color32 {
    let mut value = egui::ecolor::Hsva::from(color);
    let target = egui::ecolor::Hsva::from(style);
    let base = egui::ecolor::Hsva::from(Color32::from_rgb(80, 153, 241));
    value.h = target.h;
    value.s = (value.s * target.s / base.s).clamp(0.0, 1.0);
    Color32::from(value)
}

pub fn style_tint(ctx: &egui::Context, color: Color32) -> Color32 {
    let state = options(ctx);
    if state.custom_colors {
        recolor(color, state.style_color)
    } else {
        color
    }
}

pub fn apply_colors(ctx: &egui::Context) {
    let state = options(ctx);
    if state.custom_colors {
        ctx.style_mut(|style| {
            style.visuals.panel_fill = state.background;
            style.visuals.window_fill = state.surface;
            style.visuals.override_text_color = Some(state.text);
            style.visuals.hyperlink_color = state.accent;
            style.visuals.selection.bg_fill = state.accent;
            for widget in [
                &mut style.visuals.widgets.noninteractive,
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
                &mut style.visuals.widgets.open,
            ] {
                widget.bg_fill = recolor(widget.bg_fill, state.style_color);
                widget.weak_bg_fill = recolor(widget.weak_bg_fill, state.style_color);
                widget.bg_stroke.color = recolor(widget.bg_stroke.color, state.style_color);
                widget.fg_stroke.color = recolor(widget.fg_stroke.color, state.style_color);
            }
        });
    }
}

pub fn menu(ui: &mut egui::Ui) {
    let mut state = options(ui.ctx());
    ui.menu_button(crate::i18n::t("Debug"), |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
        ui.spacing_mut().interact_size.y = 22.0;
        ui.set_min_width(180.0);
        ui.checkbox(
            &mut state.layout_bounds,
            crate::i18n::t("Show layout bounds"),
        );
        ui.checkbox(
            &mut state.show_window_size,
            crate::i18n::t("Show window size"),
        );
        ui.separator();
        let update_id = egui::Id::new("debug-update-available");
        let mut available = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(update_id))
            .unwrap_or(false);
        if ui
            .checkbox(&mut available, crate::i18n::t("Simulate available update"))
            .changed()
        {
            ui.ctx()
                .data_mut(|data| data.insert_temp(update_id, available));
            ui.ctx().request_repaint();
        }
        ui.separator();
        if ui.button(crate::i18n::t("Window size...")).clicked() {
            state.size_window = true;
            state.focus_size = true;
            ui.close_menu();
        }
        if ui.button(crate::i18n::t("GIF export...")).clicked() {
            crate::gif_export::open(ui.ctx());
            ui.close_menu();
        }
        if ui.button(crate::i18n::t("Colors...")).clicked() {
            state.colors_window = true;
            state.focus_colors = true;
            ui.close_menu();
        }
    });
    save(ui.ctx(), state);
}

fn resize(ctx: &egui::Context, size: [f32; 2]) {
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::Fullscreen(false),
    );
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::Maximized(false),
    );
    ctx.send_viewport_cmd_to(
        egui::ViewportId::ROOT,
        egui::ViewportCommand::InnerSize(egui::vec2(size[0], size[1])),
    );
}

pub fn panels(ctx: &egui::Context) {
    let mut state = options(ctx);
    let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
    let mut size_open = state.size_window;
    debug_window(ctx, "Window size", &mut size_open, [320.0, 250.0], |ui| {
        ui.checkbox(
            &mut state.show_window_size,
            crate::i18n::t("Show window size"),
        );
        ui.separator();
        let update_id = egui::Id::new("debug-update-available");
        let mut available = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(update_id))
            .unwrap_or(false);
        if ui
            .checkbox(&mut available, crate::i18n::t("Simulate available update"))
            .changed()
        {
            ui.ctx()
                .data_mut(|data| data.insert_temp(update_id, available));
            ui.ctx().request_repaint();
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::t("W"));
            ui.add(
                egui::DragValue::new(&mut state.size[0])
                    .range(620.0..=3840.0)
                    .speed(1.0),
            );
            ui.label(crate::i18n::t("H"));
            ui.add(
                egui::DragValue::new(&mut state.size[1])
                    .range(500.0..=2160.0)
                    .speed(1.0),
            );
        });
        if ui.button(crate::i18n::t("Apply size")).clicked() {
            resize(ctx, state.size);
        }
        ui.separator();
        if ui.button(crate::i18n::t("Default size")).clicked() {
            state.size = crate::DEFAULT_WINDOW_SIZE;
            resize(ctx, state.size);
        }
        ui.horizontal_wrapped(|ui| {
            for size in [
                [620.0, 500.0],
                [800.0, 600.0],
                [900.0, 650.0],
                [1024.0, 768.0],
                [1280.0, 720.0],
                [1600.0, 900.0],
                [1920.0, 1080.0],
            ] {
                if ui.button(format!("{} × {}", size[0], size[1])).clicked() {
                    state.size = size;
                    resize(ctx, size);
                }
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if fullscreen {
                    "Exit fullscreen"
                } else {
                    "Fullscreen"
                })
                .clicked()
            {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::ROOT,
                    egui::ViewportCommand::Fullscreen(!fullscreen),
                );
            }
            if ui.button(crate::i18n::t("Maximize")).clicked() {
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::ROOT,
                    egui::ViewportCommand::Fullscreen(false),
                );
                ctx.send_viewport_cmd_to(
                    egui::ViewportId::ROOT,
                    egui::ViewportCommand::Maximized(true),
                );
            }
        });
        ui.weak(crate::i18n::t("Press Esc in Settings to exit fullscreen."));
    });
    state.size_window = size_open;
    if state.focus_size && size_open {
        reveal(ctx, "Window size");
    }
    state.focus_size = false;

    let mut colors_open = state.colors_window;
    debug_window(ctx, "Colors", &mut colors_open, [380.0, 650.0], |ui| {
        ui.checkbox(
            &mut state.custom_colors,
            crate::i18n::t("Enable color overrides"),
        );
        ui.add_enabled_ui(state.custom_colors, |ui| {
            ui.vertical(|ui| {
                if color_editor(ui, "Style color", &mut state.style_color) {
                    let [background, surface, text, _] = crate::design::default_debug_colors(ctx);
                    state.background = recolor(background, state.style_color);
                    state.surface = recolor(surface, state.style_color);
                    state.text = recolor(text, state.style_color);
                    state.accent = state.style_color;
                }
            });
            ui.separator();
            let count = if ui.available_width() >= 640.0 { 2 } else { 1 };
            ui.columns(count, |columns| {
                for (index, (label, color)) in [
                    ("Background", &mut state.background),
                    ("Surfaces", &mut state.surface),
                    ("Text", &mut state.text),
                    ("Accent", &mut state.accent),
                ]
                .into_iter()
                .enumerate()
                {
                    color_editor(&mut columns[index % count], label, color);
                    columns[index % count].add_space(12.0);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::t("Copy values")).clicked() {
                state.clipboard_error = copy_values(&state).err();
            }
            if ui.button(crate::i18n::t("Paste values")).clicked() {
                state.clipboard_error = paste_values(&mut state).err();
            }
        });
        if let Some(error) = &state.clipboard_error {
            ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error)));
        }
        if ui.button(crate::i18n::t("Reset colors")).clicked() {
            let [background, surface, text, accent] = crate::design::default_debug_colors(ctx);
            state.background = background;
            state.surface = surface;
            state.text = text;
            state.accent = accent;
            state.style_color = accent;
            ctx.request_repaint();
        }
    });
    state.colors_window = colors_open;
    if state.focus_colors && colors_open {
        reveal(ctx, "Colors");
    }
    state.focus_colors = false;
    if state.show_window_size {
        if let Some(rect) = ctx.input(|input| input.viewport().inner_rect) {
            let screen = ctx.screen_rect();
            ctx.debug_painter().text(
                screen.center_bottom() - egui::vec2(0.0, 32.0),
                egui::Align2::CENTER_CENTER,
                crate::i18n::t(&(format!("W {:.0}  H {:.0}", rect.width(), rect.height()))),
                egui::FontId::monospace(11.0),
                ctx.style().visuals.weak_text_color(),
            );
        }
    }
    ctx.tessellation_options_mut(|options| {
        options.debug_paint_text_rects = state.layout_bounds;
    });
    save(ctx, state);
}

pub fn outline(ctx: &egui::Context, rect: egui::Rect, _label: &str) {
    if options(ctx).layout_bounds {
        ctx.debug_painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0_f32, Color32::from_rgb(62, 215, 210)),
            egui::StrokeKind::Inside,
        );
    }
}

fn color_editor(ui: &mut egui::Ui, name: &str, color: &mut Color32) -> bool {
    let mut changed = false;
    ui.push_id(name, |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 4.0, *color);
                ui.label(crate::i18n::t(&(name)));
            });
            ui.collapsing(crate::i18n::t("Color picker"), |ui| {
                changed |= graphical_picker(ui, color);
            });
            let id = ui.id().with("fields");
            let previous = ui
                .ctx()
                .data(|data| data.get_temp::<(Color32, String, String)>(id));
            let rgba = color.to_srgba_unmultiplied();
            let mut fields = previous
                .filter(|value| value.0 == *color)
                .unwrap_or_else(|| {
                    (
                        *color,
                        format!(
                            "#{:02X}{:02X}{:02X}{:02X}",
                            rgba[0], rgba[1], rgba[2], rgba[3]
                        ),
                        format!("{}, {}, {}, {}", rgba[0], rgba[1], rgba[2], rgba[3]),
                    )
                });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("HEX"));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut fields.1)
                            .desired_width((ui.available_width() - 115.0).clamp(90.0, 220.0)),
                    )
                    .changed()
                {
                    let value = fields.1.trim().trim_start_matches('#');
                    if (value.len() == 6 || value.len() == 8) && value.is_ascii() {
                        if let Ok(number) = u32::from_str_radix(value, 16) {
                            let bytes = if value.len() == 6 {
                                [(number >> 16) as u8, (number >> 8) as u8, number as u8, 255]
                            } else {
                                [
                                    (number >> 24) as u8,
                                    (number >> 16) as u8,
                                    (number >> 8) as u8,
                                    number as u8,
                                ]
                            };
                            *color = Color32::from_rgba_unmultiplied(
                                bytes[0], bytes[1], bytes[2], bytes[3],
                            );
                            fields.2 =
                                format!("{}, {}, {}, {}", bytes[0], bytes[1], bytes[2], bytes[3]);
                            changed = true;
                        }
                    }
                }
                if ui.button(crate::i18n::t("Copy HEX")).clicked() {
                    ui.ctx().copy_text(fields.1.clone());
                }
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::t("RGBA"));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut fields.2)
                            .desired_width((ui.available_width() - 48.0).max(130.0)),
                    )
                    .changed()
                {
                    let values: Result<Vec<u8>, _> = fields
                        .2
                        .split(',')
                        .map(|part| part.trim().parse::<u8>())
                        .collect();
                    if let Ok(values) = values {
                        if values.len() == 4 {
                            *color = Color32::from_rgba_unmultiplied(
                                values[0], values[1], values[2], values[3],
                            );
                            fields.1 = format!(
                                "#{:02X}{:02X}{:02X}{:02X}",
                                values[0], values[1], values[2], values[3]
                            );
                            changed = true;
                        }
                    }
                }
            });
            fields.0 = *color;
            ui.ctx().data_mut(|data| data.insert_temp(id, fields));
        });
    });
    changed
}

fn copy_values(state: &DebugOptions) -> Result<(), String> {
    let colors = [
        state.style_color,
        state.background,
        state.surface,
        state.text,
        state.accent,
    ]
    .map(|color| color.to_srgba_unmultiplied());
    let text = serde_json::to_string_pretty(&colors).map_err(|error| error.to_string())?;
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .map_err(|error| error.to_string())
}

fn paste_values(state: &mut DebugOptions) -> Result<(), String> {
    let text = arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .map_err(|error| error.to_string())?;
    let colors: [[u8; 4]; 5] = serde_json::from_str(&text).map_err(|_| {
        "Clipboard must contain five RGBA colors copied with Copy values.".to_owned()
    })?;
    let [style, background, surface, text, accent] =
        colors.map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
    state.style_color = style;
    state.background = background;
    state.surface = surface;
    state.text = text;
    state.accent = accent;
    Ok(())
}

fn graphical_picker(ui: &mut egui::Ui, color: &mut Color32) -> bool {
    let id = ui.id().with("hsv-value");
    let mut hsv = ui
        .ctx()
        .data(|data| data.get_temp::<(Color32, egui::ecolor::Hsva)>(id))
        .filter(|value| value.0 == *color)
        .map(|value| value.1)
        .unwrap_or_else(|| egui::ecolor::Hsva::from(*color));
    let before = hsv;
    let (square, response) = ui.allocate_exact_size(
        egui::vec2(
            ui.available_width(),
            (ui.available_width() * 0.52).clamp(100.0, 220.0),
        ),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer) = response.interact_pointer_pos() {
        hsv.s = ((pointer.x - square.left()) / square.width()).clamp(0.0, 1.0);
        hsv.v = (1.0 - (pointer.y - square.top()) / square.height()).clamp(0.0, 1.0);
    }
    let (hue, hue_response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 16.0),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer) = hue_response.interact_pointer_pos() {
        hsv.h = ((pointer.x - hue.left()) / hue.width()).clamp(0.0, 1.0);
    }
    let mut mesh = egui::Mesh::default();
    for y in 0..=12 {
        for x in 0..=24 {
            let s = x as f32 / 24.0;
            let v = 1.0 - y as f32 / 12.0;
            mesh.colored_vertex(
                egui::pos2(
                    square.left() + s * square.width(),
                    square.top() + (1.0 - v) * square.height(),
                ),
                Color32::from(egui::ecolor::Hsva {
                    h: hsv.h,
                    s,
                    v,
                    a: 1.0,
                }),
            );
        }
    }
    for y in 0..12_u32 {
        for x in 0..24_u32 {
            let index = y * 25 + x;
            mesh.add_triangle(index, index + 1, index + 26);
            mesh.add_triangle(index, index + 26, index + 25);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    for step in 0..48 {
        let left = hue.left() + hue.width() * step as f32 / 48.0;
        let right = hue.left() + hue.width() * (step + 1) as f32 / 48.0;
        ui.painter().rect_filled(
            egui::Rect::from_min_max(egui::pos2(left, hue.top()), egui::pos2(right, hue.bottom())),
            0.0,
            Color32::from(egui::ecolor::Hsva {
                h: step as f32 / 48.0,
                s: 1.0,
                v: 1.0,
                a: 1.0,
            }),
        );
    }
    let marker = egui::pos2(
        square.left() + hsv.s * square.width(),
        square.top() + (1.0 - hsv.v) * square.height(),
    );
    ui.painter()
        .circle_stroke(marker, 5.0, Stroke::new(2.0_f32, Color32::BLACK));
    ui.painter()
        .circle_stroke(marker, 4.0, Stroke::new(1.0_f32, Color32::WHITE));
    let x = hue.left() + hsv.h * hue.width();
    ui.painter().line_segment(
        [egui::pos2(x, hue.top()), egui::pos2(x, hue.bottom())],
        Stroke::new(2.0_f32, Color32::WHITE),
    );
    *color = Color32::from(hsv);
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, (*color, hsv)));
    hsv != before
}

fn debug_window(
    ctx: &egui::Context,
    title: &str,
    open: &mut bool,
    size: [f32; 2],
    mut contents: impl FnMut(&mut egui::Ui),
) {
    if !*open {
        return;
    }
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of(("debug-window", title)),
        egui::ViewportBuilder::default()
            .with_title(format!("CursorFinder Debug · {}", crate::i18n::t(title)))
            .with_inner_size(size)
            .with_min_inner_size([280.0, 180.0])
            .with_resizable(true)
            .with_taskbar(true),
        |child, class| {
            if class == egui::ViewportClass::Embedded {
                egui::Window::new(crate::i18n::t(&(title)))
                    .open(open)
                    .resizable(true)
                    .vscroll(true)
                    .show(child, |ui| contents(ui));
            } else if child.input(|input| input.viewport().close_requested()) {
                *open = false;
            } else {
                egui::CentralPanel::default().show(child, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| contents(ui));
                });
            }
        },
    );
}

fn reveal(ctx: &egui::Context, title: &str) {
    let id = egui::ViewportId::from_hash_of(("debug-window", title));
    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
    ctx.request_repaint_of(id);
}
