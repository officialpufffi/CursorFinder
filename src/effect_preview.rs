use crate::settings::{Effect, EffectStyle, Highlight};
use eframe::egui::{self, Color32, Pos2, Stroke};

fn movement(time: f32) -> egui::Vec2 {
    let time = time.clamp(0.0, 4.2);
    egui::vec2((time * 9.0).sin() * 22.0, (time * 5.0).sin() * 8.0)
}

fn rgba(rgb: [u8; 3], alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        rgb[0],
        rgb[1],
        rgb[2],
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

pub fn show(ui: &mut egui::Ui, config: &EffectStyle, elapsed: f32, shake: bool) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(190.0), 110.0),
        egui::Sense::hover(),
    );
    paint(
        &ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())),
        rect,
        config,
        elapsed,
        shake,
        ui.visuals().extreme_bg_color,
        Some(ui.visuals().weak_text_color().gamma_multiply(0.12)),
    );
    if shake || (elapsed >= 0.0 && elapsed <= config.duration_ms as f32 / 1000.0 + 0.4) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
}

pub(crate) fn paint(
    painter: &egui::Painter,
    rect: egui::Rect,
    config: &EffectStyle,
    elapsed: f32,
    shake: bool,
    background: Color32,
    grid: Option<Color32>,
) {
    painter.rect_filled(rect, 10.0, background);
    if let Some(grid) = grid {
        for index in 1..8 {
            let x = rect.left() + index as f32 * rect.width() / 8.0;
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                Stroke::new(0.5_f32, grid),
            );
        }
    }
    let time = if shake {
        elapsed.rem_euclid(7.5)
    } else {
        elapsed.max(0.0)
    };
    let active_time = time - if shake { 0.7 } else { 0.0 };
    let hold_end = if shake { 4.2 } else { 0.0 } + config.duration_ms as f32 / 1000.0;
    let fade = if elapsed < 0.0 {
        0.0
    } else {
        (active_time / 0.12).clamp(0.0, 1.0) * ((hold_end + 0.35 - time) / 0.35).clamp(0.0, 1.0)
    };
    let moving = shake || config.effect == Effect::Trail;
    let offset = if moving {
        movement(time)
    } else {
        egui::Vec2::ZERO
    };
    let cursor = rect.center() + offset - egui::vec2(7.0, 10.0);
    let mut cursor_scale = 1.0;
    if fade > 0.0 {
        let duration = if shake {
            config.cycle_ms
        } else {
            config.duration_ms
        } as f32
            / 1000.0;
        let progress = if shake {
            (active_time / duration).fract()
        } else {
            (active_time / duration).clamp(0.0, 1.0)
        };
        match config.effect {
            Effect::Pulse => {
                let size = (config.diameter as f32 * 0.18).min(42.0);
                let radius = 3.0 + size * progress;
                for index in 0..config.rings {
                    painter.circle_stroke(
                        cursor,
                        config.ring_radius(radius, index),
                        Stroke::new(
                            1.5_f32,
                            rgba(config.ring_color(index), fade * (1.0 - progress).powf(0.65)),
                        ),
                    );
                }
            }
            Effect::Spotlight => {
                painter.rect_filled(
                    rect,
                    10.0,
                    Color32::from_black_alpha((config.dimming as f32 * 2.55 * fade) as u8),
                );
                let radius = (config.spotlight_size as f32 * 0.12).clamp(12.0, 42.0);
                let softness = config.softness as f32 * 0.15;
                for index in (0..20).rev() {
                    let fraction = index as f32 / 20.0;
                    painter.circle_filled(
                        cursor,
                        radius + softness * fraction,
                        background.gamma_multiply(1.0 - fraction),
                    );
                }
            }
            Effect::Crosshair => {
                let gap = config.crosshair_gap as f32 * 0.2;
                let length = if config.crosshair_fullscreen {
                    rect.width()
                } else {
                    config.crosshair_length as f32 * 0.2
                };
                let stroke = Stroke::new(
                    (config.crosshair_width as f32 * 0.5).max(1.0),
                    rgba(
                        config.crosshair_color,
                        fade * config.crosshair_opacity as f32 / 100.0,
                    ),
                );
                for direction in [
                    egui::vec2(1.0, 0.0),
                    egui::vec2(-1.0, 0.0),
                    egui::vec2(0.0, 1.0),
                    egui::vec2(0.0, -1.0),
                ] {
                    painter.line_segment(
                        [cursor + direction * gap, cursor + direction * length],
                        stroke,
                    );
                }
            }
            Effect::Orbit | Effect::FocusBrackets => {
                let shape = Highlight {
                    style: config.clone(),
                    ..Highlight::default()
                };
                let scale = (40.0 / crate::effect_shapes::extent(&shape)).min(0.6);
                let phase = if config.effect == Effect::Orbit {
                    active_time * 1000.0 / config.duration_ms as f32
                } else {
                    (active_time / 0.7).min(0.7)
                };
                for segment in crate::effect_shapes::segments(&shape, phase) {
                    let a = cursor + egui::vec2(segment.a[0], segment.a[1]) * scale;
                    let b = cursor + egui::vec2(segment.b[0], segment.b[1]) * scale;
                    let radius = (segment.radius * scale).max(0.6);
                    let color = rgba(segment.color, segment.alpha * fade);
                    if segment.a != segment.b {
                        painter.line_segment([a, b], Stroke::new(radius * 2.0, color));
                    }
                    painter.circle_filled(a, radius, color);
                    painter.circle_filled(b, radius, color);
                }
            }
            Effect::Magnify => {
                let growth = (active_time * 1000.0 / config.growth_ms as f32).clamp(0.0, 1.0);
                let actual = 1.0 + (config.scale_percent as f32 / 100.0 - 1.0) * growth;
                cursor_scale = 1.0 + actual.ln() * 0.45 * fade;
            }
            Effect::Halo => {
                let motion = if moving && time < 4.2 {
                    (time * 9.0).cos().abs()
                } else {
                    0.0
                };
                let boost = motion * config.halo_motion as f32 / 100.0;
                let radius = (config.halo_size as f32 * 0.16 * (1.0 + boost * 0.5)).min(48.0);
                for index in (1..=24).rev() {
                    let distance = radius * index as f32 / 24.0;
                    let edge = ((radius - distance)
                        / (radius * config.halo_softness as f32 / 100.0))
                        .clamp(0.0, 1.0);
                    painter.circle_stroke(
                        cursor,
                        distance,
                        Stroke::new(
                            (radius / 24.0).max(0.8),
                            rgba(
                                config.halo_color,
                                edge * edge * (3.0 - 2.0 * edge) * config.halo_opacity as f32
                                    / 100.0
                                    * fade,
                            ),
                        ),
                    );
                }
            }
            Effect::Trail => {
                let fade_seconds = config.trail_fade_ms as f32 / 1000.0;
                let mut length = 0.0;
                let mut previous = cursor;
                for index in 1..=64 {
                    let age = index as f32 / 64.0;
                    let sample_time = time - fade_seconds * age;
                    if sample_time < 0.0 {
                        break;
                    }
                    let point = rect.center() + movement(sample_time) - egui::vec2(7.0, 10.0);
                    length += previous.distance(point);
                    if length > config.trail_length as f32 * 0.15 {
                        break;
                    }
                    let color = rgba(
                        config.trail_color_at(age),
                        fade * (1.0 - age).powi(2) * config.trail_opacity as f32 / 100.0,
                    );
                    let width = (config.trail_width as f32 * 0.35 * (1.0 - age * 0.8)).max(0.5);
                    painter.line_segment([previous, point], Stroke::new(width, color));
                    previous = point;
                }
            }
        }
    }
    pointer(&painter, cursor, cursor_scale);
}

fn pointer(painter: &egui::Painter, point: Pos2, scale: f32) {
    let offsets = [
        egui::vec2(0.0, 0.0),
        egui::vec2(0.0, 18.0),
        egui::vec2(4.5, 13.5),
        egui::vec2(9.0, 20.0),
        egui::vec2(12.0, 18.0),
        egui::vec2(7.5, 11.0),
        egui::vec2(15.0, 10.0),
    ];
    let mut mesh = egui::Mesh::default();
    for offset in offsets {
        mesh.colored_vertex(point + offset * scale, Color32::WHITE);
    }
    for [a, b, c] in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
        mesh.add_triangle(a, b, c);
    }
    painter.add(egui::Shape::mesh(mesh));
    for index in 0..offsets.len() {
        painter.line_segment(
            [
                point + offsets[index] * scale,
                point + offsets[(index + 1) % offsets.len()] * scale,
            ],
            Stroke::new(0.8_f32, Color32::from_gray(45)),
        );
    }
}
