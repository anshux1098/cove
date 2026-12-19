use rune::{Color, El, col, el, row, spacer, text, text_input};

use crate::state::{FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Built-in Focus / Pomodoro timer + Pinned Top-1 Focus Task + Persistent Scratchpad.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let progress = if s.timer.total_secs > 0 {
        s.timer.remaining_secs as f32 / s.timer.total_secs as f32
    } else {
        0.0
    };

    let accent = if tok.dot_matrix_bars {
        tok.accent_primary
    } else if s.timer.running {
        theme::accent_cyan()
    } else {
        theme::accent_violet()
    };

    let active_mins = s.timer.total_secs / 60;
    let action_btns = if s.timer_completed_prompt {
        row()
            .gap(6.0)
            .child(
                el().key("timer-done-task")
                    .role("button")
                    .label("Mark focus task done")
                    .hit()
                    .h(26.0)
                    .px(12.0)
                    .radius(13.0)
                    .fill(theme::accent_emerald().alpha(0.92))
                    .hover_fill(theme::accent_emerald())
                    .center()
                    .on_press(|s: &mut IslandState| {
                        s.focus_task_edit.text.clear();
                        s.timer_completed_prompt = false;
                        s.timer.reset();
                        s.save_scratchpad();
                    })
                    .child(text("Done").font(theme::font_caption()).color(Color::BLACK)),
            )
            .child(
                el().key("timer-plus5")
                    .role("button")
                    .label("Add 5 minutes")
                    .hit()
                    .h(26.0)
                    .px(10.0)
                    .radius(13.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| {
                        s.timer_completed_prompt = false;
                        s.timer.set_preset(5);
                        s.timer.toggle();
                    })
                    .child(text("+5m").font(theme::font_caption()).color(TEXT_PRIMARY)),
            )
    } else {
        row()
            .gap(6.0)
            .child(
                el().key("timer-toggle")
                    .role("button")
                    .label("Start or pause timer")
                    .hit()
                    .h(26.0)
                    .px(14.0)
                    .radius(13.0)
                    .fill(accent)
                    .hover_fill(accent.alpha(0.88))
                    .center()
                    .on_press(|s: &mut IslandState| {
                        s.timer_completed_prompt = false;
                        s.timer.toggle();
                    })
                    .child(
                        text(if s.timer.running { "Pause" } else { "Start" })
                            .font(theme::font_body())
                            .color(theme::on_fill_ink(accent)),
                    ),
            )
            .child(
                el().key("timer-reset")
                    .role("button")
                    .label("Reset timer")
                    .hit()
                    .h(26.0)
                    .px(10.0)
                    .radius(13.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| {
                        s.timer_completed_prompt = false;
                        s.timer.reset();
                    })
                    .child(text("Reset").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
    };

    let mut readout = row()
        .w_full()
        .h(40.0)
        .px(if tok.cardless { 2.0 } else { 10.0 })
        .radius(if tok.dot_matrix_bars { 8.0 } else { 12.0 })
        .fill(tok.card)
        .items_center()
        .child(
            col()
                .gap(0.0)
                .child(
                    text(if s.timer_completed_prompt {
                        "Session Finished"
                    } else if s.timer.running {
                        "Focus Session"
                    } else {
                        "Focus Timer"
                    })
                    .font(theme::font_caption().lh(12.0))
                    .color(accent),
                )
                .child(
                    text(s.timer.formatted())
                        .font(theme::font_timer())
                        .color(TEXT_PRIMARY),
                ),
        )
        .child(spacer())
        .child(action_btns);

    if !tok.cardless {
        readout = readout.border(1.0, tok.card_border);
    }

    // Exact inner width inside expanded pill: 476.0 - 2*14.0 = 448.0.
    let bar = theme::metric_bar(448.0, 4.0, progress, accent, &tok);

    let presets = row()
        .w_full()
        .gap(5.0)
        .child(preset_btn("5m", 5, active_mins == 5, accent, &tok))
        .child(preset_btn("15m", 15, active_mins == 15, accent, &tok))
        .child(preset_btn("25m", 25, active_mins == 25, accent, &tok))
        .child(preset_btn("45m", 45, active_mins == 45, accent, &tok));

    let focus_input = row()
        .w_full()
        .h(22.0)
        .px(8.0)
        .radius(8.0)
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .border(1.0, tok.card_border)
        .items_center()
        .gap(6.0)
        .child(text("Task").font(theme::font_caption()).color(accent))
        .child(
            text_input(&s.focus_task_edit, theme::font_caption().lh(16.0))
                .key("focus-task-input")
                .label("Top-1 focus task")
                .single_line()
                .grow(1.0)
                .color(TEXT_PRIMARY)
                .placeholder("Pin current focus task (e.g. Ship auth PR)…", TEXT_MUTED)
                .on_edit(|s: &mut IslandState| {
                    s.pinned_open = true;
                    &mut s.focus_task_edit
                }),
        );

    let note_input = row()
        .w_full()
        .h(22.0)
        .px(8.0)
        .radius(8.0)
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .border(1.0, tok.card_border)
        .items_center()
        .gap(6.0)
        .child(text("Note").font(theme::font_caption()).color(TEXT_MUTED))
        .child(
            text_input(&s.scratchpad_edit, theme::font_caption().lh(16.0))
                .key("scratchpad-input")
                .label("Quick local scratchpad")
                .single_line()
                .grow(1.0)
                .color(TEXT_PRIMARY)
                .placeholder("Quick scratchpad note (auto-saved locally)…", TEXT_MUTED)
                .on_edit(|s: &mut IslandState| {
                    s.pinned_open = true;
                    &mut s.scratchpad_edit
                }),
        );

    col()
        .w_full()
        .h_full()
        .gap(4.5)
        .child(readout)
        .child(bar)
        .child(presets)
        .child(focus_input)
        .child(note_input)
}

fn preset_btn(
    label: &'static str,
    minutes: u32,
    active: bool,
    accent: Color,
    tok: &theme::SurfaceTokens,
) -> El {
    el()
        .key(format!("preset-{minutes}"))
        .role("button")
        .label(label)
        .hit()
        .grow(1.0)
        .h(20.0)
        .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
        .fill(if active { accent.alpha(0.18) } else { tok.chip })
        .hover_fill(if active { accent.alpha(0.28) } else { tok.chip_hover })
        .border(1.0, if active { accent.alpha(0.38) } else { Color::TRANSPARENT })
        .center()
        .on_press(move |s: &mut IslandState| {
            s.timer_completed_prompt = false;
            s.timer.set_preset(minutes);
        })
        .child(
            text(label)
                .font(theme::font_caption())
                .color(if active { accent } else { TEXT_PRIMARY }),
        )
}
