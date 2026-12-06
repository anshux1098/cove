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
                if let Ok(hwnd) = FindWindowW(None, w!("Rune Island Settings"))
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
        .name("rune-island-tray".into())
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
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
        GetCursorPos, GetMessageW, IDI_APPLICATION, LoadIconW, MF_CHECKED, MF_SEPARATOR,
        MF_STRING, MF_UNCHECKED, MSG, RegisterClassW, SetForegroundWindow, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TrackPopupMenuEx, TranslateMessage, WM_APP, WM_COMMAND, WM_DESTROY,
        WM_LBUTTONDBLCLK, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::PCWSTR;

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_CLIPBOARDUPDATE: u32 = 0x031D;
    const ID_OPEN_SETTINGS: usize = 1001;
    const ID_TOGGLE_EXPAND: usize = 1002;
    const ID_TOGGLE_FORM: usize = 1003;
    const ID_TOGGLE_AUTOHIDE: usize = 1004;
    const ID_TOGGLE_AUTOSTART: usize = 1005;
    const ID_QUIT: usize = 1006;

    thread_local! {
        static TRAY_CTX: RefCell<Option<TrayContext>> = const { RefCell::new(None) };
        static AUTO_HIDE_CACHE: RefCell<bool> = const { RefCell::new(true) };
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
                            let autohide = AUTO_HIDE_CACHE.with(|v| *v.borrow());

                            add(ID_OPEN_SETTINGS, "Open Settings...", None);
                            add(ID_TOGGLE_EXPAND, "Expand / Collapse Island", None);
                            add(ID_TOGGLE_FORM, "Switch Notch / Pill", None);
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            add(ID_TOGGLE_AUTOHIDE, "Auto-Hide in Fullscreen", Some(autohide));
                            add(ID_TOGGLE_AUTOSTART, "Start with Windows", Some(autostart));
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            add(ID_QUIT, "Quit Rune Island", None);

                            let _ = SetForegroundWindow(hwnd);
                            let _ = TrackPopupMenuEx(
                                menu,
                                (TPM_LEFTALIGN | TPM_BOTTOMALIGN).0,
                                pt.x,
                                pt.y,
                                hwnd,
                                None,
                            );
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
                                ID_OPEN_SETTINGS => ctx.open_settings(),
                                ID_TOGGLE_EXPAND => {
                                    ctx.overlay.update(|s, _| s.toggle_expand());
                                }
                                ID_TOGGLE_FORM => {
                                    ctx.overlay.update(|s, _| s.toggle_form_factor());
                                }
                                ID_TOGGLE_AUTOHIDE => {
                                    ctx.overlay.update(|s, _| {
                                        s.auto_hide_fullscreen = !s.auto_hide_fullscreen;
                                        let next = s.auto_hide_fullscreen;
                                        s.save_config();
                                        AUTO_HIDE_CACHE.with(|v| *v.borrow_mut() = next);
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
        let class_name: Vec<u16> = "RuneIslandTrayClass".encode_utf16().chain(Some(0)).collect();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title: Vec<u16> = "RuneIslandTray".encode_utf16().chain(Some(0)).collect();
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
        let tip = "Rune Island — AI & Desktop Companion";
        for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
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
