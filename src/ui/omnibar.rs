use std::path::PathBuf;

use rune::{El, col, el, icon, row, spacer, text, text_input};

use crate::reminders::{ParsedReminder, parse_reminder};
use crate::state::{ControlSection, DevSection, DropSection, FormFactor, IslandMode, IslandState, Room};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

#[derive(Clone, Debug)]
pub enum OmnibarAction {
    AddReminder(ParsedReminder),
    DismissReminder(u64),
    OpenPort(u16),
    KillPort(u16),
    Command(&'static str),
    LaunchApp { path: PathBuf },
    Noop,
}

#[derive(Clone, Debug)]
pub struct OmnibarResult {
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub action: OmnibarAction,
    pub dismiss_reminder_id: Option<u64>,
}

const COMMANDS: &[(&str, &str, &str)] = &[
    ("ocr", "Screen OCR Capture", "Extract text from a screen region"),
    ("color", "Screen Color Picker", "Zoomed pixel eyedropper (HEX/RGB/HSL)"),
    ("dnd", "Toggle Do Not Disturb", "Silence non-critical alerts & chimes"),
    ("mirror", "Pre-Call Webcam Mirror", "Quick camera & mic check window"),
    ("theme", "Cycle Surface Theme", "Pure Void · Studio · Dot-Matrix · Glass"),
    ("align", "Cycle Top Alignment", "Left · Center · Right"),
    ("audio", "Open Audio Output & Mixer", "Switch speakers/headphones & app levels"),
    ("control", "Open Control Center", "Brightness, Volume, Wi-Fi, BT, Power"),
    ("dev", "Open Dev Room", "AI Agent sessions & Localhost ports"),
    ("drop", "Open Drop Shelf", "Files, QR Drop & Clipboard history"),
    ("now", "Open Now Room", "Media, synced lyrics & focus companion"),
    ("settings", "Open Cove Settings", "Configure appearance, hooks & hotkeys"),
];

/// Scores how well `needle` (already lowercased) matches `haystack`.
/// Higher score = stronger match: exact (1000) > prefix (700) > word-start (500) > substring (350) > fuzzy (100+).
fn fuzzy_score(haystack: &str, needle: &str) -> Option<u32> {
    if needle.is_empty() {
        return None;
    }
    let hay = haystack.to_ascii_lowercase();
    if hay == needle {
        return Some(1000);
    }
    if hay.starts_with(needle) {
        return Some(700u32.saturating_sub(hay.len().min(80) as u32));
    }
    if let Some(pos) = hay.find(needle) {
        let word_start = pos == 0
            || hay[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_whitespace() || matches!(c, '-' | '_' | '/' | '·'));
        let base: u32 = if word_start { 500 } else { 350 };
        return Some(base.saturating_sub(pos.min(60) as u32));
    }
    // Subsequence fuzzy match with consecutive-char bonus
    let mut h_chars = hay.char_indices().peekable();
    let mut consecutive = 0u32;
    let mut score = 100u32;
    let mut last_idx: Option<usize> = None;
    for nc in needle.chars() {
        let mut found = None;
        for (idx, hc) in h_chars.by_ref() {
            if hc == nc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        if let Some(prev) = last_idx
            && idx == prev + 1
        {
            consecutive += 1;
            score += 18 + consecutive * 6;
        } else {
            consecutive = 0;
        }
        last_idx = Some(idx);
    }
    Some(score.saturating_sub((hay.len() as u32).min(40)))
}

pub fn build_results(s: &IslandState) -> Vec<OmnibarResult> {
    let q = s.omnibar_edit.text.trim();
    let lower = q.to_ascii_lowercase();
    let mut results = Vec::new();

    if q.is_empty() {
        // Show upcoming reminders first (with inline dismiss ×), then quick suggestions
        for rem in s.reminders.iter().filter(|r| !r.fired).take(2) {
            results.push(OmnibarResult {
                title: rem.text.clone(),
                subtitle: rem.when_label.clone(),
                badge: "Reminder",
                action: OmnibarAction::DismissReminder(rem.id),
                dismiss_reminder_id: Some(rem.id),
            });
        }
        for &(id, title, sub) in COMMANDS.iter().take(4usize.saturating_sub(results.len())) {
            results.push(OmnibarResult {
                title: title.into(),
                subtitle: sub.into(),
                badge: "Action",
                action: OmnibarAction::Command(id),
                dismiss_reminder_id: None,
            });
        }
        return results;
    }

    // 1. Live natural-language reminder preview
    let parsed_rem = parse_reminder(q);
    if let Some(parsed) = parsed_rem.clone() {
        results.push(OmnibarResult {
            title: format!("Remind: {}", parsed.text),
            subtitle: parsed.when_label.clone(),
            badge: "Enter ↵",
            action: OmnibarAction::AddReminder(parsed),
            dismiss_reminder_id: None,
        });
    }

    // 2. Direct port open (`:5173`) or kill (`kill 5173`)
    if let Some(rest) = q.strip_prefix(':')
        && let Ok(port) = rest.trim().parse::<u16>()
        && port > 0
    {
        results.push(OmnibarResult {
            title: format!("Open http://localhost:{port}"),
            subtitle: "Launch in default browser".into(),
            badge: "Port",
            action: OmnibarAction::OpenPort(port),
            dismiss_reminder_id: None,
        });
    } else if let Some(rest) = lower.strip_prefix("kill ")
        && let Ok(port) = rest.trim().parse::<u16>()
        && port > 0
    {
        results.push(OmnibarResult {
            title: format!("Stop dev server on :{port}"),
            subtitle: "Terminate listening dev process".into(),
            badge: "Kill",
            action: OmnibarAction::KillPort(port),
            dismiss_reminder_id: None,
        });
    }

    // 3. Exact command match ranks first!
    let mut matched_exact_cmds = Vec::new();
    let mut scored_cmds: Vec<(u32, usize)> = Vec::new();
    for (idx, &(id, title, sub)) in COMMANDS.iter().enumerate() {
        if id == lower {
            matched_exact_cmds.push(idx);
            continue;
        }
        let best = [
            fuzzy_score(id, &lower).map(|sc| sc + 100),
            fuzzy_score(title, &lower),
            fuzzy_score(sub, &lower).map(|sc| sc.saturating_sub(120)),
        ]
        .into_iter()
        .flatten()
        .max();
        if let Some(score) = best {
            scored_cmds.push((score, idx));
        }
    }
    scored_cmds.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    for idx in matched_exact_cmds {
        let (id, title, sub) = COMMANDS[idx];
        results.push(OmnibarResult {
            title: title.into(),
            subtitle: sub.into(),
            badge: "Action",
            action: OmnibarAction::Command(id),
            dismiss_reminder_id: None,
        });
    }

    // 4. Upcoming reminders (before non-exact commands & apps)
    let wants_all_reminders = parsed_rem.is_none()
        && ("reminders".starts_with(&lower) && lower.len() >= 3);
    if wants_all_reminders {
        let active: Vec<_> = s.reminders.iter().filter(|r| !r.fired).collect();
        if active.is_empty() {
            results.push(OmnibarResult {
                title: "No upcoming reminders".into(),
                subtitle: "Try \"call mom 6pm\" or \"tea in 15m\"".into(),
                badge: "Tip",
                action: OmnibarAction::Noop,
                dismiss_reminder_id: None,
            });
        } else {
            for rem in active {
                if results.len() >= 4 {
                    break;
                }
                results.push(OmnibarResult {
                    title: rem.text.clone(),
                    subtitle: format!("{} · click × to dismiss", rem.when_label),
                    badge: "Reminder",
                    action: OmnibarAction::DismissReminder(rem.id),
                    dismiss_reminder_id: Some(rem.id),
                });
            }
        }
    } else if results.len() < 4 {
        let mut scored_rems: Vec<(u32, &crate::reminders::Reminder)> = s
            .reminders
            .iter()
            .filter(|r| !r.fired)
            .filter_map(|r| {
                fuzzy_score(&r.text, &lower)
                    .or_else(|| fuzzy_score(&r.when_label, &lower).map(|sc| sc.saturating_sub(80)))
                    .map(|sc| (sc, r))
            })
            .collect();
        scored_rems.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.due_unix_secs.cmp(&b.1.due_unix_secs)));
        for (_, rem) in scored_rems {
            if results.len() >= 4 {
                break;
            }
            results.push(OmnibarResult {
                title: rem.text.clone(),
                subtitle: rem.when_label.clone(),
                badge: "Reminder",
                action: OmnibarAction::DismissReminder(rem.id),
                dismiss_reminder_id: Some(rem.id),
            });
        }
    }

    // 5. Ranked prefix / fuzzy command matches
    for (_, idx) in scored_cmds {
        if results.len() >= 4 {
            break;
        }
        let (id, title, sub) = COMMANDS[idx];
        results.push(OmnibarResult {
            title: title.into(),
            subtitle: sub.into(),
            badge: "Action",
            action: OmnibarAction::Command(id),
            dismiss_reminder_id: None,
        });
    }

    // 6. Ranked installed Start Menu apps
    if results.len() < 4 {
        let mut scored_apps: Vec<(u32, usize)> = s
            .installed_apps
            .iter()
            .enumerate()
            .filter_map(|(i, app)| fuzzy_score(&app.name, &lower).map(|sc| (sc, i)))
            .collect();
        scored_apps.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, i) in scored_apps {
            if results.len() >= 4 {
                break;
            }
            let app = &s.installed_apps[i];
            results.push(OmnibarResult {
                title: app.name.clone(),
                subtitle: "Launch app".into(),
                badge: "App",
                action: OmnibarAction::LaunchApp {
                    path: app.path.clone(),
                },
                dismiss_reminder_id: None,
            });
        }
    }

    if results.is_empty() {
        results.push(OmnibarResult {
            title: format!("No matches for \"{q}\""),
            subtitle: "Try :5173, ocr, or \"tea in 10m\"".into(),
            badge: "Tip",
            action: OmnibarAction::Noop,
            dismiss_reminder_id: None,
        });
    }

    results.truncate(4);
    results
}

pub fn execute_action(s: &mut IslandState, action: OmnibarAction) {
    if matches!(action, OmnibarAction::Noop) {
        return;
    }
    if let OmnibarAction::DismissReminder(id) = action {
        s.dismiss_reminder(id);
        s.toast = Some(crate::state::Toast {
            title: "Reminder dismissed".into(),
            body: String::new(),
            expires_at: std::time::Instant::now() + std::time::Duration::from_secs(2),
        });
        return;
    }
    s.close_omnibar();
    match action {
        OmnibarAction::AddReminder(parsed) => {
            s.add_reminder(parsed.text, parsed.due_unix_secs, parsed.when_label);
        }
        OmnibarAction::OpenPort(port) => {
            s.open_localhost_port(port);
        }
        OmnibarAction::KillPort(port) => {
            if let Some(entry) = s.dev_ports.iter().find(|p| p.port == port).cloned() {
                s.confirm_kill_pid = Some((entry.pid, port));
                s.request_kill_port(entry.pid, port);
            } else {
                s.open_dev_sub(DevSection::Ports);
                s.mode = IslandMode::Expanded;
            }
        }
        OmnibarAction::LaunchApp { path, .. } => {
            crate::win::apps::launch_shortcut(&path);
        }
        OmnibarAction::Command(cmd) => match cmd {
            "ocr" => {
                crate::win::capture::spawn_capture_tool(crate::win::capture::CaptureMode::Ocr);
            }
            "color" => {
                crate::win::capture::spawn_capture_tool(
                    crate::win::capture::CaptureMode::ColorPicker,
                );
            }
            "dnd" => s.toggle_dnd(),
            "mirror" => crate::win::camera::open_mirror_window(),
            "theme" => s.cycle_theme(),
            "align" => s.cycle_edge_align(),
            "audio" => {
                s.open_control_sub(ControlSection::Audio);
                s.mode = IslandMode::Expanded;
            }
            "control" => {
                s.open_control_sub(ControlSection::Center);
                s.mode = IslandMode::Expanded;
            }
            "dev" => {
                s.open_dev_sub(DevSection::Agents);
                s.mode = IslandMode::Expanded;
            }
            "drop" => {
                s.open_drop_sub(DropSection::Shelf);
                s.mode = IslandMode::Expanded;
            }
            "now" => {
                s.open_room(Room::Now);
                s.mode = IslandMode::Expanded;
            }
            "settings" => s.open_settings(),
            _ => {}
        },
        OmnibarAction::DismissReminder(_) | OmnibarAction::Noop => {}
    }
}

pub fn execute_selected(s: &mut IslandState) {
    let results = build_results(s);
    if results.is_empty() {
        s.close_omnibar();
        return;
    }
    let idx = s.omnibar_selected.min(results.len() - 1);
    let action = results[idx].action.clone();
    execute_action(s, action);
}

pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let results = build_results(s);
    let selected = if results.is_empty() {
        0
    } else {
        s.omnibar_selected.min(results.len() - 1)
    };

    let input_row = row()
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .items_center()
        .child(
            text("⌘")
                .font(theme::font_title())
                .color(tok.accent_primary),
        )
        .child(
            text_input(&s.omnibar_edit, theme::font_title().lh(22.0))
                .key("omnibar-input")
                .label("Cove Omnibar command, app, or reminder")
                .single_line()
                .grow(1.0)
                .color(TEXT_PRIMARY)
                .placeholder(
                    "Type an app, :5173, ocr, or \"call mom 6pm\"…",
                    TEXT_MUTED,
                )
                .on_edit(|s: &mut IslandState| {
                    s.omnibar_selected = 0;
                    &mut s.omnibar_edit
                }),
        )
        .child(theme::keycap("ESC", None));

    let mut list = col().w_full().gap(3.0).px(8.0).pb(8.0);
    for (idx, item) in results.iter().enumerate() {
        let on = idx == selected;
        let act = item.action.clone();
        let is_rem = matches!(
            act,
            OmnibarAction::AddReminder(_) | OmnibarAction::DismissReminder(_)
        );
        let is_kill = matches!(act, OmnibarAction::KillPort(_));
        let is_noop = matches!(act, OmnibarAction::Noop);
        let badge_col = if is_kill {
            theme::accent_rose()
        } else if is_rem {
            theme::accent_amber()
        } else if is_noop {
            TEXT_MUTED
        } else {
            tok.accent_primary
        };

        let mut row_el = row()
            .key(format!("omni-row-{idx}"))
            .w_full()
            .h(29.0)
            .px(8.0)
            .gap(7.0)
            .radius(if tok.dot_matrix_bars { 6.0 } else { 9.0 })
            .fill(if on && !is_noop {
                badge_col.alpha(0.16)
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(if is_noop {
                rune::Color::TRANSPARENT
            } else {
                tok.chip
            })
            .border(
                1.0,
                if on && !is_noop {
                    badge_col.alpha(0.36)
                } else {
                    rune::Color::TRANSPARENT
                },
            )
            .items_center()
            .child(el().w(3.0).h(14.0).radius(1.5).fill(if on && !is_noop {
                badge_col
            } else {
                rune::Color::TRANSPARENT
            }))
            .child(
                row()
                    .key(format!("omni-act-{idx}"))
                    .role("button")
                    .label(item.title.clone())
                    .hit()
                    .grow(1.0)
                    .h_full()
                    .gap(8.0)
                    .items_center()
                    .on_press(move |s: &mut IslandState| execute_action(s, act.clone()))
                    .child(
                        el().grow(1.0).clip_rounded(0.0).child(
                            text(item.title.clone())
                                .font(theme::font_body())
                                .color(if is_noop { TEXT_SECONDARY } else { TEXT_PRIMARY })
                                .truncate(),
                        ),
                    )
                    .child(
                        text(item.subtitle.clone())
                            .font(theme::font_caption())
                            .color(TEXT_MUTED)
                            .truncate(),
                    )
                    .child(
                        el().h(17.0)
                            .px(6.0)
                            .radius(8.5)
                            .fill(badge_col.alpha(if is_noop { 0.10 } else { 0.16 }))
                            .center()
                            .child(
                                text(item.badge)
                                    .font(theme::font_caption())
                                    .color(badge_col),
                            ),
                    ),
            );

        if let Some(rem_id) = item.dismiss_reminder_id {
            row_el = row_el.child(
                el().key(format!("omni-rem-dismiss-{idx}"))
                    .role("button")
                    .label("Dismiss reminder")
                    .hit()
                    .size(18.0, 18.0)
                    .radius(9.0)
                    .fill(tok.chip)
                    .hover_fill(theme::accent_rose().alpha(0.28))
                    .center()
                    .on_press(move |s: &mut IslandState| s.dismiss_reminder(rem_id))
                    .child(icon(&theme::ICON_CLOSE, 9.0).color(TEXT_SECONDARY)),
            );
        }

        list = list.child(row_el);
    }

    let mut out = col().key("omnibar-root").w_full().h_full().pt(4.0).child(input_row);
    if !results.is_empty() {
        out = out
            .child(el().w_full().h(1.0).fill(tok.divider))
            .child(spacer())
            .child(list);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reminders::Reminder;
    use crate::win::apps::AppShortcut;

    fn test_state() -> IslandState {
        let mut s = IslandState::default();
        s.persist_config = false;
        s.reminders = vec![
            Reminder {
                id: 1,
                text: "Standup sync".into(),
                due_unix_secs: 1_700_000_600,
                when_label: "Today at 10:00".into(),
                fired: false,
            },
            Reminder {
                id: 2,
                text: "Review dev PR".into(),
                due_unix_secs: 1_700_001_200,
                when_label: "Today at 11:00".into(),
                fired: false,
            },
        ];
        s.installed_apps = vec![
            AppShortcut {
                name: "DevToys".into(),
                path: PathBuf::from("C:/Apps/DevToys.lnk"),
            },
            AppShortcut {
                name: "Discord".into(),
                path: PathBuf::from("C:/Apps/Discord.lnk"),
            },
        ];
        s
    }

    #[test]
    fn exact_command_ranks_before_reminders_and_apps() {
        let mut s = test_state();
        s.omnibar_edit.text = "dev".into();
        let res = build_results(&s);
        assert!(matches!(res[0].action, OmnibarAction::Command("dev")));
        // Reminder mentioning "dev" ranks before "DevToys" app
        let rem_pos = res.iter().position(|r| r.dismiss_reminder_id == Some(2)).unwrap();
        let app_pos = res.iter().position(|r| r.title == "DevToys").unwrap();
        assert!(rem_pos < app_pos);
    }

    #[test]
    fn blank_and_reminders_query_expose_dismiss_ids() {
        let mut s = test_state();
        let blank = build_results(&s);
        assert_eq!(blank[0].dismiss_reminder_id, Some(1));
        assert_eq!(blank[1].dismiss_reminder_id, Some(2));

        s.omnibar_edit.text = "reminders".into();
        let rems = build_results(&s);
        assert_eq!(rems.len(), 2);
        assert_eq!(rems[0].dismiss_reminder_id, Some(1));

        s.dismiss_reminder(1);
        let after = build_results(&s);
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].dismiss_reminder_id, Some(2));
    }

    #[test]
    fn fuzzy_score_orders_prefix_over_subsequence() {
        let exact = fuzzy_score("settings", "settings").unwrap();
        let prefix = fuzzy_score("Open Settings", "set").unwrap();
        let sub = fuzzy_score("Screen OCR Capture", "ocr").unwrap();
        let fuzz = fuzzy_score("Screen Color Picker", "scp").unwrap();
        assert!(exact > prefix);
        assert!(prefix > fuzz);
        assert!(sub > fuzz);
        assert!(fuzzy_score("Discord", "zzz").is_none());
    }
}
