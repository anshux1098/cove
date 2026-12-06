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

    let action_btns = if s.timer_completed_prompt {
        row()
            .gap(6.0)
            .child(
                el().key("timer-done-task")
                    .role("button")
                    .label("Mark focus task done")
                    .hit()
                    .h(28.0)
                    .px(12.0)
                    .radius(14.0)
                    .fill(theme::accent_emerald().alpha(0.92))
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
                    .h(28.0)
                    .px(10.0)
                    .radius(14.0)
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
                    .h(28.0)
                    .px(14.0)
                    .radius(14.0)
                    .fill(accent)
                    .center()
                    .on_press(|s: &mut IslandState| {
                        s.timer_completed_prompt = false;
                        s.timer.toggle();
                    })
                    .child(
                        text(if s.timer.running { "Pause" } else { "Start" })
                            .font(theme::font_body())
                            .color(Color::BLACK),
                    ),
            )
            .child(
                el().key("timer-reset")
                    .role("button")
                    .label("Reset timer")
                    .hit()
                    .h(28.0)
                    .px(10.0)
                    .radius(14.0)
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
        .px(if tok.cardless { 4.0 } else { 10.0 })
        .py(if tok.cardless { 4.0 } else { 7.0 })
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(tok.card)
        .items_center()
        .child(
            col()
                .gap(1.0)
                .child(
                    text(if s.timer_completed_prompt {
                        "Session Finished"
                    } else if s.timer.running {
                        "Focus Session"
                    } else {
                        "Focus Timer"
                    })
                    .font(theme::font_caption())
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

    let bar = theme::metric_bar(436.0, 4.5, progress, accent, &tok);

    let presets = row()
        .w_full()
        .gap(6.0)
        .child(preset_btn("5m", 5, &tok))
        .child(preset_btn("15m", 15, &tok))
        .child(preset_btn("25m", 25, &tok))
        .child(preset_btn("45m", 45, &tok));

    let focus_input = row()
        .w_full()
        .h(24.0)
        .px(8.0)
        .radius(8.0)
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .border(1.0, tok.card_border)
        .items_center()
        .gap(6.0)
        .child(text("Task").font(theme::font_caption()).color(accent))
        .child(
            text_input(&s.focus_task_edit, theme::font_caption().lh(18.0))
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
        .h(26.0)
        .px(8.0)
        .radius(8.0)
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .border(1.0, tok.card_border)
        .items_center()
        .gap(6.0)
        .child(text("Note").font(theme::font_caption()).color(TEXT_MUTED))
        .child(
            text_input(&s.scratchpad_edit, theme::font_caption().lh(18.0))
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
        .gap(6.0)
        .child(readout)
        .child(bar)
        .child(presets)
        .child(focus_input)
        .child(note_input)
}

fn preset_btn(label: &'static str, minutes: u32, tok: &theme::SurfaceTokens) -> El {
    el()
        .key(format!("preset-{minutes}"))
        .role("button")
        .label(label)
        .hit()
        .grow(1.0)
        .h(22.0)
        .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
        .fill(tok.chip)
        .hover_fill(tok.chip_hover)
        .center()
        .on_press(move |s: &mut IslandState| {
            s.timer_completed_prompt = false;
            s.timer.set_preset(minutes);
        })
        .child(text(label).font(theme::font_caption()).color(TEXT_PRIMARY))
}
