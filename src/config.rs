use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::state::{
    EdgeAlign, FormFactor, FullscreenBehavior, IdlePresence, MaximizedBehavior, MonitorPolicy,
};
use crate::theme::ThemePreset;

pub fn data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let portable = dir.join("data");
        if portable.is_dir() {
            return portable;
        }
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Cove")
}

/// Persistent user configuration stored in `%APPDATA%\Cove\config.json` (or `.\data\config.json` in portable mode).
/// Automatically reads legacy `%APPDATA%\RuneIsland\config.json` if no Cove config exists yet.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    pub form_factor: FormFactor,
    pub edge_align: EdgeAlign,
    pub monitor_policy: MonitorPolicy,
    pub theme: ThemePreset,
    pub ambient_rim_glow: bool,
    pub auto_hide_fullscreen: bool,
    pub fullscreen_behavior: FullscreenBehavior,
    pub maximized_behavior: MaximizedBehavior,
    pub idle_presence: IdlePresence,
    pub show_hardware_osd: bool,
    pub show_mascot: bool,
    pub show_lyrics_in_pill: bool,
    pub show_weather: bool,
    pub sound_cues: bool,
    pub auto_dnd_focus: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            form_factor: FormFactor::DockedNotch,
            edge_align: EdgeAlign::Center,
            monitor_policy: MonitorPolicy::FollowActive,
            theme: ThemePreset::PureVoid,
            ambient_rim_glow: true,
            auto_hide_fullscreen: true,
            fullscreen_behavior: FullscreenBehavior::AutoHide,
            maximized_behavior: MaximizedBehavior::SlimLine,
            idle_presence: IdlePresence::Standard,
            show_hardware_osd: true,
            show_mascot: true,
            show_lyrics_in_pill: true,
            show_weather: true,
            sound_cues: true,
            auto_dnd_focus: true,
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        data_dir().join("config.json")
    }

    fn legacy_config_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RuneIsland").join("config.json")
    }

    pub fn load() -> Self {
        let primary = Self::config_path();
        if primary.exists() {
            Self::load_from(&primary)
        } else {
            Self::load_from(&Self::legacy_config_path())
        }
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

/// Persistent Focus Task + Quick Scratchpad stored locally in `%APPDATA%\Cove\scratchpad.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ScratchpadData {
    pub focus_task: String,
    pub note: String,
}

impl ScratchpadData {
    pub fn scratchpad_path() -> PathBuf {
        data_dir().join("scratchpad.json")
    }

    pub fn load() -> Self {
        let primary = Self::scratchpad_path();
        if primary.exists() {
            Self::load_from(&primary)
        } else {
            let legacy = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join("RuneIsland")
                .join("scratchpad.json");
            Self::load_from(&legacy)
        }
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
