pub mod agent;
pub mod clipboard;
pub mod compact;
pub mod control;
pub mod dev;
pub mod drop_room;
pub mod hud;
pub mod mascot;
pub mod mirror;
pub mod now;
pub mod omnibar;
pub mod ports;
pub mod settings;
pub mod shelf;
pub mod timer;

use rune::{Color, Cx, El, MotionIntent, col, el, icon, row, spacer, text};

use crate::state::{
    AgentActivity, DropSection, FormFactor, FullscreenBehavior, IslandMode, IslandState, Room,
    VolumeCommand,
};
use crate::theme::{self, SHADOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};

/// Root Rune view for the Cove Horizon overlay canvas.
///
/// Priority Arbiter: `Approval > Hardware OSD > Banners > Toast > Active Agent > Live Lyrics > Timer > Media`
pub fn view(s: &IslandState, cx: &mut Cx<IslandState>) -> El {
    let needs_tick = s.timer.running
        || s.toast.is_some()
        || s.osd.is_some()
        || s.port_banner.is_some()
        || s.download_banner.is_some()
        || (s.mode == IslandMode::Expanded
            && s.room == Room::Drop
            && s.drop_sub == DropSection::Shelf
            && s.qr_drop.is_some())
        || s.media.playing
        || s.activity.is_busy();
    crate::state::IDLE_NEEDS_TICK.store(needs_tick, std::sync::atomic::Ordering::Relaxed);

    let is_notch = s.form_factor == FormFactor::DockedNotch;
    let tok = theme::surface_tokens(s.theme, is_notch);
    let is_stealth = s.is_oled_stealth();
    let is_slim = s.is_compact_slim();
    let is_micro_fs = s.fullscreen_active
        && s.fullscreen_behavior == FullscreenBehavior::MicroTelemetry
        && s.mode == IslandMode::Compact;
    let has_osd = s.active_osd().is_some();
    let has_port_banner = s.active_port_banner().is_some();
    let has_dl_banner = s.active_download_banner().is_some();
    let has_live_lyric = s.show_lyrics_in_pill
        && s.media.playing
        && s.lyrics.active_lines(s.media.position_secs).is_some();

    let (w, h, base_r) = match s.mode {
        IslandMode::Compact => {
            if is_stealth {
                (144.0, 5.0, 2.5)
            } else if is_slim {
                (152.0, 7.0, 3.5)
            } else if is_micro_fs {
                (198.0, 26.0, 13.0)
            } else if has_osd {
                (296.0, 38.0, 19.0)
            } else if has_port_banner || has_dl_banner {
                (378.0, 40.0, 20.0)
            } else if has_live_lyric {
                (322.0, 38.0, 19.0)
            } else {
                (if is_notch { 238.0 } else { 250.0 }, 36.0, 18.0)
            }
        }
        IslandMode::Peek => (
            if has_port_banner || has_dl_banner {
                380.0
            } else {
                352.0
            },
            42.0,
            21.0,
        ),
        IslandMode::QuickMenu => (558.0, 52.0, 24.0),
        IslandMode::Omnibar => {
            let count = omnibar::build_results(s).len();
            let oh = if count == 0 {
                46.0
            } else {
                48.0 + (count as f32 * 32.0) + 12.0
            };
            (492.0, oh, 20.0)
        }
        IslandMode::Approval => (476.0, 182.0, 28.0),
        IslandMode::Expanded => (476.0, 238.0, 28.0),
    };
    let radius = (base_r * tok.corner_radius_mul).min(h * 0.5);

    let content = match s.mode {
        IslandMode::Compact | IslandMode::Peek => compact::view(s),
        IslandMode::QuickMenu => quick_menu_view(s),
        IslandMode::Omnibar => omnibar::view(s),
        IslandMode::Approval => agent::approval_view(s),
        IslandMode::Expanded => expanded_view(s),
    };

    let corners = if is_notch {
        [0.0, 0.0, radius, radius]
    } else {
        [radius, radius, radius, radius]
    };

    let act_color = theme::activity_color(s.activity);
    let media_accent = s.media.accent_color;
    let vivid = s.ambient_rim_glow;
    let rim_width = if vivid && !is_micro_fs { 1.3 } else { 1.0 };

    let (rim_top, rim_bottom) = if s.drag_hovering {
        (tok.accent_primary.alpha(0.90), tok.accent_primary.alpha(0.42))
    } else if s.mode == IslandMode::Approval {
        (theme::accent_amber().alpha(0.78), theme::accent_amber().alpha(0.32))
    } else if s.activity.is_busy() {
        let hi = if vivid { 0.68 } else { 0.44 };
        let lo = if vivid { 0.36 } else { 0.22 };
        (
            if is_notch { Color::TRANSPARENT } else { act_color.alpha(hi) },
            act_color.alpha(lo),
        )
    } else if s.media.playing
        && let Some(c) = media_accent
    {
        let hi = if vivid { 0.62 } else { 0.40 };
        let lo = if vivid { 0.32 } else { 0.18 };
        (
            if is_notch { Color::TRANSPARENT } else { c.alpha(hi) },
            c.alpha(lo),
        )
    } else if vivid && !is_micro_fs {
        let mist = tok.accent_primary;
        (
            if is_notch { Color::TRANSPARENT } else { mist.alpha(0.30) },
            mist.alpha(0.18),
        )
    } else {
        (tok.rim_top, tok.rim_bottom)
    };

    let spring = match s.mode {
        IslandMode::Compact => theme::spring_settle(),
        _ => theme::spring_morph(),
    };

    let mut pill = el()
        .key("island-pill")
        .hit()
        .size(w, h)
        .corners(corners)
        .continuous_corners();

    if is_stealth {
        pill = pill.fill(Color::TRANSPARENT);
    } else if is_slim {
        pill = pill.fill(Color {
            r: 0.01,
            g: 0.012,
            b: 0.016,
            a: 0.88,
        });
    } else if let Some(bottom) = tok.fill_bottom {
        pill = pill.gradient(tok.fill, bottom);
    } else {
        pill = pill.fill(tok.fill);
    }

    // Cove Horizon Pure Void optical ambient blooms floating in pure #000000 void
    if s.theme == ThemePreset::PureVoid && !is_micro_fs && !is_stealth && !is_slim {
        if s.mode == IslandMode::Approval {
            pill = pill.radial_gradient(
                [0.5, 0.10],
                220.0,
                [
                    (0.0, theme::accent_amber().alpha(0.20)),
                    (0.62, theme::accent_amber().alpha(0.03)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        } else if s.mode == IslandMode::Expanded
            && s.room == Room::Now
            && (s.media.available || s.media.playing)
        {
            let glow = media_accent.unwrap_or_else(theme::accent_violet);
            pill = pill.radial_gradient(
                [0.14, 0.48],
                205.0,
                [
                    (0.0, glow.alpha(0.26)),
                    (0.52, glow.alpha(0.06)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        } else if s.mode == IslandMode::Expanded
            && s.room == Room::Dev
            && (s.activity.is_busy() || !s.sessions.is_empty())
        {
            let glow = s
                .active_session()
                .map(|sess| theme::activity_color(sess.activity))
                .unwrap_or(act_color);
            pill = pill.radial_gradient(
                [0.18, 0.30],
                190.0,
                [
                    (0.0, glow.alpha(0.16)),
                    (0.58, glow.alpha(0.03)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        } else if s.mode == IslandMode::Expanded
            && s.room == Room::Control
            && s.system.night_light
        {
            pill = pill.radial_gradient(
                [0.72, 0.42],
                185.0,
                [
                    (0.0, theme::accent_amber().alpha(0.14)),
                    (0.60, theme::accent_amber().alpha(0.02)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        }
    }

    // Windows 11 behind-window HostBackdropBrush Chromatic Liquid Glass (`SystemMaterial::Glass`).
    if s.theme == ThemePreset::LiquidGlass
        && !cx.renderer_kind().is_cpu()
        && !is_stealth
        && !is_slim
    {
        pill = pill.system_material_with(
            rune::SystemMaterial::Glass,
            rune::MaterialParams::new()
                .luminosity_opacity(0.62)
                .tint_opacity(0.14)
                .saturation(1.65),
        );
    }

    if !is_stealth && !is_slim {
        pill = pill
            .border_gradient(rim_width, rim_top, rim_bottom)
            .shadow(if is_notch { 8.0 } else { 10.0 }, 24.0, SHADOW);
    }

    let pill = pill
        .clip_corners(corners)
        .motion(spring)
        .motion_intent(MotionIntent::OVERSHOOT)
        .on_hover_change::<IslandState>(|s, inside, _tx| s.on_hover_changed(inside))
        .on_secondary_press::<IslandState>(|s, _press, _tx| s.toggle_quick_menu())
        .on_drop_hover::<IslandState>(|s, inside, _tx| s.on_file_drag_hover(inside))
        .on_drop_files::<IslandState>(|s, paths, _tx| s.add_dropped_files(paths))
        .child(content);

    let assembly = if is_notch && !is_stealth && !is_slim {
        row()
            .items_start()
            .child(
                icon(&theme::ICON_NOTCH_EAR_LEFT, 14.0)
                    .key("notch-ear-left")
                    .color(tok.fill),
            )
            .child(pill)
            .child(
                icon(&theme::ICON_NOTCH_EAR_RIGHT, 14.0)
                    .key("notch-ear-right")
                    .color(tok.fill),
            )
    } else {
        row().items_start().child(pill)
    };

    col()
        .w_full()
        .h_full()
        .items_center()
        .pt(if is_notch || is_stealth || is_slim {
            0.0
        } else {
            8.0
        })
        .motion(spring)
        .child(assembly)
}

fn quick_menu_view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let form_label = match s.form_factor {
        FormFactor::DockedNotch => "Notch",
        FormFactor::FloatingPill => "Pill",
    };
    let mon_label = match s.monitor_policy {
        crate::state::MonitorPolicy::FollowActive => "Follow",
        crate::state::MonitorPolicy::PrimaryOnly => "Primary",
    };
    let vol_pct = if s.system.muted {
        0
    } else {
        s.system.volume_percent
    };
    let mic_color = if s.system.mic_muted {
        theme::accent_rose()
    } else {
        theme::accent_emerald()
    };
    let dnd_on = s.dnd_effective();
    let v_sep = || {
        el().w(1.0)
            .h(16.0)
            .fill(theme::scale_alpha(tok.divider, 1.35))
    };

    row()
        .key("quick-menu-bar")
        .w_full()
        .h_full()
        .px(9.0)
        .gap(4.0)
        .items_center()
        .child(
            el()
                .key("qm-form-factor")
                .role("button")
                .label("Switch Notch or Pill form factor")
                .hit()
                .h(26.0)
                .px(8.0)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_form_factor())
                .child(text(form_label).font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el()
                .key("qm-align")
                .role("button")
                .label("Cycle top-edge alignment")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.cycle_edge_align())
                .child(
                    text(s.edge_align.label())
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                ),
        )
        .child(
            el()
                .key("qm-theme")
                .role("button")
                .label("Cycle surface theme")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.cycle_theme())
                .child(
                    row()
                        .gap(4.5)
                        .items_center()
                        .child(el().size(5.0, 5.0).radius(2.5).fill(tok.accent_primary))
                        .child(
                            text(s.theme.label())
                                .font(theme::font_caption())
                                .color(TEXT_PRIMARY),
                        ),
                ),
        )
        .child(
            el()
                .key("qm-monitor")
                .role("button")
                .label("Toggle monitor tracking policy")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_monitor_policy())
                .child(text(mon_label).font(theme::font_caption()).color(TEXT_SECONDARY)),
        )
        .child(spacer())
        .child(v_sep())
        .child(spacer())
        .child(
            el()
                .key("qm-mic")
                .role("button")
                .label("Toggle microphone mute")
                .hit()
                .size(26.0, 26.0)
                .radius(13.0)
                .fill(mic_color.alpha(0.18))
                .hover_fill(mic_color.alpha(0.28))
                .center()
                .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::ToggleMicMute))
                .child(
                    icon(
                        if s.system.mic_muted {
                            &theme::ICON_MIC_OFF
                        } else {
                            &theme::ICON_MIC
                        },
                        12.5,
                    )
                    .color(mic_color),
                ),
        )
        .child(
            row()
                .h(26.0)
                .px(4.0)
                .gap(2.0)
                .radius(13.0)
                .fill(tok.chip)
                .items_center()
                .child(
                    el()
                        .key("qm-vol-down")
                        .role("button")
                        .label("Volume down")
                        .hit()
                        .size(19.0, 19.0)
                        .radius(9.5)
                        .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 })
                        .hover_fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.22 })
                        .center()
                        .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(-10)))
                        .child(text("−").font(theme::font_caption()).color(TEXT_PRIMARY)),
                )
                .child(
                    el().w(34.0).center().child(
                        text(format!("{vol_pct}%"))
                            .font(theme::font_mono())
                            .color(if s.system.muted {
                                theme::accent_rose()
                            } else {
                                tok.accent_primary
                            }),
                    ),
                )
                .child(
                    el()
                        .key("qm-vol-up")
                        .role("button")
                        .label("Volume up")
                        .hit()
                        .size(19.0, 19.0)
                        .radius(9.5)
                        .fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 })
                        .hover_fill(Color { r: 1.0, g: 1.0, b: 1.0, a: 0.22 })
                        .center()
                        .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(10)))
                        .child(text("+").font(theme::font_caption()).color(TEXT_PRIMARY)),
                ),
        )
        .child(spacer())
        .child(v_sep())
        .child(spacer())
        .child(
            el()
                .key("qm-dnd")
                .role("button")
                .label("Toggle Do Not Disturb")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(if dnd_on {
                    theme::accent_amber().alpha(0.22)
                } else {
                    tok.chip
                })
                .hover_fill(if dnd_on {
                    theme::accent_amber().alpha(0.32)
                } else {
                    tok.chip_hover
                })
                .center()
                .on_press(|s: &mut IslandState| s.toggle_dnd())
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(icon(&theme::ICON_MOON, 10.0).color(if dnd_on {
                            theme::accent_amber()
                        } else {
                            TEXT_MUTED
                        }))
                        .child(
                            text("DND")
                                .font(theme::font_caption())
                                .color(if dnd_on {
                                    theme::accent_amber()
                                } else {
                                    TEXT_SECONDARY
                                }),
                        ),
                ),
        )
        .child(
            el()
                .key("qm-mirror")
                .role("button")
                .label("Open Pre-Call Webcam Mirror")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| {
                    s.mode = IslandMode::Compact;
                    crate::win::camera::open_mirror_window();
                })
                .child(text("Mirror").font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el()
                .key("qm-settings")
                .role("button")
                .label("Open Settings window")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.open_settings())
                .child(text("Settings").font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el()
                .key("qm-quit")
                .role("button")
                .label("Quit Cove")
                .hit()
                .h(26.0)
                .px(7.5)
                .radius(13.0)
                .fill(theme::accent_rose().alpha(0.18))
                .hover_fill(theme::accent_rose().alpha(0.28))
                .center()
                .on_press_tx(|_: &mut IslandState, tx| tx.quit())
                .child(text("Quit").font(theme::font_caption()).color(theme::accent_rose())),
        )
}

/// Concept A — "Cove Horizon":
/// 1. Calm Whisper Top Bar (`SAT 19 DEC · 24° Clear` on left; quiet `DND`, `Pin`, `×` on right)
/// 2. Focused Room Body (`Now`, `Dev`, `Drop`, `Control`)
/// 3. Centered Floating Spatial Pill Dock (`[● Now   Dev   Drop   Control]`)
fn expanded_view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let pin_fill = if s.pinned_open {
        tok.accent_primary.alpha(0.20)
    } else {
        Color::TRANSPARENT
    };
    let pin_fg = if s.pinned_open {
        tok.accent_primary
    } else {
        TEXT_MUTED
    };

    let media_iris = (s.media.playing && s.activity == AgentActivity::Idle)
        .then_some(s.media.accent_color.unwrap_or_else(|| tok.accent_primary));

    let whisper_left = if s.show_weather {
        if let Some(w) = &s.system.weather_label {
            format!("{} · {w}", s.system.date_label)
        } else {
            s.system.date_label.clone()
        }
    } else {
        s.system.date_label.clone()
    };

    let header = row()
        .w_full()
        .h(30.0)
        .px(14.0)
        .gap(8.0)
        .items_center()
        .child(mascot::view_tinted(
            s.activity,
            s.tick,
            s.hovered,
            18.0,
            media_iris,
        ))
        .child(
            text(whisper_left)
                .font(theme::font_caption())
                .color(TEXT_MUTED)
                .truncate(),
        )
        .child(spacer())
        .child(
            el()
                .key("dnd-toggle-btn")
                .role("button")
                .label("Toggle Do Not Disturb")
                .hit()
                .h(20.0)
                .px(7.5)
                .radius(10.0)
                .fill(if s.dnd_effective() {
                    theme::accent_amber().alpha(0.20)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_dnd())
                .child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(icon(&theme::ICON_MOON, 9.5).color(if s.dnd_effective() {
                            theme::accent_amber()
                        } else {
                            TEXT_MUTED
                        }))
                        .child(
                            text("DND")
                                .font(theme::font_caption())
                                .color(if s.dnd_effective() {
                                    theme::accent_amber()
                                } else {
                                    TEXT_MUTED
                                }),
                        ),
                ),
        )
        .child(
            el()
                .key("pin-btn")
                .role("button")
                .label("Pin Cove open")
                .hit()
                .size(20.0, 20.0)
                .radius(10.0)
                .fill(pin_fill)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.pinned_open = !s.pinned_open)
                .child(icon(&theme::ICON_PIN, 10.0).color(pin_fg)),
        )
        .child(
            el()
                .key("collapse-btn")
                .role("button")
                .label("Collapse Cove")
                .hit()
                .size(20.0, 20.0)
                .radius(10.0)
                .fill(Color::TRANSPARENT)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| {
                    s.pinned_open = false;
                    s.save_scratchpad();
                    s.mode = IslandMode::Compact;
                })
                .child(icon(&theme::ICON_CLOSE, 9.5).color(TEXT_SECONDARY)),
        );

    let body = match s.room {
        Room::Now => now::view(s),
        Room::Dev => dev::view(s),
        Room::Drop => drop_room::view(s),
        Room::Control => control::view(s),
    };

    col()
        .w_full()
        .h_full()
        .pb(8.0)
        .child(header)
        .child(el().w_full().h(1.0).fill(tok.divider))
        .child(el().w_full().grow(1.0).px(14.0).pt(7.0).pb(4.0).child(body))
        .child(
            row()
                .w_full()
                .h(30.0)
                .items_center()
                .child(spacer())
                .child(spatial_dock(s, &tok))
                .child(spacer()),
        )
}

/// Centered floating 4-room spatial pill dock (`Now · Dev · Drop · Control`).
fn spatial_dock(s: &IslandState, tok: &theme::SurfaceTokens) -> El {
    let has_busy_agent = s.activity.is_busy()
        || s.sessions
            .iter()
            .any(|sess| sess.activity.is_busy() || sess.activity == AgentActivity::WaitingApproval);
    let has_shelf = !s.shelf_items.is_empty();

    let mut dock = row()
        .key("spatial-dock")
        .h(26.0)
        .px(4.0)
        .gap(3.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(if tok.cardless {
            Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.04,
            }
        } else {
            tok.card
        })
        .border(
            1.0,
            if tok.cardless {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 }
            } else {
                tok.card_border
            },
        )
        .items_center();

    for room in Room::ALL {
        let on = room == s.room;
        let active_fill = if on {
            if tok.preset == ThemePreset::LiquidGlass {
                Color {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.24,
                }
            } else {
                Color {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.13,
                }
            }
        } else {
            Color::TRANSPARENT
        };

        let dot_color = if on {
            Some(tok.accent_primary)
        } else if room == Room::Dev && has_busy_agent {
            Some(theme::activity_color(s.activity))
        } else if room == Room::Drop && has_shelf {
            Some(tok.accent_primary.alpha(0.75))
        } else {
            None
        };

        let mut inner = row().gap(5.0).items_center();
        if let Some(c) = dot_color {
            inner = inner.child(el().size(4.5, 4.5).radius(2.25).fill(c));
        }
        inner = inner.child(
            text(room.label())
                .font(theme::font_caption())
                .color(if on { TEXT_PRIMARY } else { TEXT_MUTED }),
        );

        dock = dock.child(
            el()
                .key(format!("room-{}", room.label()))
                .role("button")
                .label(format!("Switch to {} room", room.label()))
                .hit()
                .h(20.0)
                .px(10.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
                .fill(active_fill)
                .hover_fill(tok.chip)
                .center()
                .motion(theme::spring_settle())
                .on_press(move |s: &mut IslandState| s.open_room(room))
                .child(inner),
        );
    }

    dock
}
