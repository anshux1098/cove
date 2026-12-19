//! Single-file self-installer & uninstaller for Cove (`Cove-Setup.exe` / `--setup` / `--uninstall`).
//!
//! Copies the running executable to `%LOCALAPPDATA%\Programs\Cove\cove.exe`, creates a Start Menu
//! shortcut, registers a standard Windows `HKCU\...\Uninstall\Cove` entry (no admin rights needed),
//! and launches Cove right away.

use std::path::PathBuf;

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("Cove")
}

pub fn should_run_setup(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--setup") {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .is_some_and(|n| n.contains("cove-setup"))
}

pub fn run_install() -> i32 {
    #[cfg(windows)]
    {
        let Ok(src) = std::env::current_exe() else {
            show_error("Could not determine the installer executable path.");
            return 1;
        };
        let dir = install_dir();
        if let Err(err) = std::fs::create_dir_all(&dir) {
            show_error(&format!(
                "Could not create Cove install folder:\n{}\n\n{err}",
                dir.display()
            ));
            return 1;
        }
        let dst = dir.join("cove.exe");
        if src != dst {
            if let Err(err) = copy_with_running_stop(&src, &dst) {
                show_error(&format!(
                    "Could not install Cove to:\n{}\n\n{err}\n\nPlease quit Cove from the system tray and try again.",
                    dst.display()
                ));
                return 1;
            }
        }
        if let Err(err) = register_uninstall(&dst) {
            eprintln!("cove: failed to register uninstall entry: {err}");
        }
        if let Err(err) = create_start_menu_shortcut(&dst) {
            eprintln!("cove: failed to create Start Menu shortcut: {err}");
        }
        let _ = crate::win::startup::set_autostart_for_exe(true, &dst.to_string_lossy());
        if let Err(err) = std::process::Command::new(&dst).spawn() {
            show_error(&format!("Cove was installed, but failed to launch:\n{err}"));
            return 1;
        }
        0
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn run_uninstall() -> i32 {
    #[cfg(windows)]
    {
        stop_running_cove_instances(true);
        let _ = crate::win::startup::set_autostart_enabled(false);
        remove_uninstall_entry();
        remove_start_menu_shortcut();
        let dir = install_dir();
        if std::fs::remove_dir_all(&dir).is_err() && dir.exists() {
            // If invoked from inside the install dir, schedule cleanup right after exit.
            schedule_delayed_dir_delete(&dir);
        }
        0
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[cfg(windows)]
fn copy_with_running_stop(src: &std::path::Path, dst: &std::path::Path) -> Result<(), String> {
    if std::fs::copy(src, dst).is_ok() {
        return Ok(());
    }
    // `cove.exe` is likely running and holding a file lock — stop it and retry.
    stop_running_cove_instances(false);
    std::thread::sleep(std::time::Duration::from_millis(350));
    if std::fs::copy(src, dst).is_ok() {
        return Ok(());
    }
    stop_running_cove_instances(true);
    std::thread::sleep(std::time::Duration::from_millis(350));
    std::fs::copy(src, dst)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn stop_running_cove_instances(force: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let self_pid = std::process::id();
    let filter = format!("PID ne {self_pid}");
    let mut args = vec!["/IM", "cove.exe", "/FI", &filter];
    if force {
        args.push("/F");
    }
    let _ = std::process::Command::new("taskkill")
        .args(&args)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(windows)]
fn schedule_delayed_dir_delete(dir: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let escaped = dir.to_string_lossy().replace('"', "\"\"");
    let cmd = format!("timeout /t 2 /nobreak >nul & rmdir /s /q \"{escaped}\"");
    let _ = std::process::Command::new("cmd")
        .args(["/C", &cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

#[cfg(windows)]
fn show_error(message: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{PCWSTR, w};

    let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Cove Setup"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(windows)]
fn register_uninstall(exe: &std::path::Path) -> Result<(), String> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegSetValueExW,
    };
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Cove"
        .encode_utf16()
        .chain(Some(0))
        .collect();

    unsafe {
        let mut hkey = Default::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| e.to_string())?;

        let set_sz = |name: &str, val: &str| {
            let k: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            let v: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2);
            let _ = RegSetValueExW(hkey, PCWSTR(k.as_ptr()), Some(0), REG_SZ, Some(bytes));
        };

        let exe_s = exe.to_string_lossy();
        set_sz("DisplayName", "Cove");
        set_sz("DisplayVersion", env!("CARGO_PKG_VERSION"));
        set_sz("Publisher", "Cove");
        set_sz("DisplayIcon", &exe_s);
        set_sz("InstallLocation", &install_dir().to_string_lossy());
        set_sz("UninstallString", &format!("\"{exe_s}\" --uninstall"));

        let _ = RegCloseKey(hkey);
    }
    Ok(())
}

#[cfg(windows)]
fn remove_uninstall_entry() {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW};
    use windows::core::PCWSTR;
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Cove"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()));
    }
}

#[cfg(windows)]
fn shortcut_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Cove.lnk")
}

#[cfg(windows)]
fn create_start_menu_shortcut(exe: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let lnk = shortcut_path();
    if let Some(parent) = lnk.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let script = format!(
        "$ws=New-Object -ComObject WScript.Shell;$s=$ws.CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk.to_string_lossy().replace('\'', "''"),
        exe.to_string_lossy().replace('\'', "''"),
        install_dir().to_string_lossy().replace('\'', "''"),
    );
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("PowerShell exited with {status}"))
    }
}

#[cfg(windows)]
fn remove_start_menu_shortcut() {
    let _ = std::fs::remove_file(shortcut_path());
}

#[cfg(test)]
mod tests {
    use super::{install_dir, should_run_setup};

    #[test]
    fn detects_setup_flag_and_install_dir_name() {
        assert!(should_run_setup(&["cove.exe".into(), "--setup".into()]));
        assert!(!should_run_setup(&["cove.exe".into()]));
        assert!(install_dir().ends_with("Programs\\Cove") || install_dir().ends_with("Programs/Cove"));
    }
}
