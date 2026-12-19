use rune::{Color, El, col, el, icon, row, spacer, text};

use crate::agents::AgentKind;
use crate::state::{AgentActivity, FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Multi-Agent AI Command Center:
/// - Empty state: quiet centered standby + 1-click hook setup row
/// - Active state: Tier 1 switcher + `↗ Focus`, Tier 2 hero + collapsible `Hooks x/4 ▾`, Tier 3 stepped 3-row timeline
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    if s.sessions.is_empty() {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(
                col()
                    .items_center()
                    .gap(4.0)
                    .child(
                        text("No AI agents connected")
                            .font(theme::font_title())
                            .color(TEXT_PRIMARY),
                    )
                    .child(
                        text("Pick an agent below to track live edits & approve commands")
                            .font(theme::font_caption())
                            .color(TEXT_MUTED),
                    ),
            )
            .child(hooks_row(s, &tok, true))
            .child(
                text(
                    s.hook_notice
                        .clone()
                        .unwrap_or_else(|| "Local only · listens on 127.0.0.1:47291".into()),
                )
                .font(theme::font_caption())
                .color(TEXT_MUTED)
                .truncate(),
            );
    }

    let Some(active) = s.active_session() else {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(12.0)
            .child(
                col()
                    .items_center()
                    .gap(4.0)
                    .child(
                        text("No AI agents connected")
                            .font(theme::font_title())
                            .color(TEXT_PRIMARY),
                    )
                    .child(
                        text("Pick an agent below to track live edits & approve commands")
                            .font(theme::font_caption())
                            .color(TEXT_MUTED),
                    ),
            )
            .child(hooks_row(s, &tok, true))
            .child(
                text(
                    s.hook_notice
                        .clone()
                        .unwrap_or_else(|| "Local only · listens on 127.0.0.1:47291".into()),
                )
                .font(theme::font_caption())
                .color(TEXT_MUTED)
                .truncate(),
            );
    };
    let act_color = if tok.dot_matrix_bars && active.activity.is_busy() {
        tok.accent_primary
    } else {
        theme::activity_color(active.activity)
    };

    // Tier 1: Parallel session pills + 1 primary Focus CTA
    let mut pills = row().gap(5.0).items_center().grow(1.0);
    for (idx, sess) in s.sessions.iter().take(3).enumerate() {
        let selected = idx == s.selected_session;
        let dot = theme::activity_color(sess.activity);
        let label = format!("{} · {}", crate::state::short_agent_label(&sess.agent), sess.repo);
        pills = pills.child(
            el()
                .key(format!("sess-{idx}"))
                .role("button")
                .label(format!("{label} ({})", sess.activity.label()))
                .hit()
                .h(22.0)
                .px(8.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 11.0 })
                .fill(if selected { dot.alpha(0.18) } else { tok.chip })
                .hover_fill(if selected { dot.alpha(0.26) } else { tok.chip_hover })
                .border(
                    1.0,
                    if selected {
                        dot.alpha(0.65)
                    } else {
                        tok.card_border
                    },
                )
                .center()
                .on_press(move |s: &mut IslandState| s.selected_session = idx)
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .child(el().size(5.5, 5.5).radius(2.75).fill(dot))
                        .child(
                            text(label)
                                .font(theme::font_caption())
                                .color(if selected { TEXT_PRIMARY } else { TEXT_SECONDARY })
                                .truncate(),
                        ),
                ),
        );
    }
    if s.sessions.len() > 3 {
        let extra = s.sessions.len() - 3;
        pills = pills.child(
            el().h(20.0)
                .px(6.5)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
                .fill(tok.chip)
                .center()
                .child(text(format!("+{extra}")).font(theme::font_caption()).color(TEXT_MUTED)),
        );
    }

    let tier1 = row()
        .w_full()
        .items_center()
        .gap(6.0)
        .child(pills)
        .child(
            el()
                .key("focus-session-btn")
                .role("button")
                .label("Focus agent terminal or IDE")
                .hit()
                .h(22.0)
                .px(9.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 11.0 })
                .fill(tok.accent_primary.alpha(0.20))
                .hover_fill(tok.accent_primary.alpha(0.32))
                .center()
                .on_press(|s: &mut IslandState| s.focus_active_session())
                .child(
                    text("↗ Focus")
                        .font(theme::font_caption())
                        .color(tok.accent_primary),
                ),
        );

    // Tier 2: Hero status line + collapsible Hooks badge
    let badge_label = match active.activity {
        AgentActivity::Done => "DONE",
        AgentActivity::Error => "ERROR",
        AgentActivity::WaitingApproval => "WAIT",
        AgentActivity::Idle => "IDLE",
        _ => "ACTIVE",
    };
    let installed_count = AgentKind::ALL
        .iter()
        .filter(|k| s.hook_statuses.iter().any(|h| h.kind == **k && h.installed))
        .count();

    let tier2 = row()
        .w_full()
        .items_center()
        .gap(7.0)
        .child(
            el().h(17.0)
                .px(5.5)
                .radius(4.5)
                .fill(act_color.alpha(0.20))
                .center()
                .child(text(badge_label).font(theme::font_keycap()).color(act_color)),
        )
        .child(
            text(format!(
                "{} · Turn {} · {}",
                active.activity.label(),
                active.turns.max(1),
                active.elapsed_label()
            ))
            .font(theme::font_body())
            .color(TEXT_PRIMARY)
            .truncate(),
        )
        .child(spacer())
        .child(
            el()
                .key("agent-hooks-toggle")
                .role("button")
                .label("Toggle hook installer drawer")
                .hit()
                .h(19.0)
                .px(7.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 9.5 })
                .fill(if s.show_hooks_drawer {
                    tok.accent_primary.alpha(0.18)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.toggle_hooks_drawer())
                .child(
                    text(format!(
                        "Hooks {}/{} {}",
                        installed_count,
                        AgentKind::ALL.len(),
                        if s.show_hooks_drawer { "▴" } else { "▾" }
                    ))
                    .font(theme::font_caption())
                    .color(if s.show_hooks_drawer {
                        tok.accent_primary
                    } else {
                        TEXT_SECONDARY
                    }),
                ),
        );

    // Tier 3: Collapsible Hook Drawer OR Stepped 3-Row Live Timeline
    let tier3 = if s.show_hooks_drawer {
        col()
            .w_full()
            .grow(1.0)
            .center()
            .gap(6.0)
            .child(hooks_row(s, &tok, false))
            .child(
                text(
                    s.hook_notice
                        .clone()
                        .unwrap_or_else(|| "Click an agent to connect or remove · stays on this PC".into()),
                )
                .font(theme::font_caption())
                .color(TEXT_MUTED)
                .truncate(),
            )
    } else if active.logs.is_empty() {
        col()
            .w_full()
            .grow(1.0)
            .center()
            .child(
                text("Waiting for next tool event…")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
    } else {
        let mut feed = col()
            .w_full()
            .grow(1.0)
            .gap(if tok.cardless { 1.0 } else { 4.0 });

        for (idx, entry) in active.logs.iter().take(3).enumerate() {
            if tok.cardless && idx > 0 {
                feed = feed.child(el().w_full().h(1.0).fill(tok.divider));
            }
            let (prefix, op_alpha) = match idx {
                0 => ("›", 1.0),
                1 => ("·", 0.72),
                _ => ("·", 0.48),
            };
            let dot_col = theme::activity_color(entry.activity).alpha(op_alpha);
            let mut r = row()
                .key(format!("log-{idx}"))
                .w_full()
                .h(24.0)
                .px(if tok.cardless { 4.0 } else { 9.0 })
                .gap(7.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 8.0 })
                .fill(tok.card)
                .hover_fill(tok.card_hover)
                .items_center()
                .child(text(prefix).font(theme::font_mono()).color(dot_col))
                .child(
                    el().w(60.0).clip_rounded(0.0).child(
                        text(entry.tool.clone())
                            .font(theme::font_caption())
                            .color(TEXT_PRIMARY.alpha(op_alpha))
                            .truncate(),
                    ),
                )
                .child(
                    el().grow(1.0).clip_rounded(0.0).child(
                        text(entry.detail.clone())
                            .font(theme::font_mono())
                            .color(TEXT_SECONDARY.alpha(op_alpha))
                            .truncate(),
                    ),
                );
            if !tok.cardless {
                r = r.border(1.0, tok.card_border);
            }
            feed = feed.child(r);
        }
        feed
    };

    col()
        .w_full()
        .h_full()
        .gap(7.0)
        .child(tier1)
        .child(tier2)
        .child(tier3)
}

fn hooks_row(s: &IslandState, tok: &theme::SurfaceTokens, centered: bool) -> El {
    let mut r = row().gap(6.0).items_center();
    if centered {
        r = r.center();
    } else {
        r = r.w_full().center();
    }
    for kind in AgentKind::ALL {
        let status = s.hook_statuses.iter().find(|h| h.kind == kind);
        let installed = status.is_some_and(|h| h.installed);
        let detected = status.is_some_and(|h| h.detected);
        let dot_color = if installed {
            theme::accent_emerald()
        } else if detected {
            theme::accent_amber()
        } else {
            TEXT_MUTED
        };
        r = r.child(
            el()
                .key(format!("hook-{}", kind.label()))
                .role("button")
                .label(format!("Toggle {} hook", kind.display_name()))
                .hit()
                .h(22.0)
                .px(9.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 11.0 })
                .fill(if installed {
                    theme::accent_emerald().alpha(0.16)
                } else {
                    tok.chip
                })
                .hover_fill(tok.chip_hover)
                .border(
                    1.0,
                    if installed {
                        theme::accent_emerald().alpha(0.4)
                    } else {
                        tok.card_border
                    },
                )
                .center()
                .on_press(move |s: &mut IslandState| s.toggle_agent_hook(kind))
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .child(el().size(5.0, 5.0).radius(2.5).fill(dot_color))
                        .child(
                            text(kind.label())
                                .font(theme::font_caption())
                                .color(if installed {
                                    theme::accent_emerald()
                                } else {
                                    TEXT_SECONDARY
                                }),
                        ),
                ),
        );
    }
    r
}

/// High-priority permission approval view with Linear/Raycast beveled keycap badges.
pub fn approval_view(s: &IslandState) -> El {
    let Some(prompt) = &s.pending_permission else {
        return view(s);
    };
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);

    let header = row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(
            el()
                .size(28.0, 28.0)
                .radius(14.0)
                .fill(theme::accent_amber().alpha(0.18))
                .center()
                .child(icon(&theme::ICON_ROBO, 15.0).color(theme::accent_amber())),
        )
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(
                    text(format!("{} · {} requests permission", prompt.agent, prompt.repo))
                        .font(theme::font_title())
                        .color(TEXT_PRIMARY)
                        .truncate(),
                )
                .child(
                    text(prompt.reason.clone())
                        .font(theme::font_caption())
                        .color(TEXT_SECONDARY)
                        .truncate(),
                ),
        )
        .child(
            el()
                .h(22.0)
                .px(9.0)
                .radius(11.0)
                .fill(theme::accent_amber().alpha(0.18))
                .center()
                .child(
                    text(prompt.tool.clone())
                        .font(theme::font_caption())
                        .color(theme::accent_amber()),
                ),
        );

    let command_box = row()
        .w_full()
        .px(12.0)
        .py(9.0)
        .gap(6.0)
        .items_center()
        .radius(if tok.dot_matrix_bars { 8.0 } else { 12.0 })
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .border(1.0, theme::accent_amber().alpha(0.28))
        .child(text("$").font(theme::font_mono()).color(theme::accent_amber()))
        .child(
            el().grow(1.0).clip_rounded(0.0).child(
                text(prompt.command.clone())
                    .font(theme::font_mono())
                    .color(TEXT_PRIMARY)
                    .truncate(),
            ),
        );

    let actions = row()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .key("perm-deny")
                .role("button")
                .label("Deny permission")
                .hit()
                .grow(1.0)
                .h(34.0)
                .radius(if tok.dot_matrix_bars { 8.0 } else { 14.0 })
                .fill(theme::accent_rose().alpha(0.16))
                .hover_fill(theme::accent_rose().alpha(0.26))
                .border(1.0, theme::accent_rose().alpha(0.38))
                .center()
                .gap(5.0)
                .on_press(|s: &mut IslandState| s.resolve_permission(false))
                .child(icon(&theme::ICON_CLOSE, 12.0).color(theme::accent_rose()))
                .child(text("Deny").font(theme::font_body()).color(theme::accent_rose()))
                .child(theme::keycap("Alt", Some(theme::accent_rose())))
                .child(theme::keycap("Shift", Some(theme::accent_rose())))
                .child(theme::keycap("N", Some(theme::accent_rose()))),
        )
        .child(
            row()
                .key("perm-allow")
                .role("button")
                .label("Allow permission")
                .hit()
                .grow(1.0)
                .h(34.0)
                .radius(if tok.dot_matrix_bars { 8.0 } else { 14.0 })
                .fill(theme::accent_emerald().alpha(0.92))
                .hover_fill(theme::accent_emerald())
                .center()
                .gap(5.0)
                .on_press(|s: &mut IslandState| s.resolve_permission(true))
                .child(icon(&theme::ICON_CHECK, 13.0).color(Color::BLACK))
                .child(text("Allow").font(theme::font_body()).color(Color::BLACK))
                .child(theme::keycap("Alt", Some(Color::BLACK.alpha(0.75))))
                .child(theme::keycap("Shift", Some(Color::BLACK.alpha(0.75))))
                .child(theme::keycap("Y", Some(Color::BLACK.alpha(0.75)))),
        );

    col()
        .w_full()
        .h_full()
        .padding(14.0)
        .gap(8.0)
        .child(header)
        .child(command_box)
        .child(spacer())
        .child(
            row()
                .w_full()
                .px(2.0)
                .child(
                    text("Runs only if you allow · Auto-denies on timeout")
                        .font(theme::font_caption())
                        .color(TEXT_MUTED),
                ),
        )
        .child(actions)
}
