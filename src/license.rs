//! 7-Day Free Trial & Offline-Cached License Activation Engine (LemonSqueezy / Polar.sh ready).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config;

pub const TRIAL_DAYS: u64 = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LicenseStatus {
    TrialActive { days_left: u64 },
    TrialExpired,
    Licensed { key_masked: String },
}

impl LicenseStatus {
    pub fn badge_text(&self) -> String {
        match self {
            Self::TrialActive { days_left } => format!("Trial · {days_left}d left"),
            Self::TrialExpired => "Trial Ended".into(),
            Self::Licensed { .. } => "Pro Lifetime".into(),
        }
    }

    pub fn diagnostics_label(&self) -> &'static str {
        match self {
            Self::TrialActive { .. } => "trial-active",
            Self::TrialExpired => "trial-expired",
            Self::Licensed { .. } => "licensed",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LicenseState {
    pub trial_started_unix: u64,
    pub license_key: Option<String>,
}

impl Default for LicenseState {
    fn default() -> Self {
        Self {
            trial_started_unix: now_unix(),
            license_key: None,
        }
    }
}

impl LicenseState {
    /// Stores license data in `%APPDATA%\Cove\license.json` (or `.\data\license.json` in portable mode).
    pub fn file_path() -> PathBuf {
        config::data_dir().join("license.json")
    }

    /// Legacy v1 location read automatically if no Cove license file exists yet.
    pub fn legacy_file_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RuneIsland").join("license.json")
    }

    pub fn load() -> Self {
        Self::load_with_fallback(&Self::file_path(), &Self::legacy_file_path())
    }

    /// Loads from `primary` if valid; otherwise migrates silently from `legacy` if present,
    /// falling back to a fresh 7-day offline trial saved at `primary`.
    pub fn load_with_fallback(primary: &Path, legacy: &Path) -> Self {
        if let Ok(raw) = std::fs::read_to_string(primary)
            && let Ok(parsed) = serde_json::from_str::<Self>(&raw)
        {
            return parsed;
        }
        if primary != legacy
            && let Ok(raw) = std::fs::read_to_string(legacy)
            && let Ok(parsed) = serde_json::from_str::<Self>(&raw)
        {
            parsed.save_to(primary);
            return parsed;
        }
        let fresh = Self::default();
        fresh.save_to(primary);
        fresh
    }

    #[allow(dead_code)]
    pub fn load_from(path: &Path) -> Self {
        if let Ok(raw) = std::fs::read_to_string(path)
            && let Ok(parsed) = serde_json::from_str::<Self>(&raw)
        {
            return parsed;
        }
        let fresh = Self::default();
        fresh.save_to(path);
        fresh
    }

    pub fn save(&self) {
        self.save_to(&Self::file_path());
    }

    pub fn save_to(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn status(&self) -> LicenseStatus {
        self.status_at(now_unix())
    }

    pub fn status_at(&self, now: u64) -> LicenseStatus {
        if let Some(key) = &self.license_key
            && is_valid_key_format(key)
        {
            return LicenseStatus::Licensed {
                key_masked: mask_key(key),
            };
        }
        let elapsed_days = now.saturating_sub(self.trial_started_unix) / 86_400;
        if elapsed_days < TRIAL_DAYS {
            LicenseStatus::TrialActive {
                days_left: TRIAL_DAYS - elapsed_days,
            }
        } else {
            LicenseStatus::TrialExpired
        }
    }

    pub fn activate(&mut self, key: &str) -> Result<(), &'static str> {
        self.activate_to(key, &Self::file_path())
    }

    pub fn activate_to(&mut self, key: &str, path: &Path) -> Result<(), &'static str> {
        let trimmed = key.trim().to_ascii_uppercase();
        if !is_valid_key_format(&trimmed) {
            return Err("Expected COVE-XXXX-XXXX-XXXX, legacy RUNE-XXXX-XXXX-XXXX, or UUID key");
        }
        self.license_key = Some(trimmed);
        self.save_to(path);
        Ok(())
    }

    pub fn deactivate(&mut self) {
        self.license_key = None;
        self.save();
    }
}

/// Validates `COVE-XXXX-XXXX-XXXX`, legacy `RUNE-XXXX-XXXX-XXXX`, or standard UUID license keys
/// (LemonSqueezy / Polar.sh). 100% offline — no phone-home calls.
pub fn is_valid_key_format(key: &str) -> bool {
    let k = key.trim().to_ascii_uppercase();
    if let Some(rest) = k.strip_prefix("COVE-").or_else(|| k.strip_prefix("RUNE-")) {
        let parts: Vec<&str> = rest.split('-').collect();
        if parts.len() == 3
            && parts
                .iter()
                .all(|seg| seg.len() >= 4 && seg.chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return true;
        }
    }
    // Standard 36-char UUID license key format (e.g. LemonSqueezy / Polar.sh)
    k.len() == 36
        && k.split('-').map(str::len).collect::<Vec<_>>() == [8, 4, 4, 4, 12]
        && k.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub fn mask_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 9 {
        return trimmed.to_owned();
    }
    let head: String = chars.iter().take(5).collect();
    let tail: String = chars
        .iter()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{head}••••-{tail}")
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
