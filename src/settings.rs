use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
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
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not read settings: {error}")),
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
