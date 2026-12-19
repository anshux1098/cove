use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use qrcode::QrCode;
use rune::{OverlayHandle, Pixels};

use crate::state::{IslandState, Toast};

#[derive(Clone)]
pub struct QrDropSession {
    pub url: String,
    pub lan_ip: String,
    pub port: u16,
    pub shared_files: Vec<PathBuf>,
    pub shared_text: Option<String>,
    pub expires_at: Instant,
    pub pixels: Pixels,
    pub stop: Arc<AtomicBool>,
}

impl QrDropSession {
    pub fn remaining_label(&self) -> String {
        let secs = self
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs();
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

pub fn detect_lan_ipv4() -> Ipv4Addr {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
        && sock.connect("8.8.8.8:80").is_ok()
        && let Ok(SocketAddr::V4(addr)) = sock.local_addr()
        && !addr.ip().is_loopback()
    {
        return *addr.ip();
    }
    Ipv4Addr::LOCALHOST
}

pub fn generate_token() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let pid = std::process::id() as u128;
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed) as u128;
    let mixed = nanos ^ (pid.wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ (seq.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    format!("{:016x}", (mixed as u64) ^ ((mixed >> 64) as u64))
}

pub fn build_qr_pixels(url: &str, scale: u32) -> Option<Pixels> {
    let code = QrCode::new(url.as_bytes()).ok()?;
    let width = code.width() as u32;
    let quiet = 2u32;
    let total_mods = width + quiet * 2;
    let img_px = total_mods * scale;
    let mut rgba = vec![255u8; (img_px * img_px * 4) as usize];

    for my in 0..width {
        for mx in 0..width {
            let dark = code[(mx as usize, my as usize)] == qrcode::Color::Dark;
            if !dark {
                continue;
            }
            let px0 = (mx + quiet) * scale;
            let py0 = (my + quiet) * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    let idx = (((py0 + dy) * img_px + (px0 + dx)) * 4) as usize;
                    rgba[idx] = 0;
                    rgba[idx + 1] = 0;
                    rgba[idx + 2] = 0;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }

    let pixels = Pixels::new();
    pixels.set(img_px, img_px, rgba);
    Some(pixels)
}

pub fn start_session(
    shared_files: Vec<PathBuf>,
    shared_text: Option<String>,
    overlay: Option<OverlayHandle<IslandState>>,
) -> Result<QrDropSession, String> {
    let listener = TcpListener::bind("0.0.0.0:0").map_err(|e| format!("LAN bind failed: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("local_addr: {e}"))?
        .port();
    let _ = listener.set_nonblocking(true);

    let ip = detect_lan_ipv4().to_string();
    let token = generate_token();
    let url = format!("http://{ip}:{port}/{token}");
    let pixels = build_qr_pixels(&url, 4).ok_or("Failed to encode QR matrix")?;

    let stop = Arc::new(AtomicBool::new(false));
    let expires_at = Instant::now() + Duration::from_secs(600);

    let session = QrDropSession {
        url,
        lan_ip: ip,
        port,
        shared_files: shared_files.clone(),
        shared_text: shared_text.clone(),
        expires_at,
        pixels,
        stop: stop.clone(),
    };

    let stop_bg = stop.clone();
    std::thread::Builder::new()
        .name("cove-qr-drop".into())
        .spawn(move || {
            run_qr_server(
                listener,
                token,
                shared_files,
                shared_text,
                expires_at,
                stop_bg,
                overlay,
            );
        })
        .ok();

    Ok(session)
}

fn run_qr_server(
    listener: TcpListener,
    token: String,
    shared_files: Vec<PathBuf>,
    shared_text: Option<String>,
    expires_at: Instant,
    stop: Arc<AtomicBool>,
    overlay: Option<OverlayHandle<IslandState>>,
) {
    while !stop.load(Ordering::Relaxed) && Instant::now() < expires_at {
        match listener.accept() {
            Ok((stream, _)) => {
                let consumed = handle_client(
                    stream,
                    &token,
                    &shared_files,
                    shared_text.as_deref(),
                    overlay.as_ref(),
                );
                if consumed {
                    stop.store(true, Ordering::Relaxed);
                    if let Some(ov) = &overlay {
                        ov.update(|s, _| {
                            s.qr_drop = None;
                            s.toast = Some(Toast {
                                title: "QR Share Complete".into(),
                                body: "Delivered to phone · Link expired".into(),
                                expires_at: Instant::now() + Duration::from_secs(4),
                            });
                        });
                    }
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(_) => break,
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    token: &str,
    shared_files: &[PathBuf],
    shared_text: Option<&str>,
    overlay: Option<&OverlayHandle<IslandState>>,
) -> bool {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let mut head_buf = vec![0u8; 8192];
    let mut filled = 0usize;
    let header_end = loop {
        if filled >= head_buf.len() {
            write_http(&mut stream, 400, "text/plain", b"Headers too large", None);
            return false;
        }
        match stream.read(&mut head_buf[filled..]) {
            Ok(0) | Err(_) => return false,
            Ok(n) => {
                filled += n;
                if let Some(pos) = head_buf[..filled].windows(4).position(|w| w == b"\r\n\r\n") {
                    break pos;
                }
            }
        }
    };
    let head_slice = &head_buf[..filled];
    let header_str = String::from_utf8_lossy(&head_slice[..header_end]);
    let mut lines = header_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query) = raw_target.split_once('?').unwrap_or((raw_target, ""));

    let mut content_len: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }

    let prefix = format!("/{token}");
    if !path.starts_with(&prefix) {
        write_http(&mut stream, 404, "text/plain", b"Expired or invalid QR link", None);
        return false;
    }
    let sub = &path[prefix.len()..];

    if method == "GET" && (sub.is_empty() || sub == "/") {
        let html = build_portal_html(&prefix, shared_files, shared_text);
        write_http(&mut stream, 200, "text/html; charset=utf-8", html.as_bytes(), None);
        return false;
    }

    if method == "GET" && let Some(idx_str) = sub.strip_prefix("/file/") {
        if let Ok(idx) = idx_str.parse::<usize>()
            && let Some(file_path) = shared_files.get(idx)
            && let Ok(bytes) = std::fs::read(file_path)
        {
            let fname = file_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "download.bin".into());
            let disp = format!("attachment; filename=\"{}\"", fname.replace('"', "_"));
            write_http(&mut stream, 200, "application/octet-stream", &bytes, Some(&disp));
            // Consume one-time share after first file download when files were shared
            return shared_files.len() == 1;
        }
        write_http(&mut stream, 404, "text/plain", b"File not found", None);
        return false;
    }

    if method == "POST" && (sub == "/upload" || sub == "/note") {
        const MAX_UPLOAD: usize = 64 * 1024 * 1024;
        if content_len > MAX_UPLOAD {
            write_http(&mut stream, 413, "text/plain", b"Too large (64MB limit)", None);
            return false;
        }
        let body_start = header_end + 4;
        let mut body = Vec::with_capacity(content_len);
        body.extend_from_slice(&head_slice[body_start..]);
        while body.len() < content_len {
            let mut chunk = [0u8; 16384];
            match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(read_n) => body.extend_from_slice(&chunk[..read_n]),
            }
        }
        if body.len() < content_len {
            write_http(&mut stream, 400, "text/plain", b"Incomplete upload", None);
            return false;
        }
        body.truncate(content_len);

        if sub == "/note" {
            let note = String::from_utf8_lossy(&body).trim().to_owned();
            if !note.is_empty()
                && let Some(ov) = overlay
            {
                ov.update(move |s, _| {
                    s.push_clipboard_text(note.clone());
                    s.toast = Some(Toast {
                        title: "Note from Phone".into(),
                        body: note,
                        expires_at: Instant::now() + Duration::from_secs(4),
                    });
                });
            }
            write_http(&mut stream, 200, "text/plain", b"Note sent to PC!", None);
            return false;
        }

        let raw_name = query
            .split('&')
            .find_map(|kv| kv.strip_prefix("name="))
            .map(percent_decode)
            .unwrap_or_else(|| "phone_upload.bin".into());
        let safe_name = sanitize_filename(&raw_name);
        let dir = qr_inbox_dir();
        let _ = std::fs::create_dir_all(&dir);
        let dest = unique_dest_path(&dir, &safe_name);
        if std::fs::write(&dest, &body).is_ok() {
            if let Some(ov) = overlay {
                let d_name = safe_name.clone();
                ov.update(move |s, _| {
                    s.add_dropped_files(std::slice::from_ref(&dest));
                    s.toast = Some(Toast {
                        title: "From Phone -> Shelf".into(),
                        body: d_name,
                        expires_at: Instant::now() + Duration::from_secs(4),
                    });
                });
            }
            write_http(&mut stream, 200, "text/plain", b"Received!", None);
            return false;
        }
        write_http(&mut stream, 500, "text/plain", b"Save failed", None);
    }

    write_http(&mut stream, 404, "text/plain", b"Not Found", None);
    false
}

fn qr_inbox_dir() -> PathBuf {
    crate::config::data_dir().join("qr_inbox")
}

fn sanitize_filename(name: &str) -> String {
    let base = name.rsplit(['\\', '/']).next().unwrap_or("upload.bin");
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        "phone_upload.bin".into()
    } else {
        trimmed.to_owned()
    }
}

fn unique_dest_path(dir: &std::path::Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    dir.join(format!("{ts}_{name}"))
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        } else if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn build_portal_html(prefix: &str, files: &[PathBuf], text: Option<&str>) -> String {
    let mut files_html = String::new();
    for (idx, p) in files.iter().enumerate() {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let esc = html_escape(&name);
        files_html.push_str(&format!(
            "<a class='btn' href='{prefix}/file/{idx}'>Download {esc}</a>"
        ));
    }
    if let Some(txt) = text {
        let esc = html_escape(txt);
        files_html.push_str(&format!("<pre class='note'>{esc}</pre>"));
    }
    if files_html.is_empty() {
        files_html.push_str("<p class='muted'>Send photos, files, or notes straight to your PC Shelf.</p>");
    }

    format!(
        r#"<!doctype html><html><head><meta name="viewport" content="width=device-width,initial-scale=1"><title>Cove QR Drop</title>
<style>
body{{margin:0;padding:20px;font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;background:#08090d;color:#f4f6fb;}}
.card{{max-width:440px;margin:0 auto;background:#12141b;border:1px solid #262a36;border-radius:18px;padding:18px;}}
h2{{margin:0 0 8px;font-size:18px;}} .muted{{color:#8e96a8;font-size:13px;}}
.btn{{display:block;text-align:center;background:#2dd4bf;color:#051014;font-weight:600;padding:12px;border-radius:12px;text-decoration:none;margin:10px 0;border:0;width:100%;font-size:15px;}}
input,textarea{{width:100%;box-sizing:border-box;background:#0b0c10;color:#fff;border:1px solid #2b3040;border-radius:10px;padding:10px;margin:8px 0;font-size:14px;}}
.note{{background:#0b0c10;padding:12px;border-radius:10px;overflow:auto;font-size:13px;}}
#st{{margin-top:8px;font-size:13px;color:#38bdf8;}}
</style></head><body><div class='card'><h2>Cove · LAN Drop</h2>{files_html}
<hr style='border:0;border-top:1px solid #222633;margin:16px 0'>
<input type='file' id='f'><button class='btn' style='background:#38bdf8' onclick='sendFile()'>Send File to PC</button>
<textarea id='n' rows='2' placeholder='Quick text / link to PC clipboard...'></textarea>
<button class='btn' style='background:#a78bfa' onclick='sendNote()'>Send Text to PC</button>
<div id='st'></div></div>
<script>
async function sendFile(){{const i=document.getElementById('f');if(!i.files.length)return;const f=i.files[0];document.getElementById('st').textContent='Uploading...';
const r=await fetch('{prefix}/upload?name='+encodeURIComponent(f.name),{{method:'POST',body:f}});document.getElementById('st').textContent=await r.text();}}
async function sendNote(){{const v=document.getElementById('n').value;if(!v)return;const r=await fetch('{prefix}/note',{{method:'POST',body:v}});document.getElementById('st').textContent=await r.text();}}
</script></body></html>"#
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn write_http(
    stream: &mut TcpStream,
    status: u16,
    ctype: &str,
    body: &[u8],
    disp: Option<&str>,
) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let disp_hdr = disp
        .map(|d| format!("Content-Disposition: {d}\r\n"))
        .unwrap_or_default();
    let hdr = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n{disp_hdr}Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

#[cfg(test)]
mod tests {
    use super::{html_escape, percent_decode, sanitize_filename};

    #[test]
    fn sanitizes_traversal_and_dot_filenames() {
        assert_eq!(sanitize_filename("../../evil.png"), "evil.png");
        assert_eq!(sanitize_filename(".."), "phone_upload.bin");
        assert_eq!(sanitize_filename(".hidden.jpg"), "hidden.jpg");
        assert_eq!(sanitize_filename("my photo (1).jpg"), "my photo 1.jpg");
    }

    #[test]
    fn decodes_percent_and_escapes_html() {
        assert_eq!(percent_decode("hello%20world+1.png"), "hello world 1.png");
        assert_eq!(
            html_escape(r#"<script>"x"&'y'</script>"#),
            "&lt;script&gt;&quot;x&quot;&amp;&#39;y&#39;&lt;/script&gt;"
        );
    }
}
