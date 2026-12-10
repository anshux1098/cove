use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::state::PowerProfile;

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
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:nightlight"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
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
    let (_, body) = text.split_once("\r\n\r\n")?;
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
