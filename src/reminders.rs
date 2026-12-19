use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// A locally stored natural-language micro-reminder (`%APPDATA%\Cove\reminders.json`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reminder {
    pub id: u64,
    pub text: String,
    pub due_unix_secs: u64,
    pub when_label: String,
    #[serde(default)]
    pub fired: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedReminder {
    pub text: String,
    pub due_unix_secs: u64,
    pub when_label: String,
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn reminders_path() -> PathBuf {
    crate::config::data_dir().join("reminders.json")
}

pub fn load_reminders() -> Vec<Reminder> {
    load_reminders_from(&reminders_path())
}

pub fn load_reminders_from(path: &Path) -> Vec<Reminder> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_reminders(items: &[Reminder]) {
    save_reminders_to(&reminders_path(), items);
}

pub fn save_reminders_to(path: &Path, items: &[Reminder]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(items) {
        let _ = std::fs::write(path, json);
    }
}

/// Returns current local time-of-day as `(hour, minute, second)` using Win32 `GetLocalTime`.
pub fn local_hms() -> (u32, u32, u32) {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let st = unsafe { GetLocalTime() };
        (st.wHour as u32, st.wMinute as u32, st.wSecond as u32)
    }
    #[cfg(not(windows))]
    {
        let secs = now_unix_secs() % 86_400;
        ((secs / 3600) as u32, ((secs % 3600) / 60) as u32, (secs % 60) as u32)
    }
}

/// Parses natural-language micro-reminders with zero external dependencies:
/// - `"review PR in 20m"` / `"tea in 5 min"` / `"deploy in 1 hour"` / `"stretch in 30s"`
/// - `"call mom 6pm"` / `"call mom at 5:30pm"` / `"standup 9:30am"` / `"sync 14:30"`
/// - `"lunch noon"` / `"backup midnight"` / `"call mom 12pm"` / `"alarm 12am"`
/// - `"dentist tomorrow 9:30"` / `"report tomorrow at 10am"` / `"check build tomorrow noon"`
pub fn parse_reminder(input: &str) -> Option<ParsedReminder> {
    parse_reminder_at(input, now_unix_secs(), local_hms())
}

pub fn parse_reminder_at(input: &str, now_unix: u64, hms: (u32, u32, u32)) -> Option<ParsedReminder> {
    let trimmed = input.trim();
    if trimmed.len() < 3 {
        return None;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }

    // Pattern 1: "... in <N><s|m|h>" or "... in <N> <sec|min|hour|hrs|mins|secs>"
    if let Some((text_part, delta_secs, label)) = parse_relative_suffix(&words) {
        let text = clean_reminder_text(&text_part);
        if !text.is_empty() {
            return Some(ParsedReminder {
                text,
                due_unix_secs: now_unix.saturating_add(delta_secs),
                when_label: label,
            });
        }
    }

    // Pattern 2: "... [tomorrow] [at] <time|noon|midnight>"
    let last = words[words.len() - 1].trim_end_matches(|c| c == '.' || c == ',' || c == '!');
    if let Some((hour, minute)) = parse_clock_token(last) {
        let mut cut = words.len() - 1;
        // Strip optional "at" directly before the time token ("call mom at 5:30pm")
        if cut >= 1 && words[cut - 1].eq_ignore_ascii_case("at") {
            cut -= 1;
        }
        // Check for optional "tomorrow" before time or before "at <time>"
        let is_tomorrow = cut >= 1 && words[cut - 1].eq_ignore_ascii_case("tomorrow");
        if is_tomorrow {
            cut -= 1;
        }
        let title_words = &words[..cut];
        let mut title = clean_reminder_text(&title_words.join(" "));
        // Guard against stray trailing "at" after stripping tomorrow ("call mom at tomorrow 5pm")
        if title.to_ascii_lowercase().ends_with(" at") {
            let new_len = title.len() - 3;
            title.truncate(new_len);
            title = title.trim().to_owned();
        }
        if !title.is_empty() {
            let now_secs_of_day = hms.0 * 3600 + hms.1 * 60 + hms.2;
            let target_secs_of_day = hour * 3600 + minute * 60;
            let (offset_secs, day_word) = if is_tomorrow {
                (86_400 + target_secs_of_day as i64 - now_secs_of_day as i64, "Tomorrow")
            } else if target_secs_of_day > now_secs_of_day {
                (target_secs_of_day as i64 - now_secs_of_day as i64, "Today")
            } else {
                (86_400 + target_secs_of_day as i64 - now_secs_of_day as i64, "Tomorrow")
            };
            let due_unix_secs = now_unix.saturating_add(offset_secs.max(1) as u64);
            let when_label = format!("{day_word} at {hour:02}:{minute:02}");
            return Some(ParsedReminder {
                text: title,
                due_unix_secs,
                when_label,
            });
        }
    }

    None
}

fn clean_reminder_text(raw: &str) -> String {
    let t = raw.trim().trim_end_matches(',').trim();
    let lower = t.to_ascii_lowercase();
    for prefix in ["remind me to ", "remind me ", "remind "] {
        if lower.starts_with(prefix) && t.len() > prefix.len() {
            return t[prefix.len()..].trim().to_owned();
        }
    }
    t.to_owned()
}

fn parse_relative_suffix(words: &[&str]) -> Option<(String, u64, String)> {
    let n = words.len();
    // "... in 20m"
    if n >= 3 && words[n - 2].eq_ignore_ascii_case("in") {
        let tok = words[n - 1].to_ascii_lowercase();
        if let Some((secs, lbl)) = parse_compact_duration(&tok) {
            return Some((words[..n - 2].join(" "), secs, lbl));
        }
    }
    // "... in 20 min"
    if n >= 4 && words[n - 3].eq_ignore_ascii_case("in") {
        let num: u64 = words[n - 2].parse().ok()?;
        let unit = words[n - 1].to_ascii_lowercase();
        if num == 0 {
            return None;
        }
        let (mul, short) = match unit.as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => (1, "s"),
            "m" | "min" | "mins" | "minute" | "minutes" => (60, "m"),
            "h" | "hr" | "hrs" | "hour" | "hours" => (3600, "h"),
            _ => return None,
        };
        let secs = num.saturating_mul(mul).min(7 * 86_400);
        return Some((words[..n - 3].join(" "), secs, format!("In {num}{short}")));
    }
    None
}

fn parse_compact_duration(tok: &str) -> Option<(u64, String)> {
    let split = tok.find(|c: char| !c.is_ascii_digit())?;
    if split == 0 {
        return None;
    }
    let num: u64 = tok[..split].parse().ok()?;
    if num == 0 {
        return None;
    }
    let unit = &tok[split..];
    let (mul, short) = match unit {
        "s" | "sec" | "secs" => (1, "s"),
        "m" | "min" | "mins" => (60, "m"),
        "h" | "hr" | "hrs" => (3600, "h"),
        _ => return None,
    };
    Some((num.saturating_mul(mul).min(7 * 86_400), format!("In {num}{short}")))
}

fn parse_clock_token(tok: &str) -> Option<(u32, u32)> {
    let lower = tok.to_ascii_lowercase();
    if lower == "noon" {
        return Some((12, 0));
    }
    if lower == "midnight" {
        return Some((0, 0));
    }
    let (core, am_pm) = if let Some(s) = lower.strip_suffix("am") {
        (s, Some(false))
    } else if let Some(s) = lower.strip_suffix("pm") {
        (s, Some(true))
    } else {
        (lower.as_str(), None)
    };

    let (h_raw, m_raw) = if let Some((h, m)) = core.split_once(':') {
        if m.len() != 2 {
            return None;
        }
        (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)
    } else {
        // Bare numbers like "6" require am/pm so "fix bug 2" doesn't parse as a reminder.
        am_pm?;
        (core.parse::<u32>().ok()?, 0)
    };

    if m_raw >= 60 {
        return None;
    }
    let hour = match am_pm {
        Some(false) => {
            if h_raw == 0 || h_raw > 12 {
                return None;
            }
            if h_raw == 12 { 0 } else { h_raw }
        }
        Some(true) => {
            if h_raw == 0 || h_raw > 12 {
                return None;
            }
            if h_raw == 12 { 12 } else { h_raw + 12 }
        }
        None => {
            if h_raw >= 24 {
                return None;
            }
            h_raw
        }
    };
    Some((hour, m_raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_noon_midnight_and_12h_edges() {
        let now = 1_700_000_000;
        let noon_rem = parse_reminder_at("lunch noon", now, (10, 0, 0)).unwrap();
        assert_eq!(noon_rem.text, "lunch");
        assert_eq!(noon_rem.when_label, "Today at 12:00");
        assert_eq!(noon_rem.due_unix_secs, now + 7200);

        let mid_rem = parse_reminder_at("backup at midnight", now, (22, 0, 0)).unwrap();
        assert_eq!(mid_rem.text, "backup");
        assert_eq!(mid_rem.when_label, "Tomorrow at 00:00");
        assert_eq!(mid_rem.due_unix_secs, now + 7200);

        let twelve_pm = parse_reminder_at("standup 12pm", now, (9, 0, 0)).unwrap();
        assert_eq!(twelve_pm.text, "standup");
        assert_eq!(twelve_pm.when_label, "Today at 12:00");

        let twelve_am = parse_reminder_at("cron 12am", now, (23, 0, 0)).unwrap();
        assert_eq!(twelve_am.text, "cron");
        assert_eq!(twelve_am.when_label, "Tomorrow at 00:00");
    }

    #[test]
    fn parses_relative_and_tomorrow_at_times() {
        let now = 1_700_000_000;
        let one_hr = parse_reminder_at("stretch in 1 hour", now, (10, 0, 0)).unwrap();
        assert_eq!(one_hr.text, "stretch");
        assert_eq!(one_hr.when_label, "In 1h");
        assert_eq!(one_hr.due_unix_secs, now + 3600);

        let at_half = parse_reminder_at("call mom at 5:30pm", now, (14, 0, 0)).unwrap();
        assert_eq!(at_half.text, "call mom");
        assert_eq!(at_half.when_label, "Today at 17:30");

        let tmr_at = parse_reminder_at("dentist tomorrow at 5:30pm.", now, (19, 0, 0)).unwrap();
        assert_eq!(tmr_at.text, "dentist");
        assert_eq!(tmr_at.when_label, "Tomorrow at 17:30");
    }

    #[test]
    fn rejects_ambiguous_or_invalid_inputs() {
        let now = 1_700_000_000;
        assert!(parse_reminder_at("fix bug 2", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("noon", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("midnight", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("tea in 0m", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("call at 25:00", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("call 9:5", now, (10, 0, 0)).is_none());
        assert!(parse_reminder_at("at 5:30pm", now, (10, 0, 0)).is_none());
    }
}
