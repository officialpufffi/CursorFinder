use crate::settings::Shake;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Detector {
    anchor: Option<[f32; 2]>,
    last: Option<Instant>,
    direction: Option<[f32; 2]>,
    started: Option<Instant>,
    turns: u32,
    rotation: f32,
}

impl Detector {
    pub fn clear(&mut self) {
        self.anchor = None;
        self.last = None;
        self.direction = None;
        self.started = None;
        self.turns = 0;
        self.rotation = 0.0;
    }

    pub fn sample(&mut self, point: [f32; 2], now: Instant, config: &Shake) -> bool {
        if self
            .last
            .is_some_and(|last| now.duration_since(last) > Duration::from_millis(500))
            || self.started.is_some_and(|first| {
                now.duration_since(first) > Duration::from_millis(config.interval_ms as u64)
            })
        {
            self.clear();
        }
        self.last = Some(now);
        let Some(anchor) = self.anchor else {
            self.anchor = Some(point);
            return false;
        };
        let dx = point[0] - anchor[0];
        let dy = point[1] - anchor[1];
        let distance = dx.hypot(dy);
        if distance > 1000.0 {
            self.clear();
            self.anchor = Some(point);
            return false;
        }
        let threshold = 48.0 - config.sensitivity as f32 * 0.35;
        if distance < threshold {
            return false;
        }
        let direction = [dx / distance, dy / distance];
        let mut fire = false;
        if let Some(previous) = self.direction {
            let dot = previous[0] * direction[0] + previous[1] * direction[1];
            if dot < -0.5 {
                self.rotation = 0.0;
                self.turns = self.turns.saturating_add(1).min(config.reversals);
                self.started = Some(now);
                fire = self.turns >= config.reversals;
            } else {
                let angle = (previous[0] * direction[1] - previous[1] * direction[0]).atan2(dot);
                if angle.abs() >= 0.01 {
                    if self.rotation.signum() != angle.signum() {
                        self.rotation = 0.0;
                    }
                    self.rotation += angle;
                    self.started = Some(now);
                    if self.rotation.abs() >= std::f32::consts::PI {
                        self.rotation -= self.rotation.signum() * std::f32::consts::PI;
                        self.turns = self.turns.saturating_add(1).min(config.reversals);
                    }
                    fire = self.turns >= config.reversals;
                }
            }
        } else {
            self.started = Some(now);
        }
        self.direction = Some(direction);
        self.anchor = Some(point);
        fire
    }
}

#[derive(Default)]
pub struct MagnifyMotion {
    last_tick: Option<Instant>,
    activity: Option<Instant>,
    scale: f32,
}

impl MagnifyMotion {
    pub fn pump(&mut self, now: Instant) {
        if self.activity.is_none() {
            self.scale = 1.0;
            self.last_tick = Some(now);
        }
        self.activity = Some(now);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, now: Instant, config: &Shake) -> Option<f32> {
        let activity = self.activity?;
        let dt = self
            .last_tick
            .replace(now)
            .map_or(0.0, |tick| now.duration_since(tick).as_secs_f32())
            .min(0.1);
        let max = config.scale_percent as f32 / 100.0;
        if now.duration_since(activity) <= Duration::from_millis(config.duration_ms as u64) {
            self.scale =
                (self.scale + dt * (max - 1.0) * 1000.0 / config.growth_ms as f32).min(max);
        } else {
            self.scale -= dt * (max - 1.0) / 0.35;
        }
        if self.scale < 1.0 {
            self.clear();
            None
        } else {
            Some(self.scale)
        }
    }

    #[cfg(test)]
    pub fn active(&self) -> bool {
        self.activity.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circles_trigger_in_both_directions_and_sustain_activation() {
        let config = Shake::default();
        for clockwise in [-1.0, 1.0] {
            let mut detector = Detector::default();
            let start = Instant::now();
            let mut early = false;
            let mut late = 0;
            for step in 0..=216 {
                let angle = clockwise * step as f32 * std::f32::consts::TAU / 72.0;
                let fire = detector.sample(
                    [80.0 * angle.cos(), 80.0 * angle.sin()],
                    start + Duration::from_millis(step * 16),
                    &config,
                );
                if step <= 36 {
                    early |= fire;
                }
                if step >= 144 && fire {
                    late += 1;
                }
            }
            assert!(!early);
            assert!(late > 10);
        }
    }

    #[test]
    fn tiny_circles_and_single_curved_moves_do_not_trigger() {
        let config = Shake::default();
        let start = Instant::now();
        for (radius, steps) in [(3.0, 216), (80.0, 24)] {
            let mut detector = Detector::default();
            for step in 0..=steps {
                let angle = step as f32 * std::f32::consts::TAU / 72.0;
                assert!(!detector.sample(
                    [radius * angle.cos(), radius * angle.sin()],
                    start + Duration::from_millis(step * 16),
                    &config
                ));
            }
        }
    }

    #[test]
    fn comfortable_reversals_trigger_and_keep_growing_without_cooldown() {
        let config = Shake::default();
        let mut detector = Detector::default();
        let start = Instant::now();
        for index in 0..15 {
            let fire = detector.sample(
                [(index % 2) as f32 * 60.0, 0.0],
                start + Duration::from_millis(index * 350),
                &config,
            );
            assert_eq!(fire, index >= 4);
        }
    }

    #[test]
    fn straight_motion_small_jitter_and_stale_reversals_do_not_trigger() {
        let config = Shake::default();
        let start = Instant::now();
        for mode in 0..3 {
            let mut detector = Detector::default();
            for index in 0..40 {
                let x = if mode == 0 {
                    index as f32 * 40.0
                } else {
                    (index % 2) as f32 * if mode == 1 { 5.0 } else { 60.0 }
                };
                let delay = if mode == 2 { 2500 } else { 16 };
                assert!(!detector.sample(
                    [x, 0.0],
                    start + Duration::from_millis(index * delay),
                    &config
                ));
            }
        }
    }

    #[test]
    fn magnify_grows_monotonically_then_shrinks_and_can_restart() {
        let config = Shake::default();
        let mut motion = MagnifyMotion::default();
        let start = Instant::now();
        motion.pump(start);
        assert_eq!(motion.update(start, &config), Some(1.0));
        let mut previous = 1.0;
        for step in 1..=200 {
            let now = start + Duration::from_millis(step * 16);
            if step % 20 == 0 {
                motion.pump(now);
            }
            let scale = motion.update(now, &config).unwrap();
            assert!(scale >= previous && scale <= 8.0);
            previous = scale;
        }
        assert_eq!(previous, 8.0);
        for step in 201..=350 {
            motion.update(start + Duration::from_millis(step * 16), &config);
        }
        assert!(!motion.active());
        motion.pump(start + Duration::from_secs(8));
        assert_eq!(
            motion.update(start + Duration::from_secs(8), &config),
            Some(1.0)
        );
    }
}
