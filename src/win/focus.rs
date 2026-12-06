#[cfg(windows)]
use windows::Win32::Foundation::{HWND, LPARAM};
#[cfg(windows)]
use windows::core::BOOL;

/// Walks the Windows process tree upward from the current hook process to find the
/// nearest ancestor that owns a visible top-level window (e.g., Windows Terminal, VS Code,
/// Cursor, or Antigravity) so clicking a session jumps straight to that window.
#[cfg(windows)]
pub fn find_ancestor_window_pid() -> Option<u32> {
    use std::collections::HashMap;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut parents: HashMap<u32, u32> = HashMap::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);

        let mut cur = std::process::id();
        for _ in 0..8 {
            let Some(&parent) = parents.get(&cur) else {
                break;
            };
            if parent == 0 || parent == cur {
                break;
            }
            if find_window_for_pid(parent).is_some() {
                return Some(parent);
            }
            cur = parent;
        }
    }
    None
}

#[cfg(windows)]
pub fn is_foreground_process(pid: Option<u32>) -> bool {
    let Some(target) = pid else { return false };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut fg_pid));
        fg_pid != 0 && fg_pid == target
    }
}

#[cfg(not(windows))]
pub fn is_foreground_process(_pid: Option<u32>) -> bool {
    false
}

/// Brings the window associated with `pid` (or matching `repo_hint` in window title) to the foreground.
#[cfg(windows)]
pub fn focus_session_window(pid: Option<u32>, repo_hint: &str) -> bool {
    let hwnd = pid
        .and_then(find_window_for_pid)
        .or_else(|| find_window_by_title(repo_hint));

    let Some(hwnd) = hwnd else {
        return false;
    };

    unsafe {
        use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, IsIconic, SW_RESTORE,
            SetForegroundWindow, ShowWindow,
        };

        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd).as_bool() {
            return true;
        }

        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, true);
            let ok = SetForegroundWindow(hwnd).as_bool();
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
            return ok;
        }
        false
    }
}

#[cfg(not(windows))]
pub fn focus_session_window(_pid: Option<u32>, _repo_hint: &str) -> bool {
    false
}

#[cfg(windows)]
fn find_window_for_pid(target_pid: u32) -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, GW_OWNER,
        IsWindowVisible,
    };

    struct Search {
        pid: u32,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let state = &mut *(lparam.0 as *mut Search);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                if !owner.0.is_null() {
                    return BOOL(1);
                }
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == state.pid && GetWindowTextLengthW(hwnd) > 0 {
                state.found = Some(hwnd);
                return BOOL(0);
            }
            BOOL(1)
        }
    }

    let mut search = Search {
        pid: target_pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut search as *mut Search as isize));
    }
    search.found
}

#[cfg(windows)]
fn find_window_by_title(hint: &str) -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, IsWindowVisible,
    };

    if hint.trim().is_empty() {
        return None;
    }

    struct Search {
        needle: String,
        found: Option<HWND>,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let state = &mut *(lparam.0 as *mut Search);
            if !IsWindowVisible(hwnd).as_bool() {
                return BOOL(1);
            }
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
                if title.contains(&state.needle) {
                    state.found = Some(hwnd);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
    }

    let mut search = Search {
        needle: hint.to_ascii_lowercase(),
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut search as *mut Search as isize));
    }
    search.found
}
