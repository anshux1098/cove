use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::state::{AppAudioSession, AudioOutputDevice, PowerProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioKind {
    Wifi,
    Bluetooth,
}

/// Sets built-in laptop display brightness via Windows WMI off the UI thread.
pub fn set_brightness_async(percent: u8) {
    let pct = percent.min(100);
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let script = format!(
                "(Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue).WmiSetBrightness(1,{pct})"
            );
            let _ = std::process::Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        });
    }
    #[cfg(not(windows))]
    {
        let _ = pct;
    }
}

/// Switches Windows active power scheme (`Power Saver`, `Balanced`, `High Performance`).
pub fn set_power_profile_async(profile: PowerProfile) {
    #[cfg(windows)]
    {
        let guid = match profile {
            PowerProfile::Saver => "a1841308-3541-4fab-bc81-f71556f20b4a",
            PowerProfile::Balanced => "381b4222-f694-41f0-9685-ff5bb260df2e",
            PowerProfile::Performance => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
        };
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("powercfg")
                .args(["/setactive", guid])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        });
    }
    #[cfg(not(windows))]
    {
        let _ = profile;
    }
}

pub fn open_night_light_settings() {
    open_ms_settings("ms-settings:nightlight");
}

pub fn open_ms_settings(uri: &str) {
    let _ = crate::win::apps::shell_open_target(uri);
}

/// Reads current Windows Wi-Fi and Bluetooth radio states (`None` if no hardware radio).
#[cfg(windows)]
pub fn read_radio_states() -> (Option<bool>, Option<bool>) {
    use windows::Devices::Radios::{Radio, RadioKind as WinRadioKind, RadioState};

    let Ok(op) = Radio::GetRadiosAsync() else {
        return (None, None);
    };
    let Ok(list) = op.join() else {
        return (None, None);
    };

    let mut wifi = None;
    let mut bt = None;
    for r in &list {
        if let Ok(kind) = r.Kind() {
            let on = r.State().ok().map(|s| s == RadioState::On);
            if kind == WinRadioKind::WiFi {
                wifi = on;
            } else if kind == WinRadioKind::Bluetooth {
                bt = on;
            }
        }
    }
    (wifi, bt)
}

#[cfg(not(windows))]
pub fn read_radio_states() -> (Option<bool>, Option<bool>) {
    (Some(true), Some(true))
}

/// Toggles Wi-Fi or Bluetooth hardware radio asynchronously, falling back to Windows Settings if blocked.
pub fn set_radio_async(kind: RadioKind, on: bool) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            use windows::Devices::Radios::{
                Radio, RadioAccessStatus, RadioKind as WinRadioKind, RadioState,
            };

            let target = match kind {
                RadioKind::Wifi => WinRadioKind::WiFi,
                RadioKind::Bluetooth => WinRadioKind::Bluetooth,
            };
            let ok = (|| -> windows::core::Result<bool> {
                let access = Radio::RequestAccessAsync()?.join()?;
                if access != RadioAccessStatus::Allowed {
                    return Ok(false);
                }
                let list = Radio::GetRadiosAsync()?.join()?;
                for r in &list {
                    if r.Kind().is_ok_and(|k| k == target) {
                        let st = r
                            .SetStateAsync(if on { RadioState::On } else { RadioState::Off })?
                            .join()?;
                        return Ok(st == RadioAccessStatus::Allowed);
                    }
                }
                Ok(false)
            })()
            .unwrap_or(false);

            if !ok {
                let uri = match kind {
                    RadioKind::Wifi => "ms-settings:network-wifi",
                    RadioKind::Bluetooth => "ms-settings:bluetooth",
                };
                open_ms_settings(uri);
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (kind, on);
    }
}

/// Lists active Windows audio render endpoints (`Speakers`, `Headphones`, etc.).
#[cfg(windows)]
pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToStringAlloc,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};

    unsafe fn dev_id(d: &IMMDevice) -> Option<String> {
        unsafe {
            let p = d.GetId().ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    unsafe fn dev_name(d: &IMMDevice) -> Option<String> {
        unsafe {
            let store = d.OpenPropertyStore(STGM_READ).ok()?;
            let mut prop = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let pw = PropVariantToStringAlloc(&prop).ok();
            let _ = PropVariantClear(&mut prop);
            let pw = pw?;
            let s = pw.to_string().ok();
            CoTaskMemFree(Some(pw.0 as _));
            s.filter(|n| !n.trim().is_empty())
        }
    }

    unsafe {
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return Vec::new();
        };
        let default_id = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .ok()
            .and_then(|d| dev_id(&d));
        let Ok(col) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        let count = col.GetCount().unwrap_or(0);
        let mut out = Vec::new();
        for i in 0..count {
            if let Ok(d) = col.Item(i)
                && let Some(id) = dev_id(&d)
            {
                let name = dev_name(&d).unwrap_or_else(|| "Speakers".into());
                let is_default = default_id.as_deref() == Some(id.as_str());
                out.push(AudioOutputDevice {
                    id,
                    name,
                    is_default,
                });
            }
        }
        out
    }
}

#[cfg(not(windows))]
pub fn list_audio_outputs() -> Vec<AudioOutputDevice> {
    Vec::new()
}

/// Switches the default Windows audio render device via `IPolicyConfig` (off the UI thread).
pub fn set_default_audio_output_async(device_id: String) {
    #[cfg(windows)]
    {
        #[allow(non_snake_case)]
        mod policy {
            use windows::Win32::Media::Audio::{ERole, eCommunications, eConsole, eMultimedia};
            use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
            use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, Result, interface};

            const CLSID_POLICY_CONFIG: GUID =
                GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

            #[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
            unsafe trait IPolicyConfig: IUnknown {
                fn GetMixFormat(&self) -> HRESULT;
                fn GetDeviceFormat(&self) -> HRESULT;
                fn ResetDeviceFormat(&self) -> HRESULT;
                fn SetDeviceFormat(&self) -> HRESULT;
                fn GetProcessingPeriod(&self) -> HRESULT;
                fn SetProcessingPeriod(&self) -> HRESULT;
                fn GetShareMode(&self) -> HRESULT;
                fn SetShareMode(&self) -> HRESULT;
                fn GetPropertyValue(&self) -> HRESULT;
                fn SetPropertyValue(&self) -> HRESULT;
                fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
            }

            pub fn set_default(id: PCWSTR) -> Result<()> {
                unsafe {
                    let pc: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)?;
                    for role in [eConsole, eMultimedia, eCommunications] {
                        pc.SetDefaultEndpoint(id, role).ok()?;
                    }
                }
                Ok(())
            }
        }

        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
            };
            use windows::core::PCWSTR;

            unsafe {
                let co_init_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
                let wide: Vec<u16> = device_id.encode_utf16().chain([0]).collect();
                let _ = policy::set_default(PCWSTR(wide.as_ptr()));
                if co_init_ok {
                    CoUninitialize();
                }
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = device_id;
    }
}

/// Enumerates active non-system audio sessions grouped by executable (`Spotify`, `Chrome`, etc.).
#[cfg(windows)]
pub fn list_app_audio_sessions() -> Vec<AppAudioSession> {
    use windows::Win32::Foundation::{CloseHandle, S_OK};
    use windows::Win32::Media::Audio::{
        AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::{Interface, PWSTR};

    fn friendly_exe_name(path: &str) -> (String, String) {
        let stem = std::path::Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_owned());
        let key = stem.to_ascii_lowercase();
        let display = match key.as_str() {
            "chrome" => "Chrome".into(),
            "msedge" => "Edge".into(),
            "firefox" => "Firefox".into(),
            "spotify" => "Spotify".into(),
            "discord" => "Discord".into(),
            "code" => "VS Code".into(),
            "applemusic" => "Apple Music".into(),
            "vlc" => "VLC".into(),
            other => {
                let mut ch = other.chars();
                match ch.next() {
                    Some(first) => format!("{}{}", first.to_ascii_uppercase(), ch.as_str()),
                    None => "App".into(),
                }
            }
        };
        (key, display)
    }

    unsafe fn pid_exe_path(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                h,
                PROCESS_NAME_FORMAT(0),
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok();
            let _ = CloseHandle(h);
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    unsafe {
        let Ok(enumerator): Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return Vec::new();
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return Vec::new();
        };
        let Ok(manager): Result<IAudioSessionManager2, _> = device.Activate(CLSCTX_ALL, None)
        else {
            return Vec::new();
        };
        let Ok(list) = manager.GetSessionEnumerator() else {
            return Vec::new();
        };
        let count = list.GetCount().unwrap_or(0);
        let mut rows: Vec<AppAudioSession> = Vec::new();

        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else {
                continue;
            };
            let Ok(c2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            if c2.IsSystemSoundsSession() == S_OK
                || c2.GetState().ok() == Some(AudioSessionStateExpired)
            {
                continue;
            }
            let Ok(pid) = c2.GetProcessId() else {
                continue;
            };
            let Some(path) = pid_exe_path(pid) else {
                continue;
            };
            let Ok(vol) = c2.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let pct = (vol.GetMasterVolume().unwrap_or(1.0) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            let muted = vol.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let (exe_key, name) = friendly_exe_name(&path);

            if let Some(existing) = rows.iter_mut().find(|r| r.exe_key == exe_key) {
                if pct > existing.volume_percent {
                    existing.volume_percent = pct;
                    existing.muted = muted;
                }
            } else {
                rows.push(AppAudioSession {
                    exe_key,
                    name,
                    volume_percent: pct,
                    muted,
                });
            }
        }
        rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        rows.truncate(6);
        rows
    }
}

#[cfg(not(windows))]
pub fn list_app_audio_sessions() -> Vec<AppAudioSession> {
    Vec::new()
}

pub fn set_app_volume_async(exe_key: String, percent: u8) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            update_app_audio(&exe_key, Some(percent.min(100)), None);
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (exe_key, percent);
    }
}

pub fn set_app_mute_async(exe_key: String, muted: bool) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            update_app_audio(&exe_key, None, Some(muted));
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (exe_key, muted);
    }
}

#[cfg(windows)]
fn update_app_audio(exe_key: &str, volume: Option<u8>, mute: Option<bool>) {
    use windows::Win32::Foundation::{CloseHandle, S_OK};
    use windows::Win32::Media::Audio::{
        AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2,
        IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::{Interface, PWSTR};

    unsafe {
        let co_init_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            && let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)
            && let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            && let Ok(list) = manager.GetSessionEnumerator()
        {
            let count = list.GetCount().unwrap_or(0);
            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else { continue };
                let Ok(c2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                if c2.IsSystemSoundsSession() == S_OK
                    || c2.GetState().ok() == Some(AudioSessionStateExpired)
                {
                    continue;
                }
                let Ok(pid) = c2.GetProcessId() else { continue };
                let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                    continue;
                };
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(
                    h,
                    PROCESS_NAME_FORMAT(0),
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
                .is_ok();
                let _ = CloseHandle(h);
                if !ok {
                    continue;
                }
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                let stem = std::path::Path::new(&path)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if stem == exe_key.to_ascii_lowercase()
                    && let Ok(vol) = c2.cast::<ISimpleAudioVolume>()
                {
                    if let Some(pct) = volume {
                        let _ = vol.SetMasterVolume((pct as f32) / 100.0, std::ptr::null());
                        if pct > 0 {
                            let _ = vol.SetMute(false, std::ptr::null());
                        }
                    }
                    if let Some(m) = mute {
                        let _ = vol.SetMute(m, std::ptr::null());
                    }
                }
            }
        }
        if co_init_ok {
            CoUninitialize();
        }
    }
}

/// Keyless local weather summary (e.g. `"24° Clear"`) over lightweight HTTP (`wttr.in`).
/// Called at most once every 30 minutes off the UI thread when `show_weather` is enabled.
pub fn fetch_weather_short() -> Option<String> {
    let addr = ("wttr.in", 80).to_socket_addrs().ok()?.next()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));

    let req = "GET /?format=%t%7C%C HTTP/1.1\r\nHost: wttr.in\r\nUser-Agent: curl/8.0\r\nConnection: close\r\n\r\n";
    stream.write_all(req.as_bytes()).ok()?;

    let mut raw = Vec::new();
    let _ = stream.take(4096).read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status_line = head.lines().next().unwrap_or("");
    if !status_line.starts_with("HTTP/1.") || !status_line.contains(" 200 ") {
        return None;
    }
    parse_wttr_response(body)
}

pub fn parse_wttr_response(body: &str) -> Option<String> {
    let line = body.lines().find(|l| l.contains('|'))?.trim();
    let (temp_raw, cond_raw) = line.split_once('|')?;
    let temp = temp_raw.trim().trim_start_matches('+');
    let cond = cond_raw.trim().split(',').next().unwrap_or("").trim();
    if temp.is_empty() || temp.len() > 10 || cond.is_empty() {
        return None;
    }
    let short_cond: String = cond.chars().take(16).collect();
    Some(format!("{temp} {short_cond}"))
}

/// Helper to abbreviate long Windows audio device names cleanly (e.g. `"Speakers (Realtek(R) Audio)"` -> `"Speakers"`).
pub fn short_audio_name(name: &str) -> String {
    let trimmed = name.trim();
    if let Some((head, _)) = trimmed.split_once('(') {
        let h = head.trim();
        if !h.is_empty() {
            return h.to_owned();
        }
    }
    trimmed.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{parse_wttr_response, short_audio_name};

    #[test]
    fn parses_wttr_and_rejects_errors() {
        assert_eq!(parse_wttr_response("+18°C|Sunny\n").as_deref(), Some("18°C Sunny"));
        assert_eq!(
            parse_wttr_response("-2°C|Light rain, mist\r\n").as_deref(),
            Some("-2°C Light rain")
        );
        assert!(parse_wttr_response("<html>502 Bad Gateway</html>").is_none());
        assert!(parse_wttr_response("|Sunny").is_none());
        assert!(parse_wttr_response("20°C|").is_none());
    }

    #[test]
    fn shortens_audio_device_names() {
        assert_eq!(short_audio_name("Speakers (Realtek(R) Audio)"), "Speakers");
        assert_eq!(short_audio_name("AirPods Pro"), "AirPods Pro");
        assert_eq!(short_audio_name(" (USB)"), "(USB)");
    }
}
