use crate::{
    locator::Locator,
    settings::{Effect, EffectStyle, Highlight, Settings, Trigger},
};
use eframe::egui::{self, Color32, RichText};

#[derive(Default)]
pub struct Editor {
    recording: Option<Trigger>,
    collapse_keyboard: bool,
    collapse_shake: bool,
    preview_started: Option<f64>,
    pulse: u64,
    notice: Option<String>,
    preset: Option<&'static str>,
    trail_preset: Option<&'static str>,
    shake_preset: Option<&'static str>,
    shake_trail_preset: Option<&'static str>,
    shake_preview_started: Option<f64>,
}

fn key_label(key: u32) -> String {
    let label: String = match key {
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
    };
    crate::i18n::t(&label)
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
    let label = crate::i18n::t(label);
    ui.label(&label);
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width =
            (ui.available_width() - crate::design::reset_width(ui) - 85.0).clamp(25.0, 200.0);
        ui.add(egui::Slider::new(value, range));
        if crate::design::compact_reset(ui)
            .on_hover_text(crate::i18n::t(&(format!("Reset {label}"))))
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
        let before_shake = settings.shake.style.clone();
        let fill = ui.visuals().window_fill;
        let card_width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
        let frame = egui::Frame::new()
            .fill(fill)
            .corner_radius(14)
            .inner_margin(14);
        ui.columns(2, |columns| {
            let keyboard_open_body;
            let shake_open_body;
            let mut keyboard_card = frame.begin(&mut columns[0]);
            {
                let ui = &mut keyboard_card.content_ui;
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
                    let badge = if settings.highlight.trigger == Trigger::CtrlTaps {
                        key_label(settings.highlight.repeat_key)
                    } else {
                        "Keys".to_owned()
                    };
                    card_icon(ui, &badge);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let active = settings.ctrl_highlight;
                        let color = if active {
                            Color32::from_rgb(73, 195, 120)
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        ui.scope(|ui| {
                            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(31, 110, 67);
                            ui.add_enabled(
                                locator.is_some(),
                                egui::Checkbox::new(
                                    &mut settings.ctrl_highlight,
                                    RichText::new(crate::i18n::t(
                                        &(if active { "Enabled" } else { "Disabled" }),
                                    ))
                                    .color(color),
                                ),
                            );
                        });
                    });
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(crate::i18n::t("Keyboard activation"))
                        .size(17.0)
                        .strong(),
                );
                card_description(
                    ui,
                    "Highlight your pointer with repeated key presses or a hotkey.",
                );
                ui.add_space(6.0);
                ui.label(RichText::new(settings.highlight.effect.label()).strong());
                let mut close_keyboard = false;
                let keyboard_open = if std::mem::take(&mut self.collapse_keyboard) {
                    Some(false)
                } else {
                    None
                };
                let expanded =
                    egui::CollapsingHeader::new(crate::i18n::t("Configure activation and effect"))
                        .id_salt("keyboard-configuration")
                        .open(keyboard_open)
                        .show(ui, |ui| {
                            ui.spacing_mut().slider_width =
                                (ui.available_width() - 70.0).clamp(60.0, 200.0);
                            ui.horizontal_wrapped(|ui| {
                                if crate::design::mode_button(
                                    ui,
                                    "Repeated key",
                                    settings.highlight.trigger == Trigger::CtrlTaps,
                                )
                                .clicked()
                                {
                                    settings.highlight.trigger = Trigger::CtrlTaps;
                                }
                                if crate::design::mode_button(
                                    ui,
                                    "Hotkey combination",
                                    settings.highlight.trigger == Trigger::Hotkey,
                                )
                                .clicked()
                                {
                                    settings.highlight.trigger = Trigger::Hotkey;
                                }
                            });
                            if settings.highlight.trigger == Trigger::CtrlTaps {
                                ui.label(RichText::new(crate::i18n::t("Repeated key")).strong());
                                ui.horizontal_wrapped(|ui| {
                                    egui::ComboBox::from_id_salt("repeat-key")
                                        .width(110.0)
                                        .selected_text(crate::i18n::t(
                                            &(key_label(settings.highlight.repeat_key)),
                                        ))
                                        .show_ui(ui, |ui| {
                                            for key in
                                                [0x11, 0x12, 0x10, 0x20, 0x70, 0x71, 0x72, 0x73]
                                            {
                                                ui.selectable_value(
                                                    &mut settings.highlight.repeat_key,
                                                    key,
                                                    key_label(key),
                                                );
                                            }
                                        });
                                    if crate::design::compact_reset(ui)
                                        .on_hover_text(crate::i18n::t("Reset key"))
                                        .clicked()
                                    {
                                        settings.highlight.repeat_key = 0x11;
                                    }
                                });
                                self.record_button(ui, locator, Trigger::CtrlTaps);
                                ui.label(crate::i18n::t("Presses"));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().slider_width = (ui.available_width()
                                        - crate::design::reset_width(ui)
                                        - 85.0)
                                        .clamp(25.0, 200.0);
                                    ui.add(egui::Slider::new(
                                        &mut settings.highlight.presses,
                                        2..=6,
                                    ));
                                    if crate::design::compact_reset(ui)
                                        .on_hover_text(crate::i18n::t("Reset presses"))
                                        .clicked()
                                    {
                                        settings.highlight.presses = 3;
                                    }
                                });
                                slider(
                                    ui,
                                    &mut settings.highlight.interval_ms,
                                    250..=2000,
                                    "Time window (ms)",
                                    650,
                                );
                            } else {
                                ui.label(
                                    RichText::new(crate::i18n::t("Hotkey combination")).strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    egui::ComboBox::from_id_salt("hotkey-combination")
                                        .width(170.0)
                                        .selected_text(crate::i18n::t(
                                            &(hotkey_label(&settings.highlight.hotkey)),
                                        ))
                                        .show_ui(ui, |ui| {
                                            for keys in [
                                                vec![0x11, 0x12],
                                                vec![0x10, 0x11, 0x12],
                                                vec![0x10, 0x11],
                                                vec![0x10, 0x12],
                                                vec![0x10, 0x11, 0x46],
                                                vec![0x12, 0x71],
                                            ] {
                                                let label = hotkey_label(&keys);
                                                if ui
                                                    .selectable_value(
                                                        &mut settings.highlight.hotkey,
                                                        keys,
                                                        crate::i18n::t(&(label)),
                                                    )
                                                    .clicked()
                                                {
                                                    self.cancel(locator);
                                                }
                                            }
                                        });
                                    if crate::design::compact_reset(ui)
                                        .on_hover_text(crate::i18n::t("Reset hotkey"))
                                        .clicked()
                                    {
                                        settings.highlight.hotkey = Highlight::default().hotkey;
                                        self.cancel(locator);
                                    }
                                });
                                self.record_button(ui, locator, Trigger::Hotkey);
                            }
                            if self.recording.is_some() {
                                ui.label(
                                    RichText::new(crate::i18n::t(
                                        "Recording: press your key(s), then release all keys.",
                                    ))
                                    .strong(),
                                );
                            }
                            if let Some(notice) = &self.notice {
                                ui.label(crate::i18n::t(&(notice)));
                            }
                            ui.weak(crate::i18n::t(
                        "Keys are passed through to other apps. Avoid shortcuts already in use.",
                    ));
                            ui.add_space(4.0);
                            ui.push_id("keyboard-effects", |ui| {
                                self.effect_options(ui, &mut settings.highlight.style, false)
                            });
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        locator.is_some() && settings.ctrl_highlight,
                                        crate::design::ThemedButton::new(crate::i18n::t(
                                            "Test at cursor",
                                        )),
                                    )
                                    .clicked()
                                {
                                    if let Some(locator) = locator {
                                        locator.preview();
                                    }
                                }
                            });
                            if settings.highlight != before {
                                self.preview_started = Some(now);
                            }
                            self.preview(ui, &settings.highlight, now);
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if crate::design::button(ui, "Close  \u{2191}").clicked() {
                                            close_keyboard = true;
                                        }
                                    },
                                );
                            });
                        });
                if close_keyboard {
                    self.collapse_keyboard = true;
                    ui.ctx().request_repaint();
                    self.cancel(locator);
                }
                if expanded.body_response.is_none() {
                    self.preview_started = None;
                }
                if expanded.body_response.is_none() && self.recording.is_some() {
                    self.cancel(locator);
                }
                keyboard_open_body = expanded.body_response.is_some();
            }
            let mut shake_card = frame.begin(&mut columns[1]);
            {
                let ui = &mut shake_card.content_ui;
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
                    card_icon(ui, "~");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let active = settings.shake.enabled;
                        let color = if active {
                            Color32::from_rgb(73, 195, 120)
                        } else {
                            ui.visuals().weak_text_color()
                        };
                        ui.scope(|ui| {
                            ui.visuals_mut().selection.bg_fill = Color32::from_rgb(31, 110, 67);
                            ui.add_enabled(
                                locator.is_some(),
                                egui::Checkbox::new(
                                    &mut settings.shake.enabled,
                                    RichText::new(crate::i18n::t(
                                        &(if active { "Enabled" } else { "Disabled" }),
                                    ))
                                    .color(color),
                                ),
                            );
                        });
                    });
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(crate::i18n::t("Shake to find"))
                        .size(17.0)
                        .strong(),
                );
                card_description(
                    ui,
                    "Move your mouse back and forth or in circles to find it.",
                );
                ui.add_space(6.0);
                ui.label(RichText::new(settings.shake.effect.label()).strong());
                let mut close_shake = false;
                let shake_open = if std::mem::take(&mut self.collapse_shake) {
                    Some(false)
                } else {
                    None
                };
                let shake_expanded =
                    egui::CollapsingHeader::new(crate::i18n::t("Configure detection and effect"))
                        .id_salt("shake-configuration")
                        .open(shake_open)
                        .show(ui, |ui| {
                            ui.label(RichText::new(crate::i18n::t("Shake detection")).strong());
                            slider(
                                ui,
                                &mut settings.shake.sensitivity,
                                1..=100,
                                "Sensitivity (%)",
                                65,
                            );
                            ui.label(
                                RichText::new(crate::i18n::t(
                                    "Higher sensitivity needs smaller movements.",
                                ))
                                .small()
                                .weak(),
                            );
                            slider(
                                ui,
                                &mut settings.shake.reversals,
                                2..=10,
                                "Direction changes",
                                5,
                            );
                            slider(
                                ui,
                                &mut settings.shake.interval_ms,
                                250..=2000,
                                "Time per direction change (ms)",
                                500,
                            );
                            ui.add_space(4.0);
                            ui.push_id("shake-effects", |ui| {
                                self.effect_options(ui, &mut settings.shake.style, true)
                            });
                            if ui
                                .add_enabled(
                                    locator.is_some() && settings.shake.enabled,
                                    crate::design::ThemedButton::new(crate::i18n::t(
                                        "Test at cursor",
                                    )),
                                )
                                .clicked()
                            {
                                if let Some(locator) = locator {
                                    locator.preview_shake();
                                }
                            }
                            if settings.shake.style != before_shake {
                                self.shake_preview_started = Some(now);
                            }
                            let started = *self.shake_preview_started.get_or_insert(now);
                            crate::effect_preview::show(
                                ui,
                                &settings.shake.style,
                                (now - started) as f32,
                                true,
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if crate::design::button(ui, "Close  \u{2191}").clicked() {
                                            close_shake = true;
                                        }
                                    },
                                );
                            });
                        });
                if close_shake {
                    self.collapse_shake = true;
                    ui.ctx().request_repaint();
                }
                if shake_expanded.body_response.is_none() {
                    self.shake_preview_started = None;
                }

                shake_open_body = shake_expanded.body_response.is_some();
            }
            if !keyboard_open_body && !shake_open_body {
                let height = keyboard_card
                    .content_ui
                    .min_rect()
                    .height()
                    .max(shake_card.content_ui.min_rect().height());
                let bottom = keyboard_card.content_ui.min_rect().top() + height;
                keyboard_card.content_ui.expand_to_include_y(bottom);
                let bottom = shake_card.content_ui.min_rect().top() + height;
                shake_card.content_ui.expand_to_include_y(bottom);
            }
            keyboard_card.end(&mut columns[0]);
            shake_card.end(&mut columns[1]);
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
            .add_enabled(
                locator.is_some(),
                crate::design::ThemedButton::new(crate::i18n::t(&(label))),
            )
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
    #[cfg(debug_assertions)]
    pub(crate) fn export_effect_options(&mut self, ui: &mut egui::Ui, config: &mut EffectStyle) {
        self.effect_options(ui, config, true);
    }

    fn effect_options(&mut self, ui: &mut egui::Ui, config: &mut EffectStyle, shake: bool) {
        ui.label(RichText::new(crate::i18n::t("Effect")).strong());
        egui::ComboBox::from_id_salt("effect")
            .selected_text(crate::i18n::t(&(config.effect.label())))
            .show_ui(ui, |ui| {
                for effect in Effect::ALL {
                    ui.selectable_value(&mut config.effect, effect, effect.label());
                }
            });
        slider(
            ui,
            &mut config.duration_ms,
            if shake { 300..=3000 } else { 200..=3000 },
            if shake {
                "Hold after shaking (ms)"
            } else {
                "Duration (ms)"
            },
            1000,
        );
        if config.effect == Effect::Pulse {
            slider(ui, &mut config.diameter, 48..=400, "Size (px)", 164);

            slider(
                ui,
                &mut config.rings,
                1..=10,
                "Rings",
                Highlight::default().rings,
            );
            if shake {
                slider(
                    ui,
                    &mut config.cycle_ms,
                    200..=3000,
                    "Cycle duration (ms)",
                    1000,
                );
            }
            self.effect_colors(ui, config, shake);
        } else if config.effect == Effect::Spotlight {
            slider(
                ui,
                &mut config.spotlight_size,
                80..=600,
                "Clear area size (px)",
                240,
            );
            slider(ui, &mut config.dimming, 10..=90, "Dimming (%)", 60);
            slider(ui, &mut config.softness, 0..=80, "Edge softness (px)", 24);
            if crate::design::button(ui, "Reset spotlight").clicked() {
                let defaults = Highlight::default();
                config.spotlight_size = defaults.spotlight_size;
                config.dimming = defaults.dimming;
                config.softness = defaults.softness;
            }
        } else if config.effect == Effect::Orbit {
            slider(
                ui,
                &mut config.orbit_radius,
                20..=160,
                "Orbit radius (px)",
                48,
            );
            slider(
                ui,
                &mut config.orbit_speed,
                25..=300,
                "Speed (%; 100 = 1 turn/s)",
                100,
            );
            slider(ui, &mut config.orbit_count, 1..=10, "Points", 3);
            slider(
                ui,
                &mut config.orbit_dot_size,
                4..=24,
                "Point size (px)",
                10,
            );
            slider(ui, &mut config.orbit_trail, 0..=100, "Trail (%)", 45);
            self.effect_colors(ui, config, shake);
        } else if config.effect == Effect::FocusBrackets {
            slider(
                ui,
                &mut config.brackets_size,
                32..=240,
                "Focus size (px)",
                80,
            );
            slider(
                ui,
                &mut config.brackets_travel,
                0..=120,
                "Inward travel (px)",
                60,
            );
            slider(ui, &mut config.brackets_width, 1..=12, "Line width (px)", 4);
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::t("Bracket color"));
                crate::color_picker::edit(ui, &mut config.brackets_color);
                if crate::design::compact_reset(ui).clicked() {
                    config.brackets_color = Highlight::default().brackets_color;
                }
            });
        } else if config.effect == Effect::Magnify {
            slider(
                ui,
                &mut config.scale_percent,
                125..=6000,
                "Maximum cursor size (%)",
                800,
            );
            slider(
                ui,
                &mut config.growth_ms,
                300..=8000,
                "Time to maximum size (ms)",
                1800,
            );
            ui.label(
                RichText::new(crate::i18n::t("Uses your current Windows cursor."))
                    .small()
                    .weak(),
            );
        } else if config.effect == Effect::Halo {
            slider(ui, &mut config.halo_size, 48..=500, "Size (px)", 160);
            slider(ui, &mut config.halo_softness, 5..=100, "Softness (%)", 60);
            slider(ui, &mut config.halo_opacity, 10..=100, "Brightness (%)", 65);
            slider(
                ui,
                &mut config.halo_motion,
                0..=100,
                "Motion response (%)",
                75,
            );
            single_color(ui, "Halo color", &mut config.halo_color, [90, 220, 255]);
        } else if config.effect == Effect::Trail {
            slider(ui, &mut config.trail_width, 2..=40, "Width (px)", 10);
            slider(ui, &mut config.trail_length, 100..=1600, "Length (px)", 600);
            slider(
                ui,
                &mut config.trail_fade_ms,
                100..=2000,
                "Fade time (ms)",
                700,
            );
            slider(ui, &mut config.trail_opacity, 10..=100, "Opacity (%)", 85);
            slider(ui, &mut config.trail_colors_count, 1..=10, "Colors", 3);
            let preset = if shake {
                &mut self.shake_trail_preset
            } else {
                &mut self.trail_preset
            };
            Self::palette(
                ui,
                &mut config.trail_colors,
                &mut config.trail_color,
                &mut config.trail_colors_count,
                preset,
                "Color",
            );
        } else {
            slider(
                ui,
                &mut config.crosshair_width,
                1..=12,
                "Line width (px)",
                3,
            );
            slider(
                ui,
                &mut config.crosshair_gap,
                0..=100,
                "Cursor gap (px)",
                24,
            );
            slider(
                ui,
                &mut config.crosshair_opacity,
                10..=100,
                "Opacity (%)",
                90,
            );
            ui.checkbox(
                &mut config.crosshair_fullscreen,
                crate::i18n::t("Full screen lines"),
            );
            if !config.crosshair_fullscreen {
                slider(
                    ui,
                    &mut config.crosshair_length,
                    100..=1600,
                    "Line length (px)",
                    400,
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::t("Line color"));
                crate::color_picker::edit(ui, &mut config.crosshair_color);
                if crate::design::compact_reset(ui).clicked() {
                    config.crosshair_color = Highlight::default().crosshair_color;
                }
            });
            if crate::design::button(ui, "Reset crosshair").clicked() {
                let defaults = Highlight::default();
                config.crosshair_width = defaults.crosshair_width;
                config.crosshair_gap = defaults.crosshair_gap;
                config.crosshair_opacity = defaults.crosshair_opacity;
                config.crosshair_fullscreen = defaults.crosshair_fullscreen;
                config.crosshair_length = defaults.crosshair_length;
                config.crosshair_color = defaults.crosshair_color;
            }
        }
    }
    fn effect_colors(&mut self, ui: &mut egui::Ui, config: &mut EffectStyle, shake: bool) {
        let orbit = config.effect == Effect::Orbit;
        let count = if orbit {
            &mut config.orbit_count
        } else {
            &mut config.rings
        };
        ui.push_id("keyboard-colors", |ui| {
            Self::palette(
                ui,
                &mut config.ring_colors,
                &mut config.color,
                count,
                if shake {
                    &mut self.shake_preset
                } else {
                    &mut self.preset
                },
                if orbit { "Point" } else { "Ring" },
            )
        });
    }

    fn palette(
        ui: &mut egui::Ui,
        colors: &mut Vec<[u8; 3]>,
        fallback: &mut [u8; 3],
        count: &mut u32,
        preset: &mut Option<&'static str>,
        noun: &str,
    ) {
        let noun = crate::i18n::t(noun);
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::t("Color presets"));
            egui::ComboBox::from_id_salt("color-presets")
                .selected_text(crate::i18n::t(&(preset.unwrap_or("Choose preset"))))
                .show_ui(ui, |ui| {
                    for (name, palette) in [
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
                            .selectable_label(*preset == Some(name), crate::i18n::t(&(name)))
                            .clicked()
                        {
                            *preset = Some(name);
                            ui.close_menu();
                            *count = palette.len() as u32;
                            *colors = (0..10)
                                .map(|index| palette[index % palette.len()])
                                .collect();
                        }
                    }
                });
            if crate::design::button(ui, "Reset colors").clicked() {
                *fallback = Highlight::default().color;
                colors.clear();
                *preset = None;
            }
        });
        while colors.len() < *count as usize {
            colors.push(*fallback);
        }
        let reset_width = crate::design::reset_width(ui);
        let label_width = ui
            .painter()
            .layout_no_wrap(
                format!("{noun} 10"),
                egui::TextStyle::Body.resolve(ui.style()),
                ui.visuals().text_color(),
            )
            .size()
            .x;
        let group_width = label_width + 34.0 + reset_width + 24.0;
        let groups = if ui.available_width() >= group_width * 2.0 {
            2
        } else {
            1
        };
        egui::Grid::new(("ring-color-grid", groups, &noun))
            .min_col_width(0.0)
            .num_columns(groups * 3)
            .spacing(egui::vec2(8.0, 6.0))
            .show(ui, |ui| {
                for index in 0..*count as usize {
                    ui.add(
                        egui::Label::new(format!("{} {}", noun, index + 1))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                    if ui
                        .push_id(("ring", index), |ui| {
                            crate::color_picker::edit(ui, &mut colors[index])
                        })
                        .inner
                        .changed()
                    {
                        *preset = None;
                    }
                    if crate::design::compact_reset(ui).clicked() {
                        colors[index] = Highlight::default().color;
                        *preset = None;
                    }

                    if (index + 1) % groups == 0 {
                        ui.end_row();
                    }
                }
            });
    }
    fn preview(&mut self, ui: &mut egui::Ui, config: &Highlight, now: f64) {
        let started = *self.preview_started.get_or_insert(now);
        crate::effect_preview::show(ui, &config.style, (now - started) as f32, true);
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
        crate::i18n::t(&(label)),
        egui::FontId::proportional(14.0),
        color,
    );
}

fn single_color(ui: &mut egui::Ui, label: &str, color: &mut [u8; 3], default: [u8; 3]) {
    ui.push_id(label, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::t(&(label)));
            crate::color_picker::edit(ui, color);
            if crate::design::compact_reset(ui).clicked() {
                *color = default;
            }
        })
    });
}

fn card_description(ui: &mut egui::Ui, text: &str) {
    let width = ui.available_width();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let height = [
        "Highlight your pointer with repeated key presses or a hotkey.",
        "Move your mouse back and forth or in circles to find it.",
    ]
    .into_iter()
    .flat_map(crate::i18n::text_variants)
    .map(|text| {
        ui.painter()
            .layout(text, font.clone(), ui.visuals().weak_text_color(), width)
            .size()
            .y
    })
    .fold(0.0_f32, f32::max);
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.label(RichText::new(crate::i18n::t(text)).weak());
        },
    );
}
