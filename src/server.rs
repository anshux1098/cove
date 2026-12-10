use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rune::OverlayHandle;
use serde::Deserialize;

use crate::state::{AgentActivity, IslandState, Toast};

pub const HOOK_ADDR: &str = "127.0.0.1:47291";

#[derive(Deserialize)]
struct EventPayload {
    #[serde(default)]
    session_id: String,
    #[serde(default = "default_agent")]
    agent: String,
    #[serde(default)]
    repo: String,
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    tool: String,
    #[serde(default)]
    detail: String,
}

#[derive(Deserialize)]
struct PermissionPayload {
    #[serde(default)]
    session_id: String,
    #[serde(default = "default_agent")]
    agent: String,
    #[serde(default)]
    repo: String,
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default = "default_tool")]
    tool: String,
    command: String,
    #[serde(default)]
    reason: String,
    #[serde(default = "default_timeout")]
    timeout_secs: u64,
}

#[derive(Deserialize)]
struct NotifyPayload {
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default = "default_toast_secs")]
    duration_secs: u64,
}

fn default_agent() -> String { "Claude Code".into() }
fn default_status() -> String { "running".into() }
fn default_tool() -> String { "Command".into() }
fn default_timeout() -> u64 { 120 }
fn default_toast_secs() -> u64 { 4 }

/// Starts a lightweight localhost HTTP/1.1 JSON hub for AI coding agent hooks.
///
/// Endpoints:
/// - `GET  /health`     -> `200 {"ok":true}`
/// - `POST /event`      -> update/register parallel agent session & activity feed
/// - `POST /permission` -> surface Allow/Deny card in the island and block until user decides
/// - `POST /notify`     -> display a transient toast in the compact pill
pub fn spawn(overlay: OverlayHandle<IslandState>) {
    std::thread::Builder::new()
        .name("rune-island-hooks".into())
        .spawn(move || {
            let listener = match TcpListener::bind(HOOK_ADDR) {
                Ok(l) => l,
                Err(err) => {
                    eprintln!("rune-island: failed to bind hook server on {HOOK_ADDR}: {err}");
                    return;
                }
            };
            eprintln!("rune-island: hook server listening on http://{HOOK_ADDR}");
            for stream in listener.incoming().flatten() {
                let handle = overlay.clone();
                std::thread::spawn(move || handle_connection(stream, handle));
            }
        })
        .ok();
}

fn handle_connection(mut stream: TcpStream, overlay: OverlayHandle<IslandState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.is_empty() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            return;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0).min(64 * 1024);
            }
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        write_json(&mut stream, 400, r#"{"error":"incomplete body"}"#);
        return;
    }

    match (method, path) {
        ("GET", "/health") => {
            write_json(&mut stream, 200, r#"{"ok":true,"service":"rune-island"}"#);
        }
        ("POST", "/reload-config") => {
            let cfg = crate::config::AppConfig::load();
            let ov_ref = overlay.clone();
            overlay.update(move |s, _| {
                s.apply_config(cfg);
                s.apply_edge_alignment();
                s.refresh_hook_statuses();
                match s.monitor_policy {
                    crate::state::MonitorPolicy::FollowActive => {
                        ov_ref.set_display(rune::DisplayTarget::UnderPointer);
                        ov_ref.set_follow_pointer(true);
                    }
                    crate::state::MonitorPolicy::PrimaryOnly => {
                        ov_ref.set_follow_pointer(false);
                        ov_ref.set_display(rune::DisplayTarget::Primary);
                    }
                }
            });
            write_json(&mut stream, 200, r#"{"ok":true}"#);
        }
        ("POST", "/event") => match serde_json::from_slice::<EventPayload>(&body) {
            Ok(payload) => {
                let activity = AgentActivity::from_str_loose(&payload.status);
                let tool = if payload.tool.is_empty() {
                    activity.label().to_owned()
                } else {
                    payload.tool
                };
                let repo = if payload.repo.is_empty() {
                    "Workspace".to_owned()
                } else {
                    payload.repo
                };
                let session_id = if payload.session_id.is_empty() {
                    format!("{}:{repo}", payload.agent)
                } else {
                    payload.session_id
                };
                overlay.update(move |s, _| {
                    s.push_session_event(
                        session_id,
                        payload.agent,
                        repo,
                        payload.pid,
                        tool,
                        payload.detail,
                        activity,
                    );
                });
                write_json(&mut stream, 200, r#"{"ok":true}"#);
            }
            Err(e) => {
                let msg = format!(r#"{{"error":"{}"}}"#, e.to_string().replace('"', "'"));
                write_json(&mut stream, 400, &msg);
            }
        },
        ("POST", "/permission") => match serde_json::from_slice::<PermissionPayload>(&body) {
            Ok(payload) => {
                let (tx, rx) = mpsc::channel::<bool>();
                let timeout = Duration::from_secs(payload.timeout_secs.clamp(5, 600));
                let reason = if payload.reason.is_empty() {
                    "External tool execution".to_owned()
                } else {
                    payload.reason
                };
                let repo = if payload.repo.is_empty() {
                    "Workspace".to_owned()
                } else {
                    payload.repo
                };
                let session_id = if payload.session_id.is_empty() {
                    format!("{}:{repo}", payload.agent)
                } else {
                    payload.session_id
                };
                overlay.update(move |s, _| {
                    s.push_permission_for_session(
                        session_id,
                        payload.agent,
                        repo,
                        payload.pid,
                        payload.tool,
                        payload.command,
                        reason,
                        Some(tx),
                    );
                });

                match rx.recv_timeout(timeout) {
                    Ok(true) => write_json(&mut stream, 200, r#"{"decision":"allow"}"#),
                    Ok(false) => write_json(&mut stream, 200, r#"{"decision":"deny"}"#),
                    Err(_) => {
                        overlay.update(|s, _| s.resolve_permission(false));
                        write_json(&mut stream, 408, r#"{"decision":"deny","timeout":true}"#);
                    }
                }
            }
            Err(e) => {
                let msg = format!(r#"{{"error":"{}"}}"#, e.to_string().replace('"', "'"));
                write_json(&mut stream, 400, &msg);
            }
        },
        ("POST", "/notify") => match serde_json::from_slice::<NotifyPayload>(&body) {
            Ok(payload) => {
                let expires_at = Instant::now() + Duration::from_secs(payload.duration_secs.clamp(1, 30));
                overlay.update(move |s, _| {
                    s.toast = Some(Toast {
                        title: payload.title,
                        body: payload.body,
                        expires_at,
                    });
                });
                write_json(&mut stream, 200, r#"{"ok":true}"#);
            }
            Err(e) => {
                let msg = format!(r#"{{"error":"{}"}}"#, e.to_string().replace('"', "'"));
                write_json(&mut stream, 400, &msg);
            }
        },
        _ => write_json(&mut stream, 404, r#"{"error":"not found"}"#),
    }
}

fn write_json(stream: &mut TcpStream, status: u16, json: &str) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        408 => "Request Timeout",
        _ => "Error",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}
