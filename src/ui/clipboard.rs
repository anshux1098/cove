use rune::{Cursor, DragItem, El, col, el, icon, row, spacer, text, text_input};

use crate::state::{FormFactor, IslandState};
use crate::theme::{self, NOTCH_BG, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Page 5: Local-only Clipboard History + Screen OCR (`Alt+Shift+O`) & Color Picker (`Alt+Shift+C`).
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let accent = if tok.dot_matrix_bars {
        tok.accent_primary
    } else {
        theme::accent_violet()
    };

    let raw_q = s.clipboard_filter.text.trim();
    let filter_q = raw_q.to_ascii_lowercase();
    let filtered: Vec<_> = s
        .clipboard_items
        .iter()
        .filter(|item| {
            filter_q.is_empty()
                || item.preview.to_ascii_lowercase().contains(&filter_q)
                || item.text.to_ascii_lowercase().contains(&filter_q)
        })
        .collect();

    let btn_r = if tok.dot_matrix_bars { 6.0 } else { 10.0 };

    if s.clipboard_items.is_empty() {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(4.0)
            .child(
                text("Copy text, screenshots, or pick colors anywhere")
                    .font(theme::font_body())
                    .color(TEXT_PRIMARY),
            )
            .child(
                text("Private RAM only · Skips password managers automatically")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            );
    }

    let show_filter = s.clipboard_items.len() >= 2 || !filter_q.is_empty();
    let top_bar = if show_filter {
        let mut filter_box = row()
            .grow(1.0)
            .h(22.0)
            .px(8.0)
            .radius(if tok.dot_matrix_bars { 6.0 } else { 8.0 })
            .fill(if tok.cardless { tok.chip } else { tok.card })
            .border(
                1.0,
                if !filter_q.is_empty() {
                    accent.alpha(0.45)
                } else {
                    tok.card_border
                },
            )
            .items_center()
            .gap(6.0)
            .child(text("⌕").font(theme::font_caption()).color(TEXT_MUTED))
            .child(
                text_input(&s.clipboard_filter, theme::font_caption().lh(16.0))
                    .key("clip-filter-input")
                    .label("Filter clipboard history")
                    .single_line()
                    .grow(1.0)
                    .color(TEXT_PRIMARY)
                    .placeholder("Filter snippets…", TEXT_MUTED)
                    .on_edit(|s: &mut IslandState| {
                        s.pinned_open = true;
                        &mut s.clipboard_filter
                    }),
            );
        if !filter_q.is_empty() {
            filter_box = filter_box.child(
                el()
                    .key("clip-filter-clear")
                    .role("button")
                    .label("Clear clipboard filter")
                    .hit()
                    .size(16.0, 16.0)
                    .radius(8.0)
                    .fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.clipboard_filter.text.clear())
                    .child(icon(&theme::ICON_CLOSE, 8.0).color(TEXT_SECONDARY)),
            );
        }
        row()
            .w_full()
            .h(22.0)
            .items_center()
            .gap(6.0)
            .child(filter_box)
            .child(
                el()
                    .key("clip-clear-btn")
                    .role("button")
                    .label("Clear unpinned clipboard items")
                    .hit()
                    .h(22.0)
                    .px(8.5)
                    .radius(btn_r)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.clear_unpinned_clips())
                    .child(text("Clear").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
    } else {
        row()
            .w_full()
            .h(20.0)
            .items_center()
            .gap(6.0)
            .child(
                text("Local RAM only · drag row out to paste")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
            .child(spacer())
            .child(
                el()
                    .key("clip-clear-btn")
                    .role("button")
                    .label("Clear unpinned clipboard items")
                    .hit()
                    .h(20.0)
                    .px(8.0)
                    .radius(btn_r)
                    .fill(tok.chip)
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.clear_unpinned_clips())
                    .child(text("Clear").font(theme::font_caption()).color(TEXT_SECONDARY)),
            )
    };

    let mut list = col()
        .w_full()
        .grow(1.0)
        .gap(if tok.cardless { 2.0 } else { 4.0 })
        .child(top_bar);

    if !filter_q.is_empty() && filtered.is_empty() {
        list = list.child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(8.0)
                .child(
                    text(format!("No clips match \"{raw_q}\""))
                        .font(theme::font_body())
                        .color(TEXT_SECONDARY)
                        .truncate(),
                )
                .child(
                    el()
                        .key("clip-filter-clear-empty")
                        .role("button")
                        .label("Clear clipboard filter")
                        .hit()
                        .h(22.0)
                        .px(10.0)
                        .radius(btn_r)
                        .fill(accent.alpha(0.18))
                        .hover_fill(accent.alpha(0.28))
                        .center()
                        .on_press(|s: &mut IslandState| s.clipboard_filter.text.clear())
                        .child(text("Clear filter").font(theme::font_caption()).color(accent)),
                ),
        );
        return list;
    }

    for (idx, item) in filtered.iter().take(3).enumerate() {
        if tok.cardless && idx > 0 {
            list = list.child(el().w_full().h(1.0).fill(tok.divider));
        }
        let clip_id = item.id;
        let text_to_copy = item.text.clone();
        let text_for_drag = item.text.clone();
        let img_for_drag = item.image_path.clone();
        let pinned = item.pinned;

        let mut row_el = row()
            .key(format!("clip-row-{idx}"))
            .w_full()
            .h(26.0)
            .px(if tok.cardless { 4.0 } else { 9.0 })
            .gap(7.0)
            .radius(if tok.dot_matrix_bars { 6.0 } else { 9.0 })
            .fill(if pinned {
                accent.alpha(0.08)
            } else {
                tok.card
            })
            .hover_fill(if pinned {
                accent.alpha(0.14)
            } else {
                tok.card_hover
            })
            .cursor(Cursor::Grab)
            .drag_out(move |_: &IslandState| {
                if let Some(p) = &img_for_drag {
                    Some(DragItem::new().file(p).opaque(NOTCH_BG))
                } else {
                    Some(DragItem::new().text(&text_for_drag).opaque(NOTCH_BG))
                }
            })
            .items_center()
            .child(
                el()
                    .key(format!("clip-pin-{idx}"))
                    .role("button")
                    .label(if pinned { "Unpin clipboard item" } else { "Pin clipboard item" })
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
                            .is_some_and(|c| c.image_path.is_some());
                        s.toast = Some(crate::state::Toast {
                            title: if is_img {
                                "Copied image path".into()
                            } else {
                                "Copied from Clipboard".into()
                            },
                            body: if is_img {
                                "Drag row out to share the file".into()
                            } else {
                                String::new()
                            },
                            expires_at: std::time::Instant::now()
                                + std::time::Duration::from_secs(2),
                        });
                    })
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(if let Some(swatch) = item.swatch {
                                el().size(12.0, 12.0)
                                    .radius(4.0)
                                    .fill(swatch)
                                    .border(1.0, rune::Color { r: 1.0, g: 1.0, b: 1.0, a: 0.32 })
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
}
