use rune::{Color, El, col, el, row, spacer, text};

use crate::state::{DevSection, FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY};
use crate::ui::{agent, ports};

/// Room 2 ("Dev"): Unified developer workspace combining AI Agent Sessions & Localhost Ports.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let port_count = s.dev_ports.len();
    let sess_count = s.sessions.len();

    let agents_label = if sess_count > 0 {
        format!("Agents · {sess_count}")
    } else {
        "Agents".into()
    };
    let ports_label = if port_count > 0 {
        format!("Ports · {port_count}")
    } else {
        "Ports".into()
    };

    let sub_bar = row()
        .w_full()
        .h(22.0)
        .gap(6.0)
        .items_center()
        .child(sub_pill(
            "dev-sub-agents",
            &agents_label,
            s.dev_sub == DevSection::Agents,
            DevSection::Agents,
            &tok,
        ))
        .child(sub_pill(
            "dev-sub-ports",
            &ports_label,
            s.dev_sub == DevSection::Ports,
            DevSection::Ports,
            &tok,
        ))
        .child(spacer())
        .child(match s.dev_sub {
            DevSection::Ports => text(if port_count == 0 {
                "localhost · idle"
            } else {
                "localhost · live"
            })
            .font(theme::font_caption())
            .color(TEXT_MUTED),
            DevSection::Agents => el().size(0.0, 0.0),
        });

    let content = match s.dev_sub {
        DevSection::Agents => agent::view(s),
        DevSection::Ports => ports::view(s),
    };

    col()
        .key("room-dev")
        .w_full()
        .h_full()
        .gap(6.0)
        .child(sub_bar)
        .child(el().w_full().grow(1.0).child(content))
}

fn sub_pill(
    key: &'static str,
    label: &str,
    active: bool,
    section: DevSection,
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
        .hover_fill(if active {
            tok.accent_primary.alpha(0.26)
        } else {
            tok.chip
        })
        .border(
            1.0,
            if active {
                tok.accent_primary.alpha(0.35)
            } else {
                tok.card_border
            },
        )
        .center()
        .on_press(move |s: &mut IslandState| s.open_dev_sub(section))
        .child(
            text(label.to_owned())
                .font(theme::font_caption())
                .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
        )
}
