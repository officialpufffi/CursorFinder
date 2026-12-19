use crate::settings::{Effect, Highlight};
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct Segment {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub radius: f32,
    pub alpha: f32,
    pub color: [u8; 3],
}

impl Segment {
    pub fn distance(&self, x: f32, y: f32) -> f32 {
        let dx = self.b[0] - self.a[0];
        let dy = self.b[1] - self.a[1];
        let length = dx * dx + dy * dy;
        let t = if length > 0.0 {
            (((x - self.a[0]) * dx + (y - self.a[1]) * dy) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - self.a[0] - t * dx).hypot(y - self.a[1] - t * dy)
    }
}

pub fn extent(config: &Highlight) -> f32 {
    if config.effect == Effect::Orbit {
        config.orbit_radius as f32 + config.orbit_dot_size as f32 / 2.0 + 8.0
    } else {
        config.brackets_size as f32 / 2.0
            + config.brackets_travel as f32
            + config.brackets_width as f32 / 2.0
            + 8.0
    }
}

pub fn segments(config: &Highlight, progress: f32) -> Vec<Segment> {
    let mut shapes = Vec::new();
    if config.effect == Effect::Orbit {
        let rotation =
            progress * config.duration_ms as f32 / 1000.0 * config.orbit_speed as f32 / 100.0 * TAU;
        let steps = if config.orbit_trail == 0 { 0 } else { 12 };
        for index in 0..config.orbit_count {
            for step in (0..=steps).rev() {
                let age = step as f32 / 12.0;
                let angle = rotation + index as f32 * TAU / config.orbit_count as f32
                    - age * config.orbit_trail as f32 / 100.0 * FRAC_PI_2;
                let point = [
                    angle.cos() * config.orbit_radius as f32,
                    angle.sin() * config.orbit_radius as f32,
                ];
                shapes.push(Segment {
                    color: config.ring_color(index),
                    a: point,
                    b: point,
                    radius: config.orbit_dot_size as f32 / 2.0 * (1.0 - age * 0.65),
                    alpha: if step == 0 { 1.0 } else { (1.0 - age) * 0.35 },
                });
            }
        }
    } else {
        let settle = (1.0 - (progress / 0.65).clamp(0.0, 1.0)).powi(3);
        let half = config.brackets_size as f32 / 2.0;
        let edge = half + config.brackets_travel as f32 * settle;
        let arm = config.brackets_size as f32 * 0.24;
        let round = (arm * 0.35).min(8.0);
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                let mut points = vec![[sx * (edge - arm), sy * edge]];
                for step in 0..=6 {
                    let angle = step as f32 / 6.0 * FRAC_PI_2;
                    points.push([
                        sx * (edge - round + round * angle.sin()),
                        sy * (edge - round + round * angle.cos()),
                    ]);
                }
                points.push([sx * edge, sy * (edge - arm)]);
                for pair in points.windows(2) {
                    shapes.push(Segment {
                        color: config.brackets_color,
                        a: pair[0],
                        b: pair[1],
                        radius: config.brackets_width as f32 / 2.0,
                        alpha: 1.0,
                    });
                }
            }
        }
    }
    shapes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_uses_shared_colors_for_each_point_and_its_trail() {
        let mut config = Highlight::default();
        config.effect = Effect::Orbit;
        config.ring_colors = (0..10).map(|index| [index * 20, 100, 255]).collect();
        for count in 1..=10 {
            config.orbit_count = count;
            let shapes = segments(&config, 0.5);
            assert_eq!(shapes.len(), count as usize * 13);
            for (index, trail) in shapes.chunks(13).enumerate() {
                assert!(trail
                    .iter()
                    .all(|shape| shape.color == config.ring_color(index as u32)));
            }
            config.orbit_trail = 0;
            let shapes = segments(&config, 0.5);
            assert_eq!(shapes.len(), count as usize);
            config.orbit_trail = 45;
        }
    }

    #[test]
    fn animation_geometry_stays_inside_overlay_at_limits() {
        for effect in [Effect::Orbit, Effect::FocusBrackets] {
            let mut config = Highlight::default();
            config.effect = effect;
            config.orbit_radius = 160;
            config.orbit_dot_size = 24;
            config.orbit_count = 10;
            config.orbit_trail = 100;
            config.brackets_size = 240;
            config.brackets_travel = 120;
            config.brackets_width = 12;
            for step in 0..=100 {
                for shape in segments(&config, step as f32 / 100.0) {
                    for point in [shape.a, shape.b] {
                        assert!(point[0].abs() + shape.radius < extent(&config));
                        assert!(point[1].abs() + shape.radius < extent(&config));
                    }
                    assert!((0.0..=1.0).contains(&shape.alpha));
                }
            }
        }
    }
}
