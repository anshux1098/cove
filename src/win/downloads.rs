use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::OverlayHandle;

use crate::state::{DownloadBanner, IslandState};

pub fn is_completed_download_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.is_empty()
        || lower.starts_with('.')
        || lower.starts_with("~$")
        || lower.ends_with(".crdownload")
        || lower.ends_with(".part")
        || lower.ends_with(".tmp")
        || lower.ends_with(".opdownload")
        || lower.ends_with(".download")
        || lower == "desktop.ini"
    {
        return false;
    }
    true
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn open_file_default(path: &std::path::Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let p = path.to_string_lossy().into_owned();
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", &p])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

pub fn spawn(overlay: OverlayHandle<IslandState>) {
    #[cfg(windows)]
    {
        std::thread::Builder::new()
            .name("rune-island-downloads".into())
            .spawn(move || run_downloads_watcher(overlay))
            .ok();
    }
    #[cfg(not(windows))]
    {
        let _ = overlay;
    }
}

#[cfg(windows)]
fn downloads_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Downloads"))
        .filter(|p| p.is_dir())
}

#[cfg(windows)]
fn run_downloads_watcher(overlay: OverlayHandle<IslandState>) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED, FILE_ACTION_RENAMED_NEW_NAME,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_FILE_NAME,
        FILE_NOTIFY_CHANGE_SIZE, FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
    };
    use windows::core::PCWSTR;

    let Some(dir) = downloads_dir() else { return };
    let wide: Vec<u16> = dir
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();

    let Ok(handle) = (unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }) else {
        return;
    };

    let mut buf = vec![0u8; 8192];
    let mut recent: HashMap<PathBuf, Instant> = HashMap::new();

    loop {
        let mut bytes_ret = 0u32;
        let ok = unsafe {
            ReadDirectoryChangesW(
                handle,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                false,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE,
                Some(&mut bytes_ret),
                None,
                None,
            )
            .is_ok()
        };
        if !ok || bytes_ret == 0 {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }

        let mut offset = 0usize;
        let mut candidates: Vec<PathBuf> = Vec::new();
        while offset < bytes_ret as usize {
            let info = unsafe { &*(buf.as_ptr().add(offset) as *const FILE_NOTIFY_INFORMATION) };
            let name_len = (info.FileNameLength as usize) / 2;
            let name_slice =
                unsafe { std::slice::from_raw_parts(info.FileName.as_ptr(), name_len) };
            let rel = String::from_utf16_lossy(name_slice);
            if matches!(
                info.Action,
                FILE_ACTION_ADDED | FILE_ACTION_MODIFIED | FILE_ACTION_RENAMED_NEW_NAME
            ) && is_completed_download_name(&rel)
            {
                candidates.push(dir.join(rel));
            }
            if info.NextEntryOffset == 0 {
                break;
            }
            offset += info.NextEntryOffset as usize;
        }

        for path in candidates {
            if recent
                .get(&path)
                .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
            {
                continue;
            }
            if !path.is_file() {
                continue;
            }
            // Wait briefly for size to settle so mid-write copies don't flash early
            let s1 = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            std::thread::sleep(Duration::from_millis(400));
            let s2 = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            if s2 == 0 || s1 != s2 {
                continue;
            }

            recent.insert(path.clone(), Instant::now());
            recent.retain(|_, t| t.elapsed() < Duration::from_secs(60));

            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Download".into());
            let size_label = format_bytes(s2);
            overlay.update(move |s, _| {
                if s.dnd_effective() {
                    return;
                }
                s.download_banner = Some(DownloadBanner {
                    path,
                    name,
                    size_label,
                    expires_at: Instant::now() + Duration::from_secs(10),
                });
            });
        }
    }
    #[allow(unreachable_code)]
    unsafe {
        let _ = CloseHandle(handle);
    }
}
