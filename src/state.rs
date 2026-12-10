use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// Set by `ui::view` when live animations, timers, or expiring banners require 250ms ticks.
pub static IDLE_NEEDS_TICK: AtomicBool = AtomicBool::new(false);

use rune::{Color, DisplayTarget, Image, ImageCache, OverlayHandle, TextEdit};
use serde::{Deserialize, Serialize};

use crate::agents::hooks::{self, AgentHookStatus};
use crate::agents::{AgentKind, AgentSession};
use crate::config::{AppConfig, ScratchpadData};
use crate::media::lyrics::LyricsTrack;
use crate::qr_drop::QrDropSession;
use crate::theme::ThemePreset;

/// Physical form factor of the island at the top of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormFactor {
    /// Flush against `y = 0` with pitch-black `#000000` fill and curved top-ear fillets.
    #[default]
    DockedNotch,
    /// Floats `8pt` below the top edge with rounded corners on all 4 sides and a glass specular rim.
    FloatingPill,
}

impl FormFactor {
    pub fn label(self) -> &'static str {
        match self {
            Self::DockedNotch => "Notch",
            Self::FloatingPill => "Pill",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::DockedNotch => Self::FloatingPill,
            Self::FloatingPill => Self::DockedNotch,
        }
    }
}

/// Horizontal snap alignment along the top edge of the monitor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeAlign {
    Left,
    #[default]
    Center,
    Right,
}

impl EdgeAlign {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Left => Self::Center,
            Self::Center => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn to_rune(self) -> rune::Align {
        match self {
            Self::Left => rune::Align::Start,
            Self::Center => rune::Align::Center,
            Self::Right => rune::Align::End,
        }
    }
}

/// What Cove does when a fullscreen game or video covers the monitor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FullscreenBehavior {
    /// Hide completely (0% CPU/GPU, zero visual intrusion).
    #[default]
    AutoHide,
    /// Shrink into an anti-cheat-safe micro telemetry pill (`CPU · MEM · TIME`).
    MicroTelemetry,
}

impl FullscreenBehavior {
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoHide => "Auto-Hide",
            Self::MicroTelemetry => "CPU · MEM · Time",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::AutoHide => Self::MicroTelemetry,
            Self::MicroTelemetry => Self::AutoHide,
        }
    }
}

/// Windows Power Plan presets controlled from Cove's Control room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerProfile {
    Saver,
    #[default]
    Balanced,
    Performance,
}

impl PowerProfile {
    pub const ALL: [PowerProfile; 3] = [Self::Saver, Self::Balanced, Self::Performance];

    pub fn label(self) -> &'static str {
        match self {
            Self::Saver => "Saver",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
    }
}

/// Cove Horizon's 4 calm spatial rooms (`Now · Dev · Drop · Control`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Room {
    #[default]
    Now,
    Dev,
    Drop,
    Control,
}

impl Room {
    pub const ALL: [Room; 4] = [Self::Now, Self::Dev, Self::Drop, Self::Control];

    pub fn label(self) -> &'static str {
        match self {
            Self::Now => "Now",
            Self::Dev => "Dev",
            Self::Drop => "Drop",
            Self::Control => "Control",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DevSection {
    #[default]
    Agents,
    Ports,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DropSection {
    #[default]
    Shelf,
    Clip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlSection {
    #[default]
    Center,
    Focus,
}

/// Multi-monitor placement policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorPolicy {
    /// Follows whichever monitor currently has the cursor / active workflow.
    #[default]
    FollowActive,
    /// Pinned strictly to the primary monitor.
    PrimaryOnly,
}

impl MonitorPolicy {
    pub fn toggled(self) -> Self {
        match self {
            Self::FollowActive => Self::PrimaryOnly,
            Self::PrimaryOnly => Self::FollowActive,
        }
    }
}

/// Active expansion mode of the Dynamic Island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IslandMode {
    /// Sleek compact top-center silhouette.
    #[default]
    Compact,
    /// Wider hover/activity peek (opens on mouse hover).
    Peek,
    /// Right-click quick control bar.
    QuickMenu,
    /// Full interactive widget drawer.
    Expanded,
    /// High-priority permission approval prompt.
    Approval,
}

/// Pluggable widget tabs inside the expanded Dynamic Island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetTab {
    #[default]
    Agent,
    Media,
    Shelf,
    Clip,
    Ports,
    System,
    Timer,
}

#[allow(dead_code)]
impl WidgetTab {
    pub const ALL: [WidgetTab; 7] = [
        WidgetTab::Agent,
        WidgetTab::Media,
        WidgetTab::Shelf,
        WidgetTab::Clip,
        WidgetTab::Ports,
        WidgetTab::System,
        WidgetTab::Timer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Media => "Media",
            Self::Shelf => "Shelf",
            Self::Clip => "Clip",
            Self::Ports => "Ports",
            Self::System => "System",
            Self::Timer => "Timer",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::System => "Sys",
            other => other.label(),
        }
    }
}

/// High-level activity state of a connected AI coding agent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentActivity {
    #[default]
    Idle,
    Thinking,
    Reading,
    Editing,
    Running,
    WaitingApproval,
    Done,
    Error,
}

impl AgentActivity {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "thinking" | "planning" => Self::Thinking,
            "reading" | "search" | "grep" | "read" => Self::Reading,
            "editing" | "writing" | "edit" | "write" => Self::Editing,
            "running" | "bash" | "shell" | "command" | "exec" => Self::Running,
            "approval" | "waiting" | "permission" => Self::WaitingApproval,
            "done" | "complete" | "completed" | "success" => Self::Done,
            "error" | "failed" | "fail" => Self::Error,
            _ => Self::Idle,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Standby",
            Self::Thinking => "Thinking",
            Self::Reading => "Reading",
            Self::Editing => "Editing",
            Self::Running => "Running",
            Self::WaitingApproval => "Needs Approval",
            Self::Done => "Completed",
            Self::Error => "Error",
        }
    }

    pub fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Thinking | Self::Reading | Self::Editing | Self::Running
        )
    }
}

/// Transient Hardware Heads-Up Display (OSD) morphs replacing Windows' blocky popups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HardwareOsdKind {
    Volume { percent: u8, muted: bool },
    Brightness { percent: u8 },
    MicMute { muted: bool },
    Power { percent: Option<u8>, charging: bool },
}

#[derive(Clone, Debug)]
pub struct HardwareOsd {
    pub kind: HardwareOsdKind,
    pub expires_at: Instant,
}

/// A single entry in the agent's live activity feed.
#[derive(Clone, Debug)]
pub struct AgentLogEntry {
    #[allow(dead_code)]
    pub agent: String,
    pub tool: String,
    pub detail: String,
    pub activity: AgentActivity,
}

/// A pending permission request surfaced directly in the Dynamic Island.
pub struct PermissionPrompt {
    #[allow(dead_code)]
    pub id: u64,
    pub session_id: String,
    pub agent: String,
    pub repo: String,
    pub tool: String,
    pub command: String,
    pub reason: String,
    pub responder: Option<Sender<bool>>,
}

/// An item held in the Island's temporary File Drop Shelf.
#[derive(Clone)]
pub struct ShelfItem {
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub thumb: Option<Image>,
}

impl ShelfItem {
    pub fn from_path(path: PathBuf, thumb: Option<Image>) -> Self {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_uppercase())
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "FILE".into());
        Self { path, name, ext, thumb }
    }

    pub fn is_image_ext(&self) -> bool {
        matches!(
            self.ext.as_str(),
            "PNG" | "JPG" | "JPEG" | "WEBP" | "BMP" | "GIF"
        )
    }
}

/// An entry in the local-only Clipboard History (supports text snippets & color swatches).
#[derive(Clone, Debug)]
pub struct ClipboardEntry {
    pub id: u64,
    pub text: String,
    pub preview: String,
    pub swatch: Option<Color>,
    pub image_path: Option<PathBuf>,
    pub pinned: bool,
}

/// Snapshot of Windows media playback (SMTC) with real artwork, dominant color, and timeline.
#[derive(Clone, Default)]
pub struct MediaState {
    pub title: String,
    pub artist: String,
    pub source_app: String,
    pub playing: bool,
    pub available: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub artwork: Option<Image>,
    pub accent_color: Option<Color>,
}

impl MediaState {
    pub fn track_key(&self) -> String {
        format!("{} — {}", self.artist, self.title)
    }
}

/// Snapshot of Windows system metrics (battery, volume, brightness, mic, cpu, memory, clock, weather).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemState {
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub volume_percent: u8,
    pub muted: bool,
    pub brightness_percent: u8,
    pub mic_muted: bool,
    pub night_light: bool,
    pub power_profile: PowerProfile,
    pub cpu_percent: u8,
    pub memory_percent: u8,
    pub clock: String,
    pub date_label: String,
    pub weather_label: Option<String>,
}

impl Default for SystemState {
    fn default() -> Self {
        Self {
            battery_percent: Some(86),
            charging: true,
            volume_percent: 65,
            muted: false,
            brightness_percent: 72,
            mic_muted: false,
            night_light: false,
            power_profile: PowerProfile::Balanced,
            cpu_percent: 14,
            memory_percent: 42,
            clock: "12:25".into(),
            date_label: "THU 10 DEC".into(),
            weather_label: None,
        }
    }
}

/// Built-in focus / Pomodoro timer state.
#[derive(Clone, Debug)]
pub struct TimerState {
    pub total_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub last_tick: Option<Instant>,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            total_secs: 25 * 60,
            remaining_secs: 25 * 60,
            running: false,
            last_tick: None,
        }
    }
}

impl TimerState {
    pub fn set_preset(&mut self, minutes: u32) {
        self.total_secs = minutes * 60;
        self.remaining_secs = minutes * 60;
        self.running = false;
        self.last_tick = None;
    }

    pub fn toggle(&mut self) {
        self.running = !self.running;
        self.last_tick = if self.running {
            Some(Instant::now())
        } else {
            None
        };
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.total_secs;
        self.running = false;
        self.last_tick = None;
    }

    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        let now = Instant::now();
        let last = self.last_tick.get_or_insert(now);
        let elapsed = now.duration_since(*last).as_secs() as u32;
        if elapsed > 0 {
            *last = now;
            self.remaining_secs = self.remaining_secs.saturating_sub(elapsed);
            if self.remaining_secs == 0 {
                self.running = false;
                self.last_tick = None;
            }
            return true;
        }
        false
    }

    pub fn formatted(&self) -> String {
        let m = self.remaining_secs / 60;
        let s = self.remaining_secs % 60;
        format!("{m:02}:{s:02}")
    }
}

/// Transient toast notification displayed in the island.
#[derive(Clone, Debug)]
pub struct Toast {
    pub title: String,
    pub body: String,
    pub expires_at: Instant,
}

/// Active local dev server detected listening via Win32 TCP table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevPortEntry {
    pub port: u16,
    pub pid: u32,
    pub process_name: String,
    pub friendly_label: String,
    pub started_at: Instant,
}

impl DevPortEntry {
    pub fn uptime_label(&self) -> String {
        let secs = self.started_at.elapsed().as_secs();
        if secs < 60 {
            format!("{secs}s")
        } else if secs < 3600 {
            format!("{}m", secs / 60)
        } else {
            format!("{}h", secs / 3600)
        }
    }
}

/// Interactive popup banner shown in the compact notch when a new local dev server starts.
#[derive(Clone, Debug)]
pub struct DownloadBanner {
    pub path: PathBuf,
    pub name: String,
    pub size_label: String,
    pub expires_at: Instant,
}

#[derive(Clone, Debug)]
pub struct PortBanner {
    pub port: u16,
    pub pid: u32,
    pub label: String,
    #[allow(dead_code)]
    pub process_name: String,
    pub confirm_kill: bool,
    pub expires_at: Instant,
}

/// Complete runtime state of the Rune Dynamic Island.
pub struct IslandState {
    // Persistent configuration & Cove Horizon visual craft
    pub form_factor: FormFactor,
    pub edge_align: EdgeAlign,
    pub monitor_policy: MonitorPolicy,
    pub theme: ThemePreset,
    pub ambient_rim_glow: bool,
    pub auto_hide_fullscreen: bool,
    pub fullscreen_behavior: FullscreenBehavior,
    pub show_hardware_osd: bool,
    pub show_mascot: bool,
    pub show_lyrics_in_pill: bool,
    pub show_weather: bool,
    pub sound_cues: bool,
    pub auto_dnd_focus: bool,
    pub persist_config: bool,

    // Island choreography & 4-room spatial navigation
    pub mode: IslandMode,
    pub hovered: bool,
    pub scrub_hovered: bool,
    pub pinned_open: bool,
    pub fullscreen_hidden: bool,
    pub fullscreen_active: bool,
    pub room: Room,
    pub dev_sub: DevSection,
    pub drop_sub: DropSection,
    pub control_sub: ControlSection,
    pub tab: WidgetTab,
    pub tick: u64,

    // Hardware OSD, Toasts, Dev Ports & DND
    pub osd: Option<HardwareOsd>,
    pub toast: Option<Toast>,
    pub dev_ports: Vec<DevPortEntry>,
    pub port_banner: Option<PortBanner>,
    pub download_banner: Option<DownloadBanner>,
    pub confirm_kill_pid: Option<(u32, u16)>,
    pub dnd: bool,

    // Drop Shelf Pro & Local Clipboard History
    pub shelf_items: Vec<ShelfItem>,
    pub shelf_thumb_cache: Option<ImageCache>,
    pub drag_hovering: bool,
    pub dragging_out_idx: Option<usize>,
    pub qr_drop: Option<QrDropSession>,
    pub clipboard_items: Vec<ClipboardEntry>,
    pub next_clip_id: u64,

    // AI Coding Agent Companion (Stage 3 Multi-Session Command Center)
    pub sessions: Vec<AgentSession>,
    pub selected_session: usize,
    pub hook_statuses: Vec<AgentHookStatus>,
    pub show_hooks_drawer: bool,
    pub hook_notice: Option<String>,
    pub agent_name: String,
    pub activity: AgentActivity,
    pub current_detail: String,
    pub recent_logs: VecDeque<AgentLogEntry>,
    pub pending_permission: Option<PermissionPrompt>,
    pub next_permission_id: u64,

    // Media + Synced Lyrics + System + Timer + Scratchpad
    pub media: MediaState,
    pub lyrics: LyricsTrack,
    pub system: SystemState,
    pub timer: TimerState,
    pub focus_task_edit: TextEdit,
    pub scratchpad_edit: TextEdit,
    pub timer_completed_prompt: bool,

    // Platform handles
    pub overlay: Option<OverlayHandle<IslandState>>,
    pub media_cmd_tx: Option<Sender<MediaCommand>>,
    pub volume_cmd_tx: Option<Sender<VolumeCommand>>,
    pub open_settings_cb: Option<Arc<dyn Fn() + Send + Sync>>,
}

#[derive(Clone, Copy, Debug)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
    SeekSeconds(f64),
}

#[derive(Clone, Copy, Debug)]
pub enum VolumeCommand {
    Step(i8),
    SetPercent(u8),
    #[allow(dead_code)]
    ToggleMute,
    ToggleMicMute,
}

impl Default for IslandState {
    fn default() -> Self {
        Self::from_config(AppConfig::default(), false)
    }
}

impl IslandState {
    pub fn from_config(cfg: AppConfig, persist_config: bool) -> Self {
        let mut recent_logs = VecDeque::new();
        recent_logs.push_back(AgentLogEntry {
            agent: "Claude Code".into(),
            tool: "Hook Ready".into(),
            detail: "Listening on http://127.0.0.1:47291".into(),
            activity: AgentActivity::Idle,
        });
        Self {
            form_factor: cfg.form_factor,
            edge_align: cfg.edge_align,
            monitor_policy: cfg.monitor_policy,
            theme: cfg.theme,
            ambient_rim_glow: cfg.ambient_rim_glow,
            auto_hide_fullscreen: cfg.auto_hide_fullscreen,
            fullscreen_behavior: cfg.fullscreen_behavior,
            show_hardware_osd: cfg.show_hardware_osd,
            show_mascot: cfg.show_mascot,
            show_lyrics_in_pill: cfg.show_lyrics_in_pill,
            show_weather: cfg.show_weather,
            sound_cues: cfg.sound_cues,
            auto_dnd_focus: cfg.auto_dnd_focus,
            persist_config,
            mode: IslandMode::Compact,
            hovered: false,
            scrub_hovered: false,
            pinned_open: false,
            fullscreen_hidden: false,
            fullscreen_active: false,
            room: Room::Now,
            dev_sub: DevSection::Agents,
            drop_sub: DropSection::Shelf,
            control_sub: ControlSection::Center,
            tab: WidgetTab::Agent,
            tick: 0,
            osd: None,
            toast: None,
            dev_ports: Vec::new(),
            port_banner: None,
            download_banner: None,
            confirm_kill_pid: None,
            dnd: false,
            shelf_items: Vec::new(),
            shelf_thumb_cache: None,
            drag_hovering: false,
            dragging_out_idx: None,
            qr_drop: None,
            clipboard_items: Vec::new(),
            next_clip_id: 1,
            sessions: Vec::new(),
            selected_session: 0,
            hook_statuses: Vec::new(),
            show_hooks_drawer: false,
            hook_notice: None,
            agent_name: "Cove".into(),
            activity: AgentActivity::Idle,
            current_detail: "Ready · :47291".into(),
            recent_logs,
            pending_permission: None,
            next_permission_id: 1,
            media: MediaState {
                title: "No media playing".into(),
                artist: "Windows SMTC".into(),
                source_app: "Media".into(),
                playing: false,
                available: false,
                position_secs: 0.0,
                duration_secs: 0.0,
                artwork: None,
                accent_color: None,
            },
            lyrics: LyricsTrack::default(),
            system: SystemState::default(),
            timer: TimerState::default(),
            focus_task_edit: {
                let mut te = TextEdit::default();
                if persist_config {
                    te.text = ScratchpadData::load().focus_task;
                }
                te
            },
            scratchpad_edit: {
                let mut te = TextEdit::default();
                if persist_config {
                    te.text = ScratchpadData::load().note;
                }
                te
            },
            timer_completed_prompt: false,
            overlay: None,
            media_cmd_tx: None,
            volume_cmd_tx: None,
            open_settings_cb: None,
        }
    }

    pub fn to_config(&self) -> AppConfig {
        AppConfig {
            form_factor: self.form_factor,
            edge_align: self.edge_align,
            monitor_policy: self.monitor_policy,
            theme: self.theme,
            ambient_rim_glow: self.ambient_rim_glow,
            auto_hide_fullscreen: self.auto_hide_fullscreen,
            fullscreen_behavior: self.fullscreen_behavior,
            show_hardware_osd: self.show_hardware_osd,
            show_mascot: self.show_mascot,
            show_lyrics_in_pill: self.show_lyrics_in_pill,
            show_weather: self.show_weather,
            sound_cues: self.sound_cues,
            auto_dnd_focus: self.auto_dnd_focus,
        }
    }

    pub fn apply_config(&mut self, cfg: AppConfig) {
        self.form_factor = cfg.form_factor;
        self.edge_align = cfg.edge_align;
        self.monitor_policy = cfg.monitor_policy;
        self.theme = cfg.theme;
        self.ambient_rim_glow = cfg.ambient_rim_glow;
        self.auto_hide_fullscreen = cfg.auto_hide_fullscreen;
        self.fullscreen_behavior = cfg.fullscreen_behavior;
        self.show_hardware_osd = cfg.show_hardware_osd;
        self.show_mascot = cfg.show_mascot;
        self.show_lyrics_in_pill = cfg.show_lyrics_in_pill;
        self.show_weather = cfg.show_weather;
        self.sound_cues = cfg.sound_cues;
        self.auto_dnd_focus = cfg.auto_dnd_focus;
        self.apply_edge_alignment();
    }

    pub fn open_room(&mut self, room: Room) {
        self.room = room;
        self.tab = match room {
            Room::Now => WidgetTab::Media,
            Room::Dev => match self.dev_sub {
                DevSection::Agents => WidgetTab::Agent,
                DevSection::Ports => WidgetTab::Ports,
            },
            Room::Drop => match self.drop_sub {
                DropSection::Shelf => WidgetTab::Shelf,
                DropSection::Clip => WidgetTab::Clip,
            },
            Room::Control => match self.control_sub {
                ControlSection::Center => WidgetTab::System,
                ControlSection::Focus => WidgetTab::Timer,
            },
        };
    }

    pub fn open_dev_sub(&mut self, sub: DevSection) {
        self.room = Room::Dev;
        self.dev_sub = sub;
        self.tab = match sub {
            DevSection::Agents => WidgetTab::Agent,
            DevSection::Ports => WidgetTab::Ports,
        };
    }

    pub fn open_drop_sub(&mut self, sub: DropSection) {
        self.room = Room::Drop;
        self.drop_sub = sub;
        self.tab = match sub {
            DropSection::Shelf => WidgetTab::Shelf,
            DropSection::Clip => WidgetTab::Clip,
        };
    }

    pub fn open_control_sub(&mut self, sub: ControlSection) {
        self.room = Room::Control;
        self.control_sub = sub;
        self.tab = match sub {
            ControlSection::Center => WidgetTab::System,
            ControlSection::Focus => WidgetTab::Timer,
        };
    }

    pub fn cycle_edge_align(&mut self) {
        self.edge_align = self.edge_align.next();
        self.apply_edge_alignment();
        self.save_config();
    }

    pub fn apply_edge_alignment(&self) {
        if let Some(overlay) = &self.overlay {
            overlay.set_placement(Some(rune::OverlayPlacement::Edge {
                edge: rune::ScreenEdge::Top,
                margin: 0.0,
                align: self.edge_align.to_rune(),
                inset: 0.0,
            }));
        }
    }

    pub fn set_brightness(&mut self, percent: u8) {
        let clamped = percent.min(100);
        self.system.brightness_percent = clamped;
        self.trigger_osd(HardwareOsdKind::Brightness { percent: clamped });
        crate::win::control::set_brightness_async(clamped);
    }

    pub fn set_power_profile(&mut self, profile: PowerProfile) {
        self.system.power_profile = profile;
        crate::win::control::set_power_profile_async(profile);
        self.toast = Some(Toast {
            title: format!("Power: {}", profile.label()),
            body: "Windows power scheme updated".into(),
            expires_at: Instant::now() + Duration::from_secs(2),
        });
    }

    pub fn toggle_night_light(&mut self) {
        self.system.night_light = !self.system.night_light;
        crate::win::control::open_night_light_settings();
    }

    pub fn save_config(&self) {
        if self.persist_config {
            self.to_config().save();
        }
    }

    pub fn save_scratchpad(&self) {
        if self.persist_config {
            ScratchpadData {
                focus_task: self.focus_task_edit.text.clone(),
                note: self.scratchpad_edit.text.clone(),
            }
            .save();
        }
    }

    /// Toggles between Docked Top-Edge Notch and Floating Dynamic Pill.
    pub fn toggle_form_factor(&mut self) {
        self.form_factor = self.form_factor.toggled();
        self.save_config();
    }

    /// Cycles visual surface theme (`OLED` -> `Glass` -> `Midnight`).
    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        self.save_config();
    }

    /// Toggles between Follow Active Monitor (`UnderPointer`) and Primary Monitor (`Primary`).
    pub fn toggle_monitor_policy(&mut self) {
        self.monitor_policy = self.monitor_policy.toggled();
        if let Some(overlay) = &self.overlay {
            match self.monitor_policy {
                MonitorPolicy::FollowActive => {
                    overlay.set_display(DisplayTarget::UnderPointer);
                    overlay.set_follow_pointer(true);
                }
                MonitorPolicy::PrimaryOnly => {
                    overlay.set_follow_pointer(false);
                    overlay.set_display(DisplayTarget::Primary);
                }
            }
        }
        self.save_config();
    }

    /// Triggers a sleek temporary Hardware OSD inside the compact pill.
    pub fn trigger_osd(&mut self, kind: HardwareOsdKind) {
        if !self.show_hardware_osd {
            return;
        }
        self.osd = Some(HardwareOsd {
            kind,
            expires_at: Instant::now() + Duration::from_millis(1650),
        });
    }

    /// Returns whether a Hardware OSD should currently be displayed in the compact/peek notch.
    pub fn active_osd(&self) -> Option<&HardwareOsd> {
        self.osd.as_ref().filter(|_| {
            self.pending_permission.is_none()
                && matches!(self.mode, IslandMode::Compact | IslandMode::Peek)
        })
    }

    pub fn dnd_effective(&self) -> bool {
        self.dnd || (self.auto_dnd_focus && self.timer.running)
    }

    pub fn toggle_dnd(&mut self) {
        self.dnd = !self.dnd;
        let state = if self.dnd { "On" } else { "Off" };
        self.toast = Some(Toast {
            title: format!("Do Not Disturb: {state}"),
            body: if self.dnd {
                "Agent chimes & non-critical popups muted".into()
            } else {
                "Notifications & sound cues resumed".into()
            },
            expires_at: Instant::now() + Duration::from_secs(2),
        });
    }

    pub fn active_port_banner(&self) -> Option<&PortBanner> {
        if self.dnd_effective() || self.pending_permission.is_some() || self.active_osd().is_some() {
            return None;
        }
        if matches!(self.mode, IslandMode::Compact | IslandMode::Peek) {
            self.port_banner
                .as_ref()
                .filter(|b| Instant::now() < b.expires_at)
        } else {
            None
        }
    }

    pub fn active_download_banner(&self) -> Option<&DownloadBanner> {
        if self.dnd_effective()
            || self.pending_permission.is_some()
            || self.active_osd().is_some()
            || self.active_port_banner().is_some()
        {
            return None;
        }
        if matches!(self.mode, IslandMode::Compact | IslandMode::Peek) {
            self.download_banner
                .as_ref()
                .filter(|b| Instant::now() < b.expires_at)
        } else {
            None
        }
    }

    pub fn push_captured_screenshot(&mut self, path: PathBuf) {
        self.add_dropped_files(std::slice::from_ref(&path));
        if self.dnd_effective() {
            self.mode = IslandMode::Compact;
        } else {
            self.toast = Some(Toast {
                title: "Screenshot → Shelf".into(),
                body: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                expires_at: Instant::now() + Duration::from_secs(3),
            });
        }
        let id = self.next_clip_id;
        self.next_clip_id += 1;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "screenshot.png".into());
        self.clipboard_items.insert(
            0,
            ClipboardEntry {
                id,
                text: path.to_string_lossy().into_owned(),
                preview: format!("[Image] {name}"),
                swatch: None,
                image_path: Some(path),
                pinned: false,
            },
        );
        self.clipboard_items.sort_by_key(|c| !c.pinned);
        self.clipboard_items.truncate(12);
    }

    pub fn open_localhost_port(&mut self, port: u16) {
        crate::win::ports::open_port_in_browser(port);
        self.port_banner = None;
    }

    pub fn request_kill_port(&mut self, pid: u32, port: u16) {
        // Check if either the compact banner or the Ports tab is already armed for this (pid, port)
        let banner_armed = self
            .port_banner
            .as_ref()
            .is_some_and(|b| b.pid == pid && b.port == port && b.confirm_kill);
        let tab_armed = self.confirm_kill_pid == Some((pid, port));

        if !banner_armed && !tab_armed {
            self.confirm_kill_pid = Some((pid, port));
            if let Some(b) = &mut self.port_banner
                && b.pid == pid
                && b.port == port
            {
                b.confirm_kill = true;
                b.expires_at = Instant::now() + Duration::from_secs(6);
            }
            return;
        }

        self.confirm_kill_pid = None;
        match crate::win::ports::kill_dev_process(pid) {
            Ok(()) => {
                self.dev_ports.retain(|e| e.pid != pid);
                self.port_banner = None;
                self.toast = Some(Toast {
                    title: format!("Stopped :{port}"),
                    body: format!("PID {pid} terminated"),
                    expires_at: Instant::now() + Duration::from_secs(3),
                });
            }
            Err(err) => {
                self.port_banner = None;
                self.toast = Some(Toast {
                    title: "Kill blocked".into(),
                    body: err,
                    expires_at: Instant::now() + Duration::from_secs(3),
                });
            }
        }
    }

    pub fn on_hover_changed(&mut self, inside: bool) {
        self.hovered = inside;
        if self.pending_permission.is_some() || self.drag_hovering {
            return;
        }
        if inside {
            if self.mode == IslandMode::Compact {
                self.mode = IslandMode::Peek;
            }
        } else {
            self.save_scratchpad();
            match self.mode {
                IslandMode::Peek | IslandMode::QuickMenu => {
                    self.mode = IslandMode::Compact;
                }
                IslandMode::Expanded if !self.pinned_open => {
                    self.mode = IslandMode::Compact;
                }
                _ => {}
            }
        }
    }

    pub fn on_file_drag_hover(&mut self, inside: bool) {
        self.drag_hovering = inside;
        if inside {
            self.open_drop_sub(DropSection::Shelf);
            self.mode = IslandMode::Expanded;
        }
    }

    pub fn add_dropped_files(&mut self, paths: &[PathBuf]) {
        self.drag_hovering = false;
        if self.shelf_thumb_cache.is_none()
            && let Some(ov) = &self.overlay
        {
            let wake_ov = ov.clone();
            self.shelf_thumb_cache = Some(ImageCache::new(Arc::new(move || {
                wake_ov.update(|_, _| {});
            })));
        }

        for path in paths {
            if !self.shelf_items.iter().any(|item| &item.path == path) {
                let mut item = ShelfItem::from_path(path.clone(), None);
                if item.is_image_ext()
                    && let Some(cache) = &self.shelf_thumb_cache
                {
                    item.thumb = Some(cache.file(path, 48.0, 2.0));
                }
                self.shelf_items.insert(0, item);
            }
        }
        self.shelf_items.truncate(8);
        self.open_drop_sub(DropSection::Shelf);
        self.mode = IslandMode::Expanded;
    }

    pub fn remove_shelf_item(&mut self, idx: usize) {
        if idx < self.shelf_items.len() {
            self.shelf_items.remove(idx);
        }
    }

    pub fn toggle_qr_drop(&mut self) {
        if let Some(existing) = self.qr_drop.take() {
            existing.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        let files: Vec<PathBuf> = self.shelf_items.iter().take(3).map(|i| i.path.clone()).collect();
        let text = if files.is_empty() {
            self.clipboard_items
                .first()
                .filter(|c| c.image_path.is_none())
                .map(|c| c.text.clone())
        } else {
            None
        };
        match crate::qr_drop::start_session(files, text, self.overlay.clone()) {
            Ok(sess) => {
                self.qr_drop = Some(sess);
                self.pinned_open = true;
            }
            Err(err) => {
                self.toast = Some(Toast {
                    title: "QR Drop Error".into(),
                    body: err,
                    expires_at: Instant::now() + Duration::from_secs(3),
                });
            }
        }
    }

    pub fn toggle_lyrics_in_pill(&mut self) {
        self.show_lyrics_in_pill = !self.show_lyrics_in_pill;
        self.save_config();
    }

    pub fn push_clipboard_text(&mut self, text: String) {
        let preview = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(80)
            .collect::<String>();
        if preview.is_empty() {
            return;
        }
        if let Some(existing) = self.clipboard_items.iter().position(|c| c.text == text) {
            let item = self.clipboard_items.remove(existing);
            self.clipboard_items.insert(0, item);
        } else {
            let id = self.next_clip_id;
            self.next_clip_id += 1;
            let swatch = crate::win::capture::parse_hex_color(&text);
            self.clipboard_items.insert(
                0,
                ClipboardEntry {
                    id,
                    text,
                    preview,
                    swatch,
                    image_path: None,
                    pinned: false,
                },
            );
        }
        // Keep pinned items first, cap total history at 12.
        self.clipboard_items.sort_by_key(|c| !c.pinned);
        self.clipboard_items.truncate(12);
    }

    pub fn toggle_pin_clip(&mut self, id: u64) {
        if let Some(entry) = self.clipboard_items.iter_mut().find(|c| c.id == id) {
            entry.pinned = !entry.pinned;
        }
        self.clipboard_items.sort_by_key(|c| !c.pinned);
    }

    pub fn delete_clip(&mut self, id: u64) {
        self.clipboard_items.retain(|c| c.id != id);
    }

    pub fn clear_unpinned_clips(&mut self) {
        self.clipboard_items.retain(|c| c.pinned);
    }

    /// Updates or creates an active AI agent session and refreshes top-level summary state.
    pub fn push_session_event(
        &mut self,
        session_id: String,
        agent: String,
        repo: String,
        pid: Option<u32>,
        tool: String,
        detail: String,
        activity: AgentActivity,
    ) {
        let now = Instant::now();
        let entry = AgentLogEntry {
            agent: agent.clone(),
            tool: tool.clone(),
            detail: detail.clone(),
            activity,
        };

        self.agent_name = agent.clone();
        self.activity = activity;
        self.current_detail = if detail.is_empty() {
            tool.clone()
        } else {
            detail.clone()
        };
        self.recent_logs.push_front(entry.clone());
        while self.recent_logs.len() > 6 {
            self.recent_logs.pop_back();
        }

        let bump_turn = activity != AgentActivity::Idle
            && (activity.is_busy() || activity == AgentActivity::Done);

        let (summary_toast, session_pid_for_sound) =
            if let Some(pos) = self.sessions.iter().position(|s| s.id == session_id) {
                let sess = &mut self.sessions[pos];
                sess.agent = agent;
                if !repo.is_empty() {
                    sess.repo = repo;
                }
                if pid.is_some() {
                    sess.pid = pid;
                }
                if bump_turn {
                    sess.turns = sess.turns.saturating_add(1);
                }
                sess.activity = activity;
                sess.current_tool = tool;
                sess.current_detail = detail;
                sess.last_updated = now;
                sess.logs.push_front(entry);
                while sess.logs.len() > 6 {
                    sess.logs.pop_back();
                }
                self.selected_session = pos;
                let toast = (activity == AgentActivity::Done).then(|| {
                    (
                        format!(
                            "{} finished · {}t · {}",
                            short_agent_label(&sess.agent),
                            sess.turns,
                            sess.elapsed_label()
                        ),
                        sess.repo.clone(),
                    )
                });
                (toast, sess.pid)
            } else {
                let mut logs = VecDeque::new();
                logs.push_front(entry);
                let repo_clean = if repo.is_empty() { "Workspace".into() } else { repo };
                let initial_turns = u32::from(bump_turn);
                let toast = (activity == AgentActivity::Done).then(|| {
                    (
                        format!(
                            "{} finished · {}t",
                            short_agent_label(&agent),
                            initial_turns
                        ),
                        repo_clean.clone(),
                    )
                });
                self.sessions.insert(
                    0,
                    AgentSession {
                        id: session_id,
                        agent,
                        repo: repo_clean,
                        pid,
                        activity,
                        current_tool: tool,
                        current_detail: detail,
                        turns: initial_turns,
                        started_at: now,
                        last_updated: now,
                        logs,
                    },
                );
                while self.sessions.len() > 5 {
                    self.sessions.pop();
                }
                self.selected_session = 0;
                (toast, pid)
            };

        if let Some((title, body)) = summary_toast
            && !self.dnd_effective()
        {
            self.toast = Some(Toast {
                title,
                body,
                expires_at: now + Duration::from_secs(4),
            });
        }

        let fg_focused = crate::win::focus::is_foreground_process(session_pid_for_sound);
        if self.sound_cues && !self.dnd_effective() && !fg_focused {
            match activity {
                AgentActivity::Done => crate::win::sound::play(crate::win::sound::SoundCue::AgentDone),
                AgentActivity::Error => crate::win::sound::play(crate::win::sound::SoundCue::AgentError),
                _ => {}
            }
        }

        if self.pending_permission.is_none()
            && self.mode == IslandMode::Compact
            && activity.is_busy()
            && !self.dnd_effective()
        {
            self.mode = IslandMode::Peek;
        }
    }

    pub fn active_session(&self) -> Option<&AgentSession> {
        self.sessions.get(self.selected_session).or_else(|| self.sessions.first())
    }

    pub fn focus_active_session(&mut self) {
        if let Some(sess) = self.active_session() {
            let ok = crate::win::focus::focus_session_window(sess.pid, &sess.repo);
            if !ok {
                self.hook_notice = Some(format!("Window not found for {}", sess.repo));
            } else {
                self.hook_notice = None;
            }
        }
    }

    pub fn refresh_hook_statuses(&mut self) {
        self.hook_statuses = hooks::detect_all_statuses();
    }

    pub fn toggle_hooks_drawer(&mut self) {
        self.show_hooks_drawer = !self.show_hooks_drawer;
    }

    pub fn toggle_agent_hook(&mut self, kind: AgentKind) {
        match hooks::toggle_hook(kind) {
            Ok(installed) => {
                self.refresh_hook_statuses();
                self.hook_notice = Some(if installed {
                    format!("{} hook installed", kind.display_name())
                } else {
                    format!("{} hook removed", kind.display_name())
                });
            }
            Err(err) => {
                self.hook_notice = Some(format!("{}: {err}", kind.label()));
            }
        }
    }

    pub fn push_permission(
        &mut self,
        agent: String,
        tool: String,
        command: String,
        reason: String,
        responder: Option<Sender<bool>>,
    ) {
        let sid = format!("local:{agent}");
        self.push_permission_for_session(sid, agent, "Workspace".into(), None, tool, command, reason, responder);
    }

    pub fn push_permission_for_session(
        &mut self,
        session_id: String,
        agent: String,
        repo: String,
        pid: Option<u32>,
        tool: String,
        command: String,
        reason: String,
        responder: Option<Sender<bool>>,
    ) {
        let id = self.next_permission_id;
        self.next_permission_id += 1;
        self.push_session_event(
            session_id.clone(),
            agent.clone(),
            repo.clone(),
            pid,
            tool.clone(),
            command.clone(),
            AgentActivity::WaitingApproval,
        );
        self.pending_permission = Some(PermissionPrompt {
            id,
            session_id,
            agent,
            repo,
            tool,
            command,
            reason,
            responder,
        });
        self.tab = WidgetTab::Agent;
        self.mode = IslandMode::Approval;
        if self.sound_cues
            && !self.dnd_effective()
            && !crate::win::focus::is_foreground_process(pid)
        {
            crate::win::sound::play(crate::win::sound::SoundCue::PermissionPrompt);
        }
    }

    pub fn resolve_permission(&mut self, allow: bool) {
        if let Some(prompt) = self.pending_permission.take() {
            if let Some(tx) = prompt.responder {
                let _ = tx.send(allow);
            }
            let status = if allow { "Approved" } else { "Denied" };
            let next_act = if allow {
                AgentActivity::Running
            } else {
                AgentActivity::Idle
            };
            self.push_session_event(
                prompt.session_id,
                prompt.agent,
                prompt.repo,
                None,
                format!("{status}: {}", prompt.tool),
                prompt.command,
                next_act,
            );
            self.mode = if self.hovered && self.pinned_open {
                IslandMode::Expanded
            } else {
                IslandMode::Compact
            };
        }
    }

    pub fn toggle_expand(&mut self) {
        if self.pending_permission.is_some() {
            self.mode = IslandMode::Approval;
            return;
        }
        self.mode = match self.mode {
            IslandMode::Compact | IslandMode::Peek | IslandMode::QuickMenu => IslandMode::Expanded,
            IslandMode::Expanded | IslandMode::Approval => {
                self.pinned_open = false;
                self.save_scratchpad();
                IslandMode::Compact
            }
        };
    }

    pub fn toggle_quick_menu(&mut self) {
        if self.pending_permission.is_some() {
            return;
        }
        self.mode = match self.mode {
            IslandMode::QuickMenu => IslandMode::Compact,
            _ => IslandMode::QuickMenu,
        };
    }

    pub fn open_settings(&mut self) {
        self.mode = IslandMode::Compact;
        if let Some(cb) = &self.open_settings_cb {
            cb();
        }
    }

    pub fn send_media(&self, cmd: MediaCommand) {
        if let Some(tx) = &self.media_cmd_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn send_volume(&mut self, cmd: VolumeCommand) {
        match cmd {
            VolumeCommand::Step(delta) => {
                let next = (self.system.volume_percent as i16 + delta as i16).clamp(0, 100) as u8;
                self.system.volume_percent = next;
                if next > 0 {
                    self.system.muted = false;
                }
                self.trigger_osd(HardwareOsdKind::Volume {
                    percent: self.system.volume_percent,
                    muted: self.system.muted,
                });
            }
            VolumeCommand::SetPercent(pct) => {
                let next = pct.min(100);
                self.system.volume_percent = next;
                self.system.muted = next == 0;
                self.trigger_osd(HardwareOsdKind::Volume {
                    percent: self.system.volume_percent,
                    muted: self.system.muted,
                });
            }
            VolumeCommand::ToggleMute => {
                self.system.muted = !self.system.muted;
                self.trigger_osd(HardwareOsdKind::Volume {
                    percent: self.system.volume_percent,
                    muted: self.system.muted,
                });
            }
            VolumeCommand::ToggleMicMute => {
                self.system.mic_muted = !self.system.mic_muted;
                self.trigger_osd(HardwareOsdKind::MicMute {
                    muted: self.system.mic_muted,
                });
            }
        }
        if let Some(tx) = &self.volume_cmd_tx {
            let _ = tx.send(cmd);
        }
    }
}

pub fn short_agent_label(name: &str) -> &str {
    if name.contains("Claude") {
        "Claude"
    } else if name.contains("OpenCode") {
        "OpenCode"
    } else if name.contains("Codex") {
        "Codex"
    } else if name.contains("Antigravity") {
        "Agy"
    } else {
        name
    }
}
