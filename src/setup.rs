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
            return 1;
        };
        let dir = install_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return 1;
        }
        let dst = dir.join("cove.exe");
        if src != dst {
            let _ = std::fs::copy(&src, &dst);
        }
        register_uninstall(&dst);
        create_start_menu_shortcut(&dst);
        let _ = crate::win::startup::set_autostart_for_exe(true, &dst.to_string_lossy());
        let _ = std::process::Command::new(&dst).spawn();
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
        let _ = crate::win::startup::set_autostart_enabled(false);
        remove_uninstall_entry();
        remove_start_menu_shortcut();
        let dir = install_dir();
        let _ = std::fs::remove_dir_all(&dir);
        0
    }
    #[cfg(not(windows))]
    {
        0
    }
}

#[cfg(windows)]
fn register_uninstall(exe: &std::path::Path) {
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
        if RegCreateKeyExW(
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
        .is_err()
        {
            return;
        }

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
fn create_start_menu_shortcut(exe: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let lnk = shortcut_path();
    let script = format!(
        "$ws=New-Object -ComObject WScript.Shell;$s=$ws.CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Save()",
        lnk.to_string_lossy().replace('\'', "''"),
        exe.to_string_lossy().replace('\'', "''"),
        install_dir().to_string_lossy().replace('\'', "''"),
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(windows)]
fn remove_start_menu_shortcut() {
    let _ = std::fs::remove_file(shortcut_path());
}
