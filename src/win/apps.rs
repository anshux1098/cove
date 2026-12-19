use std::path::{Path, PathBuf};

/// An installed application shortcut discovered from the Windows Start Menu (`.lnk`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppShortcut {
    pub name: String,
    pub path: PathBuf,
}

/// Scans user and machine Start Menu Programs folders for launchable `.lnk` apps (zero WinRT/COM overhead).
pub fn scan_start_menu_apps() -> Vec<AppShortcut> {
    let mut roots = Vec::new();
    if let Some(app_data) = std::env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(app_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(prog_data) = std::env::var_os("PROGRAMDATA") {
        roots.push(
            PathBuf::from(prog_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    let mut out = Vec::new();
    for root in roots {
        walk_dir(&root, 0, &mut out);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

fn walk_dir(dir: &Path, depth: usize, out: &mut Vec<AppShortcut>) {
    if depth > 4 || out.len() > 250 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_dir(&path, depth + 1, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            && let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned())
        {
            let lower = stem.to_ascii_lowercase();
            if is_ignored_shortcut_name(&lower) {
                continue;
            }
            out.push(AppShortcut { name: stem, path });
        }
    }
}

pub fn is_ignored_shortcut_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("uninstall") || lower.contains("readme") || lower.contains("help")
}

/// Safely opens a file, folder, `.lnk` shortcut, URL, or `ms-settings:` URI directly
/// via Win32 `ShellExecuteW` without spawning `cmd.exe` or risking shell metacharacter bugs.
pub fn shell_open_target(target: &str) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{PCWSTR, w};

        if target.trim().is_empty() {
            return false;
        }
        let wide: Vec<u16> = target.encode_utf16().chain(Some(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        (res.0 as isize) > 32
    }
    #[cfg(not(windows))]
    {
        let _ = target;
        false
    }
}

pub fn launch_shortcut(path: &Path) {
    let _ = shell_open_target(&path.to_string_lossy());
}

#[cfg(test)]
mod tests {
    use super::is_ignored_shortcut_name;

    #[test]
    fn filters_uninstall_readme_and_help_shortcuts() {
        assert!(is_ignored_shortcut_name("Uninstall Cove"));
        assert!(is_ignored_shortcut_name("README"));
        assert!(is_ignored_shortcut_name("Git Help"));
        assert!(!is_ignored_shortcut_name("Visual Studio Code"));
        assert!(!is_ignored_shortcut_name("Windows Terminal"));
    }
}
