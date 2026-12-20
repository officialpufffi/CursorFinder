use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize)]
pub struct Settings {
    pub appearance: Appearance,
    pub language: String,
    pub automatic_updates: bool,
    pub ctrl_highlight: bool,
    pub highlight: Highlight,
    pub shake: Shake,
    pub excluded_apps: Vec<String>,
    pub track_apps: bool,
    pub tracked_apps: Vec<String>,
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(default)]
        struct Saved {
            appearance: Appearance,
            language: String,
            automatic_updates: bool,
            ctrl_highlight: bool,
            highlight: Highlight,
            shake: Shake,
            excluded_apps: Vec<String>,
            track_apps: bool,
            tracked_apps: Vec<String>,
        }
        impl Default for Saved {
            fn default() -> Self {
                let settings = Settings::default();
                Self {
                    appearance: settings.appearance,
                    language: settings.language,
                    automatic_updates: settings.automatic_updates,
                    ctrl_highlight: settings.ctrl_highlight,
                    highlight: settings.highlight,
                    shake: settings.shake,
                    excluded_apps: settings.excluded_apps,
                    track_apps: settings.track_apps,
                    tracked_apps: settings.tracked_apps,
                }
            }
        }
        let mut value = serde_json::Value::deserialize(deserializer)?;
        let keyboard = value.get("highlight").cloned().unwrap_or_default();
        if let Some(shake) = value
            .get_mut("shake")
            .and_then(|value| value.as_object_mut())
        {
            if !shake.contains_key("ring_colors") {
                for name in ["ring_colors", "color"] {
                    if let Some(color) = keyboard.get(name) {
                        shake.insert(name.to_owned(), color.clone());
                    }
                }
            }
        }
        let saved: Saved = serde_json::from_value(value).map_err(serde::de::Error::custom)?;
        Ok(Self {
            appearance: saved.appearance,
            language: saved.language,
            automatic_updates: saved.automatic_updates,
            ctrl_highlight: saved.ctrl_highlight,
            highlight: saved.highlight,
            shake: saved.shake,
            excluded_apps: saved.excluded_apps,
            track_apps: saved.track_apps,
            tracked_apps: saved.tracked_apps,
        })
    }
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
                settings.shake.sanitize();
                settings
                    .tracked_apps
                    .retain(|path| crate::exclusions::trackable_path(path));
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
            language: "system".into(),
            automatic_updates: !cfg!(debug_assertions),
            ctrl_highlight: true,
            highlight: Highlight::default(),
            shake: Shake::default(),
            excluded_apps: Vec::new(),
            track_apps: true,
            tracked_apps: Vec::new(),
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Shake {
    #[serde(flatten)]
    pub style: EffectStyle,
    pub enabled: bool,
    pub sensitivity: u32,
    pub reversals: u32,
    pub interval_ms: u32,
}

impl Default for Shake {
    fn default() -> Self {
        Self {
            style: EffectStyle {
                effect: Effect::Magnify,
                ..EffectStyle::default()
            },
            enabled: true,
            sensitivity: 65,
            reversals: 3,
            interval_ms: 2000,
        }
    }
}

impl Shake {
    pub fn sanitize(&mut self) {
        self.style.sanitize();
        self.style.duration_ms = self.style.duration_ms.clamp(300, 3000);
        self.sensitivity = self.sensitivity.clamp(1, 100);
        self.reversals = self.reversals.clamp(2, 10);
        self.interval_ms = self.interval_ms.clamp(250, 4000);
    }
}

impl<'de> Deserialize<'de> for Shake {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(default)]
        struct Saved {
            #[serde(flatten)]
            style: EffectStyle,
            enabled: bool,
            sensitivity: u32,
            reversals: u32,
            interval_ms: u32,
        }
        impl Default for Saved {
            fn default() -> Self {
                let config = Shake::default();
                Self {
                    style: config.style,
                    enabled: config.enabled,
                    sensitivity: config.sensitivity,
                    reversals: config.reversals,
                    interval_ms: config.interval_ms,
                }
            }
        }
        let mut value = serde_json::Value::deserialize(deserializer)?;
        if let Some(map) = value.as_object_mut() {
            map.entry("effect").or_insert(serde_json::json!("Magnify"));
        }
        let saved: Saved = serde_json::from_value(value).map_err(serde::de::Error::custom)?;
        Ok(Self {
            style: saved.style,
            enabled: saved.enabled,
            sensitivity: saved.sensitivity,
            reversals: saved.reversals,
            interval_ms: saved.interval_ms,
        })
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
pub struct EffectStyle {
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
    #[serde(alias = "ripple_size")]
    pub diameter: u32,
    pub duration_ms: u32,
    #[serde(alias = "ripple_rings")]
    pub rings: u32,
    pub color: [u8; 3],
    pub ring_colors: Vec<[u8; 3]>,
    pub halo_size: u32,
    pub halo_softness: u32,
    pub halo_opacity: u32,
    pub halo_motion: u32,
    pub halo_color: [u8; 3],
    pub trail_width: u32,
    pub trail_length: u32,
    pub trail_fade_ms: u32,
    pub trail_opacity: u32,
    pub trail_colors_count: u32,
    pub trail_color: [u8; 3],
    pub trail_colors: Vec<[u8; 3]>,
    #[serde(alias = "ripple_duration_ms")]
    pub cycle_ms: u32,
    pub growth_ms: u32,
    pub scale_percent: u32,
}

impl Default for EffectStyle {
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
            ring_colors: Vec::new(),
            halo_size: 160,
            halo_softness: 60,
            halo_opacity: 65,
            halo_motion: 75,
            halo_color: [90, 220, 255],
            trail_width: 10,
            trail_length: 600,
            trail_fade_ms: 700,
            trail_opacity: 85,
            trail_colors_count: 3,
            trail_color: [90, 220, 255],
            trail_colors: Vec::new(),
            cycle_ms: 1000,
            growth_ms: 1800,
            scale_percent: 800,
        }
    }
}

impl EffectStyle {
    pub fn trail_color_at(&self, age: f32) -> [u8; 3] {
        let position = age.clamp(0.0, 1.0) * (self.trail_colors_count.max(1) - 1) as f32;
        let index = position.floor() as usize;
        let a = self
            .trail_colors
            .get(index)
            .copied()
            .unwrap_or(self.trail_color);
        let b = self.trail_colors.get(index + 1).copied().unwrap_or(a);
        std::array::from_fn(|channel| {
            (a[channel] as f32 + (b[channel] as f32 - a[channel] as f32) * position.fract()) as u8
        })
    }
}

impl EffectStyle {
    pub fn sanitize(&mut self) {
        self.ring_colors.truncate(10);
        self.trail_colors.truncate(10);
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
        self.halo_size = self.halo_size.clamp(48, 500);
        self.halo_softness = self.halo_softness.clamp(5, 100);
        self.halo_opacity = self.halo_opacity.clamp(10, 100);
        self.halo_motion = self.halo_motion.clamp(0, 100);
        self.trail_width = self.trail_width.clamp(2, 40);
        self.trail_length = self.trail_length.clamp(100, 1600);
        self.trail_fade_ms = self.trail_fade_ms.clamp(100, 2000);
        self.trail_opacity = self.trail_opacity.clamp(10, 100);
        self.trail_colors_count = self.trail_colors_count.clamp(1, 10);
        self.cycle_ms = self.cycle_ms.clamp(200, 3000);
        self.growth_ms = self.growth_ms.clamp(300, 8000);
        self.scale_percent = self.scale_percent.clamp(125, 3000);
    }
}

impl EffectStyle {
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

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Highlight {
    #[serde(flatten)]
    pub style: EffectStyle,
    pub presses: u8,
    pub interval_ms: u32,
    pub trigger: Trigger,
    pub hotkey: Vec<u32>,
    pub repeat_key: u32,
}

impl Default for Highlight {
    fn default() -> Self {
        Self {
            style: EffectStyle::default(),
            presses: 3,
            interval_ms: 650,
            trigger: Trigger::CtrlTaps,
            hotkey: vec![0x11, 0x12],
            repeat_key: 0x11,
        }
    }
}

impl Highlight {
    pub fn sanitize(&mut self) {
        self.style.sanitize();
        self.presses = self.presses.clamp(2, 6);
        self.interval_ms = self.interval_ms.clamp(250, 2000);
        if !(1..=254).contains(&self.repeat_key) {
            self.repeat_key = 0x11;
        }
        self.hotkey.retain(|key| (1..=254).contains(key));
        self.hotkey.sort_unstable();
        self.hotkey.dedup();
        if self.hotkey.is_empty() {
            self.hotkey = vec![0x11, 0x12];
        }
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
    #[serde(alias = "Ripple")]
    Pulse,
    Spotlight,
    Crosshair,
    Orbit,
    FocusBrackets,
    Magnify,
    Halo,
    Trail,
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

#[cfg(test)]
mod shake_settings_tests {
    use super::*;

    #[test]
    fn all_shake_effects_and_colors_survive_serialization() {
        for effect in [
            Effect::Magnify,
            Effect::Halo,
            Effect::Trail,
            Effect::Pulse,
            Effect::FocusBrackets,
        ] {
            let config = Shake {
                style: EffectStyle {
                    effect,
                    halo_size: 240,
                    halo_softness: 80,
                    halo_motion: 30,
                    halo_opacity: 80,
                    halo_color: [210, 80, 255],
                    trail_width: 18,
                    trail_length: 900,
                    trail_fade_ms: 1100,
                    trail_colors_count: 2,
                    trail_colors: vec![[255, 0, 0], [0, 0, 255]],
                    diameter: 200,
                    rings: 7,
                    cycle_ms: 1200,
                    brackets_size: 100,
                    brackets_travel: 80,
                    brackets_width: 6,
                    brackets_color: [255, 180, 90],
                    ..EffectStyle::default()
                },
                ..Shake::default()
            };
            let restored: Shake =
                serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
            assert!(config == restored);
        }
    }

    #[test]
    fn new_shake_settings_are_bounded_and_legacy_magnify_is_preserved() {
        let legacy: Shake =
            serde_json::from_str(r#"{"scale_percent":500,"growth_ms":1200}"#).unwrap();
        assert!(legacy.effect == Effect::Magnify);
        assert_eq!(legacy.scale_percent, 500);
        assert_eq!(legacy.growth_ms, 1200);
        let mut config = Shake {
            style: EffectStyle {
                halo_size: u32::MAX,
                halo_softness: 0,
                halo_opacity: 0,
                halo_motion: u32::MAX,
                trail_width: 0,
                trail_length: u32::MAX,
                trail_fade_ms: 0,
                trail_opacity: u32::MAX,
                trail_colors_count: u32::MAX,
                trail_colors: vec![[255, 0, 0]; 100],
                diameter: 0,
                rings: u32::MAX,
                cycle_ms: 0,
                brackets_size: u32::MAX,
                brackets_travel: u32::MAX,
                brackets_width: 0,
                ..EffectStyle::default()
            },
            ..Shake::default()
        };
        config.sanitize();
        assert_eq!(
            (
                config.halo_size,
                config.halo_softness,
                config.halo_opacity,
                config.halo_motion
            ),
            (500, 5, 10, 100)
        );
        assert_eq!(
            (
                config.trail_width,
                config.trail_length,
                config.trail_fade_ms,
                config.trail_opacity
            ),
            (2, 1600, 100, 100)
        );
        assert_eq!(config.trail_colors_count, 10);
        assert_eq!(config.trail_colors.len(), 10);
        assert_eq!(
            (config.diameter, config.rings, config.cycle_ms),
            (48, 10, 200)
        );
        assert_eq!(
            (
                config.brackets_size,
                config.brackets_travel,
                config.brackets_width
            ),
            (240, 120, 1)
        );
    }

    #[test]
    fn older_settings_receive_shake_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"ctrl_highlight":false}"#).unwrap();
        assert!(settings.shake == Shake::default());
        assert!(!settings.ctrl_highlight);
    }

    #[test]
    fn shake_settings_round_trip_and_clamp_invalid_values() {
        let mut settings = Settings::default();
        settings.shake.enabled = false;
        settings.shake.sensitivity = 75;
        settings.shake.scale_percent = 350;
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.shake == settings.shake);
        let mut shake = Shake {
            style: EffectStyle {
                growth_ms: u32::MAX,
                scale_percent: u32::MAX,
                duration_ms: 0,
                ..EffectStyle::default()
            },
            enabled: true,
            sensitivity: 0,
            reversals: u32::MAX,
            interval_ms: 0,
            ..Shake::default()
        };
        shake.sanitize();
        assert_eq!(
            (shake.sensitivity, shake.reversals, shake.interval_ms),
            (1, 10, 250)
        );
        assert_eq!(
            (shake.growth_ms, shake.scale_percent, shake.duration_ms),
            (8000, 3000, 300)
        );
    }
}

impl std::ops::Deref for Shake {
    type Target = EffectStyle;
    fn deref(&self) -> &EffectStyle {
        &self.style
    }
}
impl std::ops::DerefMut for Shake {
    fn deref_mut(&mut self) -> &mut EffectStyle {
        &mut self.style
    }
}

impl std::ops::Deref for Highlight {
    type Target = EffectStyle;
    fn deref(&self) -> &EffectStyle {
        &self.style
    }
}
impl std::ops::DerefMut for Highlight {
    fn deref_mut(&mut self) -> &mut EffectStyle {
        &mut self.style
    }
}

impl Effect {
    pub const ALL: [Self; 8] = [
        Self::Pulse,
        Self::Spotlight,
        Self::Crosshair,
        Self::Orbit,
        Self::FocusBrackets,
        Self::Magnify,
        Self::Halo,
        Self::Trail,
    ];
    pub fn label(self) -> String {
        crate::i18n::t(match self {
            Self::Pulse => "Pulse / Ripple",
            Self::Spotlight => "Spotlight",
            Self::Crosshair => "Crosshair",
            Self::Orbit => "Orbit",
            Self::FocusBrackets => "Focus brackets",
            Self::Magnify => "Magnify",
            Self::Halo => "Halo",
            Self::Trail => "Trail",
        })
    }
    pub fn motion(self) -> bool {
        matches!(self, Self::Magnify | Self::Halo | Self::Trail)
    }
}

#[cfg(test)]
mod shared_effect_tests {
    use super::*;

    #[test]
    fn every_effect_round_trips_for_both_activation_types() {
        for effect in Effect::ALL {
            let mut settings = Settings::default();
            settings.highlight.effect = effect;
            settings.shake.effect = effect;
            settings.highlight.halo_color = [255, 0, 0];
            settings.shake.halo_color = [0, 255, 0];
            settings.highlight.trail_colors = vec![[255, 0, 0]];
            settings.shake.trail_colors = vec![[0, 255, 0]];
            let restored: Settings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert!(restored.highlight == settings.highlight);
            assert!(restored.shake == settings.shake);
        }
    }

    #[test]
    fn legacy_ripple_copies_shared_colors_once_and_keeps_effect_values() {
        let mut settings: Settings = serde_json::from_str(
            r#"{
            "highlight":{"color":[10,20,30],"ring_colors":[[255,0,0],[0,255,0]]},
            "shake":{"effect":"Ripple","ripple_size":220,"ripple_rings":5,"ripple_duration_ms":900}
        }"#,
        )
        .unwrap();
        assert!(settings.shake.effect == Effect::Pulse);
        assert_eq!(
            (
                settings.shake.diameter,
                settings.shake.rings,
                settings.shake.cycle_ms
            ),
            (220, 5, 900)
        );
        assert_eq!(settings.shake.ring_colors, settings.highlight.ring_colors);
        settings.highlight.ring_colors[0] = [0, 0, 255];
        assert_eq!(settings.shake.ring_colors[0], [255, 0, 0]);
        settings.shake.ring_colors[1] = [255, 255, 0];
        assert_eq!(settings.highlight.ring_colors[1], [0, 255, 0]);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.highlight.ring_colors[0], [0, 0, 255]);
        assert_eq!(restored.shake.ring_colors[0], [255, 0, 0]);
    }

    #[test]
    fn explicit_shake_palette_is_never_replaced_on_load() {
        let settings: Settings = serde_json::from_str(
            r#"{
            "highlight":{"ring_colors":[[255,0,0]]},
            "shake":{"effect":"Orbit","ring_colors":[[0,0,255]],"color":[0,0,255]}
        }"#,
        )
        .unwrap();
        assert_eq!(settings.shake.ring_color(0), [0, 0, 255]);
        assert_eq!(settings.highlight.ring_color(0), [255, 0, 0]);
    }
}
