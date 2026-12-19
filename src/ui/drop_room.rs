use rune::{Color, El, col, el, row, spacer, text};

use crate::state::{DropSection, FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY};
use crate::ui::{clipboard, shelf};

/// Room 3 ("Drop"): Unified File Shelf, Phone QR Drop, Clipboard History, plus instant OCR & Color.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let shelf_label = if s.shelf_items.is_empty() {
        "Shelf".into()
    } else {
        format!("Shelf · {}", s.shelf_items.len())
    };
    let clip_label = if s.clipboard_items.is_empty() {
        "Clipboard".into()
    } else {
        format!("Clipboard · {}", s.clipboard_items.len())
    };

    let sub_bar = row()
        .w_full()
        .h(22.0)
        .gap(6.0)
        .items_center()
        .child(sub_pill(
            "drop-sub-shelf",
            &shelf_label,
            s.drop_sub == DropSection::Shelf,
            DropSection::Shelf,
            &tok,
        ))
        .child(sub_pill(
            "drop-sub-clip",
            &clip_label,
            s.drop_sub == DropSection::Clip,
            DropSection::Clip,
            &tok,
        ))
        .child(spacer())
        .child(
            el().key("drop-quick-ocr")
                .role("button")
                .label("Capture screen text with OCR")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .border(1.0, tok.card_border)
                .center()
                .on_press(|s: &mut IslandState| {
                    s.pinned_open = false;
                    s.mode = crate::state::IslandMode::Compact;
                    crate::win::capture::spawn_capture_tool(crate::win::capture::CaptureMode::Ocr);
                })
                .child(text("OCR").font(theme::font_caption()).color(TEXT_PRIMARY)),
        )
        .child(
            el().key("drop-quick-color")
                .role("button")
                .label("Pick screen color hex")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 10.0 })
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .border(1.0, tok.card_border)
                .center()
                .on_press(|s: &mut IslandState| {
                    s.pinned_open = false;
                    s.mode = crate::state::IslandMode::Compact;
                    crate::win::capture::spawn_capture_tool(
                        crate::win::capture::CaptureMode::ColorPicker,
                    );
                })
                .child(text("Color").font(theme::font_caption()).color(TEXT_PRIMARY)),
        );

    let content = match s.drop_sub {
        DropSection::Shelf => shelf::view(s),
        DropSection::Clip => clipboard::view(s),
    };

    col()
        .key("room-drop")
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
    section: DropSection,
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
        .on_press(move |s: &mut IslandState| s.open_drop_sub(section))
        .child(
            text(label.to_owned())
                .font(theme::font_caption())
                .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
        )
}
