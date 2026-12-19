mod agents;
mod config;
mod license;
mod media;
mod qr_drop;
mod reminders;
mod server;
mod setup;
mod state;
mod theme;
mod ui;
mod win;

use std::path::PathBuf;
use std::sync::Arc;

use rune::{
    AnyWindowSpec, App, AppSpec, DisplayTarget, KeyPolicy, OverlayInput, OverlayLevel,
    OverlayOptions, OverlayPlacement, OverlaySpec, RendererKind, RunOptions, ScreenEdge,
    WindowOptions, WindowSpec,
};

use crate::config::AppConfig;
use crate::state::{
    AgentActivity, AppAudioSession, AudioOutputDevice, ControlSection, DevSection, DropSection,
    FormFactor, FullscreenBehavior, HardwareOsdKind, IslandMode, IslandState,
    MaximizedBehavior, MonitorPolicy, PowerProfile, Room, WidgetTab,
};
use crate::theme::ThemePreset;
use crate::ui::settings::{SettingsSection, SettingsState};
use crate::win::tray::TrayContext;

const CANVAS_SIZE: (f32, f32) = (590.0, 260.0);
const SETTINGS_SIZE: (f32, f32) = (720.0, 480.0);
const MIRROR_SIZE: (f32, f32) = (380.0, 300.0);

fn is_headless_cli() -> bool {
    std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--snap"
                | "--trace"
                | "--tree"
                | "--frames"
                | "--strip"
                | "--first-pixels"
                | "--list-scenes"
                | "--list-windows"
        )
    })
}

fn app_spec() -> AppSpec<IslandState> {
    AppSpec {
        scenes: &[
            ("notch-compact", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Compact;
                s.agent_name = "Claude Code".into();
                s.activity = AgentActivity::Editing;
                s.current_detail = "src/ui/mod.rs".into();
                s.media.playing = true;
            }),
            ("pill-glass", |s| {
                s.form_factor = FormFactor::FloatingPill;
                s.theme = ThemePreset::LiquidGlass;
                s.mode = IslandMode::Compact;
                s.agent_name = "Claude Code".into();
                s.activity = AgentActivity::Thinking;
                s.current_detail = "Planning Stage 2".into();
            }),
            ("hud-volume", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Compact;
                s.trigger_osd(HardwareOsdKind::Volume {
                    percent: 68,
                    muted: false,
                });
            }),
            ("hud-mic-muted", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Compact;
                s.trigger_osd(HardwareOsdKind::MicMute { muted: true });
            }),
            ("hud-power", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Compact;
                s.trigger_osd(HardwareOsdKind::Power {
                    percent: Some(84),
                    charging: true,
                });
            }),
            ("quick-menu", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::QuickMenu;
            }),
            ("shelf-loaded", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Shelf;
                s.add_dropped_files(&[
                    PathBuf::from("C:/Projects/architecture-spec.pdf"),
                    PathBuf::from("C:/Projects/mockup-v2.png"),
                    PathBuf::from("C:/Projects/release-bundle.zip"),
                ]);
            }),
            ("expanded-agent", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Agent;
                s.push_session_event(
                    "opencode:api".into(),
                    "OpenCode".into(),
                    "api-gateway".into(),
                    None,
                    "Read".into(),
                    "src/routes/auth.ts".into(),
                    AgentActivity::Reading,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Edit".into(),
                    "src/agents/hooks.rs (+92 -4)".into(),
                    AgentActivity::Editing,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Bash".into(),
                    "cargo test --workspace".into(),
                    AgentActivity::Running,
                );
                s.hook_statuses = vec![
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Claude, detected: true, installed: true },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::OpenCode, detected: true, installed: true },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Codex, detected: true, installed: false },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Antigravity, detected: true, installed: true },
                ];
            }),
            ("approval", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.push_permission(
                    "Claude Code".into(),
                    "Bash".into(),
                    "git push origin main --force-with-lease".into(),
                    "Push 4 commits to remote repository".into(),
                    None,
                );
            }),
            ("expanded-media", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Media;
                s.media.available = true;
                s.media.playing = true;
                s.media.accent_color = Some(rune::Color { r: 0.94, g: 0.36, b: 0.68, a: 1.0 });
                s.media.source_app = "Spotify".into();
                s.media.title = "Midnight City".into();
                s.media.artist = "M83 · Hurry Up, We're Dreaming".into();
                s.media.position_secs = 74.0;
                s.media.duration_secs = 243.0;
                let (entries, offset_sec) = media::lyrics::parse_lrc_text(
                    "[01:10.00]Waiting in a car\n[01:13.50]Waiting for a ride in the dark\n[01:18.00]The night city grows",
                );
                s.lyrics = media::lyrics::LyricsTrack {
                    track_key: s.media.track_key(),
                    entries,
                    offset_sec,
                    status: media::lyrics::LyricsStatus::Ready,
                };
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Edit".into(),
                    "src/ui/mod.rs".into(),
                    AgentActivity::Editing,
                );
            }),
            ("studio-agent", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Agent;
                s.push_session_event(
                    "opencode:api".into(),
                    "OpenCode".into(),
                    "api".into(),
                    None,
                    "Bash".into(),
                    "cargo test --quiet".into(),
                    AgentActivity::Running,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Read".into(),
                    "src/state.rs".into(),
                    AgentActivity::Reading,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Bash".into(),
                    "cargo test --quiet".into(),
                    AgentActivity::Running,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    None,
                    "Edit".into(),
                    "src/ui/agent.rs (+42 -8)".into(),
                    AgentActivity::Editing,
                );
            }),
            ("ports-live", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Ports;
                s.dev_ports = vec![
                    crate::state::DevPortEntry {
                        port: 5173,
                        pid: 4120,
                        process_name: "node.exe".into(),
                        friendly_label: "Vite · Node".into(),
                        started_at: std::time::Instant::now(),
                    },
                    crate::state::DevPortEntry {
                        port: 8000,
                        pid: 8820,
                        process_name: "python.exe".into(),
                        friendly_label: "FastAPI / Python".into(),
                        started_at: std::time::Instant::now(),
                    },
                ];
            }),
            ("dotmatrix-timer", |s| {
                s.form_factor = FormFactor::FloatingPill;
                s.theme = ThemePreset::DotMatrix;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::Timer;
                s.timer.total_secs = 25 * 60;
                s.timer.remaining_secs = 18 * 60 + 42;
                s.timer.running = true;
            }),
            ("expanded-clip", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Expanded;
                s.open_drop_sub(DropSection::Clip);
                s.push_clipboard_text("cargo run --release -- --snap preview.png".into());
                s.toggle_pin_clip(1);
                s.push_clipboard_text("https://github.com/anomalyco/rune".into());
                s.push_clipboard_text("let spring = motion::MORPH;".into());
            }),
            ("expanded-system", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Expanded;
                s.tab = WidgetTab::System;
                s.system.battery_percent = Some(84);
                s.system.charging = true;
                s.system.memory_percent = 46;
                s.system.volume_percent = 72;
                s.system.mic_muted = true;
                s.system.clock = "01:30".into();
            }),
            ("cove-now", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Expanded;
                s.open_room(Room::Now);
                s.system.date_label = "SAT 19 DEC".into();
                s.system.weather_label = Some("24° Clear".into());
                s.media.available = true;
                s.media.playing = true;
                s.media.accent_color = Some(theme::srgb(244, 114, 182, 1.0));
                s.media.source_app = "Spotify".into();
                s.media.title = "Midnight City".into();
                s.media.artist = "M83".into();
                s.media.position_secs = 74.0;
                s.media.duration_secs = 243.0;
                let (entries, offset_sec) = media::lyrics::parse_lrc_text(
                    "[01:10.00]Waiting in a car\n[01:13.50]Waiting for a ride in the dark\n[01:18.00]The night city grows",
                );
                s.lyrics = media::lyrics::LyricsTrack {
                    track_key: s.media.track_key(),
                    entries,
                    offset_sec,
                    status: media::lyrics::LyricsStatus::Ready,
                };
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    Some(4242),
                    "Edit".into(),
                    "src/ui/now.rs (+124 -18)".into(),
                    AgentActivity::Editing,
                );
                s.timer.total_secs = 25 * 60;
                s.timer.remaining_secs = 21 * 60 + 18;
                s.timer.running = true;
                s.focus_task_edit.text = "Ship Cove Horizon".into();
            }),
            ("cove-dev", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Expanded;
                s.open_dev_sub(DevSection::Agents);
                s.system.date_label = "SAT 19 DEC".into();
                s.system.weather_label = Some("24° Clear".into());
                s.push_session_event(
                    "opencode:api".into(),
                    "OpenCode".into(),
                    "api-gateway".into(),
                    None,
                    "Read".into(),
                    "src/routes/auth.ts".into(),
                    AgentActivity::Reading,
                );
                s.push_session_event(
                    "claude:cove".into(),
                    "Claude Code".into(),
                    "cove".into(),
                    Some(4242),
                    "Edit".into(),
                    "src/ui/control.rs".into(),
                    AgentActivity::Editing,
                );
            }),
            ("cove-drop", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Expanded;
                s.open_drop_sub(DropSection::Shelf);
                s.system.date_label = "SAT 19 DEC".into();
                s.add_dropped_files(&[
                    PathBuf::from("C:/Projects/cove-horizon-spec.pdf"),
                    PathBuf::from("C:/Projects/mockup-v2.png"),
                ]);
            }),
            ("cove-control", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Expanded;
                s.open_control_sub(ControlSection::Center);
                s.system.date_label = "SAT 19 DEC".into();
                s.system.weather_label = Some("24° Clear".into());
                s.system.brightness_percent = 82;
                s.system.volume_percent = 68;
                s.system.cpu_percent = 14;
                s.system.memory_percent = 46;
                s.system.battery_percent = Some(86);
                s.system.night_light = true;
                s.system.wifi_on = Some(true);
                s.system.bluetooth_on = Some(true);
                s.system.audio_output_name = "AirPods Pro".into();
                s.system.power_profile = PowerProfile::Balanced;
            }),
            ("cove-audio", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Expanded;
                s.open_control_sub(ControlSection::Audio);
                s.system.date_label = "SAT 19 DEC".into();
                s.system.weather_label = Some("24° Clear".into());
                s.audio_outputs = vec![
                    AudioOutputDevice {
                        id: "1".into(),
                        name: "Headphones (AirPods Pro)".into(),
                        is_default: true,
                    },
                    AudioOutputDevice {
                        id: "2".into(),
                        name: "Speakers (Realtek Audio)".into(),
                        is_default: false,
                    },
                ];
                s.app_audio_sessions = vec![
                    AppAudioSession {
                        exe_key: "spotify".into(),
                        name: "Spotify".into(),
                        volume_percent: 84,
                        muted: false,
                    },
                    AppAudioSession {
                        exe_key: "chrome".into(),
                        name: "Chrome".into(),
                        volume_percent: 58,
                        muted: false,
                    },
                    AppAudioSession {
                        exe_key: "discord".into(),
                        name: "Discord".into(),
                        volume_percent: 100,
                        muted: true,
                    },
                ];
            }),
            ("cove-omnibar", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.ambient_rim_glow = true;
                s.mode = IslandMode::Omnibar;
                s.omnibar_edit.text = "review PR in 20m".into();
            }),
            ("cove-slim", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Compact;
                s.maximized_active = true;
                s.maximized_behavior = MaximizedBehavior::SlimLine;
            }),
            ("cove-micro-fs", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.theme = ThemePreset::PureVoid;
                s.mode = IslandMode::Compact;
                s.fullscreen_behavior = FullscreenBehavior::MicroTelemetry;
                s.fullscreen_active = true;
                s.system.cpu_percent = 14;
                s.system.memory_percent = 46;
                s.system.clock = "12:30".into();
            }),
            ("expanded-timer", |s| {
                s.form_factor = FormFactor::DockedNotch;
                s.mode = IslandMode::Expanded;
                s.open_control_sub(ControlSection::Focus);
                s.timer.total_secs = 25 * 60;
                s.timer.remaining_secs = 18 * 60 + 42;
                s.timer.running = true;
            }),
        ],
        ..AppSpec::new("Cove", CANVAS_SIZE, IslandState::default, ui::view)
    }
}

fn settings_app_spec() -> AppSpec<SettingsState> {
    settings_app_spec_with(SettingsState::default)
}

fn settings_app_spec_with(init: fn() -> SettingsState) -> AppSpec<SettingsState> {
    AppSpec {
        scenes: &[
            ("general", |s| {
                s.section = SettingsSection::General;
            }),
            ("appearance", |s| {
                s.section = SettingsSection::Appearance;
            }),
            ("agents", |s| {
                s.section = SettingsSection::Agents;
                s.server_online = Some(true);
                s.hooks = vec![
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Claude, detected: true, installed: true },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::OpenCode, detected: true, installed: true },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Codex, detected: true, installed: false },
                    agents::hooks::AgentHookStatus { kind: agents::AgentKind::Antigravity, detected: true, installed: true },
                ];
            }),
            ("media", |s| {
                s.section = SettingsSection::Media;
            }),
            ("hotkeys", |s| {
                s.section = SettingsSection::Hotkeys;
            }),
            ("license", |s| {
                s.section = SettingsSection::License;
            }),
        ],
        ..AppSpec::new("Cove Settings", SETTINGS_SIZE, init, ui::settings::view)
    }
}

fn mirror_app_spec_with(init: fn() -> ui::mirror::MirrorState) -> AppSpec<ui::mirror::MirrorState> {
    AppSpec::new("Cove Pre-Call Mirror", MIRROR_SIZE, init, ui::mirror::view)
}

fn handle_overlay_key(s: &mut IslandState, key: &rune::KeyEvent, _tx: &mut rune::Tx) -> bool {
    if s.mode == IslandMode::Omnibar {
        match key.key {
            rune::Key::Escape => {
                s.close_omnibar();
                return true;
            }
            rune::Key::Enter => {
                ui::omnibar::execute_selected(s);
                return true;
            }
            rune::Key::Down => {
                let count = ui::omnibar::build_results(s).len();
                if count > 0 {
                    s.omnibar_selected = (s.omnibar_selected + 1) % count;
                }
                return true;
            }
            rune::Key::Up => {
                let count = ui::omnibar::build_results(s).len();
                if count > 0 {
                    s.omnibar_selected = (s.omnibar_selected + count - 1) % count;
                }
                return true;
            }
            _ => {}
        }
    } else if key.key == rune::Key::Escape && s.mode == IslandMode::Expanded {
        s.pinned_open = false;
        s.save_scratchpad();
        s.mode = IslandMode::Compact;
        return true;
    }
    false
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--uninstall") {
        std::process::exit(setup::run_uninstall());
    }
    if setup::should_run_setup(&args) {
        std::process::exit(setup::run_install());
    }
    if args.get(1).map(String::as_str) == Some("--hook") {
        let code = agents::hooks::run_hook_cli(&args);
        std::process::exit(code);
    }

    if args.iter().any(|a| a == "--ocr") {
        let code = win::capture::run_capture_cli(win::capture::CaptureMode::Ocr);
        std::process::exit(code);
    }

    if args.iter().any(|a| a == "--color-picker") {
        let code = win::capture::run_capture_cli(win::capture::CaptureMode::ColorPicker);
        std::process::exit(code);
    }

    if args.iter().any(|a| a == "--mirror-window") {
        rune::run(mirror_app_spec_with(ui::mirror::MirrorState::load_live));
        return;
    }

    if args.iter().any(|a| a == "--settings-window") {
        rune::run(settings_app_spec_with(SettingsState::load_live));
        return;
    }

    if is_headless_cli() {
        if args.iter().any(|a| a == "--settings") {
            rune::run(settings_app_spec());
        } else {
            rune::run(app_spec());
        }
        return;
    }

    let cfg = AppConfig::load();
    let follow_pointer = cfg.monitor_policy == MonitorPolicy::FollowActive;
    let display = if follow_pointer {
        DisplayTarget::UnderPointer
    } else {
        DisplayTarget::Primary
    };
    let use_gpu = cfg.theme.uses_gpu();

    rune::run_windows_with(RunOptions { accessory: true }, move |_displays| {
        let mut app = App::new(app_spec()).windowless();
        let app_handle = app.handle();

        let overlay_spec = OverlaySpec::new("Cove", CANVAS_SIZE, ui::view)
            .options(OverlayOptions {
                display: display.clone(),
                follow_pointer,
                placement: Some(OverlayPlacement::Edge {
                    edge: ScreenEdge::Top,
                    margin: 0.0,
                    align: cfg.edge_align.to_rune(),
                    inset: 0.0,
                }),
                level: OverlayLevel::AboveOverlays,
                input: OverlayInput::Regions,
                keys: KeyPolicy::OnDemand,
                prewarm: use_gpu,
                ..Default::default()
            })
            .on_key(handle_overlay_key)
            .renderer(if use_gpu {
                RendererKind::Gpu
            } else {
                RendererKind::Cpu
            })
            .release_gpu_when_hidden();

        let mut initial_state = IslandState::from_config(cfg.clone(), true);
        initial_state.refresh_hook_statuses();
        let overlay = app.overlay(overlay_spec, initial_state);

        let tray_ctx = TrayContext {
            overlay: overlay.clone(),
            app: app_handle,
        };
        let open_cb_ctx = tray_ctx.clone();
        win::tray::spawn(tray_ctx);

        server::spawn(overlay.clone());
        let channels = win::spawn_workers(overlay.clone());
        let overlay_ref = overlay.clone();
        overlay.update(move |s, _| {
            s.overlay = Some(overlay_ref);
            s.media_cmd_tx = Some(channels.media_tx);
            s.volume_cmd_tx = Some(channels.volume_tx);
            s.open_settings_cb = Some(Arc::new(move || open_cb_ctx.open_settings()));
        });
        overlay.show();

        let windows: Vec<AnyWindowSpec> = vec![
            WindowSpec::from_app("host", app)
                .options(WindowOptions {
                    transparent: true,
                    ..Default::default()
                })
                .into(),
        ];
        windows
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{EdgeAlign, IdlePresence};
    use std::sync::mpsc;
    use rune::{Env, Runtime};

    #[test]
    fn config_round_trip_persists_user_preferences() {
        let tmp = std::env::temp_dir().join("rune_island_test_config.json");
        let _ = std::fs::remove_file(&tmp);

        let cfg = AppConfig {
            form_factor: FormFactor::FloatingPill,
            monitor_policy: MonitorPolicy::PrimaryOnly,
            edge_align: EdgeAlign::Right,
            theme: ThemePreset::LiquidGlass,
            ambient_rim_glow: false,
            auto_hide_fullscreen: false,
            fullscreen_behavior: FullscreenBehavior::MicroTelemetry,
            maximized_behavior: MaximizedBehavior::StayNormal,
            idle_presence: IdlePresence::OledStealth,
            show_hardware_osd: true,
            show_mascot: false,
            show_lyrics_in_pill: false,
            show_weather: false,
            sound_cues: false,
            auto_dnd_focus: false,
        };
        cfg.save_to(&tmp);
        let loaded = AppConfig::load_from(&tmp);
        assert_eq!(loaded, cfg);

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn hover_peeks_click_expands_and_leave_auto_collapses() {
        let mut rt = Runtime::new(
            IslandState::default(),
            ui::view,
            CANVAS_SIZE,
            Env::new(true, 2.0),
        );
        rt.frame(0.0);
        assert_eq!(rt.state.form_factor, FormFactor::DockedNotch);
        assert_eq!(rt.state.mode, IslandMode::Compact);

        let (x, y) = rt.find("compact-bar").unwrap();
        rt.pointer_move(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.mode, IslandMode::Peek);

        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.state.mode, IslandMode::Expanded);

        rt.update(|s, _| s.toggle_quick_menu());
        for _ in 0..15 {
            rt.frame(1.0 / 60.0);
        }

        let (tx, ty) = rt.find("qm-theme").unwrap();
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.theme, ThemePreset::PrecisionStudio);

        let (fx, fy) = rt.find("qm-form-factor").unwrap();
        rt.pointer_down(fx, fy);
        rt.pointer_up(fx, fy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.form_factor, FormFactor::FloatingPill);

        rt.pointer_move(2.0, 240.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.mode, IslandMode::Compact);
    }

    #[test]
    fn osd_priority_and_mic_mute_state() {
        let mut state = IslandState::default();
        state.send_volume(crate::state::VolumeCommand::ToggleMicMute);
        assert!(state.system.mic_muted);
        assert!(matches!(
            state.active_osd().map(|o| o.kind),
            Some(HardwareOsdKind::MicMute { muted: true })
        ));

        // Approval prompt supersedes OSD priority
        state.push_permission(
            "Claude Code".into(),
            "Bash".into(),
            "rm -rf dist".into(),
            "Clean build dir".into(),
            None,
        );
        assert!(state.active_osd().is_none());
    }

    #[test]
    fn file_drop_opens_shelf_and_holds_files() {
        let mut state = IslandState::default();
        state.on_file_drag_hover(true);
        assert_eq!(state.mode, IslandMode::Expanded);
        assert_eq!(state.tab, WidgetTab::Shelf);

        state.add_dropped_files(&[PathBuf::from("C:/tmp/report.pdf")]);
        assert_eq!(state.shelf_items.len(), 1);
        assert_eq!(state.shelf_items[0].ext, "PDF");
    }

    #[test]
    fn permission_prompt_allow_notifies_waiter() {
        let (tx, rx) = mpsc::channel();
        let mut state = IslandState::default();
        state.push_permission(
            "Claude Code".into(),
            "Bash".into(),
            "git status".into(),
            "Inspect repository".into(),
            Some(tx),
        );

        let mut rt = Runtime::new(state, ui::view, CANVAS_SIZE, Env::new(true, 2.0));
        rt.frame(0.0);
        assert_eq!(rt.state.mode, IslandMode::Approval);

        let (ax, ay) = rt.find("perm-allow").unwrap();
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(1.0 / 60.0);

        assert_eq!(rx.try_recv().unwrap(), true);
        assert!(rt.state.pending_permission.is_none());
    }

    #[test]
    fn hook_installer_installs_and_uninstalls_all_four_agents_safely() {
        let tmp = std::env::temp_dir().join("rune_island_hook_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".claude")).unwrap();
        std::fs::write(
            tmp.join(".claude").join("settings.json"),
            r#"{"theme":"dark"}"#,
        )
        .unwrap();
        std::fs::create_dir_all(tmp.join(".codex")).unwrap();
        std::fs::write(tmp.join(".codex").join("config.toml"), "model = \"o3\"\n").unwrap();
        std::fs::create_dir_all(tmp.join(".config").join("opencode")).unwrap();
        std::fs::create_dir_all(tmp.join(".gemini").join("antigravity")).unwrap();

        for kind in agents::AgentKind::ALL {
            let installed = agents::hooks::toggle_hook_in(&tmp, "C:\\Rune\\rune-island.exe", kind).unwrap();
            assert!(installed, "{kind:?} should install");
            assert!(agents::hooks::detect_status_in(&tmp, kind).installed);

            let uninstalled = agents::hooks::toggle_hook_in(&tmp, "C:\\Rune\\rune-island.exe", kind).unwrap();
            assert!(!uninstalled, "{kind:?} should uninstall");
            assert!(!agents::hooks::detect_status_in(&tmp, kind).installed);
        }

        // Verify original user keys survived intact
        let claude_raw = std::fs::read_to_string(tmp.join(".claude").join("settings.json")).unwrap();
        assert!(claude_raw.contains("\"theme\": \"dark\""));
        let codex_raw = std::fs::read_to_string(tmp.join(".codex").join("config.toml")).unwrap();
        assert!(codex_raw.contains("model = \"o3\""));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn multi_session_tracks_parallel_agents_independently() {
        let mut state = IslandState::default();
        state.push_session_event(
            "s1".into(),
            "Claude Code".into(),
            "rune-island".into(),
            Some(101),
            "Edit".into(),
            "src/main.rs".into(),
            AgentActivity::Editing,
        );
        state.push_session_event(
            "s2".into(),
            "OpenCode".into(),
            "web-app".into(),
            Some(202),
            "Bash".into(),
            "npm test".into(),
            AgentActivity::Running,
        );
        assert_eq!(state.sessions.len(), 2);
        assert_eq!(state.sessions[0].id, "s2");
        assert_eq!(state.sessions[1].id, "s1");
    }

    #[test]
    fn lyrics_parser_and_normalizer_work_with_enhanced_lrc() {
        let norm = media::lyrics::normalize_metadata(
            "Arijit Singh - Topic",
            "Tum Hi Ho (Official Video) [4K]",
        );
        assert_eq!(norm.core_artist, "Arijit Singh");
        assert_eq!(norm.core_title, "Tum Hi Ho");

        let raw = "[offset:0]\n[00:10.00]<00:10.00>First <00:10.50>line\n[00:15.00]Second line";
        let (entries, _) = media::lyrics::parse_lrc_text(raw);
        assert_eq!(entries.len(), 2);
        let track = media::lyrics::LyricsTrack {
            track_key: "test".into(),
            entries,
            offset_sec: 0.0,
            status: media::lyrics::LyricsStatus::Ready,
        };
        assert_eq!(track.active_lines(12.0).unwrap().0, "First line");
        assert_eq!(track.active_lines(16.0).unwrap().0, "Second line");
    }

    #[test]
    fn clipboard_history_pins_and_clears_unpinned() {
        let mut state = IslandState::default();
        state.push_clipboard_text("secret-api-key".into());
        let pinned_id = state.clipboard_items[0].id;
        state.toggle_pin_clip(pinned_id);
        state.push_clipboard_text("temporary snippet".into());
        assert_eq!(state.clipboard_items.len(), 2);

        state.clear_unpinned_clips();
        assert_eq!(state.clipboard_items.len(), 1);
        assert_eq!(state.clipboard_items[0].text, "secret-api-key");
    }

    #[test]
    fn settings_window_navigation_and_controls_work() {
        let mut rt = Runtime::new(
            SettingsState::default(),
            ui::settings::view,
            SETTINGS_SIZE,
            Env::new(true, 2.0),
        );
        rt.frame(0.0);
        assert_eq!(rt.state.section, SettingsSection::General);

        let (ax, ay) = rt.find("set-nav-AI Agents").unwrap();
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.section, SettingsSection::Agents);
    }

    #[test]
    fn trial_and_license_key_activation_lifecycle() {
        let mut lic = license::LicenseState {
            trial_started_unix: 1_000_000,
            license_key: None,
        };
        assert_eq!(
            lic.status_at(1_000_000 + 2 * 86_400),
            license::LicenseStatus::TrialActive { days_left: 5 }
        );
        assert_eq!(
            lic.status_at(1_000_000 + 8 * 86_400),
            license::LicenseStatus::TrialExpired
        );
        assert!(lic.activate("invalid").is_err());
        assert!(!license::is_valid_key_format("COVE-1-2-123456789012"));
        assert!(license::is_valid_key_format("COVE-A1B2-C3D4-E5F6"));
        assert!(license::is_valid_key_format("cove-a1b2-c3d4-e5f6"));
        assert!(license::is_valid_key_format("RUNE-A1B2-C3D4-E5F6"));
        assert!(license::is_valid_key_format("550e8400-e29b-41d4-a716-446655440000"));
        assert_eq!(license::mask_key("COVE-A1B2-C3D4-E5F6"), "COVE-••••-E5F6");
        assert_eq!(license::mask_key("RUNE-A1B2-C3D4-E5F6"), "RUNE-••••-E5F6");

        let tmp = std::env::temp_dir().join("cove_test_license_fallback");
        let _ = std::fs::remove_dir_all(&tmp);
        let primary = tmp.join("Cove").join("license.json");
        let legacy = tmp.join("RuneIsland").join("license.json");
        let legacy_state = license::LicenseState {
            trial_started_unix: 1_234_567,
            license_key: Some("RUNE-1111-2222-3333".into()),
        };
        legacy_state.save_to(&legacy);

        let migrated = license::LicenseState::load_with_fallback(&primary, &legacy);
        assert_eq!(migrated, legacy_state);
        assert!(primary.exists(), "legacy license should migrate into Cove path");

        let mut fresh = license::LicenseState {
            trial_started_unix: 1_000_000,
            license_key: None,
        };
        fresh.activate_to("cove-abcd-1234-ef56", &primary).unwrap();
        assert_eq!(fresh.license_key.as_deref(), Some("COVE-ABCD-1234-EF56"));
        assert!(matches!(
            fresh.status_at(1_000_000 + 99 * 86_400),
            license::LicenseStatus::Licensed { .. }
        ));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn diagnostics_summary_contains_non_pii_runtime_fields() {
        let cfg = AppConfig {
            theme: ThemePreset::LiquidGlass,
            form_factor: FormFactor::FloatingPill,
            edge_align: EdgeAlign::Right,
            ..AppConfig::default()
        };
        let lic = license::LicenseState {
            trial_started_unix: 1_000_000,
            license_key: Some("COVE-SECRET-KEY1-9999".into()),
        };
        let hooks = vec![
            agents::hooks::AgentHookStatus {
                kind: agents::AgentKind::Claude,
                detected: true,
                installed: true,
            },
            agents::hooks::AgentHookStatus {
                kind: agents::AgentKind::Codex,
                detected: true,
                installed: false,
            },
        ];
        let out = ui::settings::format_diagnostics(&cfg, &lic, &hooks, Some(true));
        assert!(out.contains(&format!("Cove v{}", env!("CARGO_PKG_VERSION"))));
        assert!(out.contains("Theme: Liquid Glass"));
        assert!(out.contains("Form Factor: Pill"));
        assert!(out.contains("Edge Alignment: Right"));
        assert!(out.contains("Hooks: 1 installed / 2 detected"));
        assert!(out.contains("Hook Server (127.0.0.1:47291): online"));
        assert!(out.contains("License: licensed"));
        assert!(!out.contains("SECRET"), "diagnostics must never leak license key");
    }

    #[test]
    fn settings_reset_defaults_requires_two_clicks_and_navigates_all_sections() {
        let mut s = SettingsState::default();
        s.cfg.theme = ThemePreset::DotMatrix;
        s.cfg.show_weather = false;
        assert!(!s.confirm_reset);

        s.press_reset_defaults(false);
        assert!(s.confirm_reset);
        assert_eq!(s.cfg.theme, ThemePreset::DotMatrix);

        // Switching sections disarms the pending reset confirmation safely.
        s.switch_section(SettingsSection::Media);
        assert!(!s.confirm_reset);
        assert_eq!(s.section, SettingsSection::Media);

        s.switch_section(SettingsSection::Hotkeys);
        assert_eq!(s.section, SettingsSection::Hotkeys);

        s.switch_section(SettingsSection::License);
        s.press_reset_defaults(false);
        assert!(s.confirm_reset);
        s.press_reset_defaults(false);
        assert!(!s.confirm_reset);
        assert_eq!(s.cfg, AppConfig::default());
    }

    #[test]
    fn ports_filter_allows_dev_and_blocks_system_processes() {
        assert!(win::ports::is_dev_process("node.exe"));
        assert!(win::ports::is_dev_process("python3.exe"));
        assert!(win::ports::is_dev_process("cargo.exe"));
        assert!(!win::ports::is_dev_process("svchost.exe"));
        assert!(!win::ports::is_dev_process("lsass.exe"));
        assert!(!win::ports::is_dev_process("explorer.exe"));
        assert_eq!(win::ports::friendly_dev_label("node.exe", 5173), "Vite · Node");
    }

    #[test]
    fn scratchpad_persists_focus_task_and_notes() {
        let tmp = std::env::temp_dir().join("rune_island_test_scratchpad.json");
        let _ = std::fs::remove_file(&tmp);
        let data = config::ScratchpadData {
            focus_task: "Ship auth PR".into(),
            note: "Check token refresh expiry".into(),
        };
        data.save_to(&tmp);
        let loaded = config::ScratchpadData::load_from(&tmp);
        assert_eq!(loaded, data);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn session_turn_count_and_dnd_gating_work() {
        let mut state = IslandState::default();
        state.dnd = true;
        state.push_session_event(
            "s1".into(),
            "Claude Code".into(),
            "app".into(),
            None,
            "Edit".into(),
            "lib.rs".into(),
            AgentActivity::Editing,
        );
        state.push_session_event(
            "s1".into(),
            "Claude Code".into(),
            "app".into(),
            None,
            "Stop".into(),
            "done".into(),
            AgentActivity::Done,
        );
        assert_eq!(state.sessions[0].turns, 2);
        // DND stays compact without flashing non-critical completion toast
        assert!(state.toast.is_none());

        // Critical permission prompts STILL break through DND
        state.push_permission_for_session(
            "s1".into(),
            "Claude Code".into(),
            "app".into(),
            None,
            "Bash".into(),
            "cargo test".into(),
            "Run suite".into(),
            None,
        );
        assert_eq!(state.mode, IslandMode::Approval);
        assert!(state.pending_permission.is_some());
    }

    #[test]
    fn color_parser_downloads_filter_and_qr_drop_encode() {
        assert!(win::capture::parse_hex_color("#38BDF8").is_some());
        assert!(win::capture::parse_hex_color("not-a-color").is_none());
        assert_eq!(win::capture::rgb_to_hsl(255, 0, 0), (0, 100, 50));

        assert!(!win::downloads::is_completed_download_name("file.crdownload"));
        assert!(!win::downloads::is_completed_download_name("video.part"));
        assert!(win::downloads::is_completed_download_name("report.pdf"));
        assert_eq!(win::downloads::format_bytes(2_500_000), "2.4 MB");

        assert!(qr_drop::build_qr_pixels("http://192.168.1.10:50000/abc", 3).is_some());
    }

    #[test]
    fn cove_horizon_rooms_alignment_and_weather_parser_work() {
        let mut state = IslandState::default();
        assert_eq!(state.room, Room::Now);
        assert_eq!(state.edge_align, EdgeAlign::Center);
        state.cycle_edge_align();
        assert_eq!(state.edge_align, EdgeAlign::Right);
        state.cycle_edge_align();
        assert_eq!(state.edge_align, EdgeAlign::Left);

        state.open_control_sub(ControlSection::Center);
        assert_eq!(state.room, Room::Control);
        assert_eq!(state.control_sub, ControlSection::Center);

        state.set_brightness(75);
        assert_eq!(state.system.brightness_percent, 75);
        assert!(matches!(
            state.active_osd().map(|o| o.kind),
            Some(HardwareOsdKind::Brightness { percent: 75 })
        ));

        assert_eq!(
            win::control::parse_wttr_response("+24°C|Clear\n").as_deref(),
            Some("24°C Clear")
        );
        assert_eq!(
            win::control::parse_wttr_response("-3°C|Partly cloudy").as_deref(),
            Some("-3°C Partly cloudy")
        );
        assert!(win::control::parse_wttr_response("bad").is_none());
    }

    #[test]
    fn maximized_filament_oled_stealth_capslock_and_audio_mixer_work() {
        let mut state = IslandState::default();
        assert!(!state.is_compact_slim());
        assert!(!state.is_oled_stealth());

        state.maximized_active = true;
        assert!(state.is_compact_slim());

        // Playing media expands visibility out of slim mode
        state.media.playing = true;
        assert!(!state.is_compact_slim());
        state.media.playing = false;
        assert!(state.is_compact_slim());

        // OLED Stealth mode hides cleanly until hovered or OSD triggers
        state.maximized_active = false;
        state.idle_presence = IdlePresence::OledStealth;
        assert!(state.is_oled_stealth());
        state.hovered = true;
        assert!(!state.is_oled_stealth());
        state.hovered = false;
        state.trigger_osd(HardwareOsdKind::CapsLock { enabled: true });
        assert!(!state.is_oled_stealth());
        state.osd = None;

        // Audio output switching & per-app mixer state
        state.audio_outputs = vec![
            AudioOutputDevice { id: "a".into(), name: "Speakers (Realtek)".into(), is_default: true },
            AudioOutputDevice { id: "b".into(), name: "Headphones (Sony)".into(), is_default: false },
        ];
        state.cycle_next_audio_output();
        assert_eq!(state.system.audio_output_name, "Headphones");
        assert!(state.audio_outputs[1].is_default);

        state.app_audio_sessions = vec![AppAudioSession {
            exe_key: "spotify".into(),
            name: "Spotify".into(),
            volume_percent: 80,
            muted: false,
        }];
        state.toggle_app_audio_mute("spotify");
        assert!(state.app_audio_sessions[0].muted);
        state.set_app_audio_volume("spotify", 45);
        assert_eq!(state.app_audio_sessions[0].volume_percent, 45);
        assert!(!state.app_audio_sessions[0].muted);
        assert_eq!(
            win::control::short_audio_name("Speakers (Realtek(R) Audio)"),
            "Speakers"
        );
    }

    #[test]
    fn omnibar_natural_reminders_and_shelf_move_mode_work() {
        let base = 1_700_000_000u64;
        let r1 = reminders::parse_reminder_at("review PR in 20m", base, (14, 0, 0)).unwrap();
        assert_eq!(r1.text, "review PR");
        assert_eq!(r1.due_unix_secs, base + 1200);
        assert_eq!(r1.when_label, "In 20m");

        let r2 = reminders::parse_reminder_at("call mom 6pm", base, (14, 0, 0)).unwrap();
        assert_eq!(r2.text, "call mom");
        assert_eq!(r2.when_label, "Today at 18:00");

        let r3 = reminders::parse_reminder_at("dentist tomorrow 9:30", base, (14, 0, 0)).unwrap();
        assert_eq!(r3.text, "dentist");
        assert_eq!(r3.when_label, "Tomorrow at 09:30");

        assert!(reminders::parse_reminder_at("fix bug 2", base, (14, 0, 0)).is_none());

        let mut state = IslandState::default();
        state.toggle_shelf_drag_mode();
        assert_eq!(state.shelf_drag_mode, crate::state::ShelfDragMode::Move);

        state.omnibar_edit.text = "call mom 6pm".into();
        let res = ui::omnibar::build_results(&state);
        assert!(!res.is_empty());
        assert!(matches!(res[0].action, ui::omnibar::OmnibarAction::AddReminder(_)));

        state.add_reminder("Check deploy".into(), base + 10, "In 10s".into());
        assert_eq!(state.reminders.len(), 1);
        let fired = state.check_due_reminders(base + 15);
        assert_eq!(fired.len(), 1);
        assert!(state.reminders[0].fired);
        state.dismiss_reminder(fired[0].id);
        assert!(state.reminders.is_empty());
    }
}
