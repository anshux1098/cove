use rune::{Color, El, Phase, col, el, icon, row, spacer, text};

use crate::state::{
    ControlSection, FormFactor, IslandMode, IslandState, PowerProfile, VolumeCommand,
};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};
use crate::ui::timer;

/// Room 4 ("Control"): Apple-grade Control Center inside the notch + Focus & Scratchpad sub-view.
/// - Left: Two sculptural vertical drag-to-scrub capsule sliders (Brightness & Volume).
/// - Right: 2×2 tactile quick tiles (Mic, Night Light, Pre-Call Mirror, Focus Timer) + Power Plan bar.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let stats_text = match s.system.battery_percent {
        Some(bat) => format!(
            "CPU {}% · MEM {}% · {bat}%",
            s.system.cpu_percent, s.system.memory_percent
        ),
        None => format!(
            "CPU {}% · MEM {}%",
            s.system.cpu_percent, s.system.memory_percent
        ),
    };

    let sub_bar = row()
        .w_full()
        .h(22.0)
        .gap(6.0)
        .items_center()
        .child(sub_pill(
            "control-sub-center",
            "Control",
            s.control_sub == ControlSection::Center,
            ControlSection::Center,
            &tok,
        ))
        .child(sub_pill(
            "control-sub-focus",
            "Focus & Notes",
            s.control_sub == ControlSection::Focus,
            ControlSection::Focus,
            &tok,
        ))
        .child(spacer())
        .child(
            text(stats_text)
                .font(theme::font_mono())
                .color(TEXT_MUTED),
        );

    let content = match s.control_sub {
        ControlSection::Center => control_center_body(s, &tok),
        ControlSection::Focus => timer::view(s),
    };

    col()
        .key("room-control")
        .w_full()
        .h_full()
        .gap(6.0)
        .child(sub_bar)
        .child(el().w_full().grow(1.0).child(content))
}

fn control_center_body(s: &IslandState, tok: &theme::SurfaceTokens) -> El {
    const SLIDER_H: f32 = 114.0;
    const SLIDER_W: f32 = 52.0;

    let bright_pct = s.system.brightness_percent;
    let vol_pct = if s.system.muted {
        0
    } else {
        s.system.volume_percent
    };

    let bright_fill = if tok.preset == ThemePreset::PureVoid {
        Color::WHITE.alpha(0.92)
    } else {
        theme::accent_amber()
    };
    let vol_fill = if s.system.muted {
        theme::accent_rose()
    } else if tok.preset == ThemePreset::PureVoid {
        Color::WHITE.alpha(0.92)
    } else {
        tok.accent_primary
    };

    let sliders = row()
        .gap(8.0)
        .items_center()
        .child(vertical_capsule_slider(
            "control-brightness-slider",
            "Display Brightness",
            &theme::ICON_SUN,
            bright_pct,
            bright_fill,
            SLIDER_W,
            SLIDER_H,
            tok,
            |s, pct, commit| {
                s.system.brightness_percent = pct;
                if commit {
                    s.set_brightness(pct);
                }
            },
        ))
        .child(vertical_capsule_slider(
            "control-volume-slider",
            "System Volume",
            &theme::ICON_VOLUME,
            vol_pct,
            vol_fill,
            SLIDER_W,
            SLIDER_H,
            tok,
            |s, pct, commit| {
                s.system.volume_percent = pct;
                s.system.muted = pct == 0;
                if commit {
                    s.send_volume(VolumeCommand::SetPercent(pct));
                }
            },
        ));

    // 2×2 Quick Tiles
    let mic_muted = s.system.mic_muted;
    let mic_color = if mic_muted {
        theme::accent_rose()
    } else {
        theme::accent_emerald()
    };
    let mic_tile = quick_tile(
        "control-tile-mic",
        if mic_muted { "Mic Muted" } else { "Mic Live" },
        if mic_muted { "Muted" } else { "Active" },
        if mic_muted {
            &theme::ICON_MIC_OFF
        } else {
            &theme::ICON_MIC
        },
        mic_color,
        !mic_muted,
        tok,
        |s| s.send_volume(VolumeCommand::ToggleMicMute),
    );

    let night_on = s.system.night_light;
    let night_tile = quick_tile(
        "control-tile-night",
        "Night Light",
        if night_on { "Warm" } else { "Standard" },
        &theme::ICON_MOON,
        theme::accent_amber(),
        night_on,
        tok,
        |s| s.toggle_night_light(),
    );

    let mirror_tile = quick_tile(
        "control-tile-mirror",
        "Pre-Call",
        "Webcam check",
        &theme::ICON_CAMERA,
        tok.accent_primary,
        false,
        tok,
        |s| {
            s.mode = IslandMode::Compact;
            crate::win::camera::open_mirror_window();
        },
    );

    let focus_running = s.timer.running;
    let focus_tile = quick_tile(
        "control-tile-focus",
        &s.timer.formatted(),
        if focus_running { "Running" } else { "Focus & Notes" },
        &theme::ICON_TIMER,
        if focus_running {
            theme::accent_emerald()
        } else {
            tok.accent_primary
        },
        focus_running,
        tok,
        |s| s.open_control_sub(ControlSection::Focus),
    );

    // Bottom segmented Power Plan bar
    let mut power_bar = row()
        .key("control-power-bar")
        .w_full()
        .h(26.0)
        .padding(2.5)
        .gap(3.0)
        .radius(if tok.dot_matrix_bars { 7.0 } else { 11.0 })
        .fill(if tok.cardless {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
        } else {
            tok.card
        })
        .border(1.0, tok.card_border)
        .items_center();

    for profile in PowerProfile::ALL {
        let on = s.system.power_profile == profile;
        let active_col = match profile {
            PowerProfile::Saver => theme::accent_emerald(),
            PowerProfile::Balanced => tok.accent_primary,
            PowerProfile::Performance => theme::accent_amber(),
        };
        power_bar = power_bar.child(
            el().key(format!("power-{}", profile.label()))
                .role("button")
                .label(format!("Switch Windows power plan to {}", profile.label()))
                .hit()
                .grow(1.0)
                .h_full()
                .radius(if tok.dot_matrix_bars { 5.0 } else { 8.5 })
                .fill(if on {
                    active_col.alpha(0.22)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(tok.chip)
                .center()
                .on_press(move |s: &mut IslandState| s.set_power_profile(profile))
                .child(
                    text(profile.label())
                        .font(theme::font_caption())
                        .color(if on { active_col } else { TEXT_MUTED }),
                ),
        );
    }

    let right_grid = col()
        .grow(1.0)
        .h(SLIDER_H)
        .gap(6.0)
        .child(row().w_full().gap(6.0).child(mic_tile).child(night_tile))
        .child(row().w_full().gap(6.0).child(mirror_tile).child(focus_tile))
        .child(spacer())
        .child(power_bar);

    row()
        .key("control-center-bento")
        .w_full()
        .h_full()
        .gap(10.0)
        .items_center()
        .child(sliders)
        .child(right_grid)
}

#[allow(clippy::too_many_arguments)]
fn vertical_capsule_slider(
    key: &'static str,
    label: &'static str,
    glyph: &'static rune::Icon,
    percent: u8,
    fill_color: Color,
    w: f32,
    h: f32,
    tok: &theme::SurfaceTokens,
    on_change: impl Fn(&mut IslandState, u8, bool) + 'static,
) -> El {
    let radius = if tok.dot_matrix_bars { 9.0 } else { 16.0 };
    let ratio = (percent as f32 / 100.0).clamp(0.0, 1.0);
    let fill_h = (h * ratio).round();
    let empty_h = (h - fill_h).max(0.0);

    // Invert icon/label color only when the luminous white fill rises behind each element
    let icon_on_fill = ratio >= 0.24 && tok.preset == ThemePreset::PureVoid;
    let fg = if icon_on_fill {
        Color::BLACK
    } else {
        TEXT_PRIMARY
    };
    let pct_fg = if ratio >= 0.86 && tok.preset == ThemePreset::PureVoid {
        Color::BLACK.alpha(0.82)
    } else {
        TEXT_SECONDARY
    };

    let bg = if tok.cardless {
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.06 }
    } else {
        tok.card
    };

    // Base fill bar rising from bottom
    let meter = col()
        .w(w)
        .h(h)
        .child(el().w_full().h(empty_h))
        .child(el().w_full().h(fill_h).fill(fill_color));

    // Overlay icon + percentage centered near bottom
    let overlay = col()
        .w(w)
        .h(h)
        .py(9.0)
        .items_center()
        .child(
            text(format!("{percent}%"))
                .font(theme::font_mono())
                .color(pct_fg),
        )
        .child(spacer())
        .child(icon(glyph, 15.0).color(fg));

    el().key(key)
        .role("slider")
        .label(label)
        .hit()
        .size(w, h)
        .radius(radius)
        .clip_rounded(radius)
        .fill(bg)
        .border(1.0, tok.card_border)
        .on_drag(move |s: &mut IslandState, d, tx| {
            let frac = (1.0 - (d.y / h)).clamp(0.0, 1.0);
            let pct = (frac * 100.0).round() as u8;
            match d.phase {
                Phase::Down | Phase::Move => {
                    on_change(s, pct, false);
                    tx.instant();
                }
                Phase::Up if !d.cancelled() => {
                    on_change(s, pct, true);
                }
                _ => {}
            }
        })
        .child(
            col()
                .w(w)
                .h(h)
                .child(meter)
                .child(overlay.offset(0.0, -h)),
        )
}

#[allow(clippy::too_many_arguments)]
fn quick_tile(
    key: &'static str,
    title: &str,
    subtitle: &str,
    glyph: &'static rune::Icon,
    accent: Color,
    active: bool,
    tok: &theme::SurfaceTokens,
    on_press: impl Fn(&mut IslandState) + 'static,
) -> El {
    let bg = if active {
        accent.alpha(0.14)
    } else if tok.cardless {
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
    } else {
        tok.card
    };
    let border = if active {
        accent.alpha(0.32)
    } else {
        tok.card_border
    };

    row()
        .key(key)
        .role("button")
        .label(title.to_owned())
        .hit()
        .grow(1.0)
        .h(38.0)
        .px(9.0)
        .gap(8.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 12.0 })
        .fill(bg)
        .hover_fill(tok.card_hover)
        .border(1.0, border)
        .items_center()
        .on_press(on_press)
        .child(
            el().size(24.0, 24.0)
                .radius(12.0)
                .fill(accent.alpha(if active { 0.24 } else { 0.14 }))
                .center()
                .child(icon(glyph, 12.5).color(accent)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(
                    text(title.to_owned())
                        .font(theme::font_caption())
                        .color(TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(subtitle.to_owned())
                        .font(theme::font_caption())
                        .color(if active { accent } else { TEXT_MUTED })
                        .truncate(),
                ),
        )
}

fn sub_pill(
    key: &'static str,
    label: &str,
    active: bool,
    section: ControlSection,
    tok: &theme::SurfaceTokens,
) -> El {
    el().key(key)
        .role("button")
        .label(label.to_owned())
        .hit()
        .h(20.0)
        .px(9.0)
        .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
        .fill(if active {
            tok.accent_primary.alpha(0.18)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(tok.chip)
        .border(
            1.0,
            if active {
                tok.accent_primary.alpha(0.35)
            } else {
                tok.card_border
            },
        )
        .center()
        .on_press(move |s: &mut IslandState| s.open_control_sub(section))
        .child(
            text(label.to_owned())
                .font(theme::font_caption())
                .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
        )
}
