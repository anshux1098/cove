use std::path::PathBuf;

use rune::{El, col, el, row, spacer, text, text_input};

use crate::reminders::{ParsedReminder, parse_reminder};
use crate::state::{ControlSection, DevSection, DropSection, FormFactor, IslandMode, IslandState, Room};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

#[derive(Clone, Debug)]
pub enum OmnibarAction {
    AddReminder(ParsedReminder),
    OpenPort(u16),
    KillPort(u16),
    Command(&'static str),
    LaunchApp { path: PathBuf },
}

#[derive(Clone, Debug)]
pub struct OmnibarResult {
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub action: OmnibarAction,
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

pub fn build_results(s: &IslandState) -> Vec<OmnibarResult> {
    let q = s.omnibar_edit.text.trim();
    let lower = q.to_ascii_lowercase();
    let mut results = Vec::new();

    if q.is_empty() {
        // Show quick suggestions + upcoming reminders when query is blank
        for rem in s.reminders.iter().filter(|r| !r.fired).take(2) {
            results.push(OmnibarResult {
                title: rem.text.clone(),
                subtitle: rem.when_label.clone(),
                badge: "Reminder",
                action: OmnibarAction::Command("now"),
            });
        }
        for &(id, title, sub) in COMMANDS.iter().take(4 - results.len().min(3)) {
            results.push(OmnibarResult {
                title: title.into(),
                subtitle: sub.into(),
                badge: "Action",
                action: OmnibarAction::Command(id),
            });
        }
        return results;
    }

    // 1. Live natural-language reminder preview
    if let Some(parsed) = parse_reminder(q) {
        results.push(OmnibarResult {
            title: format!("Remind: {}", parsed.text),
            subtitle: parsed.when_label.clone(),
            badge: "Enter ↵",
            action: OmnibarAction::AddReminder(parsed),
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
        });
    }

    // 3. Matching Cove actions
    for &(id, title, sub) in COMMANDS {
        if id.contains(&lower)
            || title.to_ascii_lowercase().contains(&lower)
            || sub.to_ascii_lowercase().contains(&lower)
        {
            results.push(OmnibarResult {
                title: title.into(),
                subtitle: sub.into(),
                badge: "Action",
                action: OmnibarAction::Command(id),
            });
        }
        if results.len() >= 4 {
            break;
        }
    }

    // 4. Matching Start Menu applications
    if results.len() < 4 {
        for app in &s.installed_apps {
            if app.name.to_ascii_lowercase().contains(&lower) {
                results.push(OmnibarResult {
                    title: app.name.clone(),
                    subtitle: "Launch app".into(),
                    badge: "App",
                    action: OmnibarAction::LaunchApp {
                        path: app.path.clone(),
                    },
                });
                if results.len() >= 4 {
                    break;
                }
            }
        }
    }

    results.truncate(4);
    results
}

pub fn execute_action(s: &mut IslandState, action: OmnibarAction) {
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
        let is_rem = matches!(act, OmnibarAction::AddReminder(_));
        let badge_col = if is_rem {
            theme::accent_amber()
        } else {
            tok.accent_primary
        };

        list = list.child(
            row()
                .key(format!("omni-row-{idx}"))
                .role("button")
                .label(item.title.clone())
                .hit()
                .w_full()
                .h(29.0)
                .px(9.0)
                .gap(8.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 9.0 })
                .fill(if on {
                    badge_col.alpha(0.16)
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover_fill(tok.chip)
                .border(
                    1.0,
                    if on {
                        badge_col.alpha(0.32)
                    } else {
                        rune::Color::TRANSPARENT
                    },
                )
                .items_center()
                .on_press(move |s: &mut IslandState| execute_action(s, act.clone()))
                .child(
                    el().grow(1.0).clip_rounded(0.0).child(
                        text(item.title.clone())
                            .font(theme::font_body())
                            .color(TEXT_PRIMARY)
                            .truncate(),
                    ),
                )
                .child(
                    text(item.subtitle.clone())
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY)
                        .truncate(),
                )
                .child(
                    el().h(17.0)
                        .px(6.0)
                        .radius(8.5)
                        .fill(badge_col.alpha(0.14))
                        .center()
                        .child(
                            text(item.badge)
                                .font(theme::font_caption())
                                .color(badge_col),
                        ),
                ),
        );
    }

    let mut out = col().key("omnibar-root").w_full().h_full().pt(4.0).child(input_row);
    if !results.is_empty() {
        out = out
            .child(el().w_full().h(1.0).fill(tok.divider.alpha(0.65)))
            .child(spacer())
            .child(list);
    }
    out
}
