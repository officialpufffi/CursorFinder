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
            diameter: 164,
            duration_ms: 750,
            rings: 1,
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
