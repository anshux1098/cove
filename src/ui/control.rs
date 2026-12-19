use rune::{Color, El, Phase, col, el, icon, row, spacer, text};

use crate::state::{
    ControlSection, FormFactor, IslandMode, IslandState, PowerProfile, VolumeCommand,
};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};
use crate::ui::timer;

/// Room 4 ("Control"): Apple-grade Control Center inside the notch + Audio Mixer + Focus & Notes.
/// - `Control`: Brightness & Volume vertical capsules + Audio Output chip + Wi-Fi/BT/Mic/Night tiles + Mirror + Power Plan.
/// - `Audio`: 1-click Output Device switcher + live Per-App Volume mixer.
/// - `Focus & Notes`: Pomodoro timer, pinned Focus Task, and persistent Scratchpad.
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
        .gap(5.0)
        .items_center()
        .child(sub_pill(
            "control-sub-center",
            "Control",
            s.control_sub == ControlSection::Center,
            ControlSection::Center,
            &tok,
        ))
        .child(sub_pill(
            "control-sub-audio",
            "Audio",
            s.control_sub == ControlSection::Audio,
            ControlSection::Audio,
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
        ControlSection::Audio => audio_mixer_body(s, &tok),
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
    const SLIDER_H: f32 = 90.0;
    const SLIDER_W: f32 = 50.0;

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

    let output_btn = row()
        .key("control-output-chip")
        .role("button")
        .label("Switch audio output or adjust app volumes")
        .hit()
        .w(108.0)
        .h(26.0)
        .px(8.0)
        .gap(6.0)
        .radius(if tok.dot_matrix_bars { 7.0 } else { 11.0 })
        .fill(if tok.cardless {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.05 }
        } else {
            tok.card
        })
        .hover_fill(tok.card_hover)
        .border(1.0, tok.card_border)
        .items_center()
        .on_press(|s: &mut IslandState| s.open_control_sub(ControlSection::Audio))
        .child(icon(&theme::ICON_HEADPHONES, 12.0).color(tok.accent_primary))
        .child(
            el().grow(1.0).clip_rounded(0.0).child(
                text(s.system.audio_output_name.clone())
                    .font(theme::font_caption())
                    .color(TEXT_PRIMARY)
                    .truncate(),
            ),
        )
        .child(text("›").font(theme::font_caption()).color(TEXT_MUTED));

    let left_col = col()
        .w(108.0)
        .gap(6.0)
        .items_center()
        .child(
            row()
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
                    if s.system.muted || vol_pct == 0 {
                        &theme::ICON_VOLUME_OFF
                    } else {
                        &theme::ICON_VOLUME
                    },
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
                )),
        )
        .child(output_btn);

    // 2×2 Quick Tiles: Wi-Fi, Bluetooth, Mic, Night Light
    let wifi_state = s.system.wifi_on;
    let wifi_on = wifi_state.unwrap_or(false);
    let wifi_tile = quick_tile(
        "control-tile-wifi",
        "Wi-Fi",
        match wifi_state {
            Some(true) => "Connected",
            Some(false) => "Off",
            None => "Open Settings",
        },
        &theme::ICON_WIFI,
        tok.accent_primary,
        wifi_on,
        tok,
        |s| s.toggle_wifi(),
    );

    let bt_state = s.system.bluetooth_on;
    let bt_on = bt_state.unwrap_or(false);
    let bt_tile = quick_tile(
        "control-tile-bt",
        "Bluetooth",
        match bt_state {
            Some(true) => "Ready",
            Some(false) => "Off",
            None => "Open Settings",
        },
        &theme::ICON_BLUETOOTH,
        theme::accent_violet(),
        bt_on,
        tok,
        |s| s.toggle_bluetooth(),
    );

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

    let mirror_chip = row()
        .key("control-tile-mirror")
        .role("button")
        .label("Open Pre-Call Webcam Mirror")
        .hit()
        .h(26.0)
        .px(9.0)
        .gap(5.0)
        .radius(if tok.dot_matrix_bars { 7.0 } else { 11.0 })
        .fill(if tok.cardless {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.04 }
        } else {
            tok.card
        })
        .hover_fill(tok.card_hover)
        .border(1.0, tok.card_border)
        .items_center()
        .on_press(|s: &mut IslandState| {
            s.mode = IslandMode::Compact;
            crate::win::camera::open_mirror_window();
        })
        .child(icon(&theme::ICON_CAMERA, 12.0).color(tok.accent_primary))
        .child(text("Mirror").font(theme::font_caption()).color(TEXT_PRIMARY));

    // Bottom segmented Power Plan bar
    let mut power_bar = row()
        .key("control-power-bar")
        .grow(1.0)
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
        let label = match profile {
            PowerProfile::Performance => "Perf",
            other => other.label(),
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
                    text(label)
                        .font(theme::font_caption())
                        .color(if on { active_col } else { TEXT_MUTED }),
                ),
        );
    }

    let bottom_row = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(mirror_chip)
        .child(power_bar);

    let right_grid = col()
        .grow(1.0)
        .gap(6.0)
        .child(row().w_full().gap(6.0).child(wifi_tile).child(bt_tile))
        .child(row().w_full().gap(6.0).child(mic_tile).child(night_tile))
        .child(bottom_row);

    row()
        .key("control-center-bento")
        .w_full()
        .h_full()
        .gap(10.0)
        .items_center()
        .child(left_col)
        .child(right_grid)
}

fn audio_mixer_body(s: &IslandState, tok: &theme::SurfaceTokens) -> El {
    let mut outputs_col = col()
        .key("audio-outputs-list")
        .w(182.0)
        .h_full()
        .gap(5.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    text("Output Devices")
                        .font(theme::font_caption())
                        .color(TEXT_MUTED),
                )
                .child(spacer())
                .child(
                    el().key("audio-cycle-output")
                        .role("button")
                        .label("Cycle next audio output")
                        .hit()
                        .h(16.0)
                        .px(6.0)
                        .radius(8.0)
                        .fill(tok.chip)
                        .hover_fill(tok.chip_hover)
                        .center()
                        .on_press(|s: &mut IslandState| s.cycle_next_audio_output())
                        .child(text("Cycle").font(theme::font_caption()).color(tok.accent_primary)),
                ),
        );

    if s.audio_outputs.is_empty() {
        outputs_col = outputs_col.child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(5.0)
                .child(icon(&theme::ICON_HEADPHONES, 16.0).color(TEXT_MUTED))
                .child(
                    text("Default output")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                ),
        );
    } else {
        for (idx, dev) in s.audio_outputs.iter().take(3).enumerate() {
            let id = dev.id.clone();
            let short = crate::win::control::short_audio_name(&dev.name);
            let name_full = dev.name.clone();
            let is_def = dev.is_default;
            outputs_col = outputs_col.child(
                row()
                    .key(format!("audio-out-{idx}"))
                    .role("button")
                    .label(format!("Switch output to {name_full}"))
                    .hit()
                    .w_full()
                    .h(28.0)
                    .px(9.0)
                    .gap(7.0)
                    .radius(if tok.dot_matrix_bars { 7.0 } else { 10.0 })
                    .fill(if is_def {
                        tok.accent_primary.alpha(0.16)
                    } else if tok.cardless {
                        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
                    } else {
                        tok.card
                    })
                    .hover_fill(tok.card_hover)
                    .border(
                        1.0,
                        if is_def {
                            tok.accent_primary.alpha(0.40)
                        } else {
                            tok.card_border
                        },
                    )
                    .items_center()
                    .on_press(move |s: &mut IslandState| {
                        s.select_audio_output(id.clone(), short.clone())
                    })
                    .child(
                        el().size(6.0, 6.0)
                            .radius(3.0)
                            .fill(if is_def { tok.accent_primary } else { TEXT_MUTED }),
                    )
                    .child(
                        el().grow(1.0).clip_rounded(0.0).child(
                            text(dev.name.clone())
                                .font(theme::font_caption())
                                .color(if is_def { TEXT_PRIMARY } else { TEXT_SECONDARY })
                                .truncate(),
                        ),
                    ),
            );
        }
    }

    let mut mixer_col = col()
        .key("audio-app-mixer")
        .grow(1.0)
        .h_full()
        .gap(5.0)
        .child(
            text("App Volume")
                .font(theme::font_caption())
                .color(TEXT_MUTED),
        );

    if s.app_audio_sessions.is_empty() {
        mixer_col = mixer_col.child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(5.0)
                .child(icon(&theme::ICON_VOLUME, 16.0).color(TEXT_MUTED))
                .child(
                    text("No apps playing audio")
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                ),
        );
    } else {
        for (idx, app) in s.app_audio_sessions.iter().take(3).enumerate() {
            let exe_mute = app.exe_key.clone();
            let exe_drag = app.exe_key.clone();
            let color = if app.muted {
                theme::accent_rose()
            } else {
                tok.accent_primary
            };
            let ratio = if app.muted {
                0.0
            } else {
                app.volume_percent as f32 / 100.0
            };
            const BAR_W: f32 = 96.0;

            let app_label = if app.muted {
                "Muted".to_owned()
            } else {
                format!("{}%", app.volume_percent)
            };
            mixer_col = mixer_col.child(
                row()
                    .key(format!("app-audio-{idx}"))
                    .w_full()
                    .h(28.0)
                    .px(8.0)
                    .gap(7.0)
                    .radius(if tok.dot_matrix_bars { 7.0 } else { 10.0 })
                    .fill(if tok.cardless {
                        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
                    } else {
                        tok.card
                    })
                    .border(1.0, tok.card_border)
                    .items_center()
                    .child(
                        el().key(format!("app-mute-{idx}"))
                            .role("button")
                            .label(format!("Mute {}", app.name))
                            .hit()
                            .size(18.0, 18.0)
                            .radius(9.0)
                            .fill(color.alpha(0.16))
                            .hover_fill(color.alpha(0.28))
                            .center()
                            .on_press(move |s: &mut IslandState| s.toggle_app_audio_mute(&exe_mute))
                            .child(
                                icon(
                                    if app.muted {
                                        &theme::ICON_VOLUME_OFF
                                    } else {
                                        &theme::ICON_VOLUME
                                    },
                                    10.5,
                                )
                                .color(color),
                            ),
                    )
                    .child(
                        el().grow(1.0).clip_rounded(0.0).child(
                            text(app.name.clone())
                                .font(theme::font_caption())
                                .color(if app.muted { TEXT_SECONDARY } else { TEXT_PRIMARY })
                                .truncate(),
                        ),
                    )
                    .child(
                        el().key(format!("app-vol-slider-{idx}"))
                            .role("slider")
                            .label(format!("Volume for {}", app.name))
                            .hit()
                            .w(BAR_W)
                            .h(16.0)
                            .items_center()
                            .on_drag(move |s: &mut IslandState, d, tx| {
                                let pct = ((d.x / BAR_W).clamp(0.0, 1.0) * 100.0).round() as u8;
                                match d.phase {
                                    Phase::Down | Phase::Move => {
                                        s.set_app_audio_volume(&exe_drag, pct);
                                        tx.instant();
                                    }
                                    Phase::Up => {
                                        if !d.cancelled() {
                                            s.set_app_audio_volume(&exe_drag, pct);
                                        }
                                    }
                                }
                            })
                            .child(theme::metric_bar(BAR_W, 5.0, ratio, color, tok)),
                    )
                    .child(
                        el().w(38.0).items_end().child(
                            text(app_label)
                                .font(if app.muted {
                                    theme::font_caption()
                                } else {
                                    theme::font_mono()
                                })
                                .color(color),
                        ),
                    ),
            );
        }
    }

    row()
        .key("control-audio-bento")
        .w_full()
        .h_full()
        .gap(10.0)
        .items_center()
        .child(outputs_col)
        .child(el().w(1.0).h(106.0).fill(theme::scale_alpha(tok.divider, 0.90)))
        .child(mixer_col)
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
    let radius = if tok.dot_matrix_bars { 9.0 } else { 15.0 };
    let ratio = (percent as f32 / 100.0).clamp(0.0, 1.0);
    let fill_h = (h * ratio).round();
    let empty_h = (h - fill_h).max(0.0);

    let icon_on_fill = ratio >= 0.16;
    let pct_on_fill = ratio >= 0.34;
    let ink_on_fill = theme::on_fill_ink(fill_color);
    let fg = if icon_on_fill {
        ink_on_fill
    } else {
        TEXT_PRIMARY
    };
    let pct_fg = if pct_on_fill {
        theme::scale_alpha(ink_on_fill, 0.90)
    } else {
        TEXT_PRIMARY.alpha(0.88)
    };

    let bg = if tok.cardless {
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.06 }
    } else {
        tok.card
    };
    let border_col = if tok.cardless {
        Color { r: 1.0, g: 1.0, b: 1.0, a: 0.10 }
    } else {
        tok.card_border
    };

    let meter = col()
        .w(w)
        .h(h)
        .child(el().w_full().h(empty_h))
        .child(el().w_full().h(fill_h).fill(fill_color));

    let overlay = col()
        .w(w)
        .h(h)
        .py(8.0)
        .gap(3.0)
        .items_center()
        .child(spacer())
        .child(
            text(format!("{percent}%"))
                .font(rune::TextStyle::new(9.5, 650.0).features("'tnum' 1"))
                .color(pct_fg),
        )
        .child(icon(glyph, 14.0).color(fg));

    el().key(key)
        .role("slider")
        .label(label)
        .hit()
        .size(w, h)
        .radius(radius)
        .clip_rounded(radius)
        .fill(bg)
        .hover_fill(tok.card_hover)
        .border(1.0, border_col)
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
        .h(42.0)
        .px(8.0)
        .gap(7.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 11.0 })
        .fill(bg)
        .hover_fill(tok.card_hover)
        .border(1.0, border)
        .items_center()
        .on_press(on_press)
        .child(
            el().size(22.0, 22.0)
                .radius(11.0)
                .fill(accent.alpha(if active { 0.24 } else { 0.14 }))
                .center()
                .child(icon(glyph, 12.0).color(accent)),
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
                        .font(rune::TextStyle::new(9.2, 500.0))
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
