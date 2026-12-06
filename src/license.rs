//! 7-Day Free Trial & Offline-Cached License Activation Engine (LemonSqueezy / Polar.sh ready).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    pub fn file_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("RuneIsland").join("license.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::file_path())
    }

    pub fn load_from(path: &std::path::Path) -> Self {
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

    pub fn save_to(&self, path: &std::path::Path) {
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
        let trimmed = key.trim().to_ascii_uppercase();
        if !is_valid_key_format(&trimmed) {
            return Err("Invalid key format (expected RUNE-XXXX-XXXX-XXXX or UUID license key)");
        }
        self.license_key = Some(trimmed);
        self.save();
        Ok(())
    }

    pub fn deactivate(&mut self) {
        self.license_key = None;
        self.save();
    }
}

/// Validates either `RUNE-XXXX-XXXX-XXXX` keys or standard UUID v4 license keys (LemonSqueezy / Polar.sh).
pub fn is_valid_key_format(key: &str) -> bool {
    let k = key.trim();
    if k.len() >= 19
        && k.starts_with("RUNE-")
        && k.split('-').count() == 4
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return true;
    }
    // Standard 36-char UUID license key format (e.g. LemonSqueezy / Polar)
    k.len() == 36
        && k.split('-').map(str::len).collect::<Vec<_>>() == [8, 4, 4, 4, 12]
        && k.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 9 {
        return key.to_owned();
    }
    let head: String = chars.iter().take(5).collect();
    let tail: String = chars.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{head}••••-{tail}")
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
