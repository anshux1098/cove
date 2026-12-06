pub mod agent;
pub mod clipboard;
pub mod compact;
pub mod hud;
pub mod mascot;
pub mod media;
pub mod mirror;
pub mod ports;
pub mod settings;
pub mod shelf;
pub mod system;
pub mod timer;

use rune::{Color, Cx, El, MotionIntent, col, el, icon, row, spacer, text};

use crate::state::{AgentActivity, FormFactor, IslandMode, IslandState, VolumeCommand, WidgetTab};
use crate::theme::{self, SHADOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};

/// Root Rune view for the transparent top-center overlay canvas.
///
/// Priority Arbiter: `Approval > Hardware OSD > Toast > Active Agent > Live Lyrics > Timer > Media`
pub fn view(s: &IslandState, cx: &mut Cx<IslandState>) -> El {
    let needs_tick = s.timer.running
        || s.toast.is_some()
        || s.osd.is_some()
        || s.port_banner.is_some()
        || s.download_banner.is_some()
        || (s.mode == IslandMode::Expanded
            && s.tab == WidgetTab::Shelf
            && s.qr_drop.is_some())
        || s.media.playing
        || s.activity.is_busy();
    crate::state::IDLE_NEEDS_TICK.store(needs_tick, std::sync::atomic::Ordering::Relaxed);

    let is_notch = s.form_factor == FormFactor::DockedNotch;
    let tok = theme::surface_tokens(s.theme, is_notch);
    let has_osd = s.active_osd().is_some();
    let has_port_banner = s.active_port_banner().is_some();
    let has_dl_banner = s.active_download_banner().is_some();
    let has_live_lyric = s.show_lyrics_in_pill
        && s.media.playing
        && s.lyrics.active_lines(s.media.position_secs).is_some();

    let (w, h, base_r) = match s.mode {
        IslandMode::Compact => {
            if has_osd {
                (292.0, 38.0, 19.0)
            } else if has_port_banner || has_dl_banner {
                (376.0, 40.0, 20.0)
            } else if has_live_lyric {
                (318.0, 38.0, 19.0)
            } else {
                (if is_notch { 236.0 } else { 248.0 }, 36.0, 18.0)
            }
        }
        IslandMode::Peek => (if has_port_banner || has_dl_banner { 378.0 } else { 348.0 }, 42.0, 21.0),
        IslandMode::QuickMenu => (522.0, 52.0, 24.0),
        IslandMode::Approval => (468.0, 178.0, 26.0),
        IslandMode::Expanded => (468.0, 226.0, 26.0),
    };
    let radius = (base_r * tok.corner_radius_mul).min(h * 0.5);

    let content = match s.mode {
        IslandMode::Compact | IslandMode::Peek => compact::view(s),
        IslandMode::QuickMenu => quick_menu_view(s),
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
    let (rim_top, rim_bottom) = if s.drag_hovering {
        (tok.accent_primary.alpha(0.85), tok.accent_primary.alpha(0.35))
    } else if s.mode == IslandMode::Approval {
        (theme::accent_amber().alpha(0.68), theme::accent_amber().alpha(0.24))
    } else if s.activity.is_busy() {
        (
            if is_notch { Color::TRANSPARENT } else { act_color.alpha(0.45) },
            act_color.alpha(0.24),
        )
    } else if s.media.playing
        && let Some(c) = media_accent
    {
        (
            if is_notch { Color::TRANSPARENT } else { c.alpha(0.42) },
            c.alpha(0.20),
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

    if let Some(bottom) = tok.fill_bottom {
        pill = pill.gradient(tok.fill, bottom);
    } else {
        pill = pill.fill(tok.fill);
    }

    // Option 1 Pure Void ambient color bloom floating in pure #000000 void
    if s.theme == ThemePreset::PureVoid {
        if s.mode == IslandMode::Approval {
            pill = pill.radial_gradient(
                [0.5, 0.10],
                220.0,
                [
                    (0.0, theme::accent_amber().alpha(0.18)),
                    (0.62, theme::accent_amber().alpha(0.03)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        } else if s.mode == IslandMode::Expanded && s.tab == WidgetTab::Media && (s.media.available || s.media.playing) {
            let glow = media_accent.unwrap_or_else(theme::accent_violet);
            pill = pill.radial_gradient(
                [0.16, 0.44],
                195.0,
                [
                    (0.0, glow.alpha(0.24)),
                    (0.50, glow.alpha(0.06)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        } else if s.mode == IslandMode::Expanded && (s.activity.is_busy() || !s.sessions.is_empty()) {
            let glow = s
                .active_session()
                .map(|sess| theme::activity_color(sess.activity))
                .unwrap_or(act_color);
            pill = pill.radial_gradient(
                [0.16, 0.28],
                185.0,
                [
                    (0.0, glow.alpha(0.15)),
                    (0.58, glow.alpha(0.03)),
                    (1.0, Color::TRANSPARENT),
                ],
            );
        }
    }

    if tok.blur_sigma > 0.0 && !cx.renderer_kind().is_cpu() {
        pill = pill.backdrop_blur(tok.blur_sigma);
    }

    let pill = pill
        .border_gradient(1.0, rim_top, rim_bottom)
        .shadow(if is_notch { 8.0 } else { 10.0 }, 24.0, SHADOW)
        .clip_corners(corners)
        .motion(spring)
        .motion_intent(MotionIntent::OVERSHOOT)
        .on_hover_change::<IslandState>(|s, inside, _tx| s.on_hover_changed(inside))
        .on_secondary_press::<IslandState>(|s, _press, _tx| s.toggle_quick_menu())
        .on_drop_hover::<IslandState>(|s, inside, _tx| s.on_file_drag_hover(inside))
        .on_drop_files::<IslandState>(|s, paths, _tx| s.add_dropped_files(paths))
        .child(content);

    let assembly = if is_notch {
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
        .pt(if is_notch { 0.0 } else { 8.0 })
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
        crate::state::MonitorPolicy::FollowActive => "Active",
        crate::state::MonitorPolicy::PrimaryOnly => "Primary",
    };
    let vol_pct = if s.system.muted { 0 } else { s.system.volume_percent };
    let mic_color = if s.system.mic_muted {
        theme::accent_rose()
    } else {
        theme::accent_emerald()
    };
    let dnd_on = s.dnd_effective();

    row()
        .key("quick-menu-bar")
        .w_full()
        .h_full()
        .px(10.0)
        .gap(5.0)
        .items_center()
        .child(
            el()
                .key("qm-form-factor")
                .role("button")
                .label("Switch Notch or Pill form factor")
                .hit()
                .h(28.0)
                .px(9.0)
                .radius(14.0)
                .fill(theme::accent_violet().alpha(0.22))
                .hover_fill(theme::accent_violet().alpha(0.32))
                .border(1.0, theme::accent_violet().alpha(0.4))
                .center()
                .on_press(|s: &mut IslandState| s.toggle_form_factor())
                .child(text(form_label).font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el()
                .key("qm-theme")
                .role("button")
                .label("Cycle surface theme")
                .hit()
                .h(28.0)
                .px(9.0)
                .radius(14.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.cycle_theme())
                .child(text(s.theme.label()).font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el()
                .key("qm-monitor")
                .role("button")
                .label("Toggle monitor tracking policy")
                .hit()
                .h(28.0)
                .px(9.0)
                .radius(14.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_monitor_policy())
                .child(text(mon_label).font(theme::font_caption()).color(TEXT_SECONDARY)),
        )
        .child(
            el()
                .key("qm-mic")
                .role("button")
                .label("Toggle microphone mute")
                .hit()
                .size(28.0, 28.0)
                .radius(14.0)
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
                        13.0,
                    )
                    .color(mic_color),
                ),
        )
        .child(
            row()
                .h(28.0)
                .px(5.0)
                .gap(4.0)
                .radius(14.0)
                .fill(tok.chip)
                .items_center()
                .child(
                    el()
                        .key("qm-vol-down")
                        .role("button")
                        .label("Volume down")
                        .hit()
                        .size(20.0, 20.0)
                        .radius(10.0)
                        .fill(tok.chip_hover)
                        .center()
                        .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(-10)))
                        .child(text("−").font(theme::font_caption()).color(TEXT_PRIMARY)),
                )
                .child(
                    text(format!("{vol_pct}%"))
                        .font(theme::font_mono())
                        .color(tok.accent_primary),
                )
                .child(
                    el()
                        .key("qm-vol-up")
                        .role("button")
                        .label("Volume up")
                        .hit()
                        .size(20.0, 20.0)
                        .radius(10.0)
                        .fill(tok.chip_hover)
                        .center()
                        .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(10)))
                        .child(text("+").font(theme::font_caption()).color(TEXT_PRIMARY)),
                ),
        )
        .child(spacer())
        .child(
            el()
                .key("qm-dnd")
                .role("button")
                .label("Toggle Do Not Disturb")
                .hit()
                .h(28.0)
                .px(8.0)
                .radius(14.0)
                .fill(if dnd_on {
                    theme::accent_amber().alpha(0.22)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_dnd())
                .child(
                    text(if dnd_on { "DND On" } else { "DND" })
                        .font(theme::font_caption())
                        .color(if dnd_on {
                            theme::accent_amber()
                        } else {
                            TEXT_SECONDARY
                        }),
                ),
        )
        .child(
            el()
                .key("qm-mirror")
                .role("button")
                .label("Open Pre-Call Webcam Mirror")
                .hit()
                .h(28.0)
                .px(8.0)
                .radius(14.0)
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
                .h(28.0)
                .px(9.0)
                .radius(14.0)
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
                .label("Quit Rune Island")
                .hit()
                .h(28.0)
                .px(9.0)
                .radius(14.0)
                .fill(theme::accent_rose().alpha(0.18))
                .hover_fill(theme::accent_rose().alpha(0.28))
                .center()
                .on_press_tx(|_: &mut IslandState, tx| tx.quit())
                .child(text("Quit").font(theme::font_caption()).color(theme::accent_rose())),
        )
}

fn expanded_view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let pin_fill = if s.pinned_open {
        tok.accent_primary.alpha(0.22)
    } else {
        tok.chip
    };
    let pin_fg = if s.pinned_open {
        tok.accent_primary
    } else {
        TEXT_MUTED
    };

    let media_iris = (s.media.playing && s.activity == AgentActivity::Idle)
        .then_some(s.media.accent_color.unwrap_or_else(|| tok.accent_primary));

    let header = row()
        .w_full()
        .h(34.0)
        .px(13.0)
        .gap(8.0)
        .items_center()
        .child(mascot::view_tinted(s.activity, s.tick, s.hovered, 20.0, media_iris))
        .child(tab_strip(s.tab, s.shelf_items.len(), &tok))
        .child(spacer())
        .child(
            el()
                .key("dnd-toggle-btn")
                .role("button")
                .label("Toggle Do Not Disturb")
                .hit()
                .h(20.0)
                .px(7.0)
                .radius(10.0)
                .fill(if s.dnd_effective() {
                    theme::accent_amber().alpha(0.22)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_dnd())
                .child(
                    text(if s.dnd_effective() { "DND" } else { "Alert" })
                        .font(theme::font_caption())
                        .color(if s.dnd_effective() {
                            theme::accent_amber()
                        } else {
                            TEXT_MUTED
                        }),
                ),
        )
        .child(
            el()
                .key("pin-btn")
                .role("button")
                .label("Pin island open")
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
                .label("Collapse island")
                .hit()
                .size(20.0, 20.0)
                .radius(10.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| {
                    s.pinned_open = false;
                    s.save_scratchpad();
                    s.mode = IslandMode::Compact;
                })
                .child(icon(&theme::ICON_CLOSE, 9.5).color(TEXT_SECONDARY)),
        );

    let body = match s.tab {
        WidgetTab::Agent => agent::view(s),
        WidgetTab::Media => media::view(s),
        WidgetTab::Shelf => shelf::view(s),
        WidgetTab::Clip => clipboard::view(s),
        WidgetTab::Ports => ports::view(s),
        WidgetTab::System => system::view(s),
        WidgetTab::Timer => timer::view(s),
    };

    let mut root = col()
        .w_full()
        .h_full()
        .pb(10.0)
        .child(header)
        .child(el().w_full().h(1.0).fill(tok.divider))
        .child(el().w_full().grow(1.0).px(14.0).pt(8.0).child(body));

    if let Some(whisper) = agent_whisper(s, &tok) {
        root = root.child(whisper);
    }
    root
}

fn agent_whisper(s: &IslandState, tok: &theme::SurfaceTokens) -> Option<El> {
    if s.tab == WidgetTab::Agent {
        return None;
    }
    let active: Vec<_> = s
        .sessions
        .iter()
        .filter(|sess| sess.activity.is_busy() || sess.activity == AgentActivity::WaitingApproval)
        .take(2)
        .collect();
    if active.is_empty() {
        return None;
    }

    let mut items = row().gap(12.0).items_center();
    for sess in active {
        let dot = theme::activity_color(sess.activity);
        let short = if sess.agent.contains("Claude") {
            "Claude"
        } else if sess.agent.contains("OpenCode") {
            "OpenCode"
        } else if sess.agent.contains("Codex") {
            "Codex"
        } else if sess.agent.contains("Antigravity") {
            "Agy"
        } else {
            &sess.agent
        };
        items = items.child(
            row()
                .gap(5.0)
                .items_center()
                .child(el().size(5.5, 5.5).radius(2.75).fill(dot))
                .child(
                    text(format!("{short} · {}", sess.activity.label()))
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY),
                ),
        );
    }

    Some(
        row()
            .key("agent-whisper-bar")
            .role("button")
            .label("Open active AI agent sessions")
            .hit()
            .w_full()
            .h(20.0)
            .px(14.0)
            .items_center()
            .hover_fill(tok.card_hover)
            .on_press(|s: &mut IslandState| s.tab = WidgetTab::Agent)
            .child(spacer())
            .child(items)
            .child(spacer()),
    )
}

fn tab_strip(active: WidgetTab, shelf_count: usize, tok: &theme::SurfaceTokens) -> El {
    let mut strip = row().key("tab-strip").items_center();
    if tok.cardless {
        strip = strip.gap(3.0);
    } else {
        strip = strip
            .gap(2.0)
            .padding(2.5)
            .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
            .fill(tok.card)
            .border(1.0, tok.card_border);
    }

    for tab in WidgetTab::ALL {
        let on = tab == active;
        let fill = if tok.cardless {
            Color::TRANSPARENT
        } else if on {
            if tok.preset == ThemePreset::LiquidGlass {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.22 }
            } else {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.13 }
            }
        } else {
            Color::TRANSPARENT
        };
        let fg = if on { TEXT_PRIMARY } else { TEXT_MUTED };
        let label = if tab == WidgetTab::Shelf && shelf_count > 0 {
            format!("Shelf·{shelf_count}")
        } else {
            tab.short_label().to_owned()
        };

        let mut btn = el()
            .key(format!("tab-{}", tab.label()))
            .role("button")
            .label(tab.label())
            .hit()
            .h(21.0)
            .px(if tok.cardless { 7.0 } else { 6.5 })
            .radius(if tok.dot_matrix_bars { 6.0 } else { 10.5 })
            .fill(fill)
            .hover_fill(tok.chip)
            .center()
            .motion(theme::spring_settle())
            .on_press(move |s: &mut IslandState| s.tab = tab);

        if tok.cardless {
            btn = btn.child(
                col()
                    .items_center()
                    .gap(1.5)
                    .child(text(label).font(theme::font_caption()).color(fg))
                    .child(
                        el().size(3.5, 3.5)
                            .radius(1.75)
                            .fill(if on { tok.accent_primary } else { Color::TRANSPARENT }),
                    ),
            );
        } else {
            btn = btn.child(text(label).font(theme::font_caption()).color(fg));
        }

        strip = strip.child(btn);
    }
    strip
}
