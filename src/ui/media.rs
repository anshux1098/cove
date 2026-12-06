use rune::{Color, El, Phase, SurfaceFit, col, el, icon, row, spacer, text};

use crate::media::lyrics::LyricsStatus;
use crate::state::{FormFactor, IslandState, MediaCommand};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, ThemePreset};

/// Page 2: Media Tab — Always shows Title + Artist + 2-line Synced Lyrics, clean Empty State,
/// adaptive scrubber, and right-balanced Lyrics toggle beside transport controls.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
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
            .w_full()
            .h_full()
            .center()
            .gap(8.0)
            .child(
                el().size(42.0, 42.0)
                    .radius(12.0)
                    .fill(accent.alpha(0.14))
                    .border(1.0, accent.alpha(0.28))
                    .center()
                    .child(icon(&theme::ICON_MUSIC, 20.0).color(accent)),
            )
            .child(
                text("Nothing playing")
                    .font(theme::font_title())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Start Spotify, YouTube, or Apple Music to sync art & C:\\lyricsh")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            );
    }

    let art_radius = if tok.dot_matrix_bars { 8.0 } else { 13.0 };
    let artwork = if let Some(img) = s.media.artwork.as_ref().filter(|i| i.size().is_some()) {
        el().size(58.0, 58.0)
            .radius(art_radius)
            .clip_rounded(art_radius)
            .border(1.0, accent.alpha(0.45))
            .pixels_fit(img.pixels(), SurfaceFit::Fill)
    } else {
        el().size(58.0, 58.0)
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
                LyricsStatus::Loading => Some("Fetching synced lyrics…".into()),
                LyricsStatus::Instrumental => Some("♪ Instrumental".into()),
                _ => None,
            };
            (line, None)
        });

    let mut meta = col()
        .grow(1.0)
        .gap(1.5)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    el().grow(1.0).clip_rounded(0.0).child(
                        text(s.media.title.clone())
                            .font(theme::font_title())
                            .color(TEXT_PRIMARY)
                            .truncate(),
                    ),
                )
                .child(
                    text(s.media.source_app.clone())
                        .font(theme::font_caption())
                        .color(accent),
                ),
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
                .font(theme::font_body())
                .color(if s.lyrics.status == LyricsStatus::Ready {
                    accent
                } else {
                    TEXT_SECONDARY
                })
                .truncate(),
        );
    }
    if let Some(nxt) = lyric_next {
        meta = meta.child(
            text(nxt)
                .font(theme::font_caption())
                .color(TEXT_MUTED)
                .truncate(),
        );
    }

    let dur = s.media.duration_secs.max(1.0);
    let ratio = (s.media.position_secs / dur).clamp(0.0, 1.0) as f32;
    const TRACK_W: f32 = 340.0;
    let track_h = if s.scrub_hovered { 6.0 } else { 3.5 };
    let fill_w = (TRACK_W * ratio).max(0.0);

    let scrub_visual = if tok.dot_matrix_bars {
        theme::metric_bar(TRACK_W, 5.5, ratio, accent, &tok)
    } else if s.scrub_hovered {
        let thumb_left = (fill_w - 4.5).clamp(0.0, TRACK_W - 9.0);
        row()
            .w(TRACK_W)
            .h(10.0)
            .items_center()
            .child(
                el().w(TRACK_W)
                    .h(track_h)
                    .radius(track_h * 0.5)
                    .fill(tok.chip)
                    .clip_rounded(track_h * 0.5)
                    .child(el().w(fill_w).h_full().radius(track_h * 0.5).fill(accent)),
            )
            .child(
                el().size(9.0, 9.0)
                    .radius(4.5)
                    .fill(Color::WHITE)
                    .offset(thumb_left - TRACK_W, 0.0),
            )
    } else {
        el().w(TRACK_W)
            .h(track_h)
            .radius(track_h * 0.5)
            .fill(tok.chip)
            .clip_rounded(track_h * 0.5)
            .child(el().w(fill_w).h_full().radius(track_h * 0.5).fill(accent))
    };

    let timeline = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            text(fmt_time(s.media.position_secs))
                .font(theme::font_mono())
                .color(TEXT_MUTED),
        )
        .child(
            el()
                .key("media-seek-track")
                .role("slider")
                .label("Seek playback timeline")
                .hit()
                .w(TRACK_W)
                .h(12.0)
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
        .child(el().w(52.0))
        .child(spacer())
        .child(
            row()
                .gap(9.0)
                .items_center()
                .child(seek_chip("media-back10", "-10s", -10.0, &tok))
                .child(media_btn(
                    "media-prev",
                    "Previous track",
                    &theme::ICON_PREV,
                    false,
                    accent,
                    MediaCommand::Previous,
                    &tok,
                ))
                .child(media_btn(
                    "media-play",
                    "Play or pause",
                    play_icon,
                    true,
                    accent,
                    MediaCommand::PlayPause,
                    &tok,
                ))
                .child(media_btn(
                    "media-next",
                    "Next track",
                    &theme::ICON_NEXT,
                    false,
                    accent,
                    MediaCommand::Next,
                    &tok,
                ))
                .child(seek_chip("media-fwd10", "+10s", 10.0, &tok)),
        )
        .child(spacer())
        .child(
            el()
                .key("media-lyrics-toggle")
                .role("button")
                .label("Toggle live lyrics in compact notch")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(10.0)
                .fill(if s.show_lyrics_in_pill {
                    accent.alpha(0.18)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_lyrics_in_pill())
                .child(
                    text(if s.show_lyrics_in_pill { "Lyrics" } else { "Muted" })
                        .font(theme::font_caption())
                        .color(if s.show_lyrics_in_pill { accent } else { TEXT_MUTED }),
                ),
        );

    let mut hero = row()
        .w_full()
        .padding(if tok.cardless { 2.0 } else { 8.0 })
        .gap(12.0)
        .radius(if tok.dot_matrix_bars { 10.0 } else { 15.0 })
        .fill(tok.card)
        .items_center()
        .child(artwork)
        .child(meta);

    if !tok.cardless {
        hero = hero.border_gradient(1.0, accent.alpha(0.26), tok.card_border);
    }

    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(hero)
        .child(timeline)
        .child(controls)
}

fn fmt_time(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn seek_chip(key: &'static str, label: &'static str, delta: f64, tok: &theme::SurfaceTokens) -> El {
    el()
        .key(key)
        .role("button")
        .label(label)
        .hit()
        .h(22.0)
        .px(7.5)
        .radius(11.0)
        .fill(tok.chip)
        .hover_fill(tok.chip_hover)
        .center()
        .on_press(move |s: &mut IslandState| {
            let next = (s.media.position_secs + delta).clamp(0.0, s.media.duration_secs.max(0.0));
            s.media.position_secs = next;
            s.send_media(MediaCommand::SeekSeconds(next));
        })
        .child(text(label).font(theme::font_caption()).color(TEXT_SECONDARY))
}

fn media_btn(
    key: &'static str,
    label: &'static str,
    glyph: &'static rune::Icon,
    primary: bool,
    accent: Color,
    cmd: MediaCommand,
    tok: &theme::SurfaceTokens,
) -> El {
    let size = if primary { 33.0 } else { 27.0 };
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
        btn = btn.border(1.2, border_col);
    }

    if primary && tok.dot_matrix_bars {
        btn.child(
            row()
                .gap(2.0)
                .items_center()
                .child(icon(glyph, 14.0).color(fg))
                .child(el().size(4.0, 4.0).radius(2.0).fill(tok.accent_primary)),
        )
    } else {
        btn.child(icon(glyph, if primary { 15.0 } else { 13.0 }).color(fg))
    }
}
