use rune::{El, col, el, icon, row, spacer, text};

use crate::state::{FormFactor, IslandState};
use crate::theme::{self, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Page 5: Local-only Clipboard History + Screen OCR (`Alt+Shift+O`) & Color Picker (`Alt+Shift+C`).
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let accent = if tok.dot_matrix_bars {
        tok.accent_primary
    } else {
        theme::accent_violet()
    };

    let mut header = row()
        .w_full()
        .items_center()
        .gap(6.0)
        .child(
            text(if s.clipboard_items.is_empty() {
                "Clipboard History".to_owned()
            } else {
                format!("Clipboard · {} held", s.clipboard_items.len())
            })
            .font(theme::font_title())
            .color(TEXT_PRIMARY),
        )
        .child(spacer())
        .child(
            el()
                .key("clip-ocr-btn")
                .role("button")
                .label("Capture Screen OCR")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(10.0)
                .fill(tok.accent_primary.alpha(0.18))
                .hover_fill(tok.accent_primary.alpha(0.30))
                .center()
                .on_press(|s: &mut IslandState| {
                    s.pinned_open = false;
                    s.mode = crate::state::IslandMode::Compact;
                    crate::win::capture::spawn_capture_tool(crate::win::capture::CaptureMode::Ocr);
                })
                .child(text("OCR").font(theme::font_caption()).color(tok.accent_primary)),
        )
        .child(
            el()
                .key("clip-color-btn")
                .role("button")
                .label("Screen Color Picker")
                .hit()
                .h(20.0)
                .px(8.0)
                .radius(10.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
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

    if !s.clipboard_items.is_empty() {
        header = header.child(
            el()
                .key("clip-clear-btn")
                .role("button")
                .label("Clear unpinned clipboard items")
                .hit()
                .h(20.0)
                .px(7.5)
                .radius(10.0)
                .fill(tok.chip)
                .hover_fill(tok.chip_hover)
                .center()
                .on_press(|s: &mut IslandState| s.clear_unpinned_clips())
                .child(text("Clear").font(theme::font_caption()).color(TEXT_SECONDARY)),
        );
    }

    let body = if s.clipboard_items.is_empty() {
        col()
            .w_full()
            .grow(1.0)
            .center()
            .gap(4.0)
            .child(
                text("Copy text, screenshots, or pick colors anywhere")
                    .font(theme::font_body())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Stored strictly in local RAM · Alt+Shift+O (OCR) · Alt+Shift+C (Color)")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
    } else {
        let mut list = col()
            .w_full()
            .grow(1.0)
            .gap(if tok.cardless { 1.0 } else { 5.0 });
        for (idx, item) in s.clipboard_items.iter().take(4).enumerate() {
            if tok.cardless && idx > 0 {
                list = list.child(el().w_full().h(1.0).fill(tok.divider));
            }
            let clip_id = item.id;
            let text_to_copy = item.text.clone();
            let pinned = item.pinned;

            let mut row_el = row()
                .key(format!("clip-row-{idx}"))
                .w_full()
                .h(30.0)
                .px(if tok.cardless { 4.0 } else { 10.0 })
                .gap(7.0)
                .radius(if tok.dot_matrix_bars { 6.0 } else { 9.0 })
                .fill(tok.card)
                .hover_fill(tok.card_hover)
                .items_center()
                .child(
                    el()
                        .key(format!("clip-pin-{idx}"))
                        .role("button")
                        .label("Pin clipboard item")
                        .hit()
                        .size(18.0, 18.0)
                        .radius(9.0)
                        .fill(if pinned { accent.alpha(0.22) } else { tok.chip })
                        .hover_fill(tok.chip_hover)
                        .center()
                        .on_press(move |s: &mut IslandState| s.toggle_pin_clip(clip_id))
                        .child(
                            icon(&theme::ICON_PIN, 10.0)
                                .color(if pinned { accent } else { TEXT_MUTED }),
                        ),
                )
                .child(
                    el()
                        .key(format!("clip-copy-{idx}"))
                        .role("button")
                        .label("Copy snippet to clipboard")
                        .hit()
                        .grow(1.0)
                        .h_full()
                        .clip_rounded(0.0)
                        .items_center()
                        .on_press_tx(move |s: &mut IslandState, tx| {
                            tx.copy(text_to_copy.clone());
                            let is_img = s
                                .clipboard_items
                                .iter()
                                .find(|c| c.id == clip_id)
                                .and_then(|c| c.image_path.clone());
                            if let Some(p) = is_img {
                                s.add_dropped_files(std::slice::from_ref(&p));
                            } else {
                                s.toast = Some(crate::state::Toast {
                                    title: "Copied from Clipboard".into(),
                                    body: String::new(),
                                    expires_at: std::time::Instant::now()
                                        + std::time::Duration::from_secs(2),
                                });
                            }
                        })
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(if let Some(swatch) = item.swatch {
                                    el().size(11.0, 11.0).radius(5.5).fill(swatch)
                                } else {
                                    el().size(0.0, 0.0)
                                })
                                .child(
                                    text(item.preview.clone())
                                        .font(theme::font_mono())
                                        .color(TEXT_PRIMARY)
                                        .truncate(),
                                ),
                        ),
                )
                .child(
                    el()
                        .key(format!("clip-del-{idx}"))
                        .role("button")
                        .label("Delete clipboard item")
                        .hit()
                        .size(18.0, 18.0)
                        .radius(9.0)
                        .fill(tok.chip)
                        .hover_fill(tok.chip_hover)
                        .center()
                        .on_press(move |s: &mut IslandState| s.delete_clip(clip_id))
                        .child(icon(&theme::ICON_CLOSE, 9.0).color(TEXT_SECONDARY)),
                );

            if !tok.cardless {
                row_el = row_el.border(
                    1.0,
                    if pinned {
                        accent.alpha(0.45)
                    } else {
                        tok.card_border
                    },
                );
            }
            list = list.child(row_el);
        }
        list
    };

    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(header)
        .child(body)
}
