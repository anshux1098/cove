use rune::{AppHandle, OverlayHandle};

use crate::state::IslandState;

/// Shared handles for tray actions (opening Settings, toggling Island, quitting).
#[derive(Clone)]
pub struct TrayContext {
    pub overlay: OverlayHandle<IslandState>,
    pub app: AppHandle<IslandState>,
}

impl TrayContext {
    pub fn open_settings(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::UI::WindowsAndMessaging::{
                FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow,
            };
            use windows::core::w;

            unsafe {
                if let Ok(hwnd) = FindWindowW(None, w!("Cove Settings"))
                    && !hwnd.0.is_null()
                {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                    return;
                }
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .arg("--settings-window")
                .spawn();
        }
    }
}

pub fn spawn(ctx: TrayContext) {
    std::thread::Builder::new()
        .name("cove-tray".into())
        .spawn(move || {
            #[cfg(windows)]
            run_tray_loop(ctx);
            #[cfg(not(windows))]
            let _ = ctx;
        })
        .ok();
}

#[cfg(windows)]
fn run_tray_loop(ctx: TrayContext) {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, RemoveClipboardFormatListener,
    };
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW, MF_CHECKED,
        MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PostMessageW, RegisterClassW,
        SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TrackPopupMenuEx, TranslateMessage,
        WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_NULL, WM_RBUTTONUP, WNDCLASSW,
        WS_OVERLAPPEDWINDOW,
    };
    use windows::core::PCWSTR;

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_CLIPBOARDUPDATE: u32 = 0x031D;
    const ID_OPEN_COVE: usize = 1001;
    const ID_OMNIBAR: usize = 1002;
    const ID_OPEN_SETTINGS: usize = 1003;
    const ID_OPEN_DATA: usize = 1004;
    const ID_TOGGLE_FORM: usize = 1005;
    const ID_TOGGLE_AUTOHIDE: usize = 1006;
    const ID_TOGGLE_AUTOSTART: usize = 1007;
    const ID_QUIT: usize = 1008;

    thread_local! {
        static TRAY_CTX: RefCell<Option<TrayContext>> = const { RefCell::new(None) };
    }

    TRAY_CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_TRAY => {
                    let event = (lparam.0 as u32) & 0xFFFF;
                    if event == WM_LBUTTONDBLCLK {
                        TRAY_CTX.with(|c| {
                            if let Some(ctx) = c.borrow().as_ref() {
                                ctx.open_settings();
                            }
                        });
                    } else if event == WM_RBUTTONUP {
                        let mut pt = POINT::default();
                        let _ = GetCursorPos(&mut pt);
                        if let Ok(menu) = CreatePopupMenu() {
                            let add = |id: usize, label: &str, checked: Option<bool>| {
                                let wide: Vec<u16> = label.encode_utf16().chain(Some(0)).collect();
                                let flags = match checked {
                                    Some(true) => MF_STRING | MF_CHECKED,
                                    Some(false) => MF_STRING | MF_UNCHECKED,
                                    None => MF_STRING,
                                };
                                let _ = AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr()));
                            };

                            let autostart = crate::win::startup::is_autostart_enabled();
                            let autohide = crate::config::AppConfig::load().auto_hide_fullscreen;

                            add(ID_OPEN_COVE, "Open Cove (Alt+Shift+I)", None);
                            add(ID_OMNIBAR, "Omnibar (Alt+Space)", None);
                            add(ID_OPEN_SETTINGS, "Open Settings...", None);
                            add(ID_OPEN_DATA, "Open Data Folder", None);
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            add(ID_TOGGLE_FORM, "Switch Notch / Pill", None);
                            add(ID_TOGGLE_AUTOHIDE, "Auto-Hide in Fullscreen", Some(autohide));
                            add(ID_TOGGLE_AUTOSTART, "Start with Windows", Some(autostart));
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            add(ID_QUIT, "Quit Cove", None);

                            let _ = SetForegroundWindow(hwnd);
                            let _ = TrackPopupMenuEx(
                                menu,
                                (TPM_LEFTALIGN | TPM_BOTTOMALIGN).0,
                                pt.x,
                                pt.y,
                                hwnd,
                                None,
                            );
                            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                            let _ = DestroyMenu(menu);
                        }
                    }
                    LRESULT(0)
                }
                WM_COMMAND => {
                    let cmd = (wparam.0 & 0xFFFF) as usize;
                    TRAY_CTX.with(|c| {
                        if let Some(ctx) = c.borrow().as_ref() {
                            match cmd {
                                ID_OPEN_COVE => {
                                    ctx.overlay.update(|s, _| s.toggle_expand());
                                }
                                ID_OMNIBAR => {
                                    ctx.overlay.update(|s, _| {
                                        if s.mode == crate::state::IslandMode::Omnibar {
                                            s.close_omnibar();
                                        } else {
                                            s.open_omnibar();
                                        }
                                    });
                                }
                                ID_OPEN_SETTINGS => ctx.open_settings(),
                                ID_OPEN_DATA => {
                                    let dir = crate::config::data_dir();
                                    let _ = std::fs::create_dir_all(&dir);
                                    let _ = crate::win::apps::shell_open_target(&dir.to_string_lossy());
                                }
                                ID_TOGGLE_FORM => {
                                    ctx.overlay.update(|s, _| s.toggle_form_factor());
                                }
                                ID_TOGGLE_AUTOHIDE => {
                                    ctx.overlay.update(|s, _| {
                                        s.auto_hide_fullscreen = !s.auto_hide_fullscreen;
                                        s.save_config();
                                    });
                                }
                                ID_TOGGLE_AUTOSTART => {
                                    let next = !crate::win::startup::is_autostart_enabled();
                                    let _ = crate::win::startup::set_autostart_enabled(next);
                                }
                                ID_QUIT => {
                                    ctx.app.quit();
                                    std::process::exit(0);
                                }
                                _ => {}
                            }
                        }
                    });
                    LRESULT(0)
                }
                WM_CLIPBOARDUPDATE => {
                    if let Some(text) = crate::win::clipboard::read_unicode_text()
                        && !text.trim().is_empty()
                        && text.len() <= 32 * 1024
                    {
                        TRAY_CTX.with(|c| {
                            if let Some(ctx) = c.borrow().as_ref() {
                                ctx.overlay.update(move |s, _| {
                                    s.push_clipboard_text(text);
                                });
                            }
                        });
                    } else if let Some(img_path) = crate::win::clipboard::read_clipboard_image_png()
                    {
                        TRAY_CTX.with(|c| {
                            if let Some(ctx) = c.borrow().as_ref() {
                                ctx.overlay.update(move |s, _| {
                                    s.push_captured_screenshot(img_path);
                                });
                            }
                        });
                    }
                    LRESULT(0)
                }
                WM_DESTROY => LRESULT(0),
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    unsafe {
        let class_name: Vec<u16> = "CoveTrayClass".encode_utf16().chain(Some(0)).collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title: Vec<u16> = "CoveTray".encode_utf16().chain(Some(0)).collect();
        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        ) else {
            return;
        };

        let hinstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
            .ok()
            .map(|h| windows::Win32::Foundation::HINSTANCE(h.0));
        let custom_icon = hinstance.and_then(|inst| LoadIconW(Some(inst), PCWSTR(1 as *const u16)).ok());
        let hicon = custom_icon
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
            .unwrap_or_default();

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: hicon,
            ..Default::default()
        };
        let tip = "Cove — Ambient Desktop & AI Companion";
        let max_tip = nid.szTip.len().saturating_sub(1);
        for (dst, src) in nid.szTip.iter_mut().take(max_tip).zip(tip.encode_utf16()) {
            *dst = src;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);

        let _ = AddClipboardFormatListener(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = RemoveClipboardFormatListener(hwnd);
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}
