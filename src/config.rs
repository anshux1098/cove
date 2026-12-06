use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::state::{FormFactor, MonitorPolicy};
use crate::theme::ThemePreset;

/// Persistent user configuration stored in `%APPDATA%\RuneIsland\config.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub form_factor: FormFactor,
    pub monitor_policy: MonitorPolicy,
    pub theme: ThemePreset,
    pub auto_hide_fullscreen: bool,
    pub show_hardware_osd: bool,
    pub show_mascot: bool,
    pub show_lyrics_in_pill: bool,
    pub sound_cues: bool,
    pub auto_dnd_focus: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            form_factor: FormFactor::DockedNotch,
            monitor_policy: MonitorPolicy::FollowActive,
            theme: ThemePreset::PureVoid,
            auto_hide_fullscreen: true,
            show_hardware_osd: true,
            show_mascot: true,
            show_lyrics_in_pill: true,
            sound_cues: true,
            auto_dnd_focus: true,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RuneIsland").join("config.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn save(&self) {
        self.save_to(&Self::config_path());
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_to(&self, path: &std::path::Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

/// Persistent Focus Task + Quick Scratchpad stored locally in `%APPDATA%\RuneIsland\scratchpad.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ScratchpadData {
    pub focus_task: String,
    pub note: String,
}

impl ScratchpadData {
    pub fn scratchpad_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RuneIsland").join("scratchpad.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::scratchpad_path())
    }

    pub fn save(&self) {
        self.save_to(&Self::scratchpad_path());
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_to(&self, path: &std::path::Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}
