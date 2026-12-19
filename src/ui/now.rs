use rune::shape::{LineCap, Shape};
use rune::{Color, El, Phase, SurfaceFit, col, el, icon, row, spacer, text};

use crate::media::lyrics::LyricsStatus;
use crate::state::{
    ControlSection, DevSection, FormFactor, IslandState, MediaCommand, Room,
};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};

/// Room 1 ("Now"): Cove Horizon's signature 2-zone ambient bento stage.
/// - Left (~56%): Album art, Track + Synced Lyric, Wavy Animated Progress Scrubber, minimal transport.
/// - Hairline vertical divider.
/// - Right (~44%): Live AI Agent pulse (or active Dev Port fallback) + interactive Focus Timer pill.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let left_zone = media_stage(s, &tok);
    let right_zone = companion_stage(s, &tok);

    row()
        .key("room-now-bento")
        .w_full()
        .h_full()
        .gap(12.0)
        .items_center()
        .child(el().w(256.0).h_full().child(left_zone))
        .child(el().w(1.0).h(124.0).fill(theme::scale_alpha(tok.divider, 0.90)))
        .child(el().grow(1.0).h_full().child(right_zone))
}

fn media_stage(s: &IslandState, tok: &theme::SurfaceTokens) -> El {
    let accent = if tok.dot_matrix_bars {
        tok.accent_primary
    } else {
        s.media.accent_color.unwrap_or_else(|| {
            if s.media.playing {
                theme::accent_emerald()
            } else {
                theme::accent_violet()
            }
        })
    };

    if !s.media.available && !s.media.playing {
        return col()
            .key("now-media-idle")
            .w_full()
            .h_full()
            .center()
            .gap(6.0)
            .child(
                el().size(38.0, 38.0)
                    .radius(12.0)
                    .fill(accent.alpha(0.14))
                    .border(1.0, accent.alpha(0.28))
                    .center()
                    .child(icon(&theme::ICON_MUSIC, 18.0).color(accent)),
            )
            .child(
                text("Quiet horizon")
                    .font(theme::font_title())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Play music to light up Cove")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
            .child(
                el().key("now-resume-btn")
                    .role("button")
                    .label("Resume media playback")
                    .hit()
                    .h(22.0)
                    .px(10.0)
                    .radius(11.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.send_media(MediaCommand::PlayPause))
                    .child(
                        row()
                            .gap(5.0)
                            .items_center()
                            .child(icon(&theme::ICON_PLAY, 10.0).color(TEXT_PRIMARY))
                            .child(text("Resume").font(theme::font_caption()).color(TEXT_PRIMARY)),
                    ),
            );
    }

    let art_radius = if tok.dot_matrix_bars { 8.0 } else { 12.0 };
    let artwork = if let Some(img) = s.media.artwork.as_ref().filter(|i| i.size().is_some()) {
        let art_box = el().size(56.0, 56.0)
            .radius(art_radius)
            .clip_rounded(art_radius)
            .border(1.0, accent.alpha(0.42))
            .pixels_fit(img.pixels(), SurfaceFit::Fill);

        // Subtle overlapping source badge only when real artwork exists (avoids double music note).
        let badge_bg = if tok.fill.a >= 0.95 {
            tok.fill
        } else {
            theme::NOTCH_BG
        };
        row()
            .w(58.0)
            .h(56.0)
            .items_end()
            .child(art_box)
            .child(
                el().size(18.0, 18.0)
                    .radius(6.0)
                    .fill(accent.alpha(0.92))
                    .border(1.5, badge_bg)
                    .center()
                    .offset(-16.0, 0.0)
                    .child(icon(&theme::ICON_MUSIC, 9.5).color(theme::on_fill_ink(accent))),
            )
    } else {
        el().size(56.0, 56.0)
            .radius(art_radius)
            .fill(accent.alpha(0.16))
            .border(1.0, accent.alpha(0.32))
            .center()
            .child(icon(&theme::ICON_MUSIC, 22.0).color(accent))
    };

    let (lyric_cur, lyric_next) = s
        .lyrics
        .active_lines(s.media.position_secs)
        .map(|(cur, nxt)| (Some(cur.to_owned()), nxt.map(ToOwned::to_owned)))
        .unwrap_or_else(|| {
            let line = match s.lyrics.status {
                LyricsStatus::Loading => Some("Syncing lyrics…".into()),
                LyricsStatus::Instrumental => Some("♪ Instrumental".into()),
                _ => None,
            };
            (line, None)
        });

    let mut meta = col()
        .grow(1.0)
        .clip_rounded(0.0)
        .gap(1.5)
        .child(
            text(s.media.title.clone())
                .font(theme::font_title())
                .color(TEXT_PRIMARY)
                .truncate(),
        )
        .child(
            text(s.media.artist.clone())
                .font(theme::font_caption())
                .color(TEXT_SECONDARY)
                .truncate(),
        );

    if let Some(cur) = lyric_cur {
        meta = meta.child(
            text(cur)
                .font(theme::font_caption())
                .color(if s.lyrics.status == LyricsStatus::Ready {
                    accent
                } else {
                    TEXT_MUTED
                })
                .truncate(),
        );
    }
    if let Some(nxt) = lyric_next {
        meta = meta.child(
            text(nxt)
                .font(rune::TextStyle::new(9.2, 480.0))
                .color(TEXT_MUTED)
                .truncate(),
        );
    }

    let hero = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(artwork)
        .child(meta);

    // Wavy animated playing scrubber (flattens on pause or hover-scrub).
    let dur = s.media.duration_secs.max(1.0);
    let ratio = (s.media.position_secs / dur).clamp(0.0, 1.0) as f32;
    const TRACK_W: f32 = 178.0;
    let scrub_visual = wavy_scrubber(
        TRACK_W,
        ratio,
        s.media.playing,
        s.scrub_hovered,
        s.tick,
        accent,
        tok,
    );

    let timeline = row()
        .w_full()
        .gap(6.0)
        .items_center()
        .child(
            text(fmt_time(s.media.position_secs))
                .font(theme::font_mono())
                .color(TEXT_MUTED),
        )
        .child(
            el().key("media-seek-track")
                .role("slider")
                .label("Seek playback timeline")
                .hit()
                .w(TRACK_W)
                .h(14.0)
                .items_center()
                .on_hover_change::<IslandState>(|s, inside, tx| {
                    s.scrub_hovered = inside;
                    tx.instant();
                })
                .on_drag(move |s: &mut IslandState, d, tx| {
                    if s.media.duration_secs <= 1.0 {
                        return;
                    }
                    let frac = (d.x / TRACK_W).clamp(0.0, 1.0) as f64;
                    let target = frac * s.media.duration_secs;
                    match d.phase {
                        Phase::Down | Phase::Move => {
                            s.media.position_secs = target;
                            tx.instant();
                        }
                        Phase::Up if !d.cancelled() => {
                            s.media.position_secs = target;
                            s.send_media(MediaCommand::SeekSeconds(target));
                        }
                        _ => {}
                    }
                })
                .child(scrub_visual),
        )
        .child(
            text(fmt_time(s.media.duration_secs))
                .font(theme::font_mono())
                .color(TEXT_MUTED),
        );

    let play_icon = if s.media.playing {
        &theme::ICON_PAUSE
    } else {
        &theme::ICON_PLAY
    };

    let controls = row()
        .w_full()
        .items_center()
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(transport_btn(
                    "media-prev",
                    "Previous track",
                    &theme::ICON_PREV,
                    false,
                    accent,
                    MediaCommand::Previous,
                    tok,
                ))
                .child(transport_btn(
                    "media-play",
                    "Play or pause",
                    play_icon,
                    true,
                    accent,
                    MediaCommand::PlayPause,
                    tok,
                ))
                .child(transport_btn(
                    "media-next",
                    "Next track",
                    &theme::ICON_NEXT,
                    false,
                    accent,
                    MediaCommand::Next,
                    tok,
                )),
        )
        .child(spacer())
        .child(
            el().key("media-lyrics-toggle")
                .role("button")
                .label("Toggle live lyrics in compact notch")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(10.0)
                .fill(if s.show_lyrics_in_pill {
                    accent.alpha(0.16)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_lyrics_in_pill())
                .child(
                    row()
                        .gap(4.5)
                        .items_center()
                        .child(
                            el().size(4.5, 4.5)
                                .radius(2.25)
                                .fill(if s.show_lyrics_in_pill {
                                    accent
                                } else {
                                    TEXT_MUTED.alpha(0.6)
                                }),
                        )
                        .child(
                            text(if s.show_lyrics_in_pill {
                                "Lyrics"
                            } else {
                                "Lyrics off"
                            })
                            .font(theme::font_caption())
                            .color(if s.show_lyrics_in_pill {
                                accent
                            } else {
                                TEXT_MUTED
                            }),
                        ),
                ),
        );

    col()
        .key("now-media-active")
        .w_full()
        .h_full()
        .py(4.0)
        .gap(8.0)
        .child(hero)
        .child(spacer())
        .child(timeline)
        .child(controls)
}

/// True continuous vector sine scrubber (`Shape::stroke_with`) + crisp vertical playhead pill.
/// Smoothly flattens into a straight hairline bar when paused or hover-scrubbing.
fn wavy_scrubber(
    track_w: f32,
    ratio: f32,
    playing: bool,
    hovered: bool,
    tick: u64,
    accent: Color,
    tok: &theme::SurfaceTokens,
) -> El {
    if tok.dot_matrix_bars {
        return theme::metric_bar(track_w, 5.0, ratio, accent, tok);
    }

    let chip_col = tok.chip;
    let clamped = ratio.clamp(0.0, 1.0);

    el().w(track_w)
        .h(14.0)
        .shape_with(move |[w, h], _scale| {
            let cy = h * 0.5;
            let playhead_x = (w * clamped).clamp(1.5, w - 1.5);
            let mut shape = Shape::new();

            // Unplayed calm track hairline
            if playhead_x + 3.0 < w {
                shape = shape.line(
                    [playhead_x + 3.0, cy],
                    [w, cy],
                    if hovered { 3.5 } else { 2.0 },
                    LineCap::Round,
                    chip_col,
                );
            }

            if hovered {
                if playhead_x > 1.5 {
                    shape = shape.line([1.0, cy], [playhead_x, cy], 4.2, LineCap::Round, accent);
                }
                // Crisp circular knob when hover-scrubbing
                shape = shape.rounded_rect(
                    [playhead_x - 4.5, cy - 4.5, 9.0, 9.0],
                    4.5,
                    Color::WHITE,
                );
            } else if playing && playhead_x >= 8.0 {
                // Continuous smooth vector sine wave up to playhead
                const STEP: f32 = 2.0;
                const WAVE_K: f32 = 0.34;
                const AMP: f32 = 2.6;
                let phase = (tick as f32) * 0.52;
                let end_x = (playhead_x - 2.5).max(2.0);
                let steps = ((end_x / STEP).ceil() as usize).max(2);
                let mut pts = Vec::with_capacity(steps + 1);

                for i in 0..=steps {
                    let x = ((i as f32) * STEP).min(end_x);
                    let env_start = (x / 7.0).min(1.0);
                    let env_end = ((end_x - x) / 6.0).min(1.0);
                    let y = cy + (x * WAVE_K - phase).sin() * AMP * env_start * env_end;
                    pts.push([x, y]);
                }

                shape = shape.stroke_with(pts, false, 2.2, LineCap::Round, accent);
                shape = shape.rounded_rect(
                    [playhead_x - 1.25, cy - 5.2, 2.5, 10.4],
                    1.25,
                    Color::WHITE,
                );
            } else {
                if playhead_x > 1.5 {
                    shape = shape.line([1.0, cy], [playhead_x, cy], 2.6, LineCap::Round, accent);
                }
                if playhead_x >= 2.0 {
                    shape = shape.rounded_rect(
                        [playhead_x - 1.1, cy - 4.2, 2.2, 8.4],
                        1.1,
                        Color::WHITE.alpha(0.88),
                    );
                }
            }

            shape
        })
}

fn companion_stage(s: &IslandState, tok: &theme::SurfaceTokens) -> El {
    let top_card = if let Some(sess) = s.active_session() {
        let dot = theme::activity_color(sess.activity);
        let short = short_agent_name(&sess.agent);
        let title = if sess.turns > 0 {
            format!("{short} · T{}", sess.turns)
        } else {
            short.to_owned()
        };
        let detail = if sess.current_detail.is_empty() {
            sess.activity.label().to_owned()
        } else {
            sess.current_detail.clone()
        };
        let pid = sess.pid;
        let repo_hint = sess.repo.clone();
        let has_pid = pid.is_some();

        let mut card = col()
            .key("now-agent-card")
            .role("button")
            .label("Open Dev room for active agent")
            .hit()
            .w_full()
            .grow(1.0)
            .px(10.0)
            .py(9.0)
            .gap(5.0)
            .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
            .fill(if tok.cardless {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
            } else {
                tok.card
            })
            .hover_fill(tok.card_hover)
            .border(1.0, dot.alpha(0.26))
            .on_press(|s: &mut IslandState| s.open_dev_sub(DevSection::Agents))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(el().size(6.5, 6.5).radius(3.25).fill(dot))
                    .child(
                        el().grow(1.0).clip_rounded(0.0).child(
                            text(title)
                                .font(theme::font_body())
                                .color(TEXT_PRIMARY)
                                .truncate(),
                        ),
                    )
                    .child(
                        text(sess.activity.label())
                            .font(theme::font_caption())
                            .color(dot),
                    ),
            )
            .child(
                text(detail)
                    .font(theme::font_caption())
                    .color(TEXT_SECONDARY)
                    .truncate(),
            );

        if has_pid {
            card = card.child(spacer()).child(
                row()
                    .w_full()
                    .items_center()
                    .child(spacer())
                    .child(
                        el().key("now-agent-focus")
                            .role("button")
                            .label("Focus agent window")
                            .hit()
                            .h(20.0)
                            .px(8.0)
                            .radius(10.0)
                            .fill(dot.alpha(0.16))
                            .hover_fill(dot.alpha(0.28))
                            .center()
                            .on_press(move |_: &mut IslandState| {
                                crate::win::focus::focus_session_window(pid, &repo_hint);
                            })
                            .child(text("↗ Focus").font(theme::font_caption()).color(dot)),
                    ),
            );
        }
        card
    } else if let Some(port) = s.dev_ports.first() {
        let p = port.port;
        let label = format!(":{p} {}", port.friendly_label);
        col()
            .key("now-port-card")
            .role("button")
            .label("Open Dev Ports")
            .hit()
            .w_full()
            .grow(1.0)
            .px(10.0)
            .py(9.0)
            .gap(5.0)
            .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
            .fill(if tok.cardless {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
            } else {
                tok.card
            })
            .hover_fill(tok.card_hover)
            .border(1.0, theme::accent_emerald().alpha(0.26))
            .on_press(|s: &mut IslandState| s.open_dev_sub(DevSection::Ports))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(el().size(6.5, 6.5).radius(3.25).fill(theme::accent_emerald()))
                    .child(
                        el().grow(1.0).clip_rounded(0.0).child(
                            text(label)
                                .font(theme::font_body())
                                .color(TEXT_PRIMARY)
                                .truncate(),
                        ),
                    ),
            )
            .child(spacer())
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(
                        text(format!("PID {}", port.pid))
                            .font(theme::font_mono())
                            .color(TEXT_MUTED),
                    )
                    .child(spacer())
                    .child(
                        el().key("now-port-open")
                            .role("button")
                            .label("Open localhost server")
                            .hit()
                            .h(20.0)
                            .px(8.0)
                            .radius(10.0)
                            .fill(theme::accent_emerald().alpha(0.18))
                            .hover_fill(theme::accent_emerald().alpha(0.30))
                            .center()
                            .on_press(move |s: &mut IslandState| s.open_localhost_port(p))
                            .child(
                                text("↗ Open")
                                    .font(theme::font_caption())
                                    .color(theme::accent_emerald()),
                            ),
                    ),
            )
    } else {
        col()
            .key("now-agent-idle")
            .role("button")
            .label("Open Dev room")
            .hit()
            .w_full()
            .grow(1.0)
            .px(10.0)
            .py(10.0)
            .gap(4.0)
            .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
            .fill(if tok.cardless {
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
            } else {
                tok.card
            })
            .hover_fill(tok.card_hover)
            .border(1.0, tok.card_border)
            .on_press(|s: &mut IslandState| s.open_room(Room::Dev))
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(el().size(6.0, 6.0).radius(3.0).fill(TEXT_MUTED))
                    .child(
                        text("Standing by")
                            .font(theme::font_body())
                            .color(TEXT_SECONDARY),
                    ),
            )
            .child(
                text("No active agents or servers")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED)
                    .truncate(),
            )
            .child(spacer())
            .child(
                text("Agents & Dev Ports ↗")
                    .font(theme::font_caption())
                    .color(tok.accent_primary.alpha(0.88)),
            )
    };

    // Interactive Focus Timer pill
    let focus_color = if s.timer.running {
        theme::accent_emerald()
    } else {
        tok.accent_primary
    };
    let task_text = s.focus_task_edit.text.trim();
    let focus_sub = if !task_text.is_empty() {
        task_text.to_owned()
    } else if s.timer.running {
        "Focusing…".into()
    } else {
        "Focus timer".into()
    };

    let focus_pill = row()
        .key("now-focus-pill")
        .w_full()
        .h(46.0)
        .px(10.0)
        .gap(8.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(if tok.cardless {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.03 }
        } else {
            tok.card
        })
        .hover_fill(tok.card_hover)
        .border(
            1.0,
            if s.timer.running {
                focus_color.alpha(0.32)
            } else {
                tok.card_border
            },
        )
        .items_center()
        .child(
            row()
                .key("now-focus-open")
                .role("button")
                .label("Open Focus & Scratchpad")
                .hit()
                .grow(1.0)
                .h_full()
                .gap(7.0)
                .items_center()
                .on_press(|s: &mut IslandState| s.open_control_sub(ControlSection::Focus))
                .child(icon(&theme::ICON_TIMER, 13.0).color(focus_color))
                .child(
                    col()
                        .grow(1.0)
                        .clip_rounded(0.0)
                        .gap(1.0)
                        .child(
                            text(s.timer.formatted())
                                .font(theme::font_mono())
                                .color(TEXT_PRIMARY),
                        )
                        .child(
                            text(focus_sub)
                                .font(theme::font_caption())
                                .color(TEXT_MUTED)
                                .truncate(),
                        ),
                ),
        )
        .child(
            el().key("now-focus-toggle")
                .role("button")
                .label("Start or pause focus timer")
                .hit()
                .size(26.0, 26.0)
                .radius(13.0)
                .fill(focus_color.alpha(0.18))
                .hover_fill(focus_color.alpha(0.30))
                .center()
                .on_press(|s: &mut IslandState| s.timer.toggle())
                .child(
                    icon(
                        if s.timer.running {
                            &theme::ICON_PAUSE
                        } else {
                            &theme::ICON_PLAY
                        },
                        11.5,
                    )
                    .color(focus_color),
                ),
        );

    col()
        .w_full()
        .h_full()
        .py(4.0)
        .gap(8.0)
        .child(top_card)
        .child(focus_pill)
}

fn short_agent_name(agent: &str) -> &str {
    if agent.contains("Claude") {
        "Claude"
    } else if agent.contains("OpenCode") {
        "OpenCode"
    } else if agent.contains("Codex") {
        "Codex"
    } else if agent.contains("Antigravity") {
        "Antigravity"
    } else {
        agent
    }
}

fn fmt_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn transport_btn(
    key: &'static str,
    label: &'static str,
    glyph: &'static rune::Icon,
    primary: bool,
    accent: Color,
    cmd: MediaCommand,
    tok: &theme::SurfaceTokens,
) -> El {
    let size = if primary { 30.0 } else { 24.0 };
    let (fill, hover, border_col, fg) = if primary {
        match tok.preset {
            ThemePreset::DotMatrix => (Color::TRANSPARENT, tok.chip, TEXT_PRIMARY, TEXT_PRIMARY),
            ThemePreset::LiquidGlass => (
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.24 },
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.34 },
                Color { r: 1.0, g: 1.0, b: 1.0, a: 0.42 },
                TEXT_PRIMARY,
            ),
            ThemePreset::PureVoid => (
                accent.alpha(0.24),
                accent.alpha(0.36),
                accent.alpha(0.55),
                TEXT_PRIMARY,
            ),
            ThemePreset::PrecisionStudio => (
                TEXT_PRIMARY,
                Color::WHITE,
                Color::TRANSPARENT,
                Color::BLACK,
            ),
        }
    } else {
        (tok.chip, tok.chip_hover, Color::TRANSPARENT, TEXT_PRIMARY)
    };

    let mut btn = el()
        .key(key)
        .role("button")
        .label(label)
        .hit()
        .size(size, size)
        .radius(size * 0.5)
        .fill(fill)
        .hover_fill(hover)
        .center()
        .on_press(move |s: &mut IslandState| {
            if matches!(cmd, MediaCommand::PlayPause) && !s.media.available {
                s.media.playing = !s.media.playing;
            }
            s.send_media(cmd);
        });

    if border_col != Color::TRANSPARENT {
        btn = btn.border(1.1, border_col);
    }

    btn.child(icon(glyph, if primary { 14.0 } else { 12.0 }).color(fg))
}
