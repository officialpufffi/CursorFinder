use super::*;
use crate::effect_shapes::Segment;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct ShakeOverlay {
    effect: Effect,
    started: Option<Instant>,
    activity: Option<Instant>,
    motion: crate::shake::MagnifyMotion,
    magnify: magnify::Magnify,
    surface: Option<Overlay>,
    pulse: Option<Overlay>,
    brackets: Option<ShapeOverlay>,
    classic: Option<EffectOverlay>,
    history: VecDeque<(POINT, Instant)>,
    previous: Option<(POINT, Instant)>,
    intensity: f32,
}

impl ShakeOverlay {
    pub(super) fn configure(&mut self, effect: Effect) {
        if self.effect != effect {
            self.hide();
            self.effect = effect;
        }
    }

    pub(super) fn follow(&self) -> io::Result<()> {
        self.magnify.follow()
    }

    pub(super) fn active(&self) -> bool {
        self.activity.is_some()
    }

    pub(super) fn activate(&mut self, now: Instant) {
        if self.started.is_none() {
            self.started = Some(now);
            if self.effect == Effect::Magnify {
                self.magnify.begin();
            }
        }
        self.activity = Some(now);
        if self.effect == Effect::Magnify {
            self.motion.pump(now);
        }
    }

    pub(super) fn hide(&mut self) {
        self.magnify.hide();
        if let Some(surface) = &self.surface {
            surface.hide();
        }
        if let Some(pulse) = &self.pulse {
            pulse.hide();
        }
        if let Some(brackets) = &self.brackets {
            brackets.surface.hide();
        }
        if let Some(classic) = &self.classic {
            classic.hide();
        }
        self.motion.clear();
        self.activity = None;
        self.started = None;
        self.history.clear();
        self.previous = None;
        self.intensity = 0.0;
    }

    fn surface(&mut self, width: i32, height: i32) -> io::Result<&mut Overlay> {
        if self
            .surface
            .as_ref()
            .is_none_or(|surface| surface.size != width || surface.height != height)
        {
            if let Some(surface) = &self.surface {
                surface.hide();
            }
            self.surface = Some(Overlay::rectangle(width, height)?);
        }
        Ok(self.surface.as_mut().unwrap())
    }

    pub(super) fn draw(&mut self, now: Instant, config: &Shake) -> io::Result<()> {
        if self.effect == Effect::Magnify {
            if let Some(scale) = self.motion.update(now, config) {
                return self.magnify.draw(scale, config);
            }
            self.hide();
            return Ok(());
        }
        let Some(activity) = self.activity else {
            return Ok(());
        };
        let age_ms = now.duration_since(activity).as_secs_f32() * 1000.0;
        if age_ms >= config.duration_ms as f32 + 350.0 || !cursor_visible() {
            self.hide();
            return Ok(());
        }
        let elapsed_ms = now.duration_since(self.started.unwrap()).as_secs_f32() * 1000.0;
        let fade = (elapsed_ms / 120.0).clamp(0.0, 1.0)
            * ((config.duration_ms as f32 + 350.0 - age_ms) / 350.0).clamp(0.0, 1.0);
        match self.effect {
            Effect::Halo => self.halo(now, config, fade),
            Effect::Trail => self.trail(now, config, fade),
            Effect::Pulse => {
                let mut ripple = Highlight {
                    style: config.style.clone(),
                    ..Highlight::default()
                };
                ripple.diameter = config.diameter;
                ripple.rings = config.rings;
                let size = ripple.diameter as i32 + 40;
                if self.pulse.as_ref().is_none_or(|pulse| pulse.size != size) {
                    if let Some(pulse) = &self.pulse {
                        pulse.hide();
                    }
                    self.pulse = Some(Overlay::new(size)?);
                }
                let progress = (elapsed_ms / config.cycle_ms as f32).fract();
                self.pulse.as_mut().unwrap().draw_with_opacity(
                    progress,
                    &ripple,
                    (fade * 255.0) as u8,
                )
            }
            Effect::FocusBrackets => {
                let shape = Highlight {
                    style: config.style.clone(),
                    ..Highlight::default()
                };
                if self
                    .brackets
                    .as_ref()
                    .is_none_or(|brackets| brackets.surface.size != ShapeOverlay::size(&shape))
                {
                    if let Some(brackets) = &self.brackets {
                        brackets.surface.hide();
                    }
                    self.brackets = Some(ShapeOverlay::new(&shape)?);
                }
                self.brackets.as_mut().unwrap().draw_with_opacity(
                    (elapsed_ms / 700.0).min(0.7),
                    &shape,
                    (fade * 255.0) as u8,
                )
            }
            Effect::Spotlight | Effect::Crosshair => {
                let mut shape = Highlight {
                    style: config.style.clone(),
                    ..Highlight::default()
                };
                shape.dimming = (shape.dimming as f32 * fade) as u32;
                shape.crosshair_opacity = (shape.crosshair_opacity as f32 * fade) as u32;
                if self.classic.is_none() {
                    self.classic = Some(EffectOverlay::new(&shape)?);
                }
                self.classic.as_mut().unwrap().draw(0.5, &shape)
            }
            Effect::Orbit => {
                let shape = Highlight {
                    style: config.style.clone(),
                    ..Highlight::default()
                };
                if self
                    .brackets
                    .as_ref()
                    .is_none_or(|window| window.surface.size != ShapeOverlay::size(&shape))
                {
                    if let Some(window) = &self.brackets {
                        window.surface.hide();
                    }
                    self.brackets = Some(ShapeOverlay::new(&shape)?);
                }
                self.brackets.as_mut().unwrap().draw_with_alpha(
                    elapsed_ms / shape.duration_ms as f32,
                    &shape,
                    (fade * 255.0) as u8,
                )
            }
            Effect::Magnify => unreachable!(),
        }
    }

    fn halo(&mut self, now: Instant, config: &Shake, fade: f32) -> io::Result<()> {
        let point = pointer()?;
        let speed = self.previous.map_or(0.0, |(previous, tick)| {
            (point.x as f32 - previous.x as f32).hypot(point.y as f32 - previous.y as f32)
                / now.duration_since(tick).as_secs_f32().max(0.001)
        });
        let dt = self
            .previous
            .map_or(0.016, |(_, tick)| now.duration_since(tick).as_secs_f32());
        self.intensity +=
            ((speed / 1800.0).clamp(0.0, 1.0) - self.intensity) * (1.0 - (-dt * 10.0).exp());
        self.previous = Some((point, now));
        let boost = self.intensity * config.halo_motion as f32 / 100.0;
        let radius = config.halo_size as f32 / 2.0 * (1.0 + boost * 0.5);
        let softness = radius * config.halo_softness as f32 / 100.0;
        let size = (config.halo_size as f32 * 1.5).ceil() as i32 + 4;
        let center = size as f32 / 2.0;
        let opacity = config.halo_opacity as f32 / 100.0 * (0.7 + boost * 0.3);
        self.surface(size, size)?.paint(
            POINT {
                x: point.x - size / 2,
                y: point.y - size / 2,
            },
            (fade * 255.0) as u8,
            |x, y| {
                let distance = (x as f32 - center).hypot(y as f32 - center);
                let edge = ((radius - distance) / softness.max(1.0)).clamp(0.0, 1.0);
                premultiply(
                    config.halo_color,
                    edge * edge * (3.0 - 2.0 * edge) * opacity,
                )
            },
        )
    }

    fn trail(&mut self, now: Instant, config: &Shake, fade: f32) -> io::Result<()> {
        let point = pointer()?;
        if self.history.back().is_some_and(|(previous, _)| {
            (point.x - previous.x).abs() > 1000 || (point.y - previous.y).abs() > 1000
        }) {
            self.history.clear();
        }
        if self.history.back().is_none_or(|(previous, _)| {
            (point.x as f32 - previous.x as f32).hypot(point.y as f32 - previous.y as f32) >= 2.0
        }) {
            self.history.push_back((point, now));
        } else if let Some((_, tick)) = self.history.back_mut() {
            *tick = now;
        }
        trim_trail(&mut self.history, now, config);
        if self.history.is_empty() {
            if let Some(surface) = &self.surface {
                surface.hide();
            }
            return Ok(());
        }
        let padding = config.trail_width as i32 + 6;
        let left = self.history.iter().map(|(point, _)| point.x).min().unwrap() - padding;
        let top = self.history.iter().map(|(point, _)| point.y).min().unwrap() - padding;
        let right = self.history.iter().map(|(point, _)| point.x).max().unwrap() + padding;
        let bottom = self.history.iter().map(|(point, _)| point.y).max().unwrap() + padding;
        let width = ((right - left + 63) / 64 * 64).max(64);
        let height = ((bottom - top + 63) / 64 * 64).max(64);
        let mut segments = Vec::new();
        for index in 0..self.history.len() {
            let (a, tick) = self.history[index];
            let b = self.history.get(index + 1).map_or(a, |(point, _)| *point);
            let age = (now.duration_since(tick).as_secs_f32() * 1000.0
                / config.trail_fade_ms as f32)
                .clamp(0.0, 1.0);
            segments.push(Segment {
                a: [a.x as f32, a.y as f32],
                b: [b.x as f32, b.y as f32],
                radius: config.trail_width as f32 / 2.0 * (1.0 - age * 0.8),
                alpha: (1.0 - age).powi(2) * config.trail_opacity as f32 / 100.0,
                color: trail_color(config, age),
            });
        }
        let pixels = shape_pixels(width, height, [-left as f32, -top as f32], &segments);
        self.surface(width, height)?.paint(
            POINT { x: left, y: top },
            (fade * 255.0) as u8,
            |x, y| pixels[(y * width + x) as usize],
        )
    }
}

fn premultiply(color: [u8; 3], alpha: f32) -> u32 {
    (((alpha * 255.0) as u32) << 24)
        | (((color[0] as f32 * alpha) as u32) << 16)
        | (((color[1] as f32 * alpha) as u32) << 8)
        | (color[2] as f32 * alpha) as u32
}

fn trail_color(config: &Shake, age: f32) -> [u8; 3] {
    config.trail_color_at(age)
}

fn trim_trail(history: &mut VecDeque<(POINT, Instant)>, now: Instant, config: &Shake) {
    while history.front().is_some_and(|(_, tick)| {
        now.duration_since(*tick) > Duration::from_millis(config.trail_fade_ms as u64)
    }) {
        history.pop_front();
    }
    while history.len() > 256 {
        history.pop_front();
    }
    let mut length = 0.0;
    for index in (1..history.len()).rev() {
        let a = history[index].0;
        let b = history[index - 1].0;
        length += (a.x as f32 - b.x as f32).hypot(a.y as f32 - b.y as f32);
        if length > config.trail_length as f32 {
            history.drain(..index);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_rasterizer_clips_segments_and_produces_premultiplied_color() {
        let segments = [Segment {
            a: [-100.0, 16.0],
            b: [100.0, 16.0],
            radius: 3.0,
            alpha: 0.5,
            color: [255, 100, 20],
        }];
        let pixels = shape_pixels(32, 32, [0.0, 0.0], &segments);
        assert_eq!(pixels.len(), 1024);
        assert_ne!(pixels[16 * 32 + 16] >> 24, 0);
        assert_eq!(pixels[0], 0);
        for pixel in pixels {
            let alpha = pixel >> 24;
            assert!(((pixel >> 16) & 255) <= alpha);
            assert!(((pixel >> 8) & 255) <= alpha);
            assert!((pixel & 255) <= alpha);
        }
    }

    #[test]
    fn changing_effect_clears_previous_animation_and_trail() {
        let mut overlay = ShakeOverlay::default();
        let now = Instant::now();
        overlay.configure(Effect::Magnify);
        overlay.activate(now);
        assert!(overlay.motion.active());
        overlay.configure(Effect::Trail);
        assert!(!overlay.active());
        assert!(!overlay.motion.active());
        overlay.activate(now);
        overlay.history.push_back((POINT { x: 10, y: 20 }, now));
        overlay.configure(Effect::Halo);
        assert!(!overlay.active());
        assert!(overlay.history.is_empty());
    }

    #[test]
    fn inactive_effect_expires_after_hold_and_fade() {
        let mut overlay = ShakeOverlay::default();
        let now = Instant::now();
        let config = Shake::default();
        overlay.configure(Effect::Halo);
        overlay.activate(now);
        overlay
            .draw(
                now + Duration::from_millis(config.duration_ms as u64 + 351),
                &config,
            )
            .unwrap();
        assert!(!overlay.active());
    }

    #[test]
    fn trail_is_limited_by_distance_age_and_sample_count() {
        let config = Shake::default();
        let now = Instant::now();
        let mut history: VecDeque<_> = (0..1000).map(|x| (POINT { x, y: 0 }, now)).collect();
        trim_trail(&mut history, now, &config);
        assert!(history.len() <= 256);
        trim_trail(&mut history, now + Duration::from_millis(2001), &config);
        assert!(history.is_empty());
        let mut history: VecDeque<_> = (0..20).map(|x| (POINT { x: x * 100, y: 0 }, now)).collect();
        trim_trail(&mut history, now, &config);
        assert!(
            history.back().unwrap().0.x - history.front().unwrap().0.x
                <= config.trail_length as i32
        );
    }

    #[test]
    fn trail_palette_interpolates_and_keeps_single_color_fallback() {
        let mut config = Shake::default();
        assert_eq!(trail_color(&config, 0.5), config.trail_color);
        config.trail_colors_count = 2;
        config.trail_colors = vec![[255, 0, 0], [0, 0, 255]];
        assert_eq!(trail_color(&config, 0.0), [255, 0, 0]);
        assert_eq!(trail_color(&config, 1.0), [0, 0, 255]);
        assert_eq!(trail_color(&config, 0.5), [127, 0, 127]);
    }
}
