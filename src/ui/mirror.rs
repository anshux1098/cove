use std::sync::atomic::Ordering;

use rune::{Cx, El, SurfaceFit, col, el, icon, row, spacer, text};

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
        .unwrap_or(180);
    let status_text = s
        .worker
        .as_ref()
        .and_then(|w| w.status.lock().ok().map(|g| g.clone()))
        .unwrap_or_else(|| "Preview mode · Connect webcam".into());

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
            .gap(6.0)
            .child(icon(&theme::ICON_ROBO, 28.0).color(theme::accent_cyan()))
            .child(
                text(status_text.clone())
                    .font(theme::font_body())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Close this window to release 100% of camera & GPU memory")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
    };

    let ratio = (mic_pm as f32 / 600.0).clamp(0.0, 1.0);
    let mic_color = if ratio > 0.8 {
        theme::accent_rose()
    } else if ratio > 0.45 {
        theme::accent_amber()
    } else {
        theme::accent_emerald()
    };

    let footer = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            row()
                .grow(1.0)
                .h(34.0)
                .px(10.0)
                .gap(8.0)
                .radius(12.0)
                .fill(CARD_BG)
                .border(1.0, theme::subtle_border())
                .items_center()
                .child(icon(&theme::ICON_MIC, 13.0).color(mic_color))
                .child(text("Mic Level").font(theme::font_caption()).color(TEXT_SECONDARY))
                .child(
                    el().grow(1.0)
                        .h(6.0)
                        .radius(3.0)
                        .fill(CHIP_BG)
                        .clip_rounded(3.0)
                        .child(
                            el().w(140.0 * ratio)
                                .h_full()
                                .radius(3.0)
                                .fill(mic_color),
                        ),
                ),
        )
        .child(
            el().key("mirror-flip-btn")
                .role("button")
                .label("Toggle horizontal mirror flip")
                .hit()
                .h(34.0)
                .px(12.0)
                .radius(12.0)
                .fill(if mirrored {
                    theme::accent_cyan().alpha(0.18)
                } else {
                    CHIP_BG
                })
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
                        .color(if mirrored { theme::accent_cyan() } else { TEXT_PRIMARY }),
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
                        .gap(6.0)
                        .items_center()
                        .child(el().size(7.0, 7.0).radius(3.5).fill(if has_frame {
                            theme::accent_emerald()
                        } else {
                            theme::accent_amber()
                        }))
                        .child(
                            text("Pre-Call Check")
                                .font(theme::font_title())
                                .color(TEXT_PRIMARY),
                        ),
                )
                .child(spacer())
                .child(text(status_text).font(theme::font_caption()).color(TEXT_MUTED)),
        )
        .child(video_box)
        .child(footer)
}
