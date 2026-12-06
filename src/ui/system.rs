use rune::{El, col, el, icon, row, spacer, text};

use crate::state::{FormFactor, IslandState, VolumeCommand};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// System HUD widget — live Windows battery, memory, mic mute, clock, and master volume controls.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let bat_text = match s.system.battery_percent {
        Some(pct) if s.system.charging => format!("{pct}% ⚡"),
        Some(pct) => format!("{pct}%"),
        None => "AC".into(),
    };
    let bat_color = match s.system.battery_percent {
        Some(p) if p <= 20 => theme::accent_rose(),
        _ if s.system.charging => theme::accent_emerald(),
        _ => tok.accent_primary,
    };

    let mic_color = if s.system.mic_muted {
        theme::accent_rose()
    } else {
        theme::accent_emerald()
    };

    let mut mic_card = el()
        .key("sys-mic-toggle")
        .role("button")
        .label("Toggle microphone mute")
        .hit()
        .grow(1.0)
        .padding(if tok.cardless { 7.0 } else { 9.0 })
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(if s.system.mic_muted {
            theme::accent_rose().alpha(0.16)
        } else {
            tok.card
        })
        .hover_fill(tok.card_hover)
        .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::ToggleMicMute))
        .child(
            col()
                .gap(3.0)
                .child(text("Mic").font(theme::font_caption()).color(TEXT_SECONDARY))
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .child(
                            icon(
                                if s.system.mic_muted {
                                    &theme::ICON_MIC_OFF
                                } else {
                                    &theme::ICON_MIC
                                },
                                13.0,
                            )
                            .color(mic_color),
                        )
                        .child(
                            text(if s.system.mic_muted { "Muted" } else { "Live" })
                                .font(theme::font_title())
                                .color(mic_color),
                        ),
                ),
        );

    if s.system.mic_muted {
        mic_card = mic_card.border(1.0, theme::accent_rose().alpha(0.35));
    } else if !tok.cardless {
        mic_card = mic_card.border(1.0, tok.card_border);
    }

    let stat_cards = row()
        .w_full()
        .gap(7.0)
        .child(stat_card("Battery", bat_text, bat_color, &tok))
        .child(stat_card(
            "Memory",
            format!("{}%", s.system.memory_percent),
            theme::accent_violet(),
            &tok,
        ))
        .child(mic_card)
        .child(stat_card("Time", s.system.clock.clone(), TEXT_PRIMARY, &tok));

    let vol_pct = if s.system.muted { 0 } else { s.system.volume_percent };
    const TRACK_W: f32 = 278.0;
    let ratio = vol_pct as f32 / 100.0;

    let mut volume_card = row()
        .w_full()
        .padding(if tok.cardless { 6.0 } else { 9.0 })
        .gap(10.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(tok.card)
        .items_center()
        .child(
            el()
                .key("vol-mute")
                .role("button")
                .label("Toggle mute")
                .hit()
                .size(26.0, 26.0)
                .radius(13.0)
                .fill(if s.system.muted {
                    theme::accent_rose().alpha(0.22)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::ToggleMute))
                .child(
                    icon(&theme::ICON_VOLUME, 13.0).color(if s.system.muted {
                        theme::accent_rose()
                    } else {
                        tok.accent_primary
                    }),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .child(
                            text(if s.system.muted { "Muted" } else { "Volume" })
                                .font(theme::font_caption())
                                .color(TEXT_SECONDARY),
                        )
                        .child(spacer())
                        .child(
                            text(format!("{vol_pct}%"))
                                .font(theme::font_mono())
                                .color(TEXT_PRIMARY),
                        ),
                )
                .child(theme::metric_bar(TRACK_W, 5.5, ratio, tok.accent_primary, &tok)),
        )
        .child(step_btn("vol-down", "−", -10, &tok))
        .child(step_btn("vol-up", "+", 10, &tok));

    if !tok.cardless {
        volume_card = volume_card.border(1.0, tok.card_border);
    }

    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(stat_cards)
        .child(volume_card)
        .child(spacer())
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text("System Controls · Local Audio & Power")
                        .font(theme::font_caption())
                        .color(TEXT_MUTED),
                )
                .child(spacer())
                .child(
                    el().key("sys-open-mirror")
                        .role("button")
                        .label("Open Pre-Call Webcam Mirror")
                        .hit()
                        .h(22.0)
                        .px(10.0)
                        .radius(11.0)
                        .fill(tok.accent_primary.alpha(0.18))
                        .hover_fill(tok.accent_primary.alpha(0.30))
                        .center()
                        .on_press(|s: &mut IslandState| {
                            s.pinned_open = false;
                            s.mode = crate::state::IslandMode::Compact;
                            crate::win::camera::open_mirror_window();
                        })
                        .child(
                            text("Pre-Call Mirror")
                                .font(theme::font_caption())
                                .color(tok.accent_primary),
                        ),
                ),
        )
}

fn stat_card(
    label: &'static str,
    value: String,
    color: rune::Color,
    tok: &theme::SurfaceTokens,
) -> El {
    let mut card = col()
        .grow(1.0)
        .padding(if tok.cardless { 7.0 } else { 9.0 })
        .gap(3.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(tok.card)
        .child(text(label).font(theme::font_caption()).color(TEXT_SECONDARY))
        .child(text(value).font(theme::font_title()).color(color));
    if !tok.cardless {
        card = card.border(1.0, tok.card_border);
    }
    card
}

fn step_btn(
    key: &'static str,
    glyph: &'static str,
    delta: i8,
    tok: &theme::SurfaceTokens,
) -> El {
    el()
        .key(key)
        .role("button")
        .label(key)
        .hit()
        .size(24.0, 24.0)
        .radius(12.0)
        .fill(tok.chip)
        .hover_fill(tok.chip_hover)
        .center()
        .on_press(move |s: &mut IslandState| s.send_volume(VolumeCommand::Step(delta)))
        .child(text(glyph).font(theme::font_title()).color(TEXT_PRIMARY))
}
