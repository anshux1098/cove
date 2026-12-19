use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use rune::tok::motion;
use rune::{Color, Cx, El, TextEdit, col, el, row, spacer, text, text_input};

use crate::agents::AgentKind;
use crate::agents::hooks::{self, AgentHookStatus};
use crate::config::{self, AppConfig};
use crate::license::{LicenseState, LicenseStatus};
use crate::server::HOOK_ADDR;
use crate::state::{FormFactor, FullscreenBehavior, MonitorPolicy};
use crate::theme::{self, CARD_BG, CHIP_BG, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};
use crate::win::startup;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    General,
    Appearance,
    Agents,
    Media,
    Hotkeys,
    License,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 6] = [
        SettingsSection::General,
        SettingsSection::Appearance,
        SettingsSection::Agents,
        SettingsSection::Media,
        SettingsSection::Hotkeys,
        SettingsSection::License,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Agents => "AI Agents",
            Self::Media => "Media & Lyrics",
            Self::Hotkeys => "Hotkeys",
            Self::License => "License",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Placement, fullscreen behavior, focus chimes, and startup",
            Self::Appearance => "Surface skins, optical rim glow, Cove Eyes, and hardware OSDs",
            Self::Agents => "Connect local coding agents and manage the approval server",
            Self::Media => "Live synced lyrics inside the notch and local LRC caches",
            Self::Hotkeys => "Global shortcuts, Copy/Move Shelf, and clipboard privacy",
            Self::License => "Offline-friendly license status, diagnostics, and local data",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeTone {
    #[default]
    Info,
    Success,
    Warn,
}

impl NoticeTone {
    fn color(self) -> Color {
        match self {
            Self::Info => theme::accent_cyan(),
            Self::Success => theme::accent_emerald(),
            Self::Warn => theme::accent_amber(),
        }
    }
}

pub struct SettingsState {
    pub section: SettingsSection,
    pub cfg: AppConfig,
    pub autostart: bool,
    pub hooks: Vec<AgentHookStatus>,
    pub license: LicenseState,
    pub license_input: TextEdit,
    pub server_online: Option<bool>,
    pub confirm_reset: bool,
    pub notice: Option<(NoticeTone, String)>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            section: SettingsSection::General,
            cfg: AppConfig::default(),
            autostart: false,
            hooks: Vec::new(),
            license: LicenseState::default(),
            license_input: TextEdit::default(),
            server_online: None,
            confirm_reset: false,
            notice: None,
        }
    }
}

impl SettingsState {
    pub fn load_live() -> Self {
        Self {
            section: SettingsSection::General,
            cfg: AppConfig::load(),
            autostart: startup::is_autostart_enabled(),
            hooks: hooks::detect_all_statuses(),
            license: LicenseState::load(),
            license_input: TextEdit::default(),
            server_online: Some(probe_hook_server()),
            confirm_reset: false,
            notice: None,
        }
    }

    pub fn set_notice(&mut self, tone: NoticeTone, msg: impl Into<String>) {
        self.notice = Some((tone, msg.into()));
    }

    pub fn switch_section(&mut self, sec: SettingsSection) {
        self.section = sec;
        self.confirm_reset = false;
        self.notice = None;
        if sec == SettingsSection::Agents && self.server_online.is_none() {
            self.server_online = Some(probe_hook_server());
        }
    }

    fn notify_daemon_reload() {
        std::thread::spawn(|| {
            if let Ok(addr) = HOOK_ADDR.parse()
                && let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(200))
            {
                let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
                let req = format!(
                    "POST /reload-config HTTP/1.1\r\nHost: {HOOK_ADDR}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(req.as_bytes());
                let _ = stream.flush();
            }
        });
    }

    fn apply_and_save(&mut self) {
        self.cfg.save();
        Self::notify_daemon_reload();
    }

    fn toggle_autostart(&mut self) {
        let next = !self.autostart;
        match startup::set_autostart_enabled(next) {
            Ok(()) => {
                self.autostart = next;
                self.set_notice(
                    NoticeTone::Success,
                    if next {
                        "Added Cove to Windows startup"
                    } else {
                        "Removed Cove from Windows startup"
                    },
                );
            }
            Err(err) => {
                self.set_notice(NoticeTone::Warn, format!("Startup error: {err}"));
            }
        }
    }

    fn toggle_hook(&mut self, kind: AgentKind) {
        match hooks::toggle_hook(kind) {
            Ok(installed) => {
                self.hooks = hooks::detect_all_statuses();
                Self::notify_daemon_reload();
                self.set_notice(
                    NoticeTone::Success,
                    if installed {
                        format!("{} hook installed (backup saved)", kind.display_name())
                    } else {
                        format!("{} hook removed", kind.display_name())
                    },
                );
            }
            Err(err) => {
                self.set_notice(NoticeTone::Warn, format!("{}: {err}", kind.display_name()));
            }
        }
    }

    fn check_server_health(&mut self) {
        let online = probe_hook_server();
        self.server_online = Some(online);
        if online {
            self.set_notice(NoticeTone::Success, format!("Hook server online at http://{HOOK_ADDR}"));
        } else {
            self.set_notice(
                NoticeTone::Warn,
                format!("Hook server offline — launch Cove to listen on http://{HOOK_ADDR}"),
            );
        }
    }

    fn send_test_permission(&mut self) {
        if !probe_hook_server() {
            self.server_online = Some(false);
            self.set_notice(
                NoticeTone::Warn,
                "Cove is not running — launch Cove first to preview approval cards",
            );
            return;
        }
        self.server_online = Some(true);
        std::thread::spawn(|| {
            let body = r#"{"session_id":"demo:settings","agent":"Claude Code","repo":"cove","tool":"Bash","command":"git push origin main","reason":"Test approval prompt from Cove Settings"}"#;
            if let Ok(addr) = HOOK_ADDR.parse()
                && let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250))
            {
                let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
                let req = format!(
                    "POST /permission HTTP/1.1\r\nHost: {HOOK_ADDR}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(req.as_bytes());
                let _ = stream.flush();
            }
        });
        self.set_notice(NoticeTone::Success, "Sent test approval prompt to Cove");
    }

    fn open_data_folder(&mut self) {
        let dir = config::data_dir();
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.set_notice(NoticeTone::Warn, format!("Could not create data folder: {err}"));
            return;
        }
        match open_folder_in_explorer(&dir) {
            Ok(()) => self.set_notice(NoticeTone::Info, "Opened Cove data folder in Explorer"),
            Err(err) => self.set_notice(NoticeTone::Warn, err),
        }
    }

    fn copy_diagnostics(&mut self) {
        let report = format_diagnostics(&self.cfg, &self.license, &self.hooks, self.server_online);
        match copy_text_to_clipboard(&report) {
            Ok(()) => self.set_notice(
                NoticeTone::Success,
                "Diagnostics copied (zero PII, safe to share)",
            ),
            Err(err) => self.set_notice(NoticeTone::Warn, err),
        }
    }

    /// Safe 2-click reset: first click arms confirmation; second click restores defaults & saves.
    pub fn press_reset_defaults(&mut self, persist: bool) {
        if !self.confirm_reset {
            self.confirm_reset = true;
            self.set_notice(
                NoticeTone::Warn,
                "Click Confirm Reset to restore all preferences to defaults",
            );
            return;
        }
        self.confirm_reset = false;
        self.cfg = AppConfig::default();
        if persist {
            self.apply_and_save();
        }
        self.set_notice(NoticeTone::Success, "Preferences reset to defaults");
    }
}

/// Builds a concise, zero-PII diagnostic summary suitable for bug reports or support messages.
/// Never includes usernames, user paths, clipboard content, or full license keys.
pub fn format_diagnostics(
    cfg: &AppConfig,
    license: &LicenseState,
    hooks: &[AgentHookStatus],
    server_online: Option<bool>,
) -> String {
    let hooks_detected = hooks.iter().filter(|h| h.detected).count();
    let hooks_installed = hooks.iter().filter(|h| h.installed).count();
    let srv = match server_online {
        Some(true) => "online",
        Some(false) => "offline",
        None => "unknown",
    };
    let lic_status = license.status().diagnostics_label();
    let portable = config::data_dir()
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("data"));

    format!(
        "Cove v{}\n\
OS: {} ({})\n\
Mode: {}\n\
Theme: {}\n\
Form Factor: {}\n\
Edge Alignment: {}\n\
Monitor Policy: {:?}\n\
Fullscreen: {}\n\
Maximized: {}\n\
Idle Presence: {}\n\
Toggles: osd={} mascot={} lyrics={} weather={} sound={} auto_dnd={}\n\
License: {}\n\
Hooks: {} installed / {} detected\n\
Hook Server ({}): {}\n\
PII: none included",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        if portable { "portable" } else { "installed" },
        cfg.theme.display_name(),
        cfg.form_factor.label(),
        cfg.edge_align.label(),
        cfg.monitor_policy,
        cfg.fullscreen_behavior.label(),
        cfg.maximized_behavior.label(),
        cfg.idle_presence.label(),
        cfg.show_hardware_osd,
        cfg.show_mascot,
        cfg.show_lyrics_in_pill,
        cfg.show_weather,
        cfg.sound_cues,
        cfg.auto_dnd_focus,
        lic_status,
        hooks_installed,
        hooks_detected,
        HOOK_ADDR,
        srv,
    )
}

fn probe_hook_server() -> bool {
    let Ok(addr) = HOOK_ADDR.parse() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(45)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(120)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(180)));
    let req = format!("GET /health HTTP/1.1\r\nHost: {HOOK_ADDR}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let _ = stream.flush();
    let mut buf = [0u8; 256];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let head = String::from_utf8_lossy(&buf[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

fn open_folder_in_explorer(dir: &std::path::Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open Explorer: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Err("Explorer is only available on Windows".into())
    }
}

#[cfg(windows)]
fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        if OpenClipboard(None).is_err() {
            return Err("Clipboard is busy — please try again".into());
        }
        let result = (|| {
            EmptyClipboard().map_err(|_| "Could not clear clipboard".to_owned())?;
            let hglobal: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, byte_len)
                .map_err(|_| "Could not allocate clipboard buffer".to_owned())?;
            let ptr = GlobalLock(hglobal) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(Some(hglobal));
                return Err("Could not lock clipboard buffer".to_owned());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hglobal);
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hglobal.0))).is_err() {
                let _ = GlobalFree(Some(hglobal));
                return Err("Could not write text to clipboard".to_owned());
            }
            // Ownership transferred to Windows on success.
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

#[cfg(not(windows))]
fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard copy is only available on Windows".into())
}

pub fn view(s: &SettingsState, _cx: &mut Cx<SettingsState>) -> El {
    let bg = theme::srgb(14, 15, 20, 1.0);
    let sidebar_bg = theme::srgb(10, 11, 15, 1.0);

    let mut nav = col()
        .w(192.0)
        .h_full()
        .padding(16.0)
        .gap(5.0)
        .fill(sidebar_bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme::subtle_border())
        .child(
            row()
                .gap(9.0)
                .pb(14.0)
                .px(4.0)
                .items_center()
                .child(
                    el().size(22.0, 22.0)
                        .radius(7.0)
                        .fill(theme::accent_cyan().alpha(0.14))
                        .border(1.0, theme::accent_cyan().alpha(0.32))
                        .center()
                        .child(el().size(8.0, 8.0).radius(4.0).fill(theme::accent_cyan())),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Cove").font(theme::font_title()).color(TEXT_PRIMARY))
                        .child(
                            text("Desktop Companion")
                                .font(theme::font_caption())
                                .color(TEXT_MUTED),
                        ),
                ),
        );

    for sec in SettingsSection::ALL {
        let on = s.section == sec;
        nav = nav.child(
            el().key(format!("set-nav-{}", sec.label()))
                .role("button")
                .label(sec.label())
                .hit()
                .w_full()
                .h(34.0)
                .px(10.0)
                .radius(10.0)
                .fill(if on {
                    theme::accent_cyan().alpha(0.14)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if on {
                    theme::accent_cyan().alpha(0.18)
                } else {
                    Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05 }
                })
                .border(
                    1.0,
                    if on {
                        theme::accent_cyan().alpha(0.28)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .motion(motion::SNAP)
                .on_press(move |s: &mut SettingsState| s.switch_section(sec))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            el().size(3.0, 14.0)
                                .radius(1.5)
                                .fill(if on {
                                    theme::accent_cyan()
                                } else {
                                    Color::TRANSPARENT
                                }),
                        )
                        .child(text(sec.label()).font(theme::font_body()).color(if on {
                            TEXT_PRIMARY
                        } else {
                            TEXT_SECONDARY
                        })),
                ),
        );
    }

    let lic_status = s.license.status();
    let lic_color = match lic_status {
        LicenseStatus::Licensed { .. } => theme::accent_emerald(),
        LicenseStatus::TrialActive { .. } => theme::accent_cyan(),
        LicenseStatus::TrialExpired => theme::accent_amber(),
    };

    nav = nav
        .child(spacer())
        .child(
            row()
                .h(26.0)
                .px(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(lic_color.alpha(0.12))
                .border(1.0, lic_color.alpha(0.26))
                .items_center()
                .child(el().size(6.0, 6.0).radius(3.0).fill(lic_color))
                .child(
                    text(lic_status.badge_text())
                        .font(theme::font_caption())
                        .color(lic_color),
                ),
        )
        .child(
            el().px(2.0).pt(3.0).child(
                text(format!("v{} · Local & Private", env!("CARGO_PKG_VERSION")))
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            ),
        );

    let body = match s.section {
        SettingsSection::General => general_section(s),
        SettingsSection::Appearance => appearance_section(s),
        SettingsSection::Agents => agents_section(s),
        SettingsSection::Media => media_section(s),
        SettingsSection::Hotkeys => hotkeys_section(),
        SettingsSection::License => license_section(s),
    };

    let header = col()
        .w_full()
        .gap(2.0)
        .pb(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme::subtle_border())
        .child(
            text(s.section.label())
                .font(rune::TextStyle::new(18.0, 700.0))
                .color(TEXT_PRIMARY),
        )
        .child(
            text(s.section.subtitle())
                .font(theme::font_caption())
                .color(TEXT_SECONDARY),
        );

    let mut content = col()
        .grow(1.0)
        .h_full()
        .px(22.0)
        .py(15.0)
        .gap(8.0)
        .child(header)
        .child(
            el().w_full()
                .grow(1.0)
                .scroll(rune::ScrollSpec::default())
                .child(body.w_full().pb(6.0).pr(4.0)),
        );

    if let Some((tone, note)) = &s.notice {
        let c = tone.color();
        content = content.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .radius(10.0)
                .fill(c.alpha(0.12))
                .border(1.0, c.alpha(0.32))
                .items_center()
                .child(el().size(6.0, 6.0).radius(3.0).fill(c))
                .child(text(note.clone()).font(theme::font_caption()).color(c)),
        );
    }

    row().w_full().h_full().fill(bg).child(nav).child(content)
}

fn section_label(label: &'static str) -> El {
    el().pt(2.0).pb(1.0).px(2.0).child(
        text(label)
            .font(theme::font_keycap())
            .color(TEXT_MUTED),
    )
}

fn general_section(s: &SettingsState) -> El {
    col()
        .w_full()
        .gap(8.0)
        .child(section_label("PLACEMENT & PRESENCE"))
        .child(choice_row(
            "set-form",
            "Form Factor",
            "Docked Hardware Notch (flush at y=0) or Floating Dynamic Pill",
            s.cfg.form_factor.label(),
            |s| {
                s.cfg.form_factor = match s.cfg.form_factor {
                    FormFactor::DockedNotch => FormFactor::FloatingPill,
                    FormFactor::FloatingPill => FormFactor::DockedNotch,
                };
                s.apply_and_save();
            },
        ))
        .child(choice_row(
            "set-align",
            "Top-Edge Alignment",
            "Anchor Cove on the Left, Center, or Right of the top screen edge",
            s.cfg.edge_align.label(),
            |s| {
                s.cfg.edge_align = s.cfg.edge_align.next();
                s.apply_and_save();
            },
        ))
        .child(choice_row(
            "set-monitor",
            "Monitor Placement",
            "Follow cursor across displays or pin to Primary Monitor",
            match s.cfg.monitor_policy {
                MonitorPolicy::FollowActive => "Follow Active",
                MonitorPolicy::PrimaryOnly => "Primary Only",
            },
            |s| {
                s.cfg.monitor_policy = s.cfg.monitor_policy.toggled();
                s.apply_and_save();
            },
        ))
        .child(choice_row(
            "set-fullscreen-mode",
            "Fullscreen Mode",
            "Auto-Hide completely or show an anti-cheat-safe CPU · MEM · Time strip",
            s.cfg.fullscreen_behavior.label(),
            |s| {
                s.cfg.fullscreen_behavior = s.cfg.fullscreen_behavior.toggled();
                s.cfg.auto_hide_fullscreen =
                    s.cfg.fullscreen_behavior == FullscreenBehavior::AutoHide;
                s.apply_and_save();
            },
        ))
        .child(choice_row(
            "set-maximized-mode",
            "Over Maximized Windows",
            "Slim into a 3px filament over Chrome/VS Code so top tabs stay clickable",
            s.cfg.maximized_behavior.label(),
            |s| {
                s.cfg.maximized_behavior = s.cfg.maximized_behavior.toggled();
                s.apply_and_save();
            },
        ))
        .child(choice_row(
            "set-idle-presence",
            "Idle Presence Style",
            "Standard Cove Eyes, Slim Line, or OLED Stealth (0px until triggered)",
            s.cfg.idle_presence.label(),
            |s| {
                s.cfg.idle_presence = s.cfg.idle_presence.next();
                s.apply_and_save();
            },
        ))
        .child(section_label("BEHAVIOR & STARTUP"))
        .child(toggle_row(
            "set-weather",
            "Whisper Header Weather",
            "Subtle local temp & sky beside the date (keyless wttr.in, every 30m)",
            if s.cfg.show_weather { "On" } else { "Off" },
            s.cfg.show_weather,
            |s| {
                s.cfg.show_weather = !s.cfg.show_weather;
                s.apply_and_save();
            },
        ))
        .child(toggle_row(
            "set-sound-cues",
            "Agent & Timer Sound Cues",
            "Subtle offline chimes when background agents finish or need approval",
            if s.cfg.sound_cues { "On" } else { "Muted" },
            s.cfg.sound_cues,
            |s| {
                s.cfg.sound_cues = !s.cfg.sound_cues;
                s.apply_and_save();
            },
        ))
        .child(toggle_row(
            "set-auto-dnd",
            "Auto-DND During Focus Timer",
            "Silence non-critical popups and chimes automatically while timer runs",
            if s.cfg.auto_dnd_focus { "On" } else { "Off" },
            s.cfg.auto_dnd_focus,
            |s| {
                s.cfg.auto_dnd_focus = !s.cfg.auto_dnd_focus;
                s.apply_and_save();
            },
        ))
        .child(toggle_row(
            "set-autostart",
            "Start with Windows",
            "Launch Cove automatically when signing in (HKCU Run)",
            if s.autostart { "On" } else { "Off" },
            s.autostart,
            |s| s.toggle_autostart(),
        ))
}

fn appearance_section(s: &SettingsState) -> El {
    let row_top = row()
        .w_full()
        .gap(10.0)
        .child(skin_card(
            ThemePreset::PureVoid,
            s.cfg.theme == ThemePreset::PureVoid,
        ))
        .child(skin_card(
            ThemePreset::PrecisionStudio,
            s.cfg.theme == ThemePreset::PrecisionStudio,
        ));
    let row_bottom = row()
        .w_full()
        .gap(10.0)
        .child(skin_card(
            ThemePreset::DotMatrix,
            s.cfg.theme == ThemePreset::DotMatrix,
        ))
        .child(skin_card(
            ThemePreset::LiquidGlass,
            s.cfg.theme == ThemePreset::LiquidGlass,
        ));

    col()
        .w_full()
        .gap(5.0)
        .child(section_label("COVE HORIZON SKINS"))
        .child(row_top)
        .child(row_bottom)
        .child(section_label("OPTICAL DETAILS"))
        .child(toggle_row(
            "set-rim-glow",
            "Ambient Optical Rim Glow",
            "Crisp 1.3px bezel filament that shifts hue with active agents and music",
            if s.cfg.ambient_rim_glow { "Vivid" } else { "Subtle" },
            s.cfg.ambient_rim_glow,
            |s| {
                s.cfg.ambient_rim_glow = !s.cfg.ambient_rim_glow;
                s.apply_and_save();
            },
        ))
        .child(toggle_row(
            "set-mascot",
            "Cove Eyes Mark",
            "Minimal kinetic twin-eye lens reflecting AI agent activity and playback",
            if s.cfg.show_mascot { "Visible" } else { "Dot Only" },
            s.cfg.show_mascot,
            |s| {
                s.cfg.show_mascot = !s.cfg.show_mascot;
                s.apply_and_save();
            },
        ))
        .child(toggle_row(
            "set-osd",
            "Hardware OSD Replacements",
            "Morph notch for Volume, Brightness, Caps Lock, Mic Mute, and Power",
            if s.cfg.show_hardware_osd { "On" } else { "Off" },
            s.cfg.show_hardware_osd,
            |s| {
                s.cfg.show_hardware_osd = !s.cfg.show_hardware_osd;
                s.apply_and_save();
            },
        ))
}

fn skin_card(preset: ThemePreset, selected: bool) -> El {
    let tok = theme::surface_tokens(preset, false);
    let badge_col = if preset.uses_gpu() {
        theme::accent_amber()
    } else {
        theme::accent_emerald()
    };

    let eye_col = if preset.is_dot_matrix() {
        theme::accent_vermilion()
    } else {
        theme::accent_cyan()
    };

    // Miniature Cove Horizon notch preview inside the card
    let mut mini_pill = row()
        .w(150.0)
        .h(24.0)
        .px(9.0)
        .radius(if preset.is_dot_matrix() { 6.0 } else { 12.0 })
        .border(
            1.0,
            if selected {
                tok.accent_primary.alpha(0.65)
            } else {
                tok.rim_top
            },
        )
        .items_center()
        .gap(6.0)
        .child(
            row()
                .gap(2.5)
                .items_center()
                .child(el().size(3.5, 5.5).radius(1.75).fill(eye_col))
                .child(el().size(3.5, 5.5).radius(1.75).fill(eye_col)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.5)
                .child(
                    el().w(46.0)
                        .h(3.0)
                        .radius(1.5)
                        .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.44 }),
                )
                .child(
                    el().w(28.0)
                        .h(2.0)
                        .radius(1.0)
                        .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.20 }),
                ),
        )
        .child(
            row()
                .gap(1.5)
                .items_center()
                .child(el().size(2.0, 5.0).radius(1.0).fill(tok.accent_primary.alpha(0.75)))
                .child(el().size(2.0, 9.0).radius(1.0).fill(tok.accent_primary))
                .child(el().size(2.0, 6.0).radius(1.0).fill(tok.accent_primary.alpha(0.85)))
                .child(el().size(2.0, 11.0).radius(1.0).fill(tok.accent_primary))
                .child(el().size(2.0, 5.0).radius(1.0).fill(tok.accent_primary.alpha(0.65))),
        );

    if preset == ThemePreset::PureVoid {
        mini_pill = mini_pill.fill(theme::NOTCH_BG);
    } else if let Some(bottom) = tok.fill_bottom {
        mini_pill = mini_pill.gradient(tok.fill, bottom);
    } else {
        mini_pill = mini_pill.fill(tok.fill);
    }

    let stage_bg = match preset {
        ThemePreset::LiquidGlass => theme::srgb(24, 58, 92, 1.0),
        ThemePreset::PrecisionStudio => theme::srgb(30, 34, 46, 1.0),
        ThemePreset::DotMatrix => theme::srgb(26, 24, 26, 1.0),
        ThemePreset::PureVoid => theme::srgb(26, 29, 36, 1.0),
    };

    let preview_stage = el()
        .w_full()
        .h(30.0)
        .radius(8.0)
        .fill(stage_bg)
        .border(1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.06 })
        .center()
        .child(mini_pill);

    let key_name = match preset {
        ThemePreset::PureVoid => "set-theme-void",
        ThemePreset::PrecisionStudio => "set-theme-studio",
        ThemePreset::DotMatrix => "set-theme-matrix",
        ThemePreset::LiquidGlass => "set-theme-glass",
    };

    col()
        .key(key_name)
        .role("button")
        .label(preset.display_name())
        .hit()
        .grow(1.0)
        .padding(8.0)
        .gap(4.0)
        .radius(12.0)
        .fill(if selected {
            theme::accent_cyan().alpha(0.09)
        } else {
            CARD_BG
        })
        .hover_fill(if selected {
            theme::accent_cyan().alpha(0.12)
        } else {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.04 }
        })
        .border(
            if selected { 1.4 } else { 1.0 },
            if selected {
                theme::accent_cyan().alpha(0.68)
            } else {
                theme::subtle_border()
            },
        )
        .on_press(move |s: &mut SettingsState| {
            let prev_gpu = s.cfg.theme.uses_gpu();
            s.cfg.theme = preset;
            s.apply_and_save();
            if prev_gpu != preset.uses_gpu() {
                s.set_notice(
                    NoticeTone::Info,
                    if preset.uses_gpu() {
                        "Switched to Liquid Glass — relaunch Cove to enable live GPU blur"
                    } else {
                        "Switched to CPU skin — relaunch Cove for ~9 MB ultra-low-RAM mode"
                    },
                );
            } else {
                s.set_notice(
                    NoticeTone::Success,
                    format!("Theme set to {}", preset.display_name()),
                );
            }
        })
        .child(preview_stage)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(6.0)
                .child(
                    text(preset.display_name())
                        .font(theme::font_title())
                        .color(TEXT_PRIMARY),
                )
                .child(spacer())
                .child(
                    row()
                        .h(18.0)
                        .px(7.0)
                        .gap(4.0)
                        .radius(9.0)
                        .fill(if selected {
                            theme::accent_cyan().alpha(0.18)
                        } else {
                            badge_col.alpha(0.14)
                        })
                        .items_center()
                        .child(if selected {
                            el().size(5.0, 5.0).radius(2.5).fill(theme::accent_cyan())
                        } else {
                            el().size(0.0, 0.0)
                        })
                        .child(
                            text(if selected { "Active" } else { preset.badge() })
                                .font(theme::font_caption())
                                .color(if selected {
                                    theme::accent_cyan()
                                } else {
                                    badge_col
                                }),
                        ),
                ),
        )
        .child(
            text(preset.subtitle())
                .font(theme::font_caption())
                .color(TEXT_SECONDARY)
                .truncate(),
        )
}

fn agents_section(s: &SettingsState) -> El {
    let (srv_label, srv_sub, srv_color) = match s.server_online {
        Some(true) => (
            "Online",
            format!("Listening on http://{HOOK_ADDR} · Ready for live events & approvals"),
            theme::accent_emerald(),
        ),
        Some(false) => (
            "Offline",
            format!("Not reachable at http://{HOOK_ADDR} · Start Cove to receive hooks"),
            theme::accent_amber(),
        ),
        None => (
            "Unknown",
            format!("Local endpoint http://{HOOK_ADDR} · Click Check to verify health"),
            TEXT_MUTED,
        ),
    };

    let server_card = row()
        .w_full()
        .padding(13.0)
        .gap(12.0)
        .radius(14.0)
        .fill(CARD_BG)
        .border(1.0, srv_color.alpha(0.32))
        .items_center()
        .child(
            el().size(9.0, 9.0)
                .radius(4.5)
                .fill(srv_color),
        )
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(
                    row()
                        .gap(7.0)
                        .items_center()
                        .child(
                            text("Local Hook Server")
                                .font(theme::font_title())
                                .color(TEXT_PRIMARY),
                        )
                        .child(
                            el().h(17.0)
                                .px(6.0)
                                .radius(8.5)
                                .fill(srv_color.alpha(0.14))
                                .center()
                                .child(text(srv_label).font(theme::font_caption()).color(srv_color)),
                        ),
                )
                .child(text(srv_sub).font(theme::font_caption()).color(TEXT_SECONDARY)),
        )
        .child(
            el().key("set-check-server")
                .role("button")
                .label("Check hook server health")
                .hit()
                .h(28.0)
                .px(12.0)
                .radius(14.0)
                .fill(CHIP_BG)
                .hover_fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 })
                .border(1.0, theme::subtle_border())
                .center()
                .on_press(|s: &mut SettingsState| s.check_server_health())
                .child(text("Check").font(theme::font_caption()).color(TEXT_PRIMARY)),
        );

    let mut list = col()
        .w_full()
        .gap(6.0)
        .child(server_card)
        .child(section_label("SUPPORTED AGENTS"));

    for kind in AgentKind::ALL {
        let st = s.hooks.iter().find(|h| h.kind == kind);
        let installed = st.is_some_and(|h| h.installed);
        let detected = st.is_some_and(|h| h.detected);

        let desc = match kind {
            AgentKind::Claude => "~/.claude/settings.json (PreToolUse, PostToolUse, Stop, PermissionRequest)",
            AgentKind::OpenCode => "~/.config/opencode/plugin/cove.ts (tool.execute.*, permission.ask)",
            AgentKind::Codex => "~/.codex/config.toml (notify bridge)",
            AgentKind::Antigravity => "~/.agents/hooks.json (SessionStart, PreToolUse, PostToolUse, Stop)",
        };

        let btn_label = if installed {
            "Uninstall"
        } else if detected {
            "Install Hook"
        } else {
            "Install"
        };

        list = list.child(toggle_row(
            match kind {
                AgentKind::Claude => "set-hook-claude",
                AgentKind::OpenCode => "set-hook-opencode",
                AgentKind::Codex => "set-hook-codex",
                AgentKind::Antigravity => "set-hook-agy",
            },
            kind.display_name(),
            desc,
            btn_label,
            installed,
            move |s| s.toggle_hook(kind),
        ));
    }

    list.child(section_label("DIAGNOSTICS"))
        .child(action_row(
            "set-test-approval",
            "Test Approval Prompt",
            "Pop a sample Allow / Deny card on your live Cove notch",
            "Send Test",
            theme::accent_cyan(),
            |s| s.send_test_permission(),
        ))
}

fn media_section(s: &SettingsState) -> El {
    col()
        .w_full()
        .gap(9.0)
        .child(section_label("PLAYBACK & LYRICS"))
        .child(toggle_row(
            "set-lyrics-pill",
            "Stream Synced Lyrics in Notch",
            "Show active LRC lyric lines inside the compact notch during playback",
            if s.cfg.show_lyrics_in_pill { "On" } else { "Off" },
            s.cfg.show_lyrics_in_pill,
            |s| {
                s.cfg.show_lyrics_in_pill = !s.cfg.show_lyrics_in_pill;
                s.apply_and_save();
            },
        ))
        .child(section_label("CACHE & PROVIDERS"))
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(7.0)
                .radius(14.0)
                .fill(CARD_BG)
                .border(1.0, theme::subtle_border())
                .child(
                    text("Lyrics Sources & Local LRC Cache")
                        .font(theme::font_title())
                        .color(TEXT_PRIMARY),
                )
                .child(
                    text("1. Primary cache: %APPDATA%\\Cove\\Lyrics (or .\\data\\Lyrics portable)")
                        .font(theme::font_mono())
                        .color(TEXT_SECONDARY),
                )
                .child(
                    text("2. Legacy fallback: C:\\lyricsh\\MinimalLyrics & RuneIsland\\Lyrics")
                        .font(theme::font_mono())
                        .color(TEXT_SECONDARY),
                )
                .child(
                    text("3. Online waterfall: LRCLIB -> Musixmatch -> NetEase (saved locally)")
                        .font(theme::font_caption())
                        .color(TEXT_MUTED),
                ),
        )
}

fn hotkeys_section() -> El {
    let rows = [
        ("Alt + Space", "Omnibar (apps, :port, ocr, color, reminders)"),
        ("Alt + Shift + I", "Expand or collapse Cove"),
        ("Alt + Shift + M", "Toggle microphone mute + Mic OSD"),
        ("Alt + Shift + Y", "Allow pending AI agent permission"),
        ("Alt + Shift + N", "Deny pending AI agent permission"),
        ("Alt + Shift + O", "Screen OCR region capture (copies text)"),
        ("Alt + Shift + C", "Zoomed Screen Color Picker (HEX/RGB/HSL)"),
        ("Right-Click", "Open inline Quick Control Bar"),
    ];
    let mut list = col()
        .w_full()
        .gap(5.0)
        .child(section_label("GLOBAL SHORTCUTS"));
    for (keys, desc) in rows {
        list = list.child(
            row()
                .w_full()
                .px(12.0)
                .py(7.0)
                .gap(10.0)
                .radius(10.0)
                .fill(CARD_BG)
                .border(1.0, theme::subtle_border())
                .items_center()
                .child(
                    el().grow(1.0).child(
                        text(desc)
                            .font(theme::font_body())
                            .color(TEXT_PRIMARY)
                            .truncate(),
                    ),
                )
                .child(
                    el().h(22.0)
                        .px(9.0)
                        .radius(6.5)
                        .fill(CHIP_BG)
                        .border(1.0, theme::accent_cyan().alpha(0.24))
                        .center()
                        .child(text(keys).font(theme::font_mono()).color(theme::accent_cyan())),
                ),
        );
    }

    list.child(section_label("WORKFLOWS & PRIVACY"))
        .child(
            col()
                .w_full()
                .px(12.0)
                .py(10.0)
                .gap(6.0)
                .radius(12.0)
                .fill(CARD_BG)
                .border(1.0, theme::subtle_border())
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(theme::accent_cyan()))
                        .child(
                            text("Copy / Move File Shelf")
                                .font(theme::font_title())
                                .color(TEXT_PRIMARY),
                        ),
                )
                .child(
                    text("Drag files to top edge; toggle Copy or Move inside Shelf, or share via QR Drop.")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY)
                        .truncate(),
                )
                .child(el().h(1.0).w_full().fill(theme::subtle_border()))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(theme::accent_emerald()))
                        .child(
                            text("Password-Manager Clipboard Privacy")
                                .font(theme::font_title())
                                .color(TEXT_PRIMARY),
                        ),
                )
                .child(
                    text("Skips items marked ExcludeClipboardContent or CanIncludeInClipboardHistory = 0.")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY)
                        .truncate(),
                ),
        )
}

fn license_section(s: &SettingsState) -> El {
    let status = s.license.status();
    let (headline, sub, accent) = match &status {
        LicenseStatus::Licensed { key_masked } => (
            "Cove Pro — Active".to_owned(),
            format!("Lifetime license ({key_masked}) · Thank you for supporting Cove"),
            theme::accent_emerald(),
        ),
        LicenseStatus::TrialActive { days_left } => (
            format!("7-Day Free Trial — {days_left} day(s) left"),
            "Full access unlocked locally · Zero telemetry, zero accounts".to_owned(),
            theme::accent_cyan(),
        ),
        LicenseStatus::TrialExpired => (
            "Free Trial Finished".to_owned(),
            "Enter a license key below whenever you're ready — works 100% offline".to_owned(),
            theme::accent_amber(),
        ),
    };

    let status_card = row()
        .w_full()
        .px(13.0)
        .py(11.0)
        .gap(10.0)
        .radius(12.0)
        .fill(CARD_BG)
        .border(1.0, accent.alpha(0.36))
        .items_center()
        .child(el().size(9.0, 9.0).radius(4.5).fill(accent))
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(headline).font(theme::font_title()).color(accent).truncate())
                .child(text(sub).font(theme::font_caption()).color(TEXT_SECONDARY).truncate()),
        );

    let is_licensed = matches!(status, LicenseStatus::Licensed { .. });

    let key_row = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(12.0)
        .fill(CARD_BG)
        .border(1.0, theme::subtle_border())
        .items_center()
        .child(
            text_input(&s.license_input, theme::font_mono().lh(24.0))
                .key("license-key-input")
                .label("License key")
                .single_line()
                .grow(1.0)
                .color(TEXT_PRIMARY)
                .placeholder("COVE-XXXX-XXXX-XXXX or UUID license key", TEXT_MUTED)
                .on_edit(|s: &mut SettingsState| &mut s.license_input),
        )
        .child(
            el().key("license-activate-btn")
                .role("button")
                .label("Activate license key")
                .hit()
                .h(30.0)
                .px(14.0)
                .radius(10.0)
                .fill(theme::accent_emerald().alpha(0.92))
                .hover_fill(theme::accent_emerald())
                .center()
                .on_press(|s: &mut SettingsState| {
                    let key = s.license_input.text.clone();
                    match s.license.activate(&key) {
                        Ok(()) => {
                            s.license_input.text.clear();
                            s.set_notice(
                                NoticeTone::Success,
                                "License activated! Thank you for supporting Cove.",
                            );
                        }
                        Err(e) => {
                            s.set_notice(NoticeTone::Warn, e);
                        }
                    }
                })
                .child(text("Activate").font(theme::font_caption()).color(Color::BLACK)),
        );

    let mut out = col().w_full().gap(7.0).child(status_card);
    if is_licensed {
        out = out.child(action_row(
            "license-deactivate-btn",
            "Deactivate License on This PC",
            "Clears locally cached key so you can move it to another PC",
            "Deactivate",
            TEXT_SECONDARY,
            |s| {
                s.license.deactivate();
                s.set_notice(NoticeTone::Info, "License deactivated on this PC");
            },
        ));
    } else {
        out = out.child(key_row).child(
            el().px(2.0).child(
                text("Accepts COVE-XXXX-XXXX-XXXX, legacy RUNE-XXXX-XXXX-XXXX, or UUID keys.")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED)
                    .truncate(),
            ),
        );
    }

    let reset_label = if s.confirm_reset {
        "Confirm?"
    } else {
        "Reset"
    };
    let reset_accent = if s.confirm_reset {
        theme::accent_amber()
    } else {
        theme::accent_rose()
    };

    out.child(section_label("SUPPORT & DATA"))
        .child(action_row(
            "support-open-data",
            "Open Data Folder",
            "Inspect config, license, reminders, and scratchpad files",
            "Open Folder",
            theme::accent_cyan(),
            |s| s.open_data_folder(),
        ))
        .child(action_row(
            "support-copy-diag",
            "Copy Diagnostics",
            "Version, OS, theme, placement, and hook counts (zero PII)",
            "Copy",
            theme::accent_emerald(),
            |s| s.copy_diagnostics(),
        ))
        .child(action_row(
            "support-reset-defaults",
            "Reset Defaults",
            if s.confirm_reset {
                "Click again to confirm — license and notes stay safe"
            } else {
                "Restore appearance and behavior settings to defaults"
            },
            reset_label,
            reset_accent,
            |s| s.press_reset_defaults(true),
        ))
        .child(
            el().pt(2.0).px(2.0).child(
                text("100% local data & hooks · Zero telemetry · Zero accounts.")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED)
                    .truncate(),
            ),
        )
}

fn toggle_row(
    key: &'static str,
    title: &'static str,
    subtitle: &'static str,
    pill_label: &'static str,
    active: bool,
    on_click: impl Fn(&mut SettingsState) + 'static,
) -> El {
    let pill_bg = if active {
        theme::accent_cyan().alpha(0.18)
    } else {
        CHIP_BG
    };
    let pill_fg = if active {
        theme::accent_cyan()
    } else {
        TEXT_SECONDARY
    };
    let dot_col = if active {
        theme::accent_cyan()
    } else {
        TEXT_MUTED
    };

    row()
        .w_full()
        .px(12.0)
        .py(8.5)
        .gap(10.0)
        .radius(12.0)
        .fill(CARD_BG)
        .border(1.0, theme::subtle_border())
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(theme::font_title()).color(TEXT_PRIMARY).truncate())
                .child(text(subtitle).font(theme::font_caption()).color(TEXT_SECONDARY).truncate()),
        )
        .child(
            el().key(key)
                .role("button")
                .label(title)
                .hit()
                .h(28.0)
                .px(11.0)
                .radius(14.0)
                .fill(pill_bg)
                .hover_fill(if active {
                    theme::accent_cyan().alpha(0.26)
                } else {
                    Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12 }
                })
                .border(
                    1.0,
                    if active {
                        theme::accent_cyan().alpha(0.45)
                    } else {
                        theme::subtle_border()
                    },
                )
                .center()
                .on_press(on_click)
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(dot_col))
                        .child(text(pill_label).font(theme::font_caption()).color(pill_fg)),
                ),
        )
}

fn choice_row(
    key: &'static str,
    title: &'static str,
    subtitle: &'static str,
    pill_label: &'static str,
    on_click: impl Fn(&mut SettingsState) + 'static,
) -> El {
    row()
        .w_full()
        .px(12.0)
        .py(8.5)
        .gap(10.0)
        .radius(12.0)
        .fill(CARD_BG)
        .border(1.0, theme::subtle_border())
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(theme::font_title()).color(TEXT_PRIMARY).truncate())
                .child(text(subtitle).font(theme::font_caption()).color(TEXT_SECONDARY).truncate()),
        )
        .child(
            el().key(key)
                .role("button")
                .label(title)
                .hit()
                .h(28.0)
                .px(12.0)
                .radius(14.0)
                .fill(CHIP_BG)
                .hover_fill(theme::accent_cyan().alpha(0.16))
                .border(1.0, theme::subtle_border())
                .center()
                .on_press(on_click)
                .child(
                    text(pill_label)
                        .font(theme::font_caption())
                        .color(TEXT_PRIMARY),
                ),
        )
}

fn action_row(
    key: &'static str,
    title: &'static str,
    subtitle: &'static str,
    btn_label: &'static str,
    accent: Color,
    on_click: impl Fn(&mut SettingsState) + 'static,
) -> El {
    row()
        .w_full()
        .px(12.0)
        .py(8.5)
        .gap(10.0)
        .radius(12.0)
        .fill(CARD_BG)
        .border(1.0, theme::subtle_border())
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(title).font(theme::font_title()).color(TEXT_PRIMARY).truncate())
                .child(text(subtitle).font(theme::font_caption()).color(TEXT_SECONDARY).truncate()),
        )
        .child(
            el().key(key)
                .role("button")
                .label(title)
                .hit()
                .h(28.0)
                .px(12.0)
                .radius(14.0)
                .fill(accent.alpha(0.14))
                .hover_fill(accent.alpha(0.24))
                .border(1.0, accent.alpha(0.36))
                .center()
                .on_press(on_click)
                .child(text(btn_label).font(theme::font_caption()).color(accent)),
        )
}
