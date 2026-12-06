pub mod hooks;

use std::collections::VecDeque;
use std::time::Instant;

use crate::state::{AgentActivity, AgentLogEntry};

/// Supported AI coding agents for the 1-Click Hook Installer & Command Center.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentKind {
    Claude,
    OpenCode,
    Codex,
    Antigravity,
}

impl AgentKind {
    pub const ALL: [AgentKind; 4] = [
        AgentKind::Claude,
        AgentKind::OpenCode,
        AgentKind::Codex,
        AgentKind::Antigravity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenCode => "OpenCode",
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
            Self::Codex => "Codex CLI",
            Self::Antigravity => "Antigravity",
        }
    }
}

/// Live state of one connected AI coding agent session (supports parallel sessions).
#[derive(Clone, Debug)]
pub struct AgentSession {
    pub id: String,
    pub agent: String,
    pub repo: String,
    pub pid: Option<u32>,
    pub activity: AgentActivity,
    pub current_tool: String,
    pub current_detail: String,
    pub turns: u32,
    pub started_at: Instant,
    pub last_updated: Instant,
    pub logs: VecDeque<AgentLogEntry>,
}

impl AgentSession {
    pub fn elapsed_label(&self) -> String {
        let secs = self.started_at.elapsed().as_secs();
        if secs < 60 {
            format!("{secs}s")
        } else {
            format!("{}m {:02}s", secs / 60, secs % 60)
        }
    }
}
