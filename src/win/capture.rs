use rune::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureMode {
    Ocr,
    ColorPicker,
}

/// Parses a standalone `#RRGGBB` string into a linear-light `rune::Color` for swatches.
pub fn parse_hex_color(input: &str) -> Option<Color> {
    let s = input.trim();
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(crate::theme::srgb(r, g, b, 1.0))
}

pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-5 {
        return (0, 0, (l * 100.0).round() as u8);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < 1e-5 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-5 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (
        ((h * 60.0).round() as u16) % 360,
        (s * 100.0).round() as u8,
        (l * 100.0).round() as u8,
    )
}

pub fn spawn_capture_tool(mode: CaptureMode) {
    if let Ok(exe) = std::env::current_exe() {
        let arg = match mode {
            CaptureMode::Ocr => "--ocr",
            CaptureMode::ColorPicker => "--color-picker",
        };
        let _ = std::process::Command::new(exe).arg(arg).spawn();
    }
}

pub fn run_capture_cli(mode: CaptureMode) -> i32 {
    #[cfg(windows)]
    {
        run_win32_capture(mode)
    }
    #[cfg(not(windows))]
    {
        let _ = mode;
        0
    }
}

#[cfg(windows)]
fn run_win32_capture(mode: CaptureMode) -> i32 {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        CreatePen, CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, FillRect, GetDC,
        GetDIBits, HBITMAP, HDC, InvalidateRect, PS_SOLID, ReleaseDC, SRCCOPY, SelectObject,
        SetBkMode, SetTextColor, StretchBlt, TRANSPARENT, TextOutW,
    };
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_ESCAPE, VK_SHIFT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW,
        GetSystemMetrics, IDC_CROSS, LoadCursorW, MSG, PostQuitMessage,
        RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SetForegroundWindow, TranslateMessage, WM_ERASEBKGND, WM_KEYDOWN,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSW,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };
    use windows::core::PCWSTR;

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    struct CaptureState {
        mode: CaptureMode,
        vw: i32,
        vh: i32,
        mem_dc: HDC,
        bmp: HBITMAP,
        pixels_bgra: Vec<u8>,
        dragging: bool,
        start_pt: (i32, i32),
        cur_pt: (i32, i32),
    }

    impl CaptureState {
        fn pixel_rgb(&self, x: i32, y: i32) -> (u8, u8, u8) {
            if x < 0 || y < 0 || x >= self.vw || y >= self.vh {
                return (0, 0, 0);
            }
            let idx = ((y as usize) * (self.vw as usize) + (x as usize)) * 4;
            if idx + 2 >= self.pixels_bgra.len() {
                return (0, 0, 0);
            }
            (
                self.pixels_bgra[idx + 2],
                self.pixels_bgra[idx + 1],
                self.pixels_bgra[idx],
            )
        }
    }

    thread_local! {
        static CAP_STATE: RefCell<Option<CaptureState>> = const { RefCell::new(None) };
    }

    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

        let screen_dc = GetDC(None);
        let mem_dc = CreateCompatibleDC(Some(screen_dc));
        let bmp = CreateCompatibleBitmap(screen_dc, vw, vh);
        let old_obj = SelectObject(mem_dc, bmp.into());
        let _ = BitBlt(mem_dc, 0, 0, vw, vh, Some(screen_dc), vx, vy, SRCCOPY);

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: vw,
                biHeight: -vh, // top-down BGRA
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels_bgra = vec![0u8; (vw as usize) * (vh as usize) * 4];
        GetDIBits(
            mem_dc,
            bmp,
            0,
            vh as u32,
            Some(pixels_bgra.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        let _ = SelectObject(mem_dc, old_obj);
        let _ = ReleaseDC(None, screen_dc);

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);

        CAP_STATE.with(|cell| {
            *cell.borrow_mut() = Some(CaptureState {
                mode,
                vw,
                vh,
                mem_dc,
                bmp,
                pixels_bgra,
                dragging: false,
                start_pt: (cursor.x - vx, cursor.y - vy),
                cur_pt: (cursor.x - vx, cursor.y - vy),
            });
        });

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            unsafe {
                match msg {
                    WM_ERASEBKGND => LRESULT(1),
                    WM_KEYDOWN => {
                        if wparam.0 as u16 == VK_ESCAPE.0 {
                            PostQuitMessage(0);
                        }
                        LRESULT(0)
                    }
                    WM_RBUTTONUP => {
                        PostQuitMessage(0);
                        LRESULT(0)
                    }
                    WM_LBUTTONDOWN => {
                        let x = (lparam.0 & 0xFFFF) as i16 as i32;
                        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                        CAP_STATE.with(|c| {
                            if let Some(st) = c.borrow_mut().as_mut() {
                                st.dragging = true;
                                st.start_pt = (x, y);
                                st.cur_pt = (x, y);
                            }
                        });
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        LRESULT(0)
                    }
                    WM_MOUSEMOVE => {
                        let x = (lparam.0 & 0xFFFF) as i16 as i32;
                        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                        CAP_STATE.with(|c| {
                            if let Some(st) = c.borrow_mut().as_mut() {
                                st.cur_pt = (x, y);
                            }
                        });
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        LRESULT(0)
                    }
                    WM_LBUTTONUP => {
                        let x = (lparam.0 & 0xFFFF) as i16 as i32;
                        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                        enum Action {
                            None,
                            PickColor(u8, u8, u8, bool, bool),
                            RunOcr(Vec<u8>, u32, u32),
                        }
                        let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                        let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                        let action = CAP_STATE.with(|c| {
                            let mut borrow = c.borrow_mut();
                            let Some(st) = borrow.as_mut() else {
                                return Action::None;
                            };
                            st.dragging = false;
                            match st.mode {
                                CaptureMode::ColorPicker => {
                                    let (r, g, b) = st.pixel_rgb(x, y);
                                    Action::PickColor(r, g, b, shift, ctrl)
                                }
                                CaptureMode::Ocr => {
                                    let x0 = st.start_pt.0.min(x).max(0);
                                    let y0 = st.start_pt.1.min(y).max(0);
                                    let x1 = st.start_pt.0.max(x).min(st.vw);
                                    let y1 = st.start_pt.1.max(y).min(st.vh);
                                    let w = (x1 - x0) as u32;
                                    let h = (y1 - y0) as u32;
                                    if w < 8 || h < 8 {
                                        return Action::None;
                                    }
                                    let mut crop = Vec::with_capacity((w * h * 4) as usize);
                                    for row in y0..y1 {
                                        let row_start =
                                            ((row as usize) * (st.vw as usize) + (x0 as usize)) * 4;
                                        let row_end = row_start + (w as usize) * 4;
                                        crop.extend_from_slice(&st.pixels_bgra[row_start..row_end]);
                                    }
                                    Action::RunOcr(crop, w, h)
                                }
                            }
                        });

                        match action {
                            Action::PickColor(r, g, b, shift, ctrl) => {
                                let hex = format!("#{r:02X}{g:02X}{b:02X}");
                                let rgb = format!("rgb({r}, {g}, {b})");
                                let (h, s, l) = rgb_to_hsl(r, g, b);
                                let hsl = format!("hsl({h}, {s}%, {l}%)");
                                let copied = if shift {
                                    rgb.clone()
                                } else if ctrl {
                                    hsl.clone()
                                } else {
                                    hex.clone()
                                };
                                set_clipboard_unicode(&copied);
                                notify_island(
                                    &format!("Picked {copied}"),
                                    &format!("{hex} · {rgb} · {hsl}"),
                                );
                            }
                            Action::RunOcr(crop, w, h) => {
                                match run_winrt_ocr(&crop, w, h) {
                                    Ok(txt) if !txt.trim().is_empty() => {
                                        set_clipboard_unicode(&txt);
                                        let preview: String = txt
                                            .split_whitespace()
                                            .collect::<Vec<_>>()
                                            .join(" ")
                                            .chars()
                                            .take(64)
                                            .collect();
                                        notify_island("OCR Copied", &preview);
                                    }
                                    Ok(_) => notify_island("OCR", "No readable text found"),
                                    Err(err) => notify_island("OCR Error", &err),
                                }
                            }
                            Action::None => {}
                        }
                        PostQuitMessage(0);
                        LRESULT(0)
                    }
                    WM_PAINT => {
                        use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
                        let mut ps = PAINTSTRUCT::default();
                        let hdc = BeginPaint(hwnd, &mut ps);
                        CAP_STATE.with(|c| {
                            if let Some(st) = c.borrow().as_ref() {
                                let back_dc = CreateCompatibleDC(Some(hdc));
                                let back_bmp = CreateCompatibleBitmap(hdc, st.vw, st.vh);
                                let old_back = SelectObject(back_dc, back_bmp.into());
                                let old_src = SelectObject(st.mem_dc, st.bmp.into());
                                let _ = BitBlt(
                                    back_dc,
                                    0,
                                    0,
                                    st.vw,
                                    st.vh,
                                    Some(st.mem_dc),
                                    0,
                                    0,
                                    SRCCOPY,
                                );

                                match st.mode {
                                    CaptureMode::Ocr => {
                                        let (cx, cy) = st.cur_pt;
                                        if st.dragging {
                                            let x0 = st.start_pt.0.min(cx);
                                            let y0 = st.start_pt.1.min(cy);
                                            let x1 = st.start_pt.0.max(cx);
                                            let y1 = st.start_pt.1.max(cy);
                                            let pen = CreatePen(PS_SOLID, 2, COLORREF(0x00EAE238));
                                            let old_pen = SelectObject(back_dc, pen.into());
                                            let null_brush = windows::Win32::Graphics::Gdi::GetStockObject(
                                                windows::Win32::Graphics::Gdi::NULL_BRUSH,
                                            );
                                            let old_br = SelectObject(back_dc, null_brush);
                                            let _ = windows::Win32::Graphics::Gdi::Rectangle(
                                                back_dc, x0, y0, x1, y1,
                                            );
                                            let _ = SelectObject(back_dc, old_br);
                                            let _ = SelectObject(back_dc, old_pen);
                                            let _ = DeleteObject(pen.into());
                                        }
                                        draw_hud_pill(
                                            back_dc,
                                            cx + 16,
                                            cy + 16,
                                            "OCR: Drag region · Esc to cancel",
                                        );
                                    }
                                    CaptureMode::ColorPicker => {
                                        let (cx, cy) = st.cur_pt;
                                        let (r, g, b) = st.pixel_rgb(cx, cy);
                                        let box_w = 184;
                                        let box_h = 114;
                                        let box_x = (cx + 20).min(st.vw - box_w - 8).max(0);
                                        let box_y = (cy + 20).min(st.vh - box_h - 8).max(0);

                                        let bg_rect = RECT {
                                            left: box_x,
                                            top: box_y,
                                            right: box_x + box_w,
                                            bottom: box_y + box_h,
                                        };
                                        let dark_br = CreateSolidBrush(COLORREF(0x00121010));
                                        let _ = FillRect(back_dc, &bg_rect, dark_br);
                                        let _ = DeleteObject(dark_br.into());

                                        // Zoomed 17x9 loupe
                                        let _ = StretchBlt(
                                            back_dc,
                                            box_x + 8,
                                            box_y + 8,
                                            box_w - 16,
                                            68,
                                            Some(st.mem_dc),
                                            (cx - 8).max(0),
                                            (cy - 4).max(0),
                                            17,
                                            9,
                                            SRCCOPY,
                                        );

                                        let swatch_rect = RECT {
                                            left: box_x + 8,
                                            top: box_y + 84,
                                            right: box_x + 28,
                                            bottom: box_y + 104,
                                        };
                                        let col_ref = COLORREF(
                                            ((b as u32) << 16) | ((g as u32) << 8) | (r as u32),
                                        );
                                        let sw_br = CreateSolidBrush(col_ref);
                                        let _ = FillRect(back_dc, &swatch_rect, sw_br);
                                        let _ = DeleteObject(sw_br.into());

                                        let label = format!("#{r:02X}{g:02X}{b:02X} ({r},{g},{b})");
                                        let wide: Vec<u16> = label.encode_utf16().collect();
                                        let _ = SetBkMode(back_dc, TRANSPARENT);
                                        let _ = SetTextColor(back_dc, COLORREF(0x00FFFFFF));
                                        let _ = TextOutW(back_dc, box_x + 34, box_y + 86, &wide);
                                    }
                                }

                                let _ = BitBlt(hdc, 0, 0, st.vw, st.vh, Some(back_dc), 0, 0, SRCCOPY);
                                let _ = SelectObject(st.mem_dc, old_src);
                                let _ = SelectObject(back_dc, old_back);
                                let _ = DeleteObject(back_bmp.into());
                                let _ = DeleteDC(back_dc);
                            }
                        });
                        let _ = EndPaint(hwnd, &ps);
                        LRESULT(0)
                    }
                    _ => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
        }

        let class_name: Vec<u16> = "CoveCaptureClass".encode_utf16().chain(Some(0)).collect();
        let cross = LoadCursorW(None, IDC_CROSS).ok().unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hCursor: cross,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title: Vec<u16> = "CoveCapture".encode_utf16().chain(Some(0)).collect();
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_VISIBLE,
            vx,
            vy,
            vw,
            vh,
            None,
            None,
            None,
            None,
        ) else {
            CAP_STATE.with(|c| {
                if let Some(st) = c.borrow_mut().take() {
                    let _ = DeleteObject(st.bmp.into());
                    let _ = DeleteDC(st.mem_dc);
                }
            });
            return 1;
        };
        let _ = SetForegroundWindow(hwnd);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        CAP_STATE.with(|c| {
            if let Some(st) = c.borrow_mut().take() {
                let _ = DeleteObject(st.bmp.into());
                let _ = DeleteDC(st.mem_dc);
            }
        });
    }
    0
}

#[cfg(windows)]
unsafe fn draw_hud_pill(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    x: i32,
    y: i32,
    label: &str,
) {
    use windows::Win32::Foundation::{COLORREF, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DeleteObject, FillRect, SetBkMode, SetTextColor, TRANSPARENT, TextOutW,
    };
    unsafe {
        let rc = RECT {
            left: x,
            top: y,
            right: x + 240,
            bottom: y + 26,
        };
        let br = CreateSolidBrush(COLORREF(0x00141212));
        let _ = FillRect(hdc, &rc, br);
        let _ = DeleteObject(br.into());
        let wide: Vec<u16> = label.encode_utf16().collect();
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(0x00FFFFFF));
        let _ = TextOutW(hdc, x + 8, y + 5, &wide);
    }
}

#[cfg(windows)]
fn run_winrt_ocr(bgra: &[u8], width: u32, height: u32) -> Result<String, String> {
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

    let co_init_ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() };
    let res = (|| {
        let writer = DataWriter::new().map_err(|e| format!("DataWriter: {e}"))?;
        writer
            .WriteBytes(bgra)
            .map_err(|e| format!("WriteBytes: {e}"))?;
        let buf = writer
            .DetachBuffer()
            .map_err(|e| format!("DetachBuffer: {e}"))?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(
            &buf,
            BitmapPixelFormat::Bgra8,
            width as i32,
            height as i32,
        )
        .map_err(|e| format!("SoftwareBitmap: {e}"))?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|e| format!("OCR language unavailable: {e}"))?;
        let result = engine
            .RecognizeAsync(&bmp)
            .map_err(|e| format!("RecognizeAsync: {e}"))?
            .join()
            .map_err(|e| format!("Recognize join: {e}"))?;
        let text = result.Text().map_err(|e| format!("Result.Text: {e}"))?;
        Ok(text.to_string_lossy())
    })();
    if co_init_ok {
        unsafe { CoUninitialize() };
    }
    res
}

#[cfg(windows)]
fn set_clipboard_unicode(text: &str) {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let byte_len = wide.len() * 2;
    unsafe {
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            return;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(Some(hmem));
            return;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);

        if OpenClipboard(None).is_ok() {
            let _ = EmptyClipboard();
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                let _ = GlobalFree(Some(hmem));
            }
            let _ = CloseClipboard();
        } else {
            let _ = GlobalFree(Some(hmem));
        }
    }
}

#[cfg(windows)]
fn notify_island(title: &str, body: &str) {
    use std::io::Write;
    use std::net::TcpStream;
    use std::time::Duration;

    let payload = serde_json::json!({ "title": title, "body": body }).to_string();
    if let Ok(addr) = crate::server::HOOK_ADDR.parse()
        && let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(200))
    {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
        let req = format!(
            "POST /notify HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            crate::server::HOOK_ADDR,
            payload.len(),
            payload
        );
        let _ = stream.write_all(req.as_bytes());
        let _ = stream.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_hex_color, rgb_to_hsl};

    #[test]
    fn parses_hex_and_rejects_invalid_strings() {
        assert!(parse_hex_color("#38BDF8").is_some());
        assert!(parse_hex_color("  #000000  ").is_some());
        assert!(parse_hex_color("#FFF").is_none());
        assert!(parse_hex_color("38BDF8").is_none());
        assert!(parse_hex_color("#GGGGGG").is_none());
    }

    #[test]
    fn converts_rgb_to_hsl() {
        assert_eq!(rgb_to_hsl(255, 0, 0), (0, 100, 50));
        assert_eq!(rgb_to_hsl(0, 255, 0), (120, 100, 50));
        assert_eq!(rgb_to_hsl(128, 128, 128).1, 0);
    }
}
