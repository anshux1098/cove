use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use rune::OverlayHandle;

use crate::state::{
    AppAudioSession, AudioOutputDevice, FullscreenBehavior, HardwareOsdKind, IslandState,
    PowerProfile, SystemState, VolumeCommand,
};

const HK_TOGGLE_ISLAND: i32 = 1;
const HK_TOGGLE_MIC: i32 = 2;
const HK_ALLOW_PROMPT: i32 = 3;
const HK_DENY_PROMPT: i32 = 4;
const HK_SCREEN_OCR: i32 = 5;
const HK_COLOR_PICKER: i32 = 6;
const HK_OMNIBAR: i32 = 7;

/// Spawns background Windows system workers:
/// 1. Polls battery/charging, memory, master volume, mic mute, local clock, and fullscreen state.
/// 2. Detects external hardware key changes (volume keys, charger plug/unplug) and pops Hardware OSDs.
/// 3. Registers global Win32 hotkeys (`Alt+Shift+I`, `Alt+Shift+M`, `Alt+Shift+Y`, `Alt+Shift+N`).
pub fn spawn(overlay: OverlayHandle<IslandState>) -> Sender<VolumeCommand> {
    let (tx, rx) = mpsc::channel::<VolumeCommand>();

    #[cfg(windows)]
    spawn_hotkey_thread(overlay.clone(), tx.clone());

    std::thread::Builder::new()
        .name("cove-system".into())
        .spawn(move || {
            #[cfg(windows)]
            let _com = ComGuard::init();

            let ov_apps = overlay.clone();
            std::thread::Builder::new()
                .name("cove-apps-scan".into())
                .spawn(move || {
                    let apps = crate::win::apps::scan_start_menu_apps();
                    ov_apps.update(move |s, _| {
                        s.installed_apps = apps;
                    });
                })
                .ok();

            // Keep slow WinRT radio queries & WASAPI enumeration off the fast 250ms OSD/hotkey/timer loop.
            let radio_cache = std::sync::Arc::new(std::sync::Mutex::new((None::<bool>, None::<bool>)));
            let radio_cache_bg = radio_cache.clone();
            std::thread::Builder::new()
                .name("cove-radios".into())
                .spawn(move || {
                    #[cfg(windows)]
                    let _com = ComGuard::init();
                    loop {
                        let next = crate::win::control::read_radio_states();
                        if let Ok(mut g) = radio_cache_bg.lock() {
                            *g = next;
                        }
                        std::thread::sleep(Duration::from_secs(3));
                    }
                })
                .ok();

            let output_name_cache = std::sync::Arc::new(std::sync::Mutex::new("Speakers".to_owned()));
            let output_name_bg = output_name_cache.clone();
            let ov_audio = overlay.clone();
            std::thread::Builder::new()
                .name("cove-audio-poll".into())
                .spawn(move || {
                    #[cfg(windows)]
                    let _com = ComGuard::init();
                    let mut prev_outputs: Vec<AudioOutputDevice> = Vec::new();
                    let mut prev_app_audio: Vec<AppAudioSession> = Vec::new();
                    loop {
                        let outputs = crate::win::control::list_audio_outputs();
                        let apps = crate::win::control::list_app_audio_sessions();
                        if let Some(def) = outputs.iter().find(|d| d.is_default)
                            && let Ok(mut g) = output_name_bg.lock()
                        {
                            *g = crate::win::control::short_audio_name(&def.name);
                        }
                        if outputs != prev_outputs || apps != prev_app_audio {
                            prev_outputs = outputs.clone();
                            prev_app_audio = apps.clone();
                            ov_audio.update(move |s, _| {
                                s.audio_outputs = outputs;
                                s.app_audio_sessions = apps;
                            });
                        }
                        std::thread::sleep(Duration::from_millis(1500));
                    }
                })
                .ok();

            let mut last_sys_poll = Instant::now() - Duration::from_secs(10);
            let mut last_reminder_poll = Instant::now() - Duration::from_secs(5);
            let mut last_weather_poll = Instant::now() - Duration::from_secs(3600);
            let mut prev_sys: Option<SystemState> = None;
            let mut prev_sent_sys: Option<SystemState> = None;
            let mut cached_weather: Option<String> = None;
            let mut prev_cpu_times: Option<(u64, u64, u64)> = None;
            let mut prev_caps: Option<bool> = None;
            let mut was_fullscreen = false;
            let mut was_maximized = false;

            loop {
                while let Ok(cmd) = rx.try_recv() {
                    #[cfg(windows)]
                    apply_volume_command(cmd);
                    #[cfg(not(windows))]
                    let _ = cmd;
                }

                let (is_fullscreen, is_maximized) = detect_window_states();
                if is_fullscreen != was_fullscreen || is_maximized != was_maximized {
                    was_fullscreen = is_fullscreen;
                    was_maximized = is_maximized;
                    let handle_for_vis = overlay.clone();
                    overlay.update(move |s, _| {
                        s.fullscreen_active = is_fullscreen;
                        s.maximized_active = is_maximized && !is_fullscreen;
                        if !s.auto_hide_fullscreen
                            || s.fullscreen_behavior == FullscreenBehavior::MicroTelemetry
                        {
                            s.fullscreen_hidden = false;
                            handle_for_vis.show();
                            return;
                        }
                        s.fullscreen_hidden = is_fullscreen;
                        if is_fullscreen {
                            handle_for_vis.hide();
                        } else {
                            handle_for_vis.show();
                        }
                    });
                }

                let caps_now = is_caps_lock_on();
                let mut caps_changed = None;
                if let Some(prev) = prev_caps {
                    if prev != caps_now {
                        caps_changed = Some(HardwareOsdKind::CapsLock { enabled: caps_now });
                    }
                }
                prev_caps = Some(caps_now);

                let now = Instant::now();
                if now.duration_since(last_reminder_poll) >= Duration::from_secs(1) {
                    last_reminder_poll = now;
                    let unix_now = crate::reminders::now_unix_secs();
                    overlay.update(move |s, _| {
                        let _ = s.check_due_reminders(unix_now);
                    });
                }

                if now.duration_since(last_weather_poll) >= Duration::from_secs(1800) {
                    last_weather_poll = now;
                    let ov_w = overlay.clone();
                    std::thread::spawn(move || {
                        if let Some(w) = crate::win::control::fetch_weather_short() {
                            ov_w.update(move |s, _| {
                                if s.show_weather {
                                    s.system.weather_label = Some(w);
                                }
                            });
                        }
                    });
                }

                let poll_sys = now.duration_since(last_sys_poll) >= Duration::from_millis(600);
                let mut detected_osd: Option<HardwareOsdKind> = caps_changed;
                let sys_snapshot = if poll_sys {
                    last_sys_poll = now;
                    let mut next = read_system_state(&mut prev_cpu_times);
                    if let Ok(r) = radio_cache.try_lock() {
                        next.wifi_on = r.0;
                        next.bluetooth_on = r.1;
                    } else if let Some(prev) = &prev_sys {
                        next.wifi_on = prev.wifi_on;
                        next.bluetooth_on = prev.bluetooth_on;
                    }
                    if let Ok(name) = output_name_cache.try_lock() {
                        next.audio_output_name = name.clone();
                    } else if let Some(prev) = &prev_sys {
                        next.audio_output_name = prev.audio_output_name.clone();
                    }
                    if let Some(prev) = &prev_sys {
                        next.brightness_percent = prev.brightness_percent;
                        next.power_profile = prev.power_profile;
                        next.night_light = prev.night_light;
                        next.weather_label = cached_weather.clone();
                        if detected_osd.is_none() {
                            if next.volume_percent != prev.volume_percent || next.muted != prev.muted {
                                detected_osd = Some(HardwareOsdKind::Volume {
                                    percent: next.volume_percent,
                                    muted: next.muted,
                                });
                            } else if next.mic_muted != prev.mic_muted {
                                detected_osd = Some(HardwareOsdKind::MicMute {
                                    muted: next.mic_muted,
                                });
                            } else if next.charging != prev.charging {
                                detected_osd = Some(HardwareOsdKind::Power {
                                    percent: next.battery_percent,
                                    charging: next.charging,
                                });
                            }
                        }
                    }
                    cached_weather = next.weather_label.clone();
                    prev_sys = Some(next.clone());
                    Some(next)
                } else {
                    None
                };

                let sys_update = sys_snapshot.filter(|next| prev_sent_sys.as_ref() != Some(next));
                if (!was_fullscreen || sys_update.is_some())
                    && (detected_osd.is_some()
                        || sys_update.is_some()
                        || crate::state::IDLE_NEEDS_TICK.load(std::sync::atomic::Ordering::Relaxed))
                {
                    if let Some(ref s) = sys_update {
                        prev_sent_sys = Some(s.clone());
                    }
                    overlay.update(move |s, _| {
                        s.tick = s.tick.wrapping_add(1);
                        let timer_ticked = s.timer.tick();
                        if timer_ticked && s.timer.remaining_secs == 0 {
                            s.timer_completed_prompt = true;
                            if s.sound_cues && !s.dnd {
                                crate::win::sound::play(crate::win::sound::SoundCue::TimerComplete);
                            }
                            let task = s.focus_task_edit.text.trim().to_owned();
                            s.toast = Some(crate::state::Toast {
                                title: if task.is_empty() {
                                    "Focus timer complete".into()
                                } else {
                                    format!("Done with {task}?")
                                },
                                body: "Open Control → Focus for Done or +5m".into(),
                                expires_at: Instant::now() + Duration::from_secs(6),
                            });
                        }
                        let now = Instant::now();
                        if let Some(toast) = &s.toast {
                            if now >= toast.expires_at {
                                s.toast = None;
                            }
                        }
                        if let Some(osd) = &s.osd {
                            if now >= osd.expires_at {
                                s.osd = None;
                            }
                        }
                        if let Some(banner) = &s.port_banner {
                            if now >= banner.expires_at {
                                s.port_banner = None;
                            }
                        }
                        if let Some(dl) = &s.download_banner {
                            if now >= dl.expires_at {
                                s.download_banner = None;
                            }
                        }
                        if let Some(kind) = detected_osd {
                            s.trigger_osd(kind);
                        }
                        if let Some(mut sys) = sys_update {
                            sys.brightness_percent = s.system.brightness_percent;
                            sys.power_profile = s.system.power_profile;
                            sys.night_light = s.system.night_light;
                            sys.weather_label = s.system.weather_label.clone();
                            s.system = sys;
                        }
                    });
                }

                std::thread::sleep(Duration::from_millis(250));
            }
        })
        .ok();

    tx
}

#[cfg(windows)]
fn spawn_hotkey_thread(overlay: OverlayHandle<IslandState>, vol_tx: Sender<VolumeCommand>) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

    std::thread::Builder::new()
        .name("cove-hotkeys".into())
        .spawn(move || unsafe {
            let mods = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
            for (id, m, vk, label) in [
                (HK_TOGGLE_ISLAND, mods, b'I' as u32, "Alt+Shift+I"),
                (HK_TOGGLE_MIC, mods, b'M' as u32, "Alt+Shift+M"),
                (HK_ALLOW_PROMPT, mods, b'Y' as u32, "Alt+Shift+Y"),
                (HK_DENY_PROMPT, mods, b'N' as u32, "Alt+Shift+N"),
                (HK_SCREEN_OCR, mods, b'O' as u32, "Alt+Shift+O"),
                (HK_COLOR_PICKER, mods, b'C' as u32, "Alt+Shift+C"),
                (HK_OMNIBAR, MOD_ALT | MOD_NOREPEAT, 0x20, "Alt+Space"),
            ] {
                if let Err(err) = RegisterHotKey(None, id, m, vk) {
                    eprintln!("cove: failed to register hotkey {label}: {err}");
                }
            }

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_HOTKEY {
                    match msg.wParam.0 as i32 {
                        HK_TOGGLE_ISLAND => {
                            overlay.update(|s, _| s.toggle_expand());
                        }
                        HK_TOGGLE_MIC => {
                            let _ = vol_tx.send(VolumeCommand::ToggleMicMute);
                            overlay.update(|s, _| {
                                s.system.mic_muted = !s.system.mic_muted;
                                s.trigger_osd(HardwareOsdKind::MicMute {
                                    muted: s.system.mic_muted,
                                });
                            });
                        }
                        HK_ALLOW_PROMPT => {
                            overlay.update(|s, _| {
                                if s.pending_permission.is_some() {
                                    s.resolve_permission(true);
                                }
                            });
                        }
                        HK_DENY_PROMPT => {
                            overlay.update(|s, _| {
                                if s.pending_permission.is_some() {
                                    s.resolve_permission(false);
                                }
                            });
                        }
                        HK_SCREEN_OCR => {
                            crate::win::capture::spawn_capture_tool(
                                crate::win::capture::CaptureMode::Ocr,
                            );
                        }
                        HK_COLOR_PICKER => {
                            crate::win::capture::spawn_capture_tool(
                                crate::win::capture::CaptureMode::ColorPicker,
                            );
                        }
                        HK_OMNIBAR => {
                            overlay.update(|s, _| {
                                if s.mode == crate::state::IslandMode::Omnibar {
                                    s.close_omnibar();
                                } else {
                                    s.open_omnibar();
                                }
                            });
                        }
                        _ => {}
                    }
                }
            }

            let _ = UnregisterHotKey(None, HK_TOGGLE_ISLAND);
            let _ = UnregisterHotKey(None, HK_TOGGLE_MIC);
            let _ = UnregisterHotKey(None, HK_ALLOW_PROMPT);
            let _ = UnregisterHotKey(None, HK_DENY_PROMPT);
            let _ = UnregisterHotKey(None, HK_SCREEN_OCR);
            let _ = UnregisterHotKey(None, HK_COLOR_PICKER);
            let _ = UnregisterHotKey(None, HK_OMNIBAR);
        })
        .ok();
}

#[cfg(windows)]
fn is_caps_lock_on() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
    unsafe { (GetKeyState(0x14) & 1) != 0 }
}

#[cfg(not(windows))]
fn is_caps_lock_on() -> bool {
    false
}

/// Returns `(is_fullscreen, is_maximized_on_active_monitor)`.
#[cfg(windows)]
fn detect_window_states() -> (bool, bool) {
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::core::BOOL;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, IsIconic, IsWindowArranged, IsWindowVisible, IsZoomed,
        WS_CAPTION, WS_THICKFRAME,
    };

    unsafe {
        let fg = GetForegroundWindow();
        let mut is_fullscreen = false;
        let target_mon = if !fg.0.is_null() {
            MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
        } else {
            return (false, false);
        };
        if target_mon.0.is_null() {
            return (false, false);
        }

        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(target_mon, &mut mi).as_bool() {
            return (false, false);
        }
        let mon = mi.rcMonitor;
        if mon.right <= mon.left || mon.bottom <= mon.top {
            return (false, false);
        }

        // Check fullscreen on foreground window
        if IsWindowVisible(fg).as_bool() {
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(fg, Some(&mut pid));
            if pid != std::process::id() {
                let mut class_buf = [0u16; 64];
                let len = GetClassNameW(fg, &mut class_buf);
                let class_name = if len > 0 {
                    String::from_utf16_lossy(&class_buf[..len as usize])
                } else {
                    String::new()
                };
                let desktop = matches!(
                    class_name.as_str(),
                    "Progman"
                        | "WorkerW"
                        | "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "Windows.UI.Core.CoreWindow"
                );
                if !desktop {
                    let mut win_rect = RECT::default();
                    if GetWindowRect(fg, &mut win_rect).is_ok() {
                        let zoomed = IsZoomed(fg).as_bool();
                        let framed = (GetWindowLongW(fg, GWL_STYLE) as u32
                            & (WS_THICKFRAME.0 | WS_CAPTION.0))
                            != 0;
                        let covers = win_rect.left <= mon.left
                            && win_rect.top <= mon.top
                            && win_rect.right >= mon.right
                            && win_rect.bottom >= mon.bottom;
                        is_fullscreen = covers && (!zoomed || !framed);
                    }
                }
            }
        }

        if is_fullscreen {
            return (true, false);
        }

        // Check whether any visible app above the desktop on this monitor is maximized or top-snapped
        struct Walk {
            mon: windows::Win32::Graphics::Gdi::HMONITOR,
            mon_rect: RECT,
            self_pid: u32,
            maximized: bool,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
            let walk = unsafe { &mut *(lp.0 as *mut Walk) };
            unsafe {
                if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                    return BOOL(1);
                }
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == walk.self_pid {
                    return BOOL(1);
                }
                let mut class_buf = [0u16; 64];
                let len = GetClassNameW(hwnd, &mut class_buf);
                if len > 0 {
                    let cname = String::from_utf16_lossy(&class_buf[..len as usize]);
                    if matches!(cname.as_str(), "Progman" | "WorkerW") {
                        return BOOL(0); // Hit desktop — stop checking windows behind desktop
                    }
                    if matches!(
                        cname.as_str(),
                        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow"
                    ) {
                        return BOOL(1);
                    }
                }
                if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != walk.mon {
                    return BOOL(1);
                }
                if IsZoomed(hwnd).as_bool() {
                    walk.maximized = true;
                    return BOOL(0);
                }
                if IsWindowArranged(hwnd).as_bool() {
                    let mut r = RECT::default();
                    if GetWindowRect(hwnd, &mut r).is_ok()
                        && r.top <= walk.mon_rect.top + 16
                    {
                        walk.maximized = true;
                        return BOOL(0);
                    }
                }
                BOOL(1)
            }
        }

        let mut walk = Walk {
            mon: target_mon,
            mon_rect: mon,
            self_pid: std::process::id(),
            maximized: false,
        };
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut walk as *mut Walk as isize));
        (false, walk.maximized)
    }
}

#[cfg(not(windows))]
fn detect_window_states() -> (bool, bool) {
    (false, false)
}

#[cfg(windows)]
struct ComGuard(bool);

#[cfg(windows)]
impl ComGuard {
    fn init() -> Self {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        let ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
        Self(ok)
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            use windows::Win32::System::Com::CoUninitialize;
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn read_system_state(prev_cpu: &mut Option<(u64, u64, u64)>) -> SystemState {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::SystemInformation::{
        GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    use windows::Win32::System::Threading::GetSystemTimes;

    let mut power = SYSTEM_POWER_STATUS::default();
    let (battery_percent, charging) = unsafe {
        if GetSystemPowerStatus(&mut power).is_ok() {
            let pct = if power.BatteryLifePercent <= 100 {
                Some(power.BatteryLifePercent)
            } else {
                None
            };
            (pct, power.ACLineStatus == 1)
        } else {
            (None, false)
        }
    };

    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let memory_percent = unsafe {
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            mem.dwMemoryLoad.min(100) as u8
        } else {
            0
        }
    };

    let ft_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
    let cpu_percent = unsafe {
        let (mut idle, mut kern, mut user) =
            (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetSystemTimes(Some(&mut idle), Some(&mut kern), Some(&mut user)).is_ok() {
            let cur = (ft_u64(idle), ft_u64(kern), ft_u64(user));
            let pct = if let Some(prev) = *prev_cpu {
                let d_idle = cur.0.saturating_sub(prev.0);
                let d_total =
                    cur.1.saturating_sub(prev.1).saturating_add(cur.2.saturating_sub(prev.2));
                if d_total > 0 {
                    (((d_total.saturating_sub(d_idle)) * 100) / d_total).min(100) as u8
                } else {
                    0
                }
            } else {
                0
            };
            *prev_cpu = Some(cur);
            pct
        } else {
            0
        }
    };

    let st = unsafe { GetLocalTime() };
    let clock = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let dow = match st.wDayOfWeek {
        0 => "SUN",
        1 => "MON",
        2 => "TUE",
        3 => "WED",
        4 => "THU",
        5 => "FRI",
        _ => "SAT",
    };
    let mon = match st.wMonth {
        1 => "JAN",
        2 => "FEB",
        3 => "MAR",
        4 => "APR",
        5 => "MAY",
        6 => "JUN",
        7 => "JUL",
        8 => "AUG",
        9 => "SEP",
        10 => "OCT",
        11 => "NOV",
        _ => "DEC",
    };
    let date_label = format!("{dow} {:02} {mon}", st.wDay);

    let (volume_percent, muted) = read_volume().unwrap_or((65, false));
    let mic_muted = read_mic_mute().unwrap_or(false);

    SystemState {
        battery_percent,
        charging,
        volume_percent,
        muted,
        brightness_percent: 72,
        mic_muted,
        night_light: false,
        wifi_on: None,
        bluetooth_on: None,
        audio_output_name: "Speakers".into(),
        power_profile: PowerProfile::Balanced,
        cpu_percent,
        memory_percent,
        clock,
        date_label,
        weather_label: None,
    }
}

#[cfg(windows)]
fn get_endpoint_volume(
    flow: windows::Win32::Media::Audio::EDataFlow,
) -> Option<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume> {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(flow, eConsole).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

#[cfg(windows)]
fn read_volume() -> Option<(u8, bool)> {
    use windows::Win32::Media::Audio::eRender;
    let ep = get_endpoint_volume(eRender)?;
    unsafe {
        let scalar = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        Some(((scalar * 100.0).round().clamp(0.0, 100.0) as u8, muted))
    }
}

#[cfg(windows)]
fn read_mic_mute() -> Option<bool> {
    use windows::Win32::Media::Audio::eCapture;
    let ep = get_endpoint_volume(eCapture)?;
    unsafe { Some(ep.GetMute().ok()?.as_bool()) }
}

#[cfg(windows)]
fn apply_volume_command(cmd: VolumeCommand) {
    use windows::Win32::Media::Audio::{eCapture, eRender};
    unsafe {
        match cmd {
            VolumeCommand::Step(delta) => {
                if let Some(ep) = get_endpoint_volume(eRender) {
                    if let Ok(cur) = ep.GetMasterVolumeLevelScalar() {
                        let next = (cur + (delta as f32) / 100.0).clamp(0.0, 1.0);
                        let _ = ep.SetMasterVolumeLevelScalar(next, std::ptr::null());
                        if next > 0.0 {
                            let _ = ep.SetMute(false, std::ptr::null());
                        }
                    }
                }
            }
            VolumeCommand::SetPercent(pct) => {
                if let Some(ep) = get_endpoint_volume(eRender) {
                    let next = (pct.min(100) as f32) / 100.0;
                    let _ = ep.SetMasterVolumeLevelScalar(next, std::ptr::null());
                    let _ = ep.SetMute(pct == 0, std::ptr::null());
                }
            }
            VolumeCommand::ToggleMute => {
                if let Some(ep) = get_endpoint_volume(eRender) {
                    if let Ok(muted) = ep.GetMute() {
                        let _ = ep.SetMute(!muted.as_bool(), std::ptr::null());
                    }
                }
            }
            VolumeCommand::ToggleMicMute => {
                if let Some(ep) = get_endpoint_volume(eCapture) {
                    if let Ok(muted) = ep.GetMute() {
                        let _ = ep.SetMute(!muted.as_bool(), std::ptr::null());
                    }
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn read_system_state() -> SystemState {
    SystemState::default()
}
