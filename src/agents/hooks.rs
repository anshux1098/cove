use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::agents::AgentKind;
use crate::server::HOOK_ADDR;

const LEGACY_HOOK_MARKER: &str = "rune-island";
const CLAUDE_HOOK_MARKER: &str = "--hook claude";
const CODEX_START: &str = "# cove-start";
const CODEX_END: &str = "# cove-end";
const LEGACY_CODEX_START: &str = "# rune-island-start";
const LEGACY_CODEX_END: &str = "# rune-island-end";
const ANTIGRAVITY_KEY: &str = "cove";
const LEGACY_ANTIGRAVITY_KEY: &str = "rune-island";
const OPENCODE_PLUGIN_FILE: &str = "cove.ts";
const LEGACY_OPENCODE_PLUGIN_FILE: &str = "rune-island.ts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentHookStatus {
    pub kind: AgentKind,
    pub detected: bool,
    pub installed: bool,
}

/// Inspects which of Claude Code, OpenCode, Codex CLI, and Antigravity are present on disk
/// and whether Cove (or legacy Rune Island) hooks are currently installed.
pub fn detect_all_statuses() -> Vec<AgentHookStatus> {
    AgentKind::ALL.iter().map(|&kind| detect_status(kind)).collect()
}

pub fn detect_status(kind: AgentKind) -> AgentHookStatus {
    let home = home_dir();
    detect_status_in(&home, kind)
}

fn is_claude_cove_entry(val: &Value) -> bool {
    let s = val.to_string();
    s.contains(CLAUDE_HOOK_MARKER) || s.contains(LEGACY_HOOK_MARKER)
}

pub fn detect_status_in(home: &Path, kind: AgentKind) -> AgentHookStatus {
    match kind {
        AgentKind::Claude => {
            let dir = home.join(".claude");
            let file = dir.join("settings.json");
            let detected = dir.exists();
            let installed = std::fs::read_to_string(&file)
                .map(|s| s.contains(CLAUDE_HOOK_MARKER) || s.contains(LEGACY_HOOK_MARKER))
                .unwrap_or(false);
            AgentHookStatus { kind, detected, installed }
        }
        AgentKind::OpenCode => {
            let dir = home.join(".config").join("opencode");
            let plugin = dir.join("plugin").join(OPENCODE_PLUGIN_FILE);
            let legacy_plugin = dir.join("plugin").join(LEGACY_OPENCODE_PLUGIN_FILE);
            let detected = dir.exists();
            let installed = plugin.exists() || legacy_plugin.exists();
            AgentHookStatus { kind, detected, installed }
        }
        AgentKind::Codex => {
            let dir = home.join(".codex");
            let file = dir.join("config.toml");
            let detected = dir.exists();
            let installed = std::fs::read_to_string(&file)
                .map(|s| {
                    s.contains(CODEX_START)
                        || s.contains(LEGACY_CODEX_START)
                        || s.contains(LEGACY_HOOK_MARKER)
                })
                .unwrap_or(false);
            AgentHookStatus { kind, detected, installed }
        }
        AgentKind::Antigravity => {
            let dir = home.join(".gemini").join("antigravity");
            let file = home.join(".agents").join("hooks.json");
            let file_alt = dir.join("hooks.json");
            let detected = dir.exists();
            let installed = [&file, &file_alt].iter().any(|p| {
                read_json_object_or_empty(p)
                    .map(|m| m.contains_key(ANTIGRAVITY_KEY) || m.contains_key(LEGACY_ANTIGRAVITY_KEY))
                    .unwrap_or(false)
            });
            AgentHookStatus { kind, detected, installed }
        }
    }
}

/// Installs or uninstalls the Cove hook for the given AI coding agent,
/// preserving existing user configuration and writing a `.bak` backup first.
pub fn toggle_hook(kind: AgentKind) -> Result<bool, String> {
    let home = home_dir();
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "cove.exe".to_owned());
    toggle_hook_in(&home, &exe, kind)
}

pub fn toggle_hook_in(home: &Path, exe_path: &str, kind: AgentKind) -> Result<bool, String> {
    let status = detect_status_in(home, kind);
    if status.installed {
        uninstall_in(home, kind)?;
        Ok(false)
    } else {
        install_in(home, exe_path, kind)?;
        Ok(true)
    }
}

pub fn install_in(home: &Path, exe_path: &str, kind: AgentKind) -> Result<(), String> {
    // `serde_json::json!` handles JSON string escaping once — only escape inner quotes for shell.
    let quoted_exe = format!("\"{}\"", exe_path.replace('"', "\\\""));
    match kind {
        AgentKind::Claude => {
            let path = home.join(".claude").join("settings.json");
            let mut root = read_json_object_or_empty(&path)?;
            backup_if_exists(&path);
            let hooks = ensure_object(&mut root, "hooks");
            for (event, matcher, timeout) in [
                ("PreToolUse", Some("*"), 5),
                ("PostToolUse", Some("*"), 5),
                ("Stop", None, 5),
                ("PermissionRequest", Some("*"), 120),
            ] {
                let arr = ensure_array(hooks, event);
                arr.retain(|v| !is_claude_cove_entry(v));
                let cmd = format!("{quoted_exe} --hook claude {event}");
                let mut entry = Map::new();
                if let Some(m) = matcher {
                    entry.insert("matcher".into(), json!(m));
                }
                entry.insert(
                    "hooks".into(),
                    json!([{
                        "type": "command",
                        "command": cmd,
                        "timeout": timeout
                    }]),
                );
                arr.push(Value::Object(entry));
            }
            write_json_pretty(&path, &Value::Object(root))
        }
        AgentKind::OpenCode => {
            let plugin_dir = home.join(".config").join("opencode").join("plugin");
            std::fs::create_dir_all(&plugin_dir).map_err(|e| {
                format!("Failed to create OpenCode plugin folder ({}): {e}", plugin_dir.display())
            })?;
            // Clean up legacy plugin file if upgrading from Rune Island.
            let legacy = plugin_dir.join(LEGACY_OPENCODE_PLUGIN_FILE);
            if legacy.exists() {
                let _ = std::fs::remove_file(&legacy);
            }
            let plugin_path = plugin_dir.join(OPENCODE_PLUGIN_FILE);
            std::fs::write(&plugin_path, opencode_plugin_source()).map_err(|e| {
                format!("Failed to write {}: {e}", plugin_path.display())
            })
        }
        AgentKind::Codex => {
            let path = home.join(".codex").join("config.toml");
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    format!("Failed to create Codex config folder ({}): {e}", parent.display())
                })?;
            }
            backup_if_exists(&path);
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            let cleaned = strip_codex_block(&existing);
            let exe_toml = exe_path.replace('\\', "\\\\").replace('"', "\\\"");
            // Top-level `notify` key must sit before any `[table]` header in Codex `config.toml`.
            let notify_line = format!(
                "{CODEX_START}\nnotify = [\"{exe_toml}\", \"--hook\", \"codex\", \"notify\"]\n{CODEX_END}\n"
            );
            let updated = if cleaned.trim().is_empty() {
                notify_line
            } else {
                format!("{notify_line}\n{cleaned}")
            };
            std::fs::write(&path, updated).map_err(|e| {
                format!("Failed to write {}: {e}", path.display())
            })
        }
        AgentKind::Antigravity => {
            let path = home.join(".agents").join("hooks.json");
            let mut root = read_json_object_or_empty(&path)?;
            backup_if_exists(&path);
            root.remove(LEGACY_ANTIGRAVITY_KEY);
            let cmd = |ev: &str| format!("{quoted_exe} --hook antigravity {ev}");
            root.insert(
                ANTIGRAVITY_KEY.into(),
                json!({
                    "enabled": true,
                    "SessionStart": [{ "type": "command", "command": cmd("SessionStart"), "timeout": 5 }],
                    "PreToolUse": [{
                        "matcher": "*",
                        "hooks": [{ "type": "command", "command": cmd("PreToolUse"), "timeout": 5 }]
                    }],
                    "PostToolUse": [{
                        "matcher": "*",
                        "hooks": [{ "type": "command", "command": cmd("PostToolUse"), "timeout": 5 }]
                    }],
                    "Stop": [{ "type": "command", "command": cmd("Stop"), "timeout": 5 }]
                }),
            );
            write_json_pretty(&path, &Value::Object(root))
        }
    }
}

pub fn uninstall_in(home: &Path, kind: AgentKind) -> Result<(), String> {
    match kind {
        AgentKind::Claude => {
            let path = home.join(".claude").join("settings.json");
            if !path.exists() {
                return Ok(());
            }
            let mut root = read_json_object_or_empty(&path)?;
            if let Some(Value::Object(hooks)) = root.get_mut("hooks") {
                for (_, val) in hooks.iter_mut() {
                    if let Value::Array(arr) = val {
                        arr.retain(|item| !is_claude_cove_entry(item));
                    }
                }
            }
            write_json_pretty(&path, &Value::Object(root))
        }
        AgentKind::OpenCode => {
            let plugin_dir = home.join(".config").join("opencode").join("plugin");
            for file in [OPENCODE_PLUGIN_FILE, LEGACY_OPENCODE_PLUGIN_FILE] {
                let path = plugin_dir.join(file);
                if path.exists() {
                    std::fs::remove_file(&path)
                        .map_err(|e| format!("Failed to remove {}: {e}", path.display()))?;
                }
            }
            Ok(())
        }
        AgentKind::Codex => {
            let path = home.join(".codex").join("config.toml");
            if !path.exists() {
                return Ok(());
            }
            let existing = std::fs::read_to_string(&path)
                .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
            let cleaned = strip_codex_block(&existing);
            std::fs::write(&path, cleaned)
                .map_err(|e| format!("Failed to write {}: {e}", path.display()))
        }
        AgentKind::Antigravity => {
            let path = home.join(".agents").join("hooks.json");
            if !path.exists() {
                return Ok(());
            }
            let mut root = read_json_object_or_empty(&path)?;
            root.remove(ANTIGRAVITY_KEY);
            root.remove(LEGACY_ANTIGRAVITY_KEY);
            write_json_pretty(&path, &Value::Object(root))
        }
    }
}

/// Fast native hook bridge entrypoint (`cove.exe --hook <agent> <event> [payload]`).
///
/// Reads hook JSON from `stdin` (or optional CLI arg for Codex), forwards to the running
/// Cove instance at `127.0.0.1:47291`, and prints valid JSON on `stdout` so the
/// calling agent never logs warnings or stalls.
pub fn run_hook_cli(args: &[String]) -> i32 {
    let agent_arg = args.get(2).map(String::as_str).unwrap_or("claude");
    let event_arg = args.get(3).map(String::as_str).unwrap_or("PreToolUse");
    let extra_arg = args.get(4).cloned();

    let mut stdin_buf = String::new();
    let _ = std::io::stdin().read_to_string(&mut stdin_buf);
    let raw_input = if stdin_buf.trim().is_empty() {
        extra_arg.unwrap_or_default()
    } else {
        stdin_buf
    };
    let parsed: Value = serde_json::from_str(&raw_input).unwrap_or_else(|_| json!({}));

    let pid = find_host_pid();
    let cwd = parsed
        .get("cwd")
        .or_else(|| parsed.get("workspace"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .or_else(|| std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let repo = Path::new(&cwd)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Workspace".into());

    let session_id = parsed
        .get("session_id")
        .or_else(|| parsed.get("conversationId"))
        .or_else(|| parsed.get("sessionId"))
        .and_then(|v| v.as_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{agent_arg}:{repo}"));

    let tool = parsed
        .get("tool_name")
        .or_else(|| parsed.get("toolName"))
        .or_else(|| parsed.get("tool"))
        .and_then(|v| v.as_str())
        .unwrap_or(event_arg)
        .to_owned();

    let detail = extract_detail(&parsed, &tool);

    let (agent_name, status) = match agent_arg {
        "claude" => ("Claude Code", map_event_to_status(event_arg, &tool)),
        "opencode" => ("OpenCode", map_event_to_status(event_arg, &tool)),
        "codex" => ("Codex CLI", map_event_to_status(event_arg, &tool)),
        "antigravity" => ("Antigravity", map_event_to_status(event_arg, &tool)),
        other => (other, map_event_to_status(event_arg, &tool)),
    };

    if event_arg.eq_ignore_ascii_case("PermissionRequest") {
        let payload = json!({
            "session_id": session_id,
            "agent": agent_name,
            "repo": repo,
            "pid": pid,
            "tool": tool,
            "command": if detail.is_empty() { "External tool execution".to_owned() } else { detail },
            "reason": format!("{agent_name} · {repo}"),
            "timeout_secs": 115
        });
        if let Some(resp) = post_json("/permission", &payload, Duration::from_secs(120)) {
            let allow = resp.get("decision").and_then(|v| v.as_str()) == Some("allow");
            if agent_arg == "claude" {
                let behavior = if allow { "allow" } else { "deny" };
                println!(
                    "{}",
                    json!({
                        "hookSpecificOutput": {
                            "hookEventName": "PermissionRequest",
                            "decision": { "behavior": behavior }
                        }
                    })
                );
            } else {
                println!("{resp}");
            }
            return 0;
        }
        println!("{{}}");
        return 0;
    }

    let payload = json!({
        "session_id": session_id,
        "agent": agent_name,
        "repo": repo,
        "pid": pid,
        "status": status,
        "tool": tool,
        "detail": detail,
    });
    let _ = post_json("/event", &payload, Duration::from_millis(600));
    println!("{{}}");
    0
}

fn map_event_to_status(event: &str, tool: &str) -> &'static str {
    let ev = event.to_ascii_lowercase();
    if ev.contains("stop") || ev.contains("notify") || ev.contains("complete") {
        return "done";
    }
    if ev.contains("post") {
        return "thinking";
    }
    let tl = tool.to_ascii_lowercase();
    if tl.contains("read") || tl.contains("view") || tl.contains("grep") || tl.contains("glob") || tl.contains("find") {
        "reading"
    } else if tl.contains("edit") || tl.contains("write") || tl.contains("replace") {
        "editing"
    } else if tl.contains("bash") || tl.contains("run") || tl.contains("command") || tl.contains("shell") {
        "running"
    } else {
        "thinking"
    }
}

fn extract_detail(parsed: &Value, fallback: &str) -> String {
    if let Some(input) = parsed.get("tool_input").or_else(|| parsed.get("toolInput")) {
        for key in ["command", "CommandLine", "file_path", "path", "TargetFile", "pattern", "query"] {
            if let Some(s) = input.get(key).and_then(|v| v.as_str()) {
                return s.to_owned();
            }
        }
    }
    for key in ["detail", "last-assistant-message", "message"] {
        if let Some(s) = parsed.get(key).and_then(|v| v.as_str()) {
            return s.chars().take(120).collect();
        }
    }
    fallback.to_owned()
}

fn post_json(path: &str, payload: &Value, timeout: Duration) -> Option<Value> {
    let mut stream = TcpStream::connect_timeout(&HOOK_ADDR.parse().ok()?, Duration::from_millis(250)).ok()?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let body = payload.to_string();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {HOOK_ADDR}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).ok()?;
    let _ = stream.flush();

    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    let (_, json_part) = resp.split_once("\r\n\r\n")?;
    serde_json::from_str(json_part).ok()
}

fn find_host_pid() -> u32 {
    #[cfg(windows)]
    {
        if let Some(pid) = crate::win::focus::find_ancestor_window_pid() {
            return pid;
        }
    }
    std::process::id()
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

fn read_json_object_or_empty(path: &Path) -> Result<Map<String, Value>, String> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    let val: Value = serde_json::from_str(&raw).map_err(|e| {
        format!(
            "Existing {} contains invalid JSON ({e}). Nothing was overwritten.",
            path.display()
        )
    })?;
    match val {
        Value::Object(map) => Ok(map),
        _ => Err(format!(
            "Expected a JSON object at the root of {}. Nothing was overwritten.",
            path.display()
        )),
    }
}

fn ensure_object<'a>(map: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    if !matches!(map.get(key), Some(Value::Object(_))) {
        map.insert(key.to_owned(), Value::Object(Map::new()));
    }
    match map.get_mut(key) {
        Some(Value::Object(obj)) => obj,
        _ => unreachable!(),
    }
}

fn ensure_array<'a>(map: &'a mut Map<String, Value>, key: &str) -> &'a mut Vec<Value> {
    if !matches!(map.get(key), Some(Value::Array(_))) {
        map.insert(key.to_owned(), Value::Array(Vec::new()));
    }
    match map.get_mut(key) {
        Some(Value::Array(arr)) => arr,
        _ => unreachable!(),
    }
}

fn write_json_pretty(path: &Path, val: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(val).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn backup_if_exists(path: &Path) {
    if path.exists() {
        let bak_name = format!("{}.bak", path.to_string_lossy());
        let _ = std::fs::copy(path, bak_name);
    }
}

fn strip_codex_block(raw: &str) -> String {
    let mut out = Vec::new();
    let mut skipping = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == CODEX_START || trimmed == LEGACY_CODEX_START {
            skipping = true;
            continue;
        }
        if trimmed == CODEX_END || trimmed == LEGACY_CODEX_END {
            skipping = false;
            continue;
        }
        if !skipping {
            out.push(line);
        }
    }
    out.join("\n").trim_start_matches('\n').to_owned()
}

fn opencode_plugin_source() -> &'static str {
    r#"// Installed by Cove — streams live OpenCode tool calls & permissions to 127.0.0.1:47291.
const BASE = "http://127.0.0.1:47291";

async function post(path: string, body: unknown) {
  try {
    const res = await fetch(`${BASE}${path}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
    });
    return await res.json();
  } catch {
    return null;
  }
}

export const CovePlugin = async (ctx: any) => {
  const repo = ctx?.directory?.split(/[\\/]/).pop() || "OpenCode";
  const sessionId = `opencode:${ctx?.directory || "default"}`;

  return {
    "tool.execute.before": async ({ tool }: any, { args }: any) => {
      const detail = args?.command || args?.filePath || args?.path || tool || "";
      const status = /read|grep|glob/i.test(tool)
        ? "reading"
        : /edit|write/i.test(tool)
        ? "editing"
        : /bash|shell/i.test(tool)
        ? "running"
        : "thinking";
      void post("/event", { session_id: sessionId, agent: "OpenCode", repo, status, tool, detail });
    },
    "tool.execute.after": async ({ tool }: any) => {
      void post("/event", { session_id: sessionId, agent: "OpenCode", repo, status: "thinking", tool, detail: "Processing output" });
    },
    "permission.ask": async (perm: any, out: any) => {
      const resp = await post("/permission", {
        session_id: sessionId,
        agent: "OpenCode",
        repo,
        tool: perm?.tool || "Tool",
        command: perm?.title || perm?.pattern || perm?.tool || "Permission requested",
        reason: `OpenCode · ${repo}`,
      });
      if (resp?.decision === "allow") out.status = "allow";
      if (resp?.decision === "deny") out.status = "deny";
    },
  };
};

export default CovePlugin;
"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_cove_exe_without_double_escaping_and_preserves_invalid_json() {
        let tmp = std::env::temp_dir().join("cove_hook_unit_test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".claude")).unwrap();
        let settings = tmp.join(".claude").join("settings.json");
        std::fs::write(&settings, r#"{"theme":"dark"}"#).unwrap();

        install_in(&tmp, r"C:\Program Files\Cove\cove.exe", AgentKind::Claude).unwrap();
        let raw = std::fs::read_to_string(&settings).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        let cmd = parsed["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        assert_eq!(cmd, r#""C:\Program Files\Cove\cove.exe" --hook claude PreToolUse"#);
        assert!(tmp.join(".claude").join("settings.json.bak").exists());

        // Broken JSON must not be overwritten.
        std::fs::write(&settings, "{not valid json").unwrap();
        let err = install_in(&tmp, r"C:\Cove\cove.exe", AgentKind::Claude).unwrap_err();
        assert!(err.contains("Nothing was overwritten"));
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{not valid json");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn strips_both_cove_and_legacy_codex_blocks() {
        let legacy = "# rune-island-start\nnotify = [\"old\"]\n# rune-island-end\nmodel = \"o3\"\n";
        assert_eq!(strip_codex_block(legacy), "model = \"o3\"");
        let cove = "# cove-start\nnotify = [\"new\"]\n# cove-end\nmodel = \"o3\"\n";
        assert_eq!(strip_codex_block(cove), "model = \"o3\"");
    }

    #[test]
    fn extracts_detail_and_maps_events() {
        assert_eq!(map_event_to_status("Stop", "Bash"), "done");
        assert_eq!(map_event_to_status("PreToolUse", "Edit"), "editing");
        assert_eq!(map_event_to_status("PreToolUse", "Read"), "reading");
        assert_eq!(map_event_to_status("PreToolUse", "Bash"), "running");
        let v = json!({"tool_input": {"command": "cargo test"}});
        assert_eq!(extract_detail(&v, "fallback"), "cargo test");
    }
}
