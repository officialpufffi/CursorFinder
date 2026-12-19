use crate::{
    locator::Locator,
    settings::{Effect, Highlight, Settings, Trigger},
};
use eframe::egui::{self, Color32, RichText, Stroke};

#[derive(Default)]
pub struct Editor {
    recording: Option<Trigger>,
    preview_started: Option<f64>,
    pulse: u64,
    notice: Option<String>,
    preset: Option<&'static str>,
}

fn key_label(key: u32) -> String {
    match key {
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x10 => "Shift".into(),
        0x5B | 0x5C => "Win".into(),
        0x08 => "Backspace".into(),
        0x2E => "Delete".into(),
        0x2D => "Insert".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x20 => "Space".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x1B => "Esc".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(key).unwrap().to_string(),
        0x70..=0x87 => format!("F{}", key - 0x6F),
        other => format!("Key 0x{other:02X}"),
    }
}
fn hotkey_label(keys: &[u32]) -> String {
    let mut keys = keys.to_vec();
    keys.sort_by_key(|key| match *key {
        0x11 => 0,
        0x12 => 1,
        0x10 => 2,
        0x5B | 0x5C => 3,
        _ => 4,
    });
    keys.into_iter()
        .map(key_label)
        .collect::<Vec<_>>()
        .join(" + ")
}
fn slider(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    label: &str,
    default: u32,
) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 150.0).clamp(35.0, 200.0);
        ui.add(egui::Slider::new(value, range));
        if crate::design::compact_reset(ui)
            .on_hover_text(format!("Reset {label}"))
            .clicked()
        {
            *value = default;
        }
    });
}
impl Editor {
    fn cancel(&mut self, locator: Option<&Locator>) {
        self.recording = None;
        if let Some(locator) = locator {
            locator.record(false);
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &mut Settings, locator: Option<&Locator>) {
        let now = ui.input(|input| input.time);
        if let Some(locator) = locator {
            let pulse = locator.pulse();
            if pulse != self.pulse {
                self.pulse = pulse;
                self.preview_started = Some(now);
            }
            if let Some(keys) = locator.recorded() {
                match self.recording.take() {
                    Some(Trigger::CtrlTaps) if keys.len() == 1 => {
                        settings.highlight.repeat_key = keys[0];
                        self.notice = None;
                    }
                    Some(Trigger::CtrlTaps) => {
                        self.notice = Some("Choose one key for repeated activation.".into());
                    }
                    Some(Trigger::Hotkey) => {
                        settings.highlight.hotkey = keys;
                        self.notice = None;
                    }
                    None => {}
                }
            }
        }
        if self.recording.is_some() {
            ui.ctx().memory_mut(|memory| {
                if let Some(id) = memory.focused() {
                    memory.surrender_focus(id);
                }
            });
        }
        let before = settings.highlight.clone();
        let fill = ui.visuals().window_fill;
        let card_width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        ui.columns(2, |columns| {
            egui::Frame::new().fill(fill).corner_radius(14).inner_margin(14).show(&mut columns[0], |ui| {
                ui.set_width((card_width - 28.0).max(0.0));
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let mut clip = ui.clip_rect();
                clip.max.x = clip.max.x.min(ui.max_rect().right());
                ui.set_clip_rect(clip);
                ui.set_min_height(160.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
                ui.spacing_mut().interact_size.y = 26.0;
                ui.horizontal(|ui| {
                    let badge = if settings.highlight.trigger == Trigger::CtrlTaps { key_label(settings.highlight.repeat_key) } else { "Keys".to_owned() };
                    card_icon(ui, &badge);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let active = settings.ctrl_highlight;
                        let color = if active { Color32::from_rgb(73, 195, 120) } else { ui.visuals().weak_text_color() };
                        ui.scope(|ui| {
                            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(31, 110, 67);
                            ui.add_enabled(locator.is_some(), egui::Checkbox::new(&mut settings.ctrl_highlight, RichText::new(if active { "Enabled" } else { "Disabled" }).color(color)));
                        });
                    });
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Keyboard activation").size(17.0).strong());
                ui.label(RichText::new("Highlight your pointer with repeated key presses or a hotkey.").weak());
                ui.add_space(6.0);
                assigned_trigger(ui, &settings.highlight);
            let expanded = egui::CollapsingHeader::new("Configure activation and effect").id_salt("keyboard-configuration").show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).clamp(60.0, 200.0);
                ui.horizontal_wrapped(|ui| {
                    if crate::design::mode_button(ui, "Repeated key", settings.highlight.trigger == Trigger::CtrlTaps).clicked() { settings.highlight.trigger = Trigger::CtrlTaps; }
                    if crate::design::mode_button(ui, "Hotkey combination", settings.highlight.trigger == Trigger::Hotkey).clicked() { settings.highlight.trigger = Trigger::Hotkey; }
                });
                if settings.highlight.trigger == Trigger::CtrlTaps {
                    ui.label(RichText::new("Repeated key").strong());
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("repeat-key").width(110.0).selected_text(key_label(settings.highlight.repeat_key)).show_ui(ui, |ui| {
                            for key in [0x11, 0x12, 0x10, 0x20, 0x70, 0x71, 0x72, 0x73] { ui.selectable_value(&mut settings.highlight.repeat_key, key, key_label(key)); }
                        });
                        if crate::design::compact_reset(ui).on_hover_text("Reset key").clicked() { settings.highlight.repeat_key = 0x11; }
                    });
                    self.record_button(ui, locator, Trigger::CtrlTaps);
                    ui.label("Presses");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().slider_width = (ui.available_width() - 150.0).clamp(35.0, 200.0);
                        ui.add(egui::Slider::new(&mut settings.highlight.presses, 2..=6));
                        if crate::design::compact_reset(ui).on_hover_text("Reset presses").clicked() { settings.highlight.presses = 3; }
                    });
                    slider(ui, &mut settings.highlight.interval_ms, 250..=2000, "Time window (ms)", 650);
                } else {
                    ui.label(RichText::new("Hotkey combination").strong());
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("hotkey-combination").width(170.0).selected_text(hotkey_label(&settings.highlight.hotkey)).show_ui(ui, |ui| {
                            for keys in [
                                vec![0x11, 0x12],
                                vec![0x10, 0x11, 0x12],
                                vec![0x10, 0x11],
                                vec![0x10, 0x12],
                                vec![0x10, 0x11, 0x46],
                                vec![0x12, 0x71],
                            ] {
                                let label = hotkey_label(&keys);
                                if ui.selectable_value(&mut settings.highlight.hotkey, keys, label).clicked() { self.cancel(locator); }
                            }
                        });
                        if crate::design::compact_reset(ui).on_hover_text("Reset hotkey").clicked() { settings.highlight.hotkey = Highlight::default().hotkey; self.cancel(locator); }
                    });
                    self.record_button(ui, locator, Trigger::Hotkey);
                }
                if self.recording.is_some() { ui.label(RichText::new("Recording: press your key(s), then release all keys.").strong()); }
                if let Some(notice) = &self.notice { ui.label(notice); }
                ui.weak("Keys are passed through to other apps. Avoid shortcuts already in use.");
                ui.add_space(4.0);
                ui.label(RichText::new("Effect").strong());
                egui::ComboBox::from_id_salt("locator-effect").selected_text(match settings.highlight.effect { Effect::Pulse => "Pulse", Effect::Spotlight => "Spotlight", Effect::Crosshair => "Crosshair", Effect::Orbit => "Orbit", Effect::FocusBrackets => "Focus brackets" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.highlight.effect, Effect::Pulse, "Pulse");
                    ui.selectable_value(&mut settings.highlight.effect, Effect::Spotlight, "Spotlight");
                    ui.selectable_value(&mut settings.highlight.effect, Effect::Crosshair, "Crosshair");
                    ui.selectable_value(&mut settings.highlight.effect, Effect::Orbit, "Orbit");
                    ui.selectable_value(&mut settings.highlight.effect, Effect::FocusBrackets, "Focus brackets");
                });
                slider(ui, &mut settings.highlight.duration_ms, 200..=3000, "Duration (ms)", 1000);
                if settings.highlight.effect == Effect::Pulse {
                slider(ui, &mut settings.highlight.diameter, 48..=400, "Size (px)", 164);

                slider(ui, &mut settings.highlight.rings, 1..=10, "Rings", Highlight::default().rings);
                self.effect_colors(ui, &mut settings.highlight);
                } else if settings.highlight.effect == Effect::Spotlight {
                    slider(ui, &mut settings.highlight.spotlight_size, 80..=600, "Clear area size (px)", 240);
                    slider(ui, &mut settings.highlight.dimming, 10..=90, "Dimming (%)", 60);
                    slider(ui, &mut settings.highlight.softness, 0..=80, "Edge softness (px)", 24);
                    if crate::design::button(ui, "Reset spotlight").clicked() {
                        let defaults = Highlight::default();
                        settings.highlight.spotlight_size = defaults.spotlight_size;
                        settings.highlight.dimming = defaults.dimming;
                        settings.highlight.softness = defaults.softness;
                    }
                } else if settings.highlight.effect == Effect::Orbit {
                    slider(ui, &mut settings.highlight.orbit_radius, 20..=160, "Orbit radius (px)", 48);
                    slider(ui, &mut settings.highlight.orbit_speed, 25..=300, "Speed (%; 100 = 1 turn/s)", 100);
                    slider(ui, &mut settings.highlight.orbit_count, 1..=10, "Points", 3);
                    slider(ui, &mut settings.highlight.orbit_dot_size, 4..=24, "Point size (px)", 10);
                    slider(ui, &mut settings.highlight.orbit_trail, 0..=100, "Trail (%)", 45);
                    self.effect_colors(ui, &mut settings.highlight);
                } else if settings.highlight.effect == Effect::FocusBrackets {
                    slider(ui, &mut settings.highlight.brackets_size, 32..=240, "Focus size (px)", 80);
                    slider(ui, &mut settings.highlight.brackets_travel, 0..=120, "Inward travel (px)", 60);
                    slider(ui, &mut settings.highlight.brackets_width, 1..=12, "Line width (px)", 4);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Bracket color");
                        crate::color_picker::edit(ui, &mut settings.highlight.brackets_color);
                        if crate::design::compact_reset(ui).clicked() { settings.highlight.brackets_color = Highlight::default().brackets_color; }
                    });
                } else {
                    slider(ui, &mut settings.highlight.crosshair_width, 1..=12, "Line width (px)", 3);
                    slider(ui, &mut settings.highlight.crosshair_gap, 0..=100, "Cursor gap (px)", 24);
                    slider(ui, &mut settings.highlight.crosshair_opacity, 10..=100, "Opacity (%)", 90);
                    ui.checkbox(&mut settings.highlight.crosshair_fullscreen, "Full screen lines");
                    if !settings.highlight.crosshair_fullscreen { slider(ui, &mut settings.highlight.crosshair_length, 100..=1600, "Line length (px)", 400); }
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Line color");
                        crate::color_picker::edit(ui, &mut settings.highlight.crosshair_color);
                        if crate::design::compact_reset(ui).clicked() { settings.highlight.crosshair_color = Highlight::default().crosshair_color; }
                    });
                    if crate::design::button(ui, "Reset crosshair").clicked() {
                        let defaults = Highlight::default();
                        settings.highlight.crosshair_width = defaults.crosshair_width;
                        settings.highlight.crosshair_gap = defaults.crosshair_gap;
                        settings.highlight.crosshair_opacity = defaults.crosshair_opacity;
                        settings.highlight.crosshair_fullscreen = defaults.crosshair_fullscreen;
                        settings.highlight.crosshair_length = defaults.crosshair_length;
                        settings.highlight.crosshair_color = defaults.crosshair_color;
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if crate::design::button(ui, "Preview").clicked() { self.preview_started = Some(now); }
                    if ui.add_enabled(locator.is_some() && settings.ctrl_highlight, crate::design::ThemedButton::new("Test at cursor")).clicked() { if let Some(locator) = locator { locator.preview(); } }
                });
                if settings.highlight != before { self.preview_started = Some(now); }
                self.preview(ui, &settings.highlight, now);

            });
            if expanded.body_response.is_none() && self.recording.is_some() { self.cancel(locator); }
            });
            egui::Frame::new().fill(fill).corner_radius(14).inner_margin(14).show(&mut columns[1], |ui| {
                ui.set_width((card_width - 28.0).max(0.0));
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let mut clip = ui.clip_rect();
                clip.max.x = clip.max.x.min(ui.max_rect().right());
                ui.set_clip_rect(clip);
                ui.set_min_height(160.0);
                card_icon(ui, "~");
                ui.add_space(6.0);
                ui.label(RichText::new("Shake to find").size(17.0).strong());
                ui.label(RichText::new("Enlarge the pointer with a quick shake.").weak());
                ui.add_space(6.0);
                ui.label(RichText::new("Coming soon").weak());
            });
        });
        if self
            .recording
            .is_some_and(|mode| mode != settings.highlight.trigger)
        {
            self.cancel(locator);
        }
    }

    fn record_button(&mut self, ui: &mut egui::Ui, locator: Option<&Locator>, mode: Trigger) {
        let label = if self.recording.is_some() {
            "Cancel recording"
        } else if mode == Trigger::CtrlTaps {
            "Record repeated key"
        } else {
            "Record hotkey"
        };
        if ui
            .add_enabled(locator.is_some(), crate::design::ThemedButton::new(label))
            .clicked()
        {
            if self.recording.is_some() {
                self.cancel(locator);
            } else {
                self.recording = Some(mode);
                self.notice = None;
                if let Some(locator) = locator {
                    locator.record(true);
                }
            }
        }
    }
    fn effect_colors(&mut self, ui: &mut egui::Ui, config: &mut Highlight) {
        let orbit = config.effect == Effect::Orbit;
        let count = |config: &Highlight| if orbit { config.orbit_count } else { config.rings } as usize;
        ui.horizontal_wrapped(|ui| {
            ui.label("Color presets");
            egui::ComboBox::from_id_salt("color-presets")
                .selected_text(self.preset.unwrap_or("Choose preset"))
                .show_ui(ui, |ui| {
                    for (name, colors) in [
                        (
                            "Rainbow",
                            vec![
                                [255, 70, 80],
                                [255, 150, 50],
                                [255, 225, 60],
                                [80, 220, 110],
                                [60, 190, 255],
                                [95, 100, 255],
                                [205, 80, 240],
                            ],
                        ),
                        (
                            "Ocean",
                            vec![[40, 130, 255], [50, 220, 230], [140, 245, 255]],
                        ),
                        (
                            "Blossom",
                            vec![[255, 180, 210], [245, 105, 170], [195, 155, 240]],
                        ),
                        (
                            "Ice",
                            vec![[235, 250, 255], [100, 220, 255], [100, 150, 255]],
                        ),
                        (
                            "Forest",
                            vec![[40, 170, 100], [140, 225, 85], [225, 245, 130]],
                        ),
                        ("Neon", vec![[255, 45, 190], [85, 255, 170], [120, 85, 255]]),
                        ("Fire", vec![[255, 55, 35], [255, 140, 25], [255, 225, 100]]),
                    ] {
                        if ui
                            .selectable_label(self.preset == Some(name), name)
                            .clicked()
                        {
                            self.preset = Some(name);
                            ui.close_menu();
                            if orbit {
                                config.orbit_count = colors.len() as u32;
                            } else {
                                config.rings = colors.len() as u32;
                            }
                            config.ring_colors =
                                (0..10).map(|index| colors[index % colors.len()]).collect();
                        }
                    }
                });
            if crate::design::button(ui, "Reset colors").clicked() {
                config.color = Highlight::default().color;
                config.ring_colors.clear();
                self.preset = None;
            }
        });
        while config.ring_colors.len() < count(config) {
            config.ring_colors.push(config.color);
        }
        let groups = if ui.available_width() >= 344.0 { 2 } else { 1 };
        egui::Grid::new("ring-color-grid")
            .min_col_width(0.0)
            .num_columns(groups * 3)
            .spacing(egui::vec2(8.0, 6.0))
            .show(ui, |ui| {
                for index in 0..count(config) {
                    ui.add(
                        egui::Label::new(format!(
                            "{} {}",
                            if orbit { "Point" } else { "Ring" },
                            index + 1
                        ))
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                    if ui
                        .push_id(("ring", index), |ui| {
                            crate::color_picker::edit(ui, &mut config.ring_colors[index])
                        })
                        .inner
                        .changed()
                    {
                        self.preset = None;
                    }
                    if crate::design::compact_reset(ui).clicked() {
                        config.ring_colors[index] = Highlight::default().color;
                        self.preset = None;
                    }

                    if (index + 1) % groups == 0 {
                        ui.end_row();
                    }
                }
            });
    }
    fn preview(&mut self, ui: &mut egui::Ui, config: &Highlight, now: f64) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(190.0), 90.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        let preview_bg = if config.effect == Effect::Spotlight {
            ui.visuals().widgets.inactive.bg_fill
        } else {
            ui.visuals().extreme_bg_color
        };
        painter.rect_filled(rect, 10.0, preview_bg);
        let center = rect.center();
        if let Some(started) = self.preview_started {
            let progress = ((now - started) * 1000.0 / config.duration_ms as f64) as f32;
            if progress < 1.0 {
                let fade =
                    (progress / 0.1).clamp(0.0, 1.0) * ((1.0 - progress) / 0.25).clamp(0.0, 1.0);
                if config.effect == Effect::Pulse {
                    let scale = ((rect.width().min(rect.height()) - 18.0)
                        / (config.diameter as f32 + 32.0))
                        .min(1.0);
                    let radius = (12.0 + (config.diameter as f32 / 2.0 - 12.0) * progress) * scale;
                    let fade = (1.0 - progress).powf(0.65);
                    for ring in 0..config.rings {
                        let rgb = config.ring_color(ring);
                        for glow in (1..=4).rev() {
                            let alpha = (fade * if glow == 1 { 240.0 } else { 22.0 }) as u8;
                            painter.circle_stroke(
                                center,
                                config.ring_radius(radius, ring),
                                Stroke::new(
                                    glow as f32 * 1.5 * scale,
                                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], alpha),
                                ),
                            );
                        }
                    }
                } else if config.effect == Effect::Spotlight {
                    let painter = painter.with_clip_rect(rect);
                    let dim = config.dimming as f32 / 100.0 * fade;
                    painter.rect_filled(rect, 10.0, Color32::from_black_alpha((dim * 255.0) as u8));
                    let radius = config.spotlight_size as f32 / 1200.0 * rect.height();
                    let softness = config.softness as f32 / 600.0 * rect.height();
                    let base = preview_bg;
                    for step in (0..=20).rev() {
                        let factor = step as f32 / 20.0;
                        let color = Color32::from_rgba_unmultiplied(
                            base.r(),
                            base.g(),
                            base.b(),
                            ((1.0 - factor) * 255.0) as u8,
                        );
                        painter.circle_filled(center, radius + softness * factor, color);
                    }
                } else if matches!(config.effect, Effect::Orbit | Effect::FocusBrackets) {
                    let painter = painter.with_clip_rect(rect);
                    let scale = ((rect.width().min(rect.height()) - 14.0)
                        / (crate::effect_shapes::extent(config) * 2.0))
                        .min(1.0);
                    for shape in crate::effect_shapes::segments(config, progress) {
                        let rgb = shape.color;
                        let a = center + egui::vec2(shape.a[0], shape.a[1]) * scale;
                        let b = center + egui::vec2(shape.b[0], shape.b[1]) * scale;
                        let color = Color32::from_rgba_unmultiplied(
                            rgb[0],
                            rgb[1],
                            rgb[2],
                            (fade * shape.alpha * 255.0) as u8,
                        );
                        if shape.a == shape.b {
                            painter.circle_filled(a, shape.radius * scale, color);
                        } else {
                            painter.line_segment(
                                [a, b],
                                Stroke::new((shape.radius * 2.0 * scale).max(0.5), color),
                            );
                            painter.circle_filled(a, shape.radius * scale, color);
                            painter.circle_filled(b, shape.radius * scale, color);
                        }
                    }
                } else {
                    let painter = painter.with_clip_rect(rect);
                    let rgb = config.crosshair_color;
                    let color = Color32::from_rgba_unmultiplied(
                        rgb[0],
                        rgb[1],
                        rgb[2],
                        (fade * config.crosshair_opacity as f32 * 2.55) as u8,
                    );
                    let gap = config.crosshair_gap as f32 * 0.15;
                    let width = (config.crosshair_width as f32 * 0.4).max(1.0);
                    let half = if config.crosshair_fullscreen {
                        rect.width()
                    } else {
                        config.crosshair_length as f32 * 0.15
                    };
                    let stroke = Stroke::new(width, color);
                    painter.line_segment(
                        [
                            center - egui::vec2(half / 2.0, 0.0),
                            center - egui::vec2(gap, 0.0),
                        ],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            center + egui::vec2(gap, 0.0),
                            center + egui::vec2(half / 2.0, 0.0),
                        ],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            center - egui::vec2(0.0, half / 2.0),
                            center - egui::vec2(0.0, gap),
                        ],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            center + egui::vec2(0.0, gap),
                            center + egui::vec2(0.0, half / 2.0),
                        ],
                        stroke,
                    );
                }
                ui.ctx().request_repaint();
            } else {
                self.preview_started = None;
            }
        }
        let vertices = [
            egui::vec2(0.0, 0.0),
            egui::vec2(0.0, 18.0),
            egui::vec2(4.5, 13.5),
            egui::vec2(9.0, 20.0),
            egui::vec2(12.0, 18.0),
            egui::vec2(7.5, 11.0),
            egui::vec2(15.0, 10.0),
        ];
        let mut mesh = egui::Mesh::default();
        for offset in vertices {
            mesh.colored_vertex(center + offset, Color32::WHITE);
        }
        for [a, b, c] in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
            mesh.add_triangle(a, b, c);
        }
        painter.add(egui::Shape::mesh(mesh));
    }
}

fn card_icon(ui: &mut egui::Ui, label: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 36.0), egui::Sense::hover());
    let color = ui.visuals().hyperlink_color;
    ui.painter()
        .rect_filled(rect, 9.0, color.gamma_multiply(0.18));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        color,
    );
}

fn assigned_trigger(ui: &mut egui::Ui, config: &Highlight) {
    ui.label(
        RichText::new(if config.trigger == Trigger::CtrlTaps {
            "Assigned key"
        } else {
            "Assigned hotkey"
        })
        .size(12.0)
        .weak(),
    );
    let labels: Vec<String> = match config.trigger {
        Trigger::CtrlTaps => vec![key_label(config.repeat_key)],
        Trigger::Hotkey => hotkey_label(&config.hotkey)
            .split(" + ")
            .map(str::to_owned)
            .collect(),
    };
    ui.horizontal_wrapped(|ui| {
        for (index, label) in labels.iter().enumerate() {
            if index > 0 {
                ui.label("+");
            }
            egui::Frame::new()
                .fill(ui.visuals().widgets.inactive.bg_fill)
                .stroke(Stroke::new(1.0_f32, ui.visuals().hyperlink_color))
                .corner_radius(5)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(RichText::new(label).strong());
                });
        }
        if config.trigger == Trigger::CtrlTaps {
            ui.label(RichText::new(format!("× {} presses", config.presses)).strong());
        }
    });
    ui.add_space(6.0);
}
