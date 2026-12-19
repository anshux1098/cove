//! Windows Startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) toggle.

#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const VALUE_NAME: &str = "Cove";
#[cfg(windows)]
const LEGACY_VALUE_NAME: &str = "RuneIsland";

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW};
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(Some(0)).collect();
    let val_name: Vec<u16> = VALUE_NAME.encode_utf16().chain(Some(0)).collect();

    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let exists = RegQueryValueExW(hkey, PCWSTR(val_name.as_ptr()), None, None, None, None)
            .is_ok()
            || {
                let legacy: Vec<u16> = LEGACY_VALUE_NAME.encode_utf16().chain(Some(0)).collect();
                RegQueryValueExW(hkey, PCWSTR(legacy.as_ptr()), None, None, None, None).is_ok()
            };
        let _ = RegCloseKey(hkey);
        exists
    }
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_autostart_enabled(enable: bool) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "cove.exe".to_owned());
    set_autostart_for_exe(enable, &exe)
}

#[cfg(windows)]
pub fn set_autostart_for_exe(enable: bool, exe_path: &str) -> Result<(), String> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteValueW, RegSetValueExW,
    };
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = RUN_SUBKEY.encode_utf16().chain(Some(0)).collect();
    let val_name: Vec<u16> = VALUE_NAME.encode_utf16().chain(Some(0)).collect();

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

        let res = if enable {
            let legacy: Vec<u16> = LEGACY_VALUE_NAME.encode_utf16().chain(Some(0)).collect();
            let _ = RegDeleteValueW(hkey, PCWSTR(legacy.as_ptr()));
            let quoted = format!("\"{exe_path}\"");
            let wide: Vec<u16> = quoted.encode_utf16().chain(Some(0)).collect();
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), Some(0), REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| e.to_string())
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let legacy: Vec<u16> = LEGACY_VALUE_NAME.encode_utf16().chain(Some(0)).collect();
            let _ = RegDeleteValueW(hkey, PCWSTR(legacy.as_ptr()));
            Ok(())
        };

        let _ = RegCloseKey(hkey);
        res
    }
}

#[cfg(not(windows))]
pub fn set_autostart_enabled(_enable: bool) -> Result<(), String> {
    Ok(())
}
