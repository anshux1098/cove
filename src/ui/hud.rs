use rune::{Color, El, el, icon, row, spacer, text};

use crate::state::{HardwareOsd, HardwareOsdKind};
use crate::theme::{self, SurfaceTokens, TEXT_PRIMARY, TEXT_SECONDARY};

/// Sleek single-row Hardware OSD view replacing Windows' legacy volume/power/mic popups.
pub fn view(osd: &HardwareOsd, is_peek: bool, tok: &SurfaceTokens) -> El {
    match osd.kind {
        HardwareOsdKind::Volume { percent, muted } => {
            let color = if muted {
                theme::accent_rose()
            } else {
                tok.accent_primary
            };
            let glyph = if muted || percent == 0 {
                &theme::ICON_VOLUME_OFF
            } else {
                &theme::ICON_VOLUME
            };
            let track_w = if is_peek { 132.0 } else { 84.0 };
            let ratio = if muted { 0.0 } else { percent as f32 / 100.0 };

            row()
                .key("hud-volume")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(color.alpha(0.16))
                        .center()
                        .child(icon(glyph, 13.0).color(color)),
                )
                .child(
                    text(if muted { "Muted" } else { "Volume" })
                        .font(theme::font_body())
                        .color(TEXT_PRIMARY),
                )
                .child(spacer())
                .child(theme::metric_bar(track_w, 5.0, ratio, color, tok))
                .child(
                    el().w(34.0).items_end().child(
                        text(format!("{percent}%"))
                            .font(theme::font_mono())
                            .color(color),
                    ),
                )
        }
        HardwareOsdKind::Brightness { percent } => {
            let color = if tok.preset == crate::theme::ThemePreset::PureVoid {
                Color::WHITE.alpha(0.95)
            } else {
                theme::accent_amber()
            };
            let track_w = if is_peek { 132.0 } else { 84.0 };
            let ratio = percent as f32 / 100.0;

            row()
                .key("hud-brightness")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(color.alpha(0.16))
                        .center()
                        .child(icon(&theme::ICON_SUN, 13.0).color(color)),
                )
                .child(text("Brightness").font(theme::font_body()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(theme::metric_bar(track_w, 5.0, ratio, color, tok))
                .child(
                    el().w(34.0).items_end().child(
                        text(format!("{percent}%"))
                            .font(theme::font_mono())
                            .color(color),
                    ),
                )
        }
        HardwareOsdKind::CapsLock { enabled } => {
            let (color, state_label) = if enabled {
                (tok.accent_primary, "CAPS ON")
            } else {
                (TEXT_SECONDARY, "CAPS OFF")
            };

            row()
                .key("hud-capslock")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(color.alpha(0.16))
                        .center()
                        .child(icon(&theme::ICON_CAPSLOCK, 13.0).color(color)),
                )
                .child(text("Caps Lock").font(theme::font_body()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(
                    el()
                        .h(18.0)
                        .px(8.0)
                        .radius(9.0)
                        .fill(color.alpha(0.16))
                        .border(1.0, color.alpha(0.28))
                        .center()
                        .child(
                            text(state_label)
                                .font(theme::font_caption())
                                .color(color),
                        ),
                )
        }
        HardwareOsdKind::MicMute { muted } => {
            let (color, label, glyph) = if muted {
                (theme::accent_rose(), "Mic Muted", &theme::ICON_MIC_OFF)
            } else {
                (theme::accent_emerald(), "Mic Live", &theme::ICON_MIC)
            };

            row()
                .key("hud-mic")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(color.alpha(0.18))
                        .center()
                        .child(icon(glyph, 13.0).color(color)),
                )
                .child(text(label).font(theme::font_body()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(
                    el()
                        .h(18.0)
                        .px(8.0)
                        .radius(9.0)
                        .fill(color.alpha(0.16))
                        .border(1.0, color.alpha(0.28))
                        .center()
                        .child(
                            text(if muted { "OFF" } else { "ON" })
                                .font(theme::font_caption())
                                .color(color),
                        ),
                )
        }
        HardwareOsdKind::Power { percent, charging } => {
            let color = if charging {
                theme::accent_emerald()
            } else if percent.is_some_and(|p| p <= 20) {
                theme::accent_rose()
            } else {
                tok.accent_primary
            };
            let title = if charging {
                "Charger Connected"
            } else {
                "On Battery"
            };
            let pct_label = percent.map(|p| format!("{p}%")).unwrap_or_else(|| "AC".into());

            let mut r = row()
                .key("hud-power")
                .w_full()
                .h_full()
                .px(12.0)
                .gap(8.0)
                .items_center()
                .child(
                    el()
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(color.alpha(0.16))
                        .center()
                        .child(icon(&theme::ICON_BOLT, 13.0).color(color)),
                )
                .child(text(title).font(theme::font_body()).color(TEXT_PRIMARY))
                .child(spacer())
                .child(
                    text(pct_label)
                        .font(theme::font_mono())
                        .color(if charging { color } else { Color::WHITE.alpha(0.85) }),
                );
            if charging {
                r = r.child(
                    text("Charging")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                );
            }
            r
        }
    }
}
