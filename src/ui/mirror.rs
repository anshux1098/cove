use std::sync::atomic::Ordering;

use rune::{Color, Cx, El, SurfaceFit, col, el, icon, row, spacer, text};

use crate::theme::{self, CARD_BG, CHIP_BG, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};
use crate::win::camera::MirrorWorker;

/// Standalone `--mirror-window` Pre-Call Webcam & Mic Check state (0 MB when closed).
pub struct MirrorState {
    pub worker: Option<MirrorWorker>,
}

impl Default for MirrorState {
    fn default() -> Self {
        Self { worker: None }
    }
}

impl MirrorState {
    pub fn load_live() -> Self {
        Self {
            worker: Some(MirrorWorker::start()),
        }
    }
}

pub fn view(s: &MirrorState, _cx: &mut Cx<MirrorState>) -> El {
    let bg = theme::srgb(12, 13, 18, 1.0);
    let mirrored = s
        .worker
        .as_ref()
        .is_some_and(|w| w.mirrored.load(Ordering::Relaxed));
    let has_frame = s
        .worker
        .as_ref()
        .is_some_and(|w| w.has_frame.load(Ordering::Relaxed));
    let mic_pm = s
        .worker
        .as_ref()
        .map(|w| w.mic_level_permille.load(Ordering::Relaxed))
        .unwrap_or(0);
    let (badge_label, badge_color, empty_title) = match &s.worker {
        None => (
            "Standby",
            TEXT_MUTED,
            "Camera preview inactive".to_owned(),
        ),
        Some(w) if has_frame => {
            let st = w
                .status
                .lock()
                .ok()
                .map(|g| g.clone())
                .unwrap_or_else(|| "Live".into());
            ("Live", theme::accent_emerald(), st)
        }
        Some(w) => {
            let st = w
                .status
                .lock()
                .ok()
                .map(|g| g.clone())
                .unwrap_or_else(|| "Starting camera...".into());
            ("Starting", theme::accent_amber(), st)
        }
    };

    let video_box = if let Some(w) = &s.worker
        && has_frame
    {
        el().w_full()
            .h(202.0)
            .radius(14.0)
            .clip_rounded(14.0)
            .border(1.0, theme::subtle_border())
            .pixels_fit(&w.pixels, SurfaceFit::Fit)
    } else {
        col()
            .w_full()
            .h(202.0)
            .radius(14.0)
            .fill(CARD_BG)
            .border(1.0, theme::subtle_border())
            .center()
            .gap(8.0)
            .child(
                el().size(48.0, 48.0)
                    .radius(24.0)
                    .fill(theme::accent_cyan().alpha(0.10))
                    .border(1.0, theme::accent_cyan().alpha(0.24))
                    .center()
                    .child(icon(&theme::ICON_CAMERA, 24.0).color(theme::accent_cyan())),
            )
            .child(
                text(empty_title)
                    .font(theme::font_title())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Close this window to release camera & mic immediately")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
    };

    let ratio = (mic_pm as f32 / 600.0).clamp(0.0, 1.0);
    let mic_pct = (ratio * 100.0).round() as u8;
    let mic_color = if s.worker.is_none() {
        TEXT_MUTED
    } else if ratio > 0.8 {
        theme::accent_rose()
    } else if ratio > 0.45 {
        theme::accent_amber()
    } else {
        theme::accent_emerald()
    };

    let bar_track_w = 104.0;
    let footer = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            row()
                .grow(1.0)
                .h(36.0)
                .px(11.0)
                .gap(8.0)
                .radius(12.0)
                .fill(CARD_BG)
                .border(1.0, theme::subtle_border())
                .items_center()
                .child(icon(&theme::ICON_MIC, 13.0).color(mic_color))
                .child(
                    text("Mic")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                )
                .child(
                    el().w(bar_track_w)
                        .h(6.0)
                        .radius(3.0)
                        .fill(CHIP_BG)
                        .clip_rounded(3.0)
                        .child(
                            el().w((bar_track_w * ratio).max(if ratio > 0.01 { 3.0 } else { 0.0 }))
                                .h_full()
                                .radius(3.0)
                                .fill(mic_color),
                        ),
                )
                .child(spacer())
                .child(
                    text(if s.worker.is_some() {
                        format!("{mic_pct}%")
                    } else {
                        "—".into()
                    })
                    .font(theme::font_mono())
                    .color(if s.worker.is_some() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }),
                ),
        )
        .child(
            el().key("mirror-flip-btn")
                .role("button")
                .label("Toggle horizontal mirror flip")
                .hit()
                .h(36.0)
                .px(13.0)
                .radius(12.0)
                .fill(if mirrored {
                    theme::accent_cyan().alpha(0.16)
                } else {
                    CHIP_BG
                })
                .hover_fill(if mirrored {
                    theme::accent_cyan().alpha(0.24)
                } else {
                    Color { r: 1.0, g: 1.0, b: 1.0, a: 0.12 }
                })
                .border(
                    1.0,
                    if mirrored {
                        theme::accent_cyan().alpha(0.45)
                    } else {
                        theme::subtle_border()
                    },
                )
                .center()
                .on_press(|s: &mut MirrorState| {
                    if let Some(w) = &s.worker {
                        let cur = w.mirrored.load(Ordering::Relaxed);
                        w.mirrored.store(!cur, Ordering::Relaxed);
                    }
                })
                .child(
                    text(if mirrored { "Mirrored" } else { "Normal" })
                        .font(theme::font_caption())
                        .color(if mirrored {
                            theme::accent_cyan()
                        } else {
                            TEXT_PRIMARY
                        }),
                ),
        );

    col()
        .w_full()
        .h_full()
        .padding(14.0)
        .gap(10.0)
        .fill(bg)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    row()
                        .gap(7.0)
                        .items_center()
                        .child(el().size(7.0, 7.0).radius(3.5).fill(badge_color))
                        .child(
                            text("Cove Pre-Call Mirror")
                                .font(theme::font_title())
                                .color(TEXT_PRIMARY),
                        ),
                )
                .child(spacer())
                .child(
                    el().h(20.0)
                        .px(8.0)
                        .radius(10.0)
                        .fill(badge_color.alpha(0.14))
                        .border(1.0, badge_color.alpha(0.30))
                        .center()
                        .child(
                            text(badge_label)
                                .font(theme::font_caption())
                                .color(badge_color),
                        ),
                ),
        )
        .child(video_box)
        .child(footer)
}
