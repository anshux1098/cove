use rune::tok::motion;
use rune::{Color, El, el, row};

use crate::state::AgentActivity;
use crate::theme::{self, TEXT_PRIMARY};

/// Minimal expressive Cove mark — sleek optical lens capsule with twin glowing eyes:
/// - Idle: serene luminous capsule ovals (zero animation ticks when idle)
/// - Agent Active: tinted optical rim + subtle focus/scan gaze
/// - WaitingApproval: amber alert glance toward action controls
#[allow(dead_code)]
pub fn view(activity: AgentActivity, tick: u64, hovered: bool, size: f32) -> El {
    view_tinted(activity, tick, hovered, size, None)
}

pub fn view_tinted(
    activity: AgentActivity,
    tick: u64,
    hovered: bool,
    size: f32,
    media_accent: Option<Color>,
) -> El {
    let color = if activity == AgentActivity::Idle {
        media_accent.unwrap_or_else(|| theme::activity_color(activity))
    } else {
        theme::activity_color(activity)
    };
    let scale = size / 22.0;

    let blinking = activity != AgentActivity::WaitingApproval
        && (activity.is_busy() || media_accent.is_some())
        && (tick % 20 == 19);

    let (gaze_x, gaze_y) = match activity {
        AgentActivity::Reading => (((tick % 4) as f32 - 1.5) * 0.85 * scale, 0.0),
        AgentActivity::Thinking => (-0.9 * scale, -0.65 * scale),
        AgentActivity::Editing | AgentActivity::Running => (0.85 * scale, 0.1 * scale),
        AgentActivity::WaitingApproval => (0.0, 0.9 * scale),
        _ if hovered => (0.65 * scale, 0.0),
        _ => (0.0, 0.0),
    };

    let (eye_w, eye_h) = if blinking {
        (3.1 * scale, 1.1 * scale)
    } else if activity == AgentActivity::WaitingApproval {
        (3.2 * scale, 4.4 * scale)
    } else if activity == AgentActivity::Editing || activity == AgentActivity::Running {
        (2.8 * scale, 3.0 * scale)
    } else {
        (2.5 * scale, 4.0 * scale)
    };

    let eye_color = if activity == AgentActivity::Idle && media_accent.is_none() {
        TEXT_PRIMARY.alpha(0.94)
    } else {
        color
    };

    let rim_alpha = if activity.is_busy() || activity == AgentActivity::WaitingApproval {
        0.58 + 0.34 * (((tick as f32) * 0.65).sin() * 0.5 + 0.5)
    } else if media_accent.is_some() {
        0.62
    } else {
        0.22
    };

    let fill_alpha = if activity == AgentActivity::Idle && media_accent.is_none() {
        0.07
    } else {
        0.14
    };

    let eye = |id: &'static str| {
        el()
            .key(id)
            .size(eye_w, eye_h)
            .radius(eye_w * 0.5)
            .fill(eye_color)
            .offset(gaze_x, gaze_y)
            .motion(motion::SNAP)
    };

    row()
        .key("mascot-root")
        .size(size, 15.0 * scale)
        .radius(7.5 * scale)
        .fill(color.alpha(fill_alpha))
        .border(1.0 * scale, color.alpha(rim_alpha))
        .center()
        .gap(3.4 * scale)
        .motion(motion::SNAP)
        .child(eye("robo-eye-l"))
        .child(eye("robo-eye-r"))
}
