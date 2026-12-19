use rune::{El, el, icon, row, spacer, text};

use crate::state::{
    AgentActivity, DevSection, FormFactor, FullscreenBehavior, IslandMode, IslandState,
    VolumeCommand,
};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};
use crate::ui::{hud, mascot};

/// Compact & Peek pill view — priority order:
/// 0. Fullscreen Micro Telemetry (`CPU · MEM · TIME` when enabled)
/// 1. Active Hardware OSD (`Volume`, `Brightness`, `MicMute`, `Power`)
/// 2. Port / Download Banners / Transient Toast / Active Agent / Live Lyrics / Timer / Media / Standby
pub fn view(s: &IslandState) -> El {
    let is_peek = s.mode == IslandMode::Peek;
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    if s.is_oled_stealth() {
        return el()
            .key("compact-bar")
            .role("button")
            .label("Reveal Cove")
            .hit()
            .w_full()
            .h_full()
            .on_press(|s: &mut IslandState| s.toggle_expand());
    }

    if s.is_compact_slim() {
        let filament_col = if s.activity.is_busy() {
            theme::activity_color(s.activity).alpha(0.85)
        } else if s.media.playing {
            s.media
                .accent_color
                .unwrap_or_else(|| tok.accent_primary)
                .alpha(0.85)
        } else {
            rune::Color::WHITE.alpha(0.38)
        };
        return row()
            .key("compact-bar")
            .role("button")
            .label("Expand Cove")
            .hit()
            .w_full()
            .h_full()
            .center()
            .on_press(|s: &mut IslandState| s.toggle_expand())
            .child(
                el().key("compact-slim-filament")
                    .w(124.0)
                    .h(3.0)
                    .radius(1.5)
                    .fill(filament_col),
            );
    }

    if s.fullscreen_active
        && s.fullscreen_behavior == FullscreenBehavior::MicroTelemetry
        && s.mode == IslandMode::Compact
    {
        return row()
            .key("compact-micro-telemetry")
            .role("button")
            .label("Cove Fullscreen Telemetry")
            .hit()
            .w_full()
            .h_full()
            .px(10.0)
            .gap(6.0)
            .items_center()
            .on_press(|s: &mut IslandState| s.toggle_expand())
            .child(
                text(format!("CPU {}%", s.system.cpu_percent))
                    .font(theme::font_mono())
                    .color(tok.accent_primary),
            )
            .child(text("·").font(theme::font_caption()).color(TEXT_MUTED))
            .child(
                text(format!("MEM {}%", s.system.memory_percent))
                    .font(theme::font_mono())
                    .color(TEXT_SECONDARY),
            )
            .child(text("·").font(theme::font_caption()).color(TEXT_MUTED))
            .child(
                text(s.system.clock.clone())
                    .font(theme::font_mono())
                    .color(TEXT_PRIMARY),
            );
    }

    if let Some(osd) = s.active_osd() {
        return row()
            .key("compact-bar")
            .role("button")
            .label("Toggle Cove")
            .hit()
            .w_full()
            .h_full()
            .on_press(|s: &mut IslandState| s.toggle_expand())
            .child(hud::view(osd, is_peek, &tok));
    }

    if let Some(banner) = s.active_port_banner() {
        let port = banner.port;
        let pid = banner.pid;
        let armed = banner.confirm_kill;
        let label = format!("{} · :{port}", banner.label);
        return row()
            .key("compact-port-banner")
            .w_full()
            .h_full()
            .px(11.0)
            .gap(7.0)
            .items_center()
            .child(el().size(7.0, 7.0).radius(3.5).fill(theme::accent_emerald()))
            .child(
                el().key("compact-bar")
                    .role("button")
                    .label("Open Ports tab")
                    .hit()
                    .grow(1.0)
                    .h_full()
                    .clip_rounded(0.0)
                    .items_center()
                    .on_press(|s: &mut IslandState| {
                        s.open_dev_sub(DevSection::Ports);
                        s.mode = IslandMode::Expanded;
                    })
                    .child(text(label).font(theme::font_body()).color(TEXT_PRIMARY).truncate()),
            )
            .child(
                el().key("port-banner-open")
                    .role("button")
                    .label("Open server in browser")
                    .hit()
                    .h(22.0)
                    .px(8.0)
                    .radius(11.0)
                    .fill(tok.accent_primary.alpha(0.20))
                    .hover_fill(tok.accent_primary.alpha(0.32))
                    .center()
                    .on_press(move |s: &mut IslandState| s.open_localhost_port(port))
                    .child(text("Open").font(theme::font_caption()).color(tok.accent_primary)),
            )
            .child(
                el().key("port-banner-kill")
                    .role("button")
                    .label("Kill dev server process")
                    .hit()
                    .h(22.0)
                    .px(8.0)
                    .radius(11.0)
                    .fill(if armed {
                        theme::accent_rose().alpha(0.92)
                    } else {
                        theme::accent_rose().alpha(0.18)
                    })
                    .hover_fill(theme::accent_rose().alpha(0.34))
                    .center()
                    .on_press(move |s: &mut IslandState| s.request_kill_port(pid, port))
                    .child(
                        text(if armed { "Sure?" } else { "Kill" })
                            .font(theme::font_caption())
                            .color(if armed {
                                rune::Color::BLACK
                            } else {
                                theme::accent_rose()
                            }),
                    ),
            )
            .child(
                el().key("port-banner-close")
                    .role("button")
                    .label("Dismiss port popup")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.port_banner = None)
                    .child(icon(&theme::ICON_CLOSE, 9.5).color(TEXT_SECONDARY)),
            );
    }

    if let Some(dl) = s.active_download_banner() {
        let open_path = dl.path.clone();
        let reveal_path = dl.path.clone();
        let shelf_path = dl.path.clone();
        let label = format!("{} · {}", dl.name, dl.size_label);
        return row()
            .key("compact-download-banner")
            .w_full()
            .h_full()
            .px(11.0)
            .gap(6.0)
            .items_center()
            .child(icon(&theme::ICON_FOLDER, 13.0).color(tok.accent_primary))
            .child(
                el().grow(1.0)
                    .clip_rounded(0.0)
                    .child(text(label).font(theme::font_body()).color(TEXT_PRIMARY).truncate()),
            )
            .child(
                el().key("dl-banner-open")
                    .role("button")
                    .label("Open downloaded file")
                    .hit()
                    .h(22.0)
                    .px(7.5)
                    .radius(11.0)
                    .fill(tok.accent_primary.alpha(0.20))
                    .hover_fill(tok.accent_primary.alpha(0.32))
                    .center()
                    .on_press(move |s: &mut IslandState| {
                        crate::win::downloads::open_file_default(&open_path);
                        s.download_banner = None;
                    })
                    .child(text("Open").font(theme::font_caption()).color(tok.accent_primary)),
            )
            .child(
                el().key("dl-banner-shelf")
                    .role("button")
                    .label("Hold download in Shelf")
                    .hit()
                    .h(22.0)
                    .px(7.5)
                    .radius(11.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(move |s: &mut IslandState| {
                        s.add_dropped_files(std::slice::from_ref(&shelf_path));
                        s.download_banner = None;
                    })
                    .child(text("Shelf").font(theme::font_caption()).color(TEXT_PRIMARY)),
            )
            .child(
                el().key("dl-banner-reveal")
                    .role("button")
                    .label("Reveal download in Explorer")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press_tx(move |s: &mut IslandState, tx| {
                        let _ = tx.reveal_path(&reveal_path);
                        s.download_banner = None;
                    })
                    .child(icon(&theme::ICON_FOLDER, 10.0).color(TEXT_SECONDARY)),
            )
            .child(
                el().key("dl-banner-close")
                    .role("button")
                    .label("Dismiss download banner")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.download_banner = None)
                    .child(icon(&theme::ICON_CLOSE, 9.5).color(TEXT_SECONDARY)),
            );
    }

    let act_color = if tok.dot_matrix_bars && s.activity.is_busy() {
        tok.accent_primary
    } else {
        theme::activity_color(s.activity)
    };
    let pulse_alpha = if s.activity.is_busy() {
        0.5 + 0.5 * (((s.tick as f32) * 0.45).sin() * 0.5 + 0.5)
    } else {
        0.92
    };
    let media_iris = (s.media.playing && s.activity == AgentActivity::Idle)
        .then_some(s.media.accent_color.unwrap_or_else(|| tok.accent_primary));

    let left = row()
        .gap(5.0)
        .items_center()
        .child(if s.show_mascot {
            mascot::view_tinted(s.activity, s.tick, s.hovered, 21.0, media_iris)
        } else {
            el()
                .key("compact-dot")
                .size(7.0, 7.0)
                .radius(3.5)
                .fill(act_color.alpha(pulse_alpha))
        });

    let multi_dots = if s.sessions.len() > 1 {
        let mut dots = row().gap(3.0).items_center();
        for sess in s.sessions.iter().take(4) {
            dots = dots.child(
                el().size(4.5, 4.5)
                    .radius(2.25)
                    .fill(theme::activity_color(sess.activity)),
            );
        }
        Some(dots)
    } else {
        None
    };

    let live_lyric = if s.show_lyrics_in_pill && s.media.playing {
        s.lyrics.active_lines(s.media.position_secs).map(|(cur, _)| cur.to_owned())
    } else {
        None
    };

    let center_text = if let Some(toast) = &s.toast {
        if is_peek && !toast.body.is_empty() {
            format!("{} · {}", toast.title, toast.body)
        } else {
            toast.title.clone()
        }
    } else if s.activity.is_busy() {
        if is_peek {
            format!("{} · {}", s.activity.label(), s.current_detail)
        } else {
            format!("{} · {}", s.agent_name, s.activity.label())
        }
    } else if let Some(lyric) = live_lyric {
        lyric
    } else if !s.shelf_items.is_empty() && is_peek {
        format!("Drop Shelf · {} file(s) ready", s.shelf_items.len())
    } else if s.timer.running {
        let task = s.focus_task_edit.text.trim();
        if task.is_empty() {
            format!("Focus · {}", s.timer.formatted())
        } else {
            format!("{task} · {}", s.timer.formatted())
        }
    } else if s.media.playing {
        s.media.title.clone()
    } else if is_peek {
        format!("{} · Click to open", s.agent_name)
    } else {
        s.agent_name.clone()
    };

    let center = text(center_text)
        .font(theme::font_body())
        .color(TEXT_PRIMARY)
        .truncate();

    let right = if is_peek {
        let vol_pct = if s.system.muted { 0 } else { s.system.volume_percent };
        row()
            .gap(4.0)
            .items_center()
            .child(
                el()
                    .key("peek-vol-down")
                    .role("button")
                    .label("Volume down")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(-5)))
                    .child(text("−").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
            .child(
                text(format!("{vol_pct}%"))
                    .font(theme::font_mono())
                    .color(tok.accent_primary),
            )
            .child(
                el()
                    .key("peek-vol-up")
                    .role("button")
                    .label("Volume up")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.send_volume(VolumeCommand::Step(5)))
                    .child(text("+").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
    } else if s.system.mic_muted {
        row()
            .gap(4.0)
            .items_center()
            .child(icon(&theme::ICON_MIC_OFF, 12.0).color(theme::accent_rose()))
            .child(
                text("MUTED")
                    .font(theme::font_caption())
                    .color(theme::accent_rose()),
            )
    } else if s.media.playing {
        let wave_color = if tok.dot_matrix_bars {
            tok.accent_primary
        } else {
            s.media.accent_color.unwrap_or_else(theme::accent_emerald)
        };
        waveform_bars(s.tick, wave_color, tok.dot_matrix_bars)
    } else if !s.shelf_items.is_empty() {
        row()
            .gap(4.0)
            .items_center()
            .child(icon(&theme::ICON_FOLDER, 12.0).color(tok.accent_primary))
            .child(
                text(format!("{}", s.shelf_items.len()))
                    .font(theme::font_mono())
                    .color(tok.accent_primary),
            )
    } else if s.timer.running {
        row()
            .gap(4.0)
            .items_center()
            .child(icon(&theme::ICON_TIMER, 12.0).color(tok.accent_primary))
            .child(
                text(s.timer.formatted())
                    .font(theme::font_mono())
                    .color(tok.accent_primary),
            )
    } else {
        let bat = s
            .system
            .battery_percent
            .map(|b| format!("{b}%"))
            .unwrap_or_default();
        row()
            .gap(6.0)
            .items_center()
            .child(text(bat).font(theme::font_caption()).color(TEXT_MUTED))
            .child(
                text(s.system.clock.clone())
                    .font(theme::font_mono())
                    .color(TEXT_SECONDARY),
            )
    };

    let mut bar = row()
        .key("compact-bar")
        .role("button")
        .label("Toggle Cove")
        .hit()
        .w_full()
        .h_full()
        .px(11.0)
        .gap(7.0)
        .items_center()
        .on_press(|s: &mut IslandState| s.toggle_expand())
        .child(left);
    if let Some(dots) = multi_dots {
        bar = bar.child(dots);
    }
    bar.child(el().grow(1.0).clip_rounded(0.0).child(center))
        .child(spacer())
        .child(right)
}

fn waveform_bars(tick: u64, color: rune::Color, dot_matrix: bool) -> El {
    let heights = [0usize, 1, 2, 3, 4].map(|i| {
        let phase = (tick as f32) * 0.58 + (i as f32) * 0.95;
        let envelope = if i == 2 { 1.0 } else if i == 1 || i == 3 { 0.85 } else { 0.65 };
        3.5 + 9.5 * envelope * (phase.sin() * 0.5 + 0.5)
    });
    let mut bars = row().gap(if dot_matrix { 2.5 } else { 2.0 }).items_center().h(15.0);
    for (i, h) in heights.into_iter().enumerate() {
        let bar_col = if dot_matrix && i % 2 == 1 {
            rune::Color::WHITE.alpha(0.85)
        } else {
            color
        };
        bars = bars.child(
            el().size(if dot_matrix { 2.6 } else { 2.2 }, h)
                .radius(if dot_matrix { 0.8 } else { 1.1 })
                .fill(bar_col),
        );
    }
    bars
}
