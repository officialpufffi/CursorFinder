use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    #[serde(default = "enabled_by_default")]
    pub ctrl_highlight: bool,
    pub highlight: Highlight,
}

fn enabled_by_default() -> bool {
    true
}

pub fn path() -> Result<PathBuf, String> {
    if std::env::args_os().any(|arg| arg == "--portable") {
        return std::env::current_exe()
            .map_err(|error| error.to_string())?
            .parent()
            .map(|parent| parent.join("settings.json"))
            .ok_or_else(|| "The application folder could not be located.".to_owned());
    }

    std::env::var_os("LOCALAPPDATA")
        .map(|root| {
            PathBuf::from(root)
                .join("CursorFinder")
                .join("settings.json")
        })
        .ok_or_else(|| "The Windows settings folder could not be located.".to_owned())
}

impl Settings {
    pub fn load() -> Result<Self, String> {
        let path = path()?;
        match fs::read(&path) {
            Ok(bytes) => {
                let mut settings: Self = serde_json::from_slice(&bytes)
                    .map_err(|error| format!("Could not read settings: {error}"))?;
                settings.highlight.sanitize();
                Ok(settings)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("Could not load settings: {error}")),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path()?;
        let parent = path
            .parent()
            .ok_or("The settings folder could not be located.")?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create settings folder: {error}"))?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        fs::write(path, bytes).map_err(|error| format!("Could not save settings: {error}"))
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            ctrl_highlight: true,
            highlight: Highlight::default(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum Trigger {
    #[default]
    CtrlTaps,
    Hotkey,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Highlight {
    pub effect: Effect,
    pub orbit_radius: u32,
    pub orbit_speed: u32,
    pub orbit_count: u32,
    pub orbit_dot_size: u32,
    pub orbit_trail: u32,
    pub brackets_size: u32,
    pub brackets_travel: u32,
    pub brackets_width: u32,
    pub brackets_color: [u8; 3],
    pub spotlight_size: u32,
    pub dimming: u32,
    pub softness: u32,
    pub crosshair_width: u32,
    pub crosshair_gap: u32,
    pub crosshair_length: u32,
    pub crosshair_fullscreen: bool,
    pub crosshair_color: [u8; 3],
    pub crosshair_opacity: u32,
    pub diameter: u32,
    pub duration_ms: u32,
    pub rings: u32,
    pub color: [u8; 3],
    pub presses: u8,
    pub interval_ms: u32,
    pub trigger: Trigger,
    pub hotkey: Vec<u32>,
    pub repeat_key: u32,
    pub ring_colors: Vec<[u8; 3]>,
}

impl Default for Highlight {
    fn default() -> Self {
        Self {
            effect: Effect::Pulse,
            orbit_radius: 48,
            orbit_speed: 100,
            orbit_count: 3,
            orbit_dot_size: 10,
            orbit_trail: 45,
            brackets_size: 80,
            brackets_travel: 60,
            brackets_width: 4,
            brackets_color: [90, 220, 255],
            spotlight_size: 240,
            dimming: 60,
            softness: 24,
            crosshair_width: 3,
            crosshair_gap: 24,
            crosshair_length: 400,
            crosshair_fullscreen: true,
            crosshair_color: [90, 220, 255],
            crosshair_opacity: 90,
            diameter: 164,
            duration_ms: 1000,
            rings: 3,
            color: [90, 220, 255],
            presses: 3,
            interval_ms: 650,
            trigger: Trigger::CtrlTaps,
            hotkey: vec![0x11, 0x12],
            repeat_key: 0x11,
            ring_colors: Vec::new(),
        }
    }
}

impl Highlight {
    pub fn sanitize(&mut self) {
        self.orbit_radius = self.orbit_radius.clamp(20, 160);
        self.orbit_speed = self.orbit_speed.clamp(25, 300);
        self.orbit_count = self.orbit_count.clamp(1, 10);
        self.orbit_dot_size = self.orbit_dot_size.clamp(4, 24);
        self.orbit_trail = self.orbit_trail.clamp(0, 100);
        self.brackets_size = self.brackets_size.clamp(32, 240);
        self.brackets_travel = self.brackets_travel.clamp(0, 120);
        self.brackets_width = self.brackets_width.clamp(1, 12);
        self.spotlight_size = self.spotlight_size.clamp(80, 600);
        self.dimming = self.dimming.clamp(10, 90);
        self.softness = self.softness.clamp(0, 80);
        self.crosshair_width = self.crosshair_width.clamp(1, 12);
        self.crosshair_gap = self.crosshair_gap.clamp(0, 100);
        self.crosshair_length = self.crosshair_length.clamp(100, 1600);
        self.crosshair_opacity = self.crosshair_opacity.clamp(10, 100);
        self.diameter = self.diameter.clamp(48, 400);
        self.duration_ms = self.duration_ms.clamp(200, 3000);
        self.rings = self.rings.clamp(1, 10);
        self.presses = self.presses.clamp(2, 6);
        self.interval_ms = self.interval_ms.clamp(250, 2000);
        if !(1..=254).contains(&self.repeat_key) {
            self.repeat_key = 0x11;
        }
        self.ring_colors.truncate(10);
        self.hotkey.retain(|key| (1..=254).contains(key));
        self.hotkey.sort_unstable();
        self.hotkey.dedup();
        if self.hotkey.is_empty() {
            self.hotkey = vec![0x11, 0x12];
        }
    }
}

impl Highlight {
    pub fn ring_color(&self, index: u32) -> [u8; 3] {
        self.ring_colors
            .get(index as usize)
            .copied()
            .unwrap_or(self.color)
    }
    pub fn ring_radius(&self, radius: f32, index: u32) -> f32 {
        radius * (1.0 - index as f32 * 0.75 / self.rings.max(1) as f32)
    }
}

#[cfg(test)]
mod highlight_tests {
    use super::*;

    #[test]
    fn legacy_colors_and_defaults_are_preserved() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"highlight":{"color":[250,100,20]}}"#).unwrap();
        settings.highlight.sanitize();
        assert_eq!(settings.highlight.repeat_key, 0x11);
        assert_eq!(settings.highlight.ring_color(0), [250, 100, 20]);
    }

    #[test]
    fn ten_rings_have_positive_ordered_radii_and_individual_colors() {
        let mut config = Highlight::default();
        config.rings = 10;
        config.ring_colors = vec![[255, 0, 0], [0, 255, 0]];
        config.sanitize();
        assert_eq!(config.rings, 10);
        assert_eq!(config.ring_color(0), [255, 0, 0]);
        assert_eq!(config.ring_color(1), [0, 255, 0]);
        for index in 1..10 {
            assert!(config.ring_radius(100.0, index) > 0.0);
            assert!(config.ring_radius(100.0, index) < config.ring_radius(100.0, index - 1));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum Effect {
    #[default]
    Pulse,
    Spotlight,
    Crosshair,
    Orbit,
    FocusBrackets,
}

#[cfg(test)]
mod effect_tests {
    use super::*;

    #[test]
    fn legacy_settings_default_to_pulse() {
        let config: Highlight = serde_json::from_str(r#"{"diameter":180}"#).unwrap();
        assert!(config.effect == Effect::Pulse);
        assert_eq!(config.diameter, 180);
        assert_eq!(config.dimming, 60);
        assert_eq!(config.duration_ms, 1000);
    }

    #[test]
    fn new_effects_preserve_options_and_existing_duration() {
        for effect in [Effect::Orbit, Effect::FocusBrackets] {
            let mut config = Highlight::default();
            config.effect = effect;
            config.duration_ms = 750;
            config.orbit_radius = 120;
            config.orbit_speed = 220;
            config.orbit_count = 4;
            config.orbit_dot_size = 18;
            config.orbit_trail = 75;
            config.ring_colors = vec![[255, 180, 90], [90, 180, 255]];
            config.brackets_size = 140;
            config.brackets_travel = 90;
            config.brackets_width = 7;
            config.brackets_color = [180, 90, 255];
            let restored: Highlight =
                serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
            assert!(restored == config);
        }
    }

    #[test]
    fn effects_and_individual_options_survive_serialization() {
        let mut config = Highlight::default();
        config.effect = Effect::Spotlight;
        config.spotlight_size = 330;
        config.dimming = 75;
        config.crosshair_color = [255, 170, 20];
        let restored: Highlight =
            serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert!(restored == config);
    }

    #[test]
    fn effect_limits_are_sanitized() {
        let mut config = Highlight::default();
        config.spotlight_size = u32::MAX;
        config.dimming = 0;
        config.softness = u32::MAX;
        config.crosshair_width = 0;
        config.crosshair_gap = u32::MAX;
        config.crosshair_length = 0;
        config.crosshair_opacity = u32::MAX;
        config.orbit_radius = 0;
        config.orbit_speed = u32::MAX;
        config.orbit_count = u32::MAX;
        config.orbit_dot_size = 0;
        config.orbit_trail = u32::MAX;
        config.brackets_size = 0;
        config.brackets_travel = u32::MAX;
        config.brackets_width = 0;
        config.sanitize();
        assert_eq!(
            (config.orbit_radius, config.orbit_speed, config.orbit_count),
            (20, 300, 10)
        );
        assert_eq!((config.orbit_dot_size, config.orbit_trail), (4, 100));
        assert_eq!(
            (
                config.brackets_size,
                config.brackets_travel,
                config.brackets_width
            ),
            (32, 120, 1)
        );
        assert_eq!(
            (config.spotlight_size, config.dimming, config.softness),
            (600, 10, 80)
        );
        assert_eq!(
            (
                config.crosshair_width,
                config.crosshair_gap,
                config.crosshair_length,
                config.crosshair_opacity
            ),
            (1, 100, 100, 100)
        );
    }
}
