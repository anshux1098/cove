use std::path::PathBuf;

/// Returns true when the clipboard carries a Windows privacy/password-manager exclusion marker
/// (`ExcludeClipboardContentFromMonitorProcessing`, `Clipboard Viewer Ignore`, or
/// `CanIncludeInClipboardHistory == 0`).
#[cfg(windows)]
fn is_clipboard_excluded() -> bool {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::core::PCWSTR;

    unsafe {
        for name in [
            "ExcludeClipboardContentFromMonitorProcessing",
            "Clipboard Viewer Ignore",
        ] {
            let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
            let fmt = RegisterClipboardFormatW(PCWSTR(wide.as_ptr()));
            if fmt != 0 && IsClipboardFormatAvailable(fmt).is_ok() {
                return true;
            }
        }

        let hist_name: Vec<u16> = "CanIncludeInClipboardHistory"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let hist_fmt = RegisterClipboardFormatW(PCWSTR(hist_name.as_ptr()));
        if hist_fmt != 0 && IsClipboardFormatAvailable(hist_fmt).is_ok() {
            if let Ok(handle) = GetClipboardData(hist_fmt) {
                let hglobal = HGLOBAL(handle.0);
                if GlobalSize(hglobal) >= std::mem::size_of::<u32>() {
                    let ptr = GlobalLock(hglobal) as *const u32;
                    if !ptr.is_null() {
                        let allow = std::ptr::read_unaligned(ptr);
                        let _ = GlobalUnlock(hglobal);
                        if allow == 0 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

/// Reads Unicode text from the Windows clipboard when triggered by `WM_CLIPBOARDUPDATE`.
/// Automatically ignores password-manager / privacy-excluded clipboard contents.
#[cfg(windows)]
pub fn read_unicode_text() -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return None;
        }
        if OpenClipboard(None).is_err() {
            return None;
        }
        let result = (|| {
            if is_clipboard_excluded() {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let max_u16 = (GlobalSize(hglobal) / 2).min(16_384);
            if max_u16 == 0 {
                return None;
            }
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < max_u16 && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let s = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hglobal);
            Some(s)
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Reads a screenshot / bitmap (`CF_DIB`) from the Windows clipboard (e.g. `Win+Shift+S`),
/// saves it as a local PNG inside Cove's `captures` folder, and returns its path.
#[cfg(windows)]
pub fn read_clipboard_image_png() -> Option<PathBuf> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_DIB: u32 = 8;

    unsafe {
        if IsClipboardFormatAvailable(CF_DIB).is_err() {
            return None;
        }
        if OpenClipboard(None).is_err() {
            return None;
        }
        let saved = (|| {
            if is_clipboard_excluded() {
                return None;
            }
            let handle = GetClipboardData(CF_DIB).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let total_size = GlobalSize(hglobal);
            if total_size < std::mem::size_of::<BITMAPINFOHEADER>() {
                return None;
            }
            let ptr = GlobalLock(hglobal) as *const u8;
            if ptr.is_null() {
                return None;
            }
            let raw = std::slice::from_raw_parts(ptr, total_size);
            let img_opt = decode_dib_rgba(raw);
            let _ = GlobalUnlock(hglobal);
            let rgba = img_opt?;

            let dir = captures_dir();
            let _ = std::fs::create_dir_all(&dir);
            prune_old_captures(&dir, 15);
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let out_path = dir.join(format!("shot_{ts}.png"));
            rgba.save(&out_path).ok()?;
            Some(out_path)
        })();
        let _ = CloseClipboard();
        saved
    }
}

#[cfg(windows)]
fn decode_dib_rgba(raw: &[u8]) -> Option<image::RgbaImage> {
    use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;

    let hdr_size = std::mem::size_of::<BITMAPINFOHEADER>();
    if raw.len() < hdr_size {
        return None;
    }
    let hdr: BITMAPINFOHEADER = unsafe { std::ptr::read_unaligned(raw.as_ptr().cast()) };
    if (hdr.biSize as usize) < hdr_size {
        return None;
    }
    // Only decode uncompressed BI_RGB (0) or BI_BITFIELDS (3) bitmaps
    if hdr.biCompression != 0 && hdr.biCompression != 3 {
        return None;
    }
    let w = hdr.biWidth.unsigned_abs();
    let h = hdr.biHeight.unsigned_abs();
    let top_down = hdr.biHeight < 0;
    let bpp = hdr.biBitCount;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || (bpp != 24 && bpp != 32) {
        return None;
    }

    let mut offset = hdr.biSize as usize;
    if hdr.biCompression == 3 && (hdr.biSize as usize) == hdr_size {
        // BI_BITFIELDS has 3 DWORD masks after BITMAPINFOHEADER when biSize == 40
        offset = offset.checked_add(12)?;
    }
    if offset >= raw.len() {
        return None;
    }

    let bytes_per_px = (bpp / 8) as usize;
    let row_bits = (w as usize).checked_mul(bpp as usize)?;
    let stride = row_bits.checked_add(31)?.checked_div(32)?.checked_mul(4)?;
    let needed = offset.checked_add(stride.checked_mul(h as usize)?)?;
    if raw.len() < needed {
        return None;
    }

    let mut out = image::RgbaImage::new(w, h);
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y };
        let row_slice = &raw[offset + src_y as usize * stride..];
        for x in 0..w {
            let p = x as usize * bytes_per_px;
            let b = row_slice[p];
            let g = row_slice[p + 1];
            let r = row_slice[p + 2];
            let a = if bytes_per_px == 4 && row_slice[p + 3] != 0 {
                row_slice[p + 3]
            } else {
                255
            };
            out.put_pixel(x, y, image::Rgba([r, g, b, a]));
        }
    }
    Some(out)
}

#[cfg(windows)]
fn captures_dir() -> PathBuf {
    crate::config::data_dir().join("captures")
}

#[cfg(windows)]
fn prune_old_captures(dir: &std::path::Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let mtime = meta.modified().ok()?;
            Some((mtime, e.path()))
        })
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by_key(|(t, _)| *t);
    for (_, path) in files.iter().take(files.len() - keep) {
        let _ = std::fs::remove_file(path);
    }
}
