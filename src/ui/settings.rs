use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

use rune::tok::motion;
use rune::{Color, Cx, El, TextEdit, col, el, row, spacer, text, text_input};

use crate::agents::AgentKind;
use crate::agents::hooks::{self, AgentHookStatus};
use crate::config::AppConfig;
use crate::license::{LicenseState, LicenseStatus};
use crate::server::HOOK_ADDR;
use crate::state::{
    EdgeAlign, FormFactor, FullscreenBehavior, IdlePresence, MaximizedBehavior, MonitorPolicy,
};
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
}

pub struct SettingsState {
    pub section: SettingsSection,
    pub cfg: AppConfig,
    pub autostart: bool,
    pub hooks: Vec<AgentHookStatus>,
    pub license: LicenseState,
    pub license_input: TextEdit,
    pub notice: Option<String>,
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
            notice: None,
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
                self.notice = Some(if next {
                    "Added to Windows startup".into()
                } else {
                    "Removed from Windows startup".into()
                });
            }
            Err(err) => {
                self.notice = Some(format!("Startup error: {err}"));
            }
        }
    }

    fn toggle_hook(&mut self, kind: AgentKind) {
        match hooks::toggle_hook(kind) {
            Ok(installed) => {
                self.hooks = hooks::detect_all_statuses();
                Self::notify_daemon_reload();
                self.notice = Some(if installed {
                    format!("{} hook installed (backup saved)", kind.display_name())
                } else {
                    format!("{} hook uninstalled", kind.display_name())
                });
            }
            Err(err) => {
                self.notice = Some(format!("{}: {err}", kind.display_name()));
            }
        }
    }

    fn send_test_permission(&mut self) {
        std::thread::spawn(|| {
            let body = r#"{"session_id":"demo:settings","agent":"Claude Code","repo":"rune-island","tool":"Bash","command":"git push origin main","reason":"Test approval prompt from Settings"}"#;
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
        self.notice = Some("Triggered test approval prompt on Cove".into());
    }
}

pub fn view(s: &SettingsState, _cx: &mut Cx<SettingsState>) -> El {
    let bg = theme::srgb(15, 16, 21, 1.0);
    let sidebar_bg = theme::srgb(10, 11, 15, 1.0);

    let mut nav = col()
        .w(186.0)
        .h_full()
        .padding(16.0)
        .gap(6.0)
        .fill(sidebar_bg)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme::subtle_border())
        .child(
            row()
                .gap(8.0)
                .pb(12.0)
                .items_center()
                .child(el().size(10.0, 10.0).radius(5.0).fill(theme::accent_cyan()))
                .child(text("Cove").font(theme::font_title()).color(TEXT_PRIMARY)),
        );

    for sec in SettingsSection::ALL {
        let on = s.section == sec;
        nav = nav.child(
            el()
                .key(format!("set-nav-{}", sec.label()))
                .role("button")
                .label(sec.label())
                .hit()
                .w_full()
                .h(34.0)
                .px(12.0)
                .radius(10.0)
                .fill(if on { theme::accent_cyan().alpha(0.16) } else { Color::TRANSPARENT })
                .items_center()
                .motion(motion::SNAP)
                .on_press(move |s: &mut SettingsState| {
                    s.section = sec;
                    s.notice = None;
                })
                .child(
                    text(sec.label())
                        .font(theme::font_body())
                        .color(if on { theme::accent_cyan() } else { TEXT_SECONDARY }),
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
            el()
                .h(24.0)
                .px(10.0)
                .radius(8.0)
                .fill(lic_color.alpha(0.14))
                .items_center()
                .child(
                    text(lic_status.badge_text())
                        .font(theme::font_caption())
                        .color(lic_color),
                ),
        )
        .child(
            text("v2.0 · Local & Private")
                .font(theme::font_caption())
                .color(TEXT_MUTED),
        );

    let body = match s.section {
        SettingsSection::General => general_section(s),
        SettingsSection::Appearance => appearance_section(s),
        SettingsSection::Agents => agents_section(s),
        SettingsSection::Media => media_section(s),
        SettingsSection::Hotkeys => hotkeys_section(),
        SettingsSection::License => license_section(s),
    };

    let mut content = col()
        .grow(1.0)
        .h_full()
        .padding(24.0)
        .gap(14.0)
        .child(
            text(s.section.label())
                .font(rune::TextStyle::new(18.0, 700.0))
                .color(TEXT_PRIMARY),
        )
        .child(el().w_full().grow(1.0).scroll(rune::ScrollSpec::default()).child(body));

    if let Some(note) = &s.notice {
        content = content.child(
            el()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(10.0)
                .fill(theme::accent_cyan().alpha(0.14))
                .child(text(note.clone()).font(theme::font_caption()).color(theme::accent_cyan())),
        );
    }

    row().w_full().h_full().fill(bg).child(nav).child(content)
}

fn general_section(s: &SettingsState) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(setting_row(
            "set-form",
            "Form Factor",
            "Docked Hardware Notch (flush at y=0) or Floating Dynamic Pill",
            s.cfg.form_factor.label(),
            true,
            |s| {
                s.cfg.form_factor = match s.cfg.form_factor {
                    FormFactor::DockedNotch => FormFactor::FloatingPill,
                    FormFactor::FloatingPill => FormFactor::DockedNotch,
                };
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-align",
            "Top-Edge Alignment",
            "Anchor Cove on the Left, Center, or Right of the top screen edge",
            s.cfg.edge_align.label(),
            s.cfg.edge_align != EdgeAlign::Center,
            |s| {
                s.cfg.edge_align = s.cfg.edge_align.next();
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-monitor",
            "Monitor Placement",
            "Follow cursor across displays or pin to Primary Monitor",
            match s.cfg.monitor_policy {
                MonitorPolicy::FollowActive => "Follow Active",
                MonitorPolicy::PrimaryOnly => "Primary Only",
            },
            s.cfg.monitor_policy == MonitorPolicy::FollowActive,
            |s| {
                s.cfg.monitor_policy = s.cfg.monitor_policy.toggled();
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-fullscreen-mode",
            "Fullscreen Mode",
            "Auto-Hide completely or show an anti-cheat-safe CPU · MEM · Time micro strip",
            s.cfg.fullscreen_behavior.label(),
            s.cfg.fullscreen_behavior == FullscreenBehavior::MicroTelemetry,
            |s| {
                s.cfg.fullscreen_behavior = s.cfg.fullscreen_behavior.toggled();
                s.cfg.auto_hide_fullscreen =
                    s.cfg.fullscreen_behavior == FullscreenBehavior::AutoHide;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-maximized-mode",
            "Over Maximized Windows",
            "Slim into a 3px optical filament over Chrome/VS Code so top browser tabs are never blocked",
            s.cfg.maximized_behavior.label(),
            s.cfg.maximized_behavior == MaximizedBehavior::SlimLine,
            |s| {
                s.cfg.maximized_behavior = s.cfg.maximized_behavior.toggled();
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-idle-presence",
            "Idle Presence Style",
            "Standard Cove Eyes, Slim Line, or OLED Stealth (0px invisible until hovered/triggered)",
            s.cfg.idle_presence.label(),
            s.cfg.idle_presence != IdlePresence::Standard,
            |s| {
                s.cfg.idle_presence = s.cfg.idle_presence.next();
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-weather",
            "Whisper Header Weather",
            "Show subtle local temperature & sky beside the date (keyless wttr.in, every 30m)",
            if s.cfg.show_weather { "Enabled" } else { "Off" },
            s.cfg.show_weather,
            |s| {
                s.cfg.show_weather = !s.cfg.show_weather;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-sound-cues",
            "Agent & Timer Sound Cues",
            "Play subtle offline chimes when background agents finish or request approval",
            if s.cfg.sound_cues { "Enabled" } else { "Muted" },
            s.cfg.sound_cues,
            |s| {
                s.cfg.sound_cues = !s.cfg.sound_cues;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-auto-dnd",
            "Auto-DND During Focus Timer",
            "Silence non-critical popups and chimes automatically while Focus Timer runs",
            if s.cfg.auto_dnd_focus { "Enabled" } else { "Off" },
            s.cfg.auto_dnd_focus,
            |s| {
                s.cfg.auto_dnd_focus = !s.cfg.auto_dnd_focus;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-autostart",
            "Start with Windows",
            "Launch Cove automatically when signing in (HKCU Run)",
            if s.autostart { "Enabled" } else { "Off" },
            s.autostart,
            |s| s.toggle_autostart(),
        ))
}

fn appearance_section(s: &SettingsState) -> El {
    let row_top = row()
        .w_full()
        .gap(10.0)
        .child(skin_card(ThemePreset::PureVoid, s.cfg.theme == ThemePreset::PureVoid))
        .child(skin_card(
            ThemePreset::PrecisionStudio,
            s.cfg.theme == ThemePreset::PrecisionStudio,
        ));
    let row_bottom = row()
        .w_full()
        .gap(10.0)
        .child(skin_card(ThemePreset::DotMatrix, s.cfg.theme == ThemePreset::DotMatrix))
        .child(skin_card(ThemePreset::LiquidGlass, s.cfg.theme == ThemePreset::LiquidGlass));

    col()
        .w_full()
        .gap(10.0)
        .child(row_top)
        .child(row_bottom)
        .child(setting_row(
            "set-rim-glow",
            "Ambient Optical Rim Glow",
            "Crisp 1.3px fiber-optic bezel filament that shifts hue with agents and music",
            if s.cfg.ambient_rim_glow { "Vivid" } else { "Subtle" },
            s.cfg.ambient_rim_glow,
            |s| {
                s.cfg.ambient_rim_glow = !s.cfg.ambient_rim_glow;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-mascot",
            "Cove Eyes Mark",
            "Minimal kinetic twin-eye optical lens reflecting AI agent activity and playback",
            if s.cfg.show_mascot { "Visible" } else { "Dot Only" },
            s.cfg.show_mascot,
            |s| {
                s.cfg.show_mascot = !s.cfg.show_mascot;
                s.apply_and_save();
            },
        ))
        .child(setting_row(
            "set-osd",
            "Hardware OSD Replacements",
            "Morph notch for Volume, Brightness, Caps Lock, Mic Mute, and Charger events",
            if s.cfg.show_hardware_osd { "Enabled" } else { "Off" },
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

    // Miniature pill preview inside the card
    let mut mini_pill = row()
        .w(118.0)
        .h(22.0)
        .px(7.0)
        .radius(if preset.is_dot_matrix() { 6.0 } else { 11.0 })
        .border(1.0, tok.rim_top)
        .items_center()
        .gap(5.0)
        .child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(if preset.is_dot_matrix() {
                    theme::accent_vermilion()
                } else {
                    theme::accent_emerald()
                }),
        )
        .child(
            el().grow(1.0)
                .h(4.0)
                .radius(2.0)
                .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.24 }),
        )
        .child(
            row()
                .gap(1.5)
                .items_center()
                .child(el().size(2.0, 5.0).radius(1.0).fill(tok.accent_primary))
                .child(el().size(2.0, 9.0).radius(1.0).fill(tok.accent_primary))
                .child(el().size(2.0, 6.0).radius(1.0).fill(tok.accent_primary)),
        );

    if let Some(bottom) = tok.fill_bottom {
        mini_pill = mini_pill.gradient(tok.fill, bottom);
    } else {
        mini_pill = mini_pill.fill(tok.fill);
    }

    let preview_stage = el()
        .w_full()
        .h(38.0)
        .radius(10.0)
        .fill(if preset == ThemePreset::LiquidGlass {
            theme::srgb(26, 56, 86, 1.0)
        } else {
            theme::srgb(28, 30, 38, 1.0)
        })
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
        .padding(10.0)
        .gap(7.0)
        .radius(14.0)
        .fill(if selected {
            theme::accent_cyan().alpha(0.10)
        } else {
            CARD_BG
        })
        .hover_fill(theme::accent_cyan().alpha(0.06))
        .border(
            if selected { 1.4 } else { 1.0 },
            if selected {
                theme::accent_cyan().alpha(0.65)
            } else {
                theme::subtle_border()
            },
        )
        .on_press(move |s: &mut SettingsState| {
            let prev_gpu = s.cfg.theme.uses_gpu();
            s.cfg.theme = preset;
            s.apply_and_save();
            if prev_gpu != preset.uses_gpu() {
                s.notice = Some(if preset.uses_gpu() {
                    "Switched to Liquid Glass (relaunch app to activate live GPU blur)".into()
                } else {
                    "Switched to CPU skin (relaunch app for ~9 MB ultra-low-RAM mode)".into()
                });
            }
        })
        .child(preview_stage)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(preset.display_name()).font(theme::font_title()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(
                    el().h(17.0)
                        .px(6.0)
                        .radius(8.5)
                        .fill(badge_col.alpha(0.15))
                        .center()
                        .child(text(preset.badge()).font(theme::font_caption()).color(badge_col)),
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
    let mut list = col().w_full().gap(9.0);
    for kind in AgentKind::ALL {
        let st = s.hooks.iter().find(|h| h.kind == kind);
        let installed = st.is_some_and(|h| h.installed);
        let detected = st.is_some_and(|h| h.detected);

        let desc = match kind {
            AgentKind::Claude => "~/.claude/settings.json (PreToolUse, PostToolUse, Stop, PermissionRequest)",
            AgentKind::OpenCode => "~/.config/opencode/plugin/rune-island.ts (tool.execute.*, permission.ask)",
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

        list = list.child(setting_row(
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
    list.child(setting_row(
        "set-test-approval",
        "Test Approval Prompt",
        "Pop an interactive Allow / Deny card on your live Dynamic Island",
        "Send Test",
        false,
        |s| s.send_test_permission(),
    ))
    .child(
        text("Local Agent Hook Server: http://127.0.0.1:47291")
            .font(theme::font_mono())
            .color(TEXT_MUTED),
    )
}

fn media_section(s: &SettingsState) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(setting_row(
            "set-lyrics-pill",
            "Stream Synced Lyrics in Notch",
            "Show active LRC lyric lines in the compact notch during playback",
            if s.cfg.show_lyrics_in_pill { "Enabled" } else { "Off" },
            s.cfg.show_lyrics_in_pill,
            |s| {
                s.cfg.show_lyrics_in_pill = !s.cfg.show_lyrics_in_pill;
                s.apply_and_save();
            },
        ))
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(14.0)
                .fill(CARD_BG)
                .child(text("Lyrics Sources & Local Cache").font(theme::font_title()).color(TEXT_PRIMARY))
                .child(
                    text("1. Local LRC cache: C:\\lyricsh\\MinimalLyrics\\@Resources\\Lyrics")
                        .font(theme::font_mono())
                        .color(TEXT_SECONDARY),
                )
                .child(
                    text("2. Fallback cache: %APPDATA%\\RuneIsland\\Lyrics")
                        .font(theme::font_mono())
                        .color(TEXT_SECONDARY),
                )
                .child(
                    text("3. Online waterfall: LRCLIB -> Musixmatch -> NetEase")
                        .font(theme::font_caption())
                        .color(TEXT_MUTED),
                ),
        )
}

fn hotkeys_section() -> El {
    let rows = [
        ("Alt + Space", "Open Cove Omnibar (apps, :port, ocr, reminders)"),
        ("Alt + Shift + I", "Expand or collapse Cove"),
        ("Alt + Shift + M", "Toggle default microphone mute + flash Mic OSD"),
        ("Alt + Shift + Y", "Allow pending AI agent permission prompt"),
        ("Alt + Shift + N", "Deny pending AI agent permission prompt"),
        ("Alt + Shift + O", "Screen OCR region capture (copies text)"),
        ("Alt + Shift + C", "Zoomed Screen Color Picker (copies HEX/RGB/HSL)"),
        ("Right-Click Notch", "Open inline Quick Control Bar"),
    ];
    let mut list = col().w_full().gap(8.0);
    for (keys, desc) in rows {
        list = list.child(
            row()
                .w_full()
                .padding(12.0)
                .radius(12.0)
                .fill(CARD_BG)
                .items_center()
                .child(text(desc).font(theme::font_body()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(
                    el()
                        .h(24.0)
                        .px(10.0)
                        .radius(8.0)
                        .fill(CHIP_BG)
                        .center()
                        .child(text(keys).font(theme::font_mono()).color(theme::accent_cyan())),
                ),
        );
    }
    list
}

fn license_section(s: &SettingsState) -> El {
    let status = s.license.status();
    let (headline, sub, accent) = match &status {
        LicenseStatus::Licensed { key_masked } => (
            "Cove Pro — Active".to_owned(),
            format!("Lifetime license active ({key_masked}) · All features unlocked"),
            theme::accent_emerald(),
        ),
        LicenseStatus::TrialActive { days_left } => (
            format!("7-Day Free Trial — {days_left} day(s) remaining"),
            "Full commercial access unlocked locally · Zero telemetry".to_owned(),
            theme::accent_cyan(),
        ),
        LicenseStatus::TrialExpired => (
            "Free Trial Ended".to_owned(),
            "Enter a license key below to continue using Pro features".to_owned(),
            theme::accent_amber(),
        ),
    };

    let status_card = col()
        .w_full()
        .padding(16.0)
        .gap(5.0)
        .radius(14.0)
        .fill(CARD_BG)
        .border(1.0, accent.alpha(0.35))
        .child(text(headline).font(theme::font_title()).color(accent))
        .child(text(sub).font(theme::font_caption()).color(TEXT_SECONDARY));

    let is_licensed = matches!(status, LicenseStatus::Licensed { .. });

    let key_row = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(12.0)
        .fill(CARD_BG)
        .items_center()
        .child(
            text_input(&s.license_input, theme::font_mono().lh(24.0))
                .key("license-key-input")
                .label("License key")
                .single_line()
                .grow(1.0)
                .color(TEXT_PRIMARY)
                .placeholder("RUNE-XXXX-XXXX-XXXX or UUID license key", TEXT_MUTED)
                .on_edit(|s: &mut SettingsState| &mut s.license_input),
        )
        .child(
            el()
                .key("license-activate-btn")
                .role("button")
                .label("Activate license key")
                .hit()
                .h(30.0)
                .px(14.0)
                .radius(10.0)
                .fill(theme::accent_emerald().alpha(0.9))
                .center()
                .on_press(|s: &mut SettingsState| {
                    let key = s.license_input.text.clone();
                    match s.license.activate(&key) {
                        Ok(()) => {
                            s.notice = Some("License activated! Thank you for supporting Cove.".into());
                        }
                        Err(e) => {
                            s.notice = Some(e.into());
                        }
                    }
                })
                .child(text("Activate").font(theme::font_caption()).color(Color::BLACK)),
        );

    let mut out = col().w_full().gap(12.0).child(status_card);
    if is_licensed {
        out = out.child(setting_row(
            "license-deactivate-btn",
            "Deactivate License on This PC",
            "Releases the locally stored license key so you can move it to another device",
            "Deactivate",
            false,
            |s| {
                s.license.deactivate();
                s.notice = Some("License deactivated on this device.".into());
            },
        ));
    } else {
        out = out.child(key_row).child(
            text("Supports offline-cached LemonSqueezy / Polar.sh UUID keys or RUNE-XXXX-XXXX-XXXX keys.")
                .font(theme::font_caption())
                .color(TEXT_MUTED),
        );
    }
    out
}

fn setting_row(
    key: &'static str,
    title: &'static str,
    subtitle: &'static str,
    pill_label: &'static str,
    active: bool,
    on_click: impl Fn(&mut SettingsState) + 'static,
) -> El {
    let pill_bg = if active {
        theme::accent_cyan().alpha(0.20)
    } else {
        CHIP_BG
    };
    let pill_fg = if active {
        theme::accent_cyan()
    } else {
        TEXT_SECONDARY
    };

    row()
        .w_full()
        .padding(14.0)
        .gap(12.0)
        .radius(14.0)
        .fill(CARD_BG)
        .items_center()
        .child(
            col()
                .grow(1.0)
                .gap(3.0)
                .child(text(title).font(theme::font_title()).color(TEXT_PRIMARY))
                .child(text(subtitle).font(theme::font_caption()).color(TEXT_SECONDARY)),
        )
        .child(
            el()
                .key(key)
                .role("button")
                .label(title)
                .hit()
                .h(28.0)
                .px(12.0)
                .radius(14.0)
                .fill(pill_bg)
                .border(
                    1.0,
                    if active {
                        theme::accent_cyan().alpha(0.45)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .center()
                .on_press(on_click)
                .child(text(pill_label).font(theme::font_caption()).color(pill_fg)),
        )
}
