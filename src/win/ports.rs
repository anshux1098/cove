use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use rune::OverlayHandle;

use crate::state::{DevPortEntry, IslandState, PortBanner, Toast};

const DEV_PROCESS_NAMES: &[&str] = &[
    "node",
    "bun",
    "deno",
    "python",
    "python3",
    "pythonw",
    "uvicorn",
    "gunicorn",
    "flask",
    "django",
    "cargo",
    "rustc",
    "go",
    "air",
    "java",
    "javaw",
    "dotnet",
    "php",
    "ruby",
    "rubyw",
    "vite",
    "esbuild",
    "tsx",
    "caddy",
    "nginx",
    "postgres",
    "redis-server",
    "mongod",
    "hugo",
    "trunk",
    "wrangler",
    "cloudflared",
];

const PROTECTED_SYSTEM_NAMES: &[&str] = &[
    "system",
    "idle",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "services",
    "lsass",
    "svchost",
    "winlogon",
    "fontdrvhost",
    "dwm",
    "explorer",
    "audiodg",
    "spoolsv",
];

pub fn is_dev_process(exe_name: &str) -> bool {
    let stem = exe_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_name)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_ascii_lowercase();
    if PROTECTED_SYSTEM_NAMES.contains(&stem.as_str()) {
        return false;
    }
    DEV_PROCESS_NAMES.contains(&stem.as_str())
}

pub fn friendly_dev_label(exe_name: &str, port: u16) -> String {
    let stem = exe_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_name)
        .trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_ascii_lowercase();

    match stem.as_str() {
        "node" => match port {
            5173 | 5174 => "Vite · Node".into(),
            3000 | 3001 => "Next / Node".into(),
            4321 => "Astro · Node".into(),
            8080 => "Node Server".into(),
            _ => "Node".into(),
        },
        "bun" => "Bun Server".into(),
        "deno" => "Deno Server".into(),
        "python" | "python3" | "pythonw" => match port {
            8000 | 8001 => "FastAPI / Python".into(),
            5000 => "Flask / Python".into(),
            8501 => "Streamlit".into(),
            _ => "Python".into(),
        },
        "uvicorn" => "Uvicorn".into(),
        "gunicorn" => "Gunicorn".into(),
        "cargo" | "rustc" => "Cargo / Rust".into(),
        "go" | "air" => "Go Server".into(),
        "dotnet" => ".NET Server".into(),
        "java" | "javaw" => "Java / Spring".into(),
        "php" => "PHP Server".into(),
        "ruby" | "rubyw" => "Ruby / Rails".into(),
        "trunk" => "Trunk WASM".into(),
        "caddy" => "Caddy".into(),
        "nginx" => "Nginx".into(),
        "postgres" => "PostgreSQL".into(),
        "redis-server" => "Redis".into(),
        "mongod" => "MongoDB".into(),
        _ => stem.to_ascii_uppercase(),
    }
}

pub fn open_port_in_browser(port: u16) {
    if port == 0 {
        return;
    }
    let url = format!("http://127.0.0.1:{port}");
    let _ = crate::win::apps::shell_open_target(&url);
}

pub fn kill_dev_process(pid: u32) -> Result<(), String> {
    if pid <= 4 {
        return Err("Refusing to terminate system process".into());
    }
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
        };

        let Some(name) = query_process_name(pid) else {
            return Err("Process already exited".into());
        };
        if !is_dev_process(&name) {
            return Err(format!("Refusing to kill non-dev process ({name})"));
        }

        unsafe {
            let handle = OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            )
            .map_err(|e| format!("OpenProcess failed: {e}"))?;
            let res = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
            res.map_err(|e| format!("TerminateProcess failed: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        Err("Only supported on Windows".into())
    }
}

pub fn spawn(overlay: OverlayHandle<IslandState>) {
    std::thread::Builder::new()
        .name("cove-ports".into())
        .spawn(move || {
            let mut baseline_done = false;
            let mut prev_map: HashMap<(u16, u32), DevPortEntry> = HashMap::new();

            loop {
                let mut current = scan_dev_listening_ports();
                // Preserve original `started_at` across scans
                for entry in &mut current {
                    if let Some(old) = prev_map.get(&(entry.port, entry.pid)) {
                        entry.started_at = old.started_at;
                    }
                }

                let cur_keys: HashSet<(u16, u32)> =
                    current.iter().map(|e| (e.port, e.pid)).collect();
                let prev_keys: HashSet<(u16, u32)> = prev_map.keys().copied().collect();

                if !baseline_done {
                    baseline_done = true;
                    prev_map = current.iter().map(|e| ((e.port, e.pid), e.clone())).collect();
                    if !current.is_empty() {
                        let list = current;
                        overlay.update(move |s, _| {
                            s.dev_ports = list;
                        });
                    }
                } else if cur_keys != prev_keys {
                    let newly_added: Vec<DevPortEntry> = current
                        .iter()
                        .filter(|e| !prev_keys.contains(&(e.port, e.pid)))
                        .cloned()
                        .collect();
                    let stopped: Vec<DevPortEntry> = prev_map
                        .iter()
                        .filter(|(k, _)| !cur_keys.contains(*k))
                        .map(|(_, v)| v.clone())
                        .collect();

                    prev_map = current.iter().map(|e| ((e.port, e.pid), e.clone())).collect();
                    let list = current;

                    overlay.update(move |s, _| {
                        s.dev_ports = list;
                        if s.dnd {
                            return;
                        }
                        if let Some(added) = newly_added.first() {
                            s.port_banner = Some(PortBanner {
                                port: added.port,
                                pid: added.pid,
                                label: added.friendly_label.clone(),
                                process_name: added.process_name.clone(),
                                confirm_kill: false,
                                expires_at: Instant::now() + Duration::from_secs(12),
                            });
                        } else if let Some(gone) = stopped.first() {
                            s.toast = Some(Toast {
                                title: format!("Server :{} stopped", gone.port),
                                body: gone.friendly_label.clone(),
                                expires_at: Instant::now() + Duration::from_secs(3),
                            });
                        }
                    });
                }

                std::thread::sleep(Duration::from_secs(2));
            }
        })
        .ok();
}

pub fn scan_dev_listening_ports() -> Vec<DevPortEntry> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
        use windows::Win32::NetworkManagement::IpHelper::{
            GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
            TCP_TABLE_OWNER_PID_LISTENER,
        };
        use windows::Win32::Networking::WinSock::AF_INET;

        let mut size: u32 = 0;
        let _ = unsafe {
            GetExtendedTcpTable(
                None,
                &mut size,
                false,
                AF_INET.0 as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if size == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; size as usize + 128];
        let mut ret = ERROR_INSUFFICIENT_BUFFER.0;
        for _ in 0..3 {
            let mut buf_size = buf.len() as u32;
            ret = unsafe {
                GetExtendedTcpTable(
                    Some(buf.as_mut_ptr().cast()),
                    &mut buf_size,
                    false,
                    AF_INET.0 as u32,
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            };
            if ret == ERROR_INSUFFICIENT_BUFFER.0 {
                let next_len = (buf_size as usize).max(buf.len()).saturating_add(512);
                buf.resize(next_len, 0);
                continue;
            }
            size = buf_size;
            break;
        }
        if ret != NO_ERROR.0 || buf.len() < std::mem::size_of::<u32>() {
            return Vec::new();
        }

        let mut pid_cache: HashMap<u32, Option<String>> = HashMap::new();
        let mut seen: HashSet<(u16, u32)> = HashSet::new();
        let mut out = Vec::new();

        unsafe {
            let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
            let rows_offset = std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table);
            let valid_bytes = (size as usize).min(buf.len());
            let max_rows = valid_bytes
                .saturating_sub(rows_offset)
                / std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
            let row_count = (table.dwNumEntries as usize).min(max_rows);
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), row_count);
            for row in rows {
                let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                let pid = row.dwOwningPid;
                if port == 0 || port == 47291 || pid <= 4 || !seen.insert((port, pid)) {
                    continue;
                }
                let proc_name = pid_cache
                    .entry(pid)
                    .or_insert_with(|| query_process_name(pid))
                    .clone();
                let Some(exe) = proc_name else { continue };
                if !is_dev_process(&exe) {
                    continue;
                }
                let friendly = friendly_dev_label(&exe, port);
                out.push(DevPortEntry {
                    port,
                    pid,
                    process_name: exe,
                    friendly_label: friendly,
                    started_at: Instant::now(),
                });
            }
        }
        out.sort_by_key(|e| e.port);
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn query_process_name(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Some(full.rsplit(['\\', '/']).next().unwrap_or(&full).to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{friendly_dev_label, is_dev_process};

    #[test]
    fn dev_process_detection_handles_paths_and_casing() {
        assert!(is_dev_process(r"C:\Program Files\nodejs\NODE.EXE"));
        assert!(is_dev_process("/usr/bin/python3"));
        assert!(is_dev_process("vite.exe"));
        assert!(!is_dev_process(r"C:\Windows\System32\svchost.exe"));
        assert!(!is_dev_process("csrss.exe"));
        assert!(!is_dev_process(""));
    }

    #[test]
    fn friendly_label_maps_common_ports() {
        assert_eq!(friendly_dev_label("node.exe", 5173), "Vite · Node");
        assert_eq!(friendly_dev_label("node.exe", 3000), "Next / Node");
        assert_eq!(friendly_dev_label("python.exe", 8000), "FastAPI / Python");
        assert_eq!(friendly_dev_label("cargo.exe", 9999), "Cargo / Rust");
    }
}
