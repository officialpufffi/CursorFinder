use crate::{
    locator::Locator,
    settings::{Highlight, Settings, Trigger},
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
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::Slider::new(value, range));
        if crate::design::button(ui, "Reset")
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
        ui.columns(2, |columns| {
            egui::Frame::new().fill(fill).corner_radius(14).inner_margin(14).show(&mut columns[0], |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(160.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                ui.spacing_mut().button_padding = egui::vec2(10.0, 5.0);
                ui.spacing_mut().interact_size.y = 26.0;
                ui.horizontal(|ui| {
                    card_icon(ui, "Ctrl");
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
            let expanded = egui::CollapsingHeader::new("Configure activation and effect").id_salt("keyboard-configuration").show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).clamp(60.0, 200.0);
                let selected = match settings.highlight.trigger {
                    Trigger::CtrlTaps => format!("{} × {}", key_label(settings.highlight.repeat_key), settings.highlight.presses),
                    Trigger::Hotkey => hotkey_label(&settings.highlight.hotkey),
                };
                ui.label(RichText::new(format!("Selected: {selected}")).strong());
                ui.horizontal_wrapped(|ui| {
                    if crate::design::button(ui, "Repeated key").clicked() { settings.highlight.trigger = Trigger::CtrlTaps; }
                    if crate::design::button(ui, "Hotkey combination").clicked() { settings.highlight.trigger = Trigger::Hotkey; }
                    if crate::design::button(ui, "Reset activation").clicked() {
                        let defaults = Highlight::default();
                        settings.highlight.trigger = defaults.trigger;
                        settings.highlight.repeat_key = defaults.repeat_key;
                        settings.highlight.presses = defaults.presses;
                        settings.highlight.interval_ms = defaults.interval_ms;
                        settings.highlight.hotkey = defaults.hotkey;
                        self.cancel(locator);
                    }
                });
                if settings.highlight.trigger == Trigger::CtrlTaps {
                    ui.horizontal_wrapped(|ui| {
                        egui::ComboBox::from_id_salt("repeat-key").selected_text(key_label(settings.highlight.repeat_key)).show_ui(ui, |ui| {
                            for key in [0x11, 0x12, 0x10, 0x20, 0x70, 0x71, 0x72, 0x73] { ui.selectable_value(&mut settings.highlight.repeat_key, key, key_label(key)); }
                        });
                        if crate::design::button(ui, "Reset key").clicked() { settings.highlight.repeat_key = 0x11; }
                        ui.label("Presses"); ui.add(egui::Slider::new(&mut settings.highlight.presses, 2..=6));
                        if crate::design::button(ui, "Reset presses").clicked() { settings.highlight.presses = 3; }
                    });
                    slider(ui, &mut settings.highlight.interval_ms, 250..=2000, "Time window (ms)", 650);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(locator.is_some(), crate::design::ThemedButton::new(if self.recording.is_some() { "Cancel recording" } else if settings.highlight.trigger == Trigger::CtrlTaps { "Record repeated key" } else { "Record hotkey" })).clicked() {
                        if self.recording.is_some() { self.cancel(locator); }
                        else { self.recording = Some(settings.highlight.trigger); self.notice = None; if let Some(locator) = locator { locator.record(true); } }
                    }
                    if settings.highlight.trigger == Trigger::Hotkey {
                        if crate::design::button(ui, "Reset hotkey").clicked() { settings.highlight.hotkey = Highlight::default().hotkey; self.cancel(locator); }
                        for (label, keys) in [("Ctrl + Alt", vec![0x11, 0x12]), ("Ctrl + Alt + Shift", vec![0x10, 0x11, 0x12])] {
                            if crate::design::button(ui, label).clicked() { settings.highlight.hotkey = keys; self.cancel(locator); }
                        }
                    }
                });
                if self.recording.is_some() { ui.label(RichText::new("Recording: press your key(s), then release all keys.").strong()); }
                if let Some(notice) = &self.notice { ui.label(notice); }
                ui.weak("Keys are passed through to other apps. Avoid shortcuts already in use.");
                ui.add_space(4.0);
                slider(ui, &mut settings.highlight.diameter, 48..=400, "Size (px)", 164);
                slider(ui, &mut settings.highlight.duration_ms, 200..=3000, "Duration (ms)", 750);
                slider(ui, &mut settings.highlight.rings, 1..=10, "Rings", 1);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Color presets");
                    egui::ComboBox::from_id_salt("color-presets").selected_text(self.preset.unwrap_or("Choose preset")).show_ui(ui, |ui| {
                    for (name, colors) in [
                        ("Rainbow", vec![[255,70,80], [255,150,50], [255,225,60], [80,220,110], [60,190,255], [95,100,255], [205,80,240]]),
                        ("Ocean", vec![[40,130,255], [50,220,230], [140,245,255]]),
                        ("Sunset", vec![[255,95,80], [255,170,55], [220,70,180]]),
                        ("Ice", vec![[235,250,255], [100,220,255], [100,150,255]]),
                        ("Forest", vec![[40,170,100], [140,225,85], [225,245,130]]),
                        ("Neon", vec![[255,45,190], [85,255,170], [120,85,255]]),
                        ("Fire", vec![[255,55,35], [255,140,25], [255,225,100]]),
                    ] {
                        if ui.selectable_label(self.preset == Some(name), name).clicked() {
                            self.preset = Some(name);
                            ui.close_menu();
                            settings.highlight.rings = colors.len() as u32;
                            settings.highlight.ring_colors = (0..10).map(|index| colors[index % colors.len()]).collect();
                        }
                    }
                    });
                    if crate::design::button(ui, "Reset colors").clicked() { settings.highlight.color = Highlight::default().color; settings.highlight.ring_colors.clear(); self.preset = None; }
                });
                let config = &mut settings.highlight;
                while config.ring_colors.len() < config.rings as usize { config.ring_colors.push(config.color); }
                let groups = ((ui.available_width() / 215.0).floor() as usize).clamp(1, 3);
                egui::Grid::new("ring-color-grid").num_columns(groups * 3).spacing(egui::vec2(8.0, 6.0)).show(ui, |ui| {
                    for index in 0..config.rings as usize {

                            ui.add(egui::Label::new(format!("Ring {}", index + 1)).wrap_mode(egui::TextWrapMode::Extend));
                            if ui.push_id(("ring", index), |ui| ui.color_edit_button_srgb(&mut config.ring_colors[index])).inner.changed() { self.preset = None; }
                            if crate::design::compact_reset(ui).clicked() { config.ring_colors[index] = Highlight::default().color; self.preset = None; }

                        if (index + 1) % groups == 0 { ui.end_row(); }
                    }
                });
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
                ui.set_width(ui.available_width());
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

    fn preview(&mut self, ui: &mut egui::Ui, config: &Highlight, now: f64) {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(190.0), 90.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        painter.rect_filled(rect, 10.0, ui.visuals().extreme_bg_color);
        let center = rect.center();
        if let Some(started) = self.preview_started {
            let progress = ((now - started) * 1000.0 / config.duration_ms as f64) as f32;
            if progress < 1.0 {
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
