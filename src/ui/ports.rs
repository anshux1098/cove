use rune::{Color, El, col, el, icon, row, spacer, text};

use crate::state::{FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Page 3: Localhost & Dev Server Manager (`Ports` tab) — tabular aligned columns + safe Kill.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let accent = tok.accent_primary;

    let header = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(el().size(6.5, 6.5).radius(3.25).fill(if s.dev_ports.is_empty() {
            TEXT_MUTED
        } else {
            theme::accent_emerald()
        }))
        .child(
            text(if s.dev_ports.is_empty() {
                "DEV SERVERS · IDLE".to_owned()
            } else {
                format!("DEV SERVERS · {} LIVE", s.dev_ports.len())
            })
            .font(theme::font_caption())
            .color(TEXT_SECONDARY),
        )
        .child(spacer())
        .child(
            text("localhost")
                .font(theme::font_mono())
                .color(TEXT_MUTED),
        );

    if s.dev_ports.is_empty() {
        return col()
            .w_full()
            .h_full()
            .gap(8.0)
            .child(header)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .center()
                    .gap(5.0)
                    .child(
                        text("No local dev servers running")
                            .font(theme::font_title())
                            .color(TEXT_PRIMARY),
                    )
                    .child(
                        text("Start node, bun, python, cargo, or go — 1-click popups will appear")
                            .font(theme::font_caption())
                            .color(TEXT_MUTED),
                    ),
            );
    }

    let mut list = col().w_full().gap(if tok.cardless { 1.0 } else { 5.0 });
    for (idx, srv) in s.dev_ports.iter().take(4).enumerate() {
        if tok.cardless && idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(tok.divider));
        }
        let port = srv.port;
        let pid = srv.pid;
        let armed = s.confirm_kill_pid == Some((pid, port));
        let url = format!("http://127.0.0.1:{port}");

        let mut r = row()
            .key(format!("port-row-{idx}"))
            .w_full()
            .h(32.0)
            .px(if tok.cardless { 4.0 } else { 10.0 })
            .gap(8.0)
            .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
            .fill(tok.card)
            .hover_fill(tok.card_hover)
            .items_center()
            .child(el().size(6.0, 6.0).radius(3.0).fill(theme::accent_emerald()))
            .child(
                el().w(48.0)
                    .clip_rounded(0.0)
                    .child(text(format!(":{port}")).font(theme::font_mono()).color(accent)),
            )
            .child(
                el().grow(1.0).clip_rounded(0.0).child(
                    text(srv.friendly_label.clone())
                        .font(theme::font_body())
                        .color(TEXT_PRIMARY)
                        .truncate(),
                ),
            )
            .child(
                el().w(30.0).clip_rounded(0.0).child(
                    text(srv.uptime_label())
                        .font(theme::font_mono())
                        .color(TEXT_MUTED),
                ),
            )
            .child(
                el()
                    .key(format!("port-open-{idx}"))
                    .role("button")
                    .label("Open in browser")
                    .hit()
                    .h(20.0)
                    .px(7.5)
                    .radius(10.0)
                    .fill(accent.alpha(0.18))
                    .hover_fill(accent.alpha(0.30))
                    .center()
                    .on_press(move |s: &mut IslandState| s.open_localhost_port(port))
                    .child(text("↗ Open").font(theme::font_caption()).color(accent)),
            )
            .child(
                el()
                    .key(format!("port-copy-{idx}"))
                    .role("button")
                    .label("Copy localhost URL")
                    .hit()
                    .h(20.0)
                    .px(6.5)
                    .radius(10.0)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press_tx(move |s: &mut IslandState, tx| {
                        tx.copy(url.clone());
                        s.toast = Some(crate::state::Toast {
                            title: format!("Copied :{port}"),
                            body: url.clone(),
                            expires_at: std::time::Instant::now()
                                + std::time::Duration::from_secs(2),
                        });
                    })
                    .child(text("Copy").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
            .child(if armed {
                el().key(format!("port-kill-{idx}"))
                    .role("button")
                    .label("Confirm terminate process")
                    .hit()
                    .h(20.0)
                    .px(8.0)
                    .radius(10.0)
                    .fill(theme::accent_rose().alpha(0.92))
                    .center()
                    .on_press(move |s: &mut IslandState| s.request_kill_port(pid, port))
                    .child(text("Sure?").font(theme::font_caption()).color(Color::BLACK))
            } else {
                el().key(format!("port-kill-{idx}"))
                    .role("button")
                    .label("Kill server process")
                    .hit()
                    .size(20.0, 20.0)
                    .radius(10.0)
                    .fill(theme::accent_rose().alpha(0.15))
                    .hover_fill(theme::accent_rose().alpha(0.30))
                    .center()
                    .on_press(move |s: &mut IslandState| s.request_kill_port(pid, port))
                    .child(icon(&theme::ICON_CLOSE, 9.5).color(theme::accent_rose()))
            });

        if !tok.cardless {
            r = r.border(1.0, tok.card_border);
        }
        list = list.child(r);
    }

    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(header)
        .child(list)
}
