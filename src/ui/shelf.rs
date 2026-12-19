use rune::{
    Color, Cursor, DragItem, DragOperation, DragOutcome, El, FileDialogOptions, SurfaceFit, col,
    el, icon, row, spacer, text,
};

use crate::state::{FormFactor, IslandState, ShelfDragMode, ShelfItem, Toast};
use crate::theme::{self, NOTCH_BG, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Page 4: Bidirectional Drop Shelf Pro + Phone↔PC Zero-Cloud QR Drop.
pub fn view(s: &IslandState) -> El {
    let tok = theme::surface_tokens(s.theme, s.form_factor == FormFactor::DockedNotch);
    let accent = tok.accent_primary;

    let is_move = s.shelf_drag_mode == ShelfDragMode::Move;
    let status_text = if let Some(qr) = &s.qr_drop {
        format!("LAN QR Drop · {} left", qr.remaining_label())
    } else if s.shelf_items.is_empty() {
        "Drop files here to hold them".to_owned()
    } else if is_move {
        "Drag out moves · removes original".to_owned()
    } else if s.shelf_items.len() > 3 {
        format!("Drag out copies · +{} more", s.shelf_items.len() - 3)
    } else {
        "Drag out copies · keeps original".to_owned()
    };

    let btn_r = if tok.dot_matrix_bars { 6.0 } else { 10.0 };
    let mut header = row()
        .w_full()
        .h(21.0)
        .items_center()
        .gap(6.0)
        .child(icon(&theme::ICON_FOLDER, 12.5).color(if is_move && s.qr_drop.is_none() && !s.shelf_items.is_empty() {
            theme::accent_amber()
        } else {
            accent
        }))
        .child(
            el().grow(1.0).clip_rounded(0.0).child(
                text(status_text)
                    .font(theme::font_caption())
                    .color(if is_move && s.qr_drop.is_none() && !s.shelf_items.is_empty() {
                        theme::accent_amber()
                    } else {
                        TEXT_SECONDARY
                    })
                    .truncate(),
            ),
        );

    if s.qr_drop.is_some() {
        header = header.child(
            el().key("shelf-qr-btn")
                .role("button")
                .label("Stop Phone LAN QR Drop")
                .hit()
                .h(20.0)
                .px(8.5)
                .radius(btn_r)
                .fill(theme::accent_rose().alpha(0.18))
                .hover_fill(theme::accent_rose().alpha(0.32))
                .center()
                .on_press(|s: &mut IslandState| s.toggle_qr_drop())
                .child(text("Stop").font(theme::font_caption()).color(theme::accent_rose())),
        );
    } else {
        header = header
            .child(
                el().key("shelf-qr-btn")
                    .role("button")
                    .label("Open Phone LAN QR Drop")
                    .hit()
                    .h(20.0)
                    .px(8.0)
                    .radius(btn_r)
                    .fill(if !s.shelf_items.is_empty() {
                        theme::accent_emerald().alpha(0.18)
                    } else {
                        tok.chip
                    })
                    .hover_fill(tok.chip_hover)
                    .center()
                    .on_press(|s: &mut IslandState| s.toggle_qr_drop())
                    .child(
                        text(if s.shelf_items.is_empty() {
                            "QR Drop"
                        } else {
                            "To Phone"
                        })
                        .font(theme::font_caption())
                        .color(if s.shelf_items.is_empty() {
                            TEXT_PRIMARY
                        } else {
                            theme::accent_emerald()
                        }),
                    ),
            )
            .child(
                el().key("shelf-add-btn")
                    .role("button")
                    .label("Add files to shelf")
                    .hit()
                    .h(20.0)
                    .px(8.0)
                    .radius(btn_r)
                    .fill(accent.alpha(0.18))
                    .hover_fill(accent.alpha(0.30))
                    .center()
                    .on_press_tx(|_: &mut IslandState, tx| {
                        tx.open_files(
                            FileDialogOptions {
                                title: "Add files to Cove Shelf".into(),
                                ..Default::default()
                            },
                            |s: &mut IslandState, result, _| {
                                if let Ok(Some(picked)) = result {
                                    if !picked.is_empty() {
                                        s.add_dropped_files(&picked);
                                    }
                                }
                            },
                        );
                    })
                    .child(text("+ Add").font(theme::font_caption()).color(accent)),
            );

        if !s.shelf_items.is_empty() {
            header = header
                .child(
                    el().key("shelf-mode-toggle")
                        .role("button")
                        .label("Toggle whether dragging files out copies or moves them")
                        .hit()
                        .h(20.0)
                        .px(7.5)
                        .radius(btn_r)
                        .fill(if is_move {
                            theme::accent_amber().alpha(0.20)
                        } else {
                            tok.chip
                        })
                        .hover_fill(tok.chip_hover)
                        .border(
                            1.0,
                            if is_move {
                                theme::accent_amber().alpha(0.45)
                            } else {
                                tok.card_border
                            },
                        )
                        .center()
                        .on_press(|s: &mut IslandState| s.toggle_shelf_drag_mode())
                        .child(
                            text(if is_move { "Drag: Move" } else { "Drag: Copy" })
                                .font(theme::font_caption())
                                .color(if is_move {
                                    theme::accent_amber()
                                } else {
                                    TEXT_PRIMARY
                                }),
                        ),
                )
                .child(
                    el().key("shelf-clear-btn")
                        .role("button")
                        .label("Clear drop shelf")
                        .hit()
                        .h(20.0)
                        .px(7.5)
                        .radius(btn_r)
                        .fill(tok.chip)
                        .hover_fill(tok.chip_hover)
                        .center()
                        .on_press(|s: &mut IslandState| s.shelf_items.clear())
                        .child(text("Clear").font(theme::font_caption()).color(TEXT_SECONDARY)),
                );
        }
    }

    let body = if let Some(qr) = &s.qr_drop {
        let share_summary = if !qr.shared_files.is_empty() {
            format!("Sharing {} file(s) · Also receives phone uploads", qr.shared_files.len())
        } else if qr.shared_text.is_some() {
            "Sharing latest clip · Also receives phone uploads".to_owned()
        } else {
            "Scan with phone camera to transfer over local Wi-Fi".to_owned()
        };
        let url_copy = qr.url.clone();

        row()
            .key("shelf-qr-panel")
            .w_full()
            .grow(1.0)
            .gap(14.0)
            .items_center()
            .child(
                el().size(98.0, 98.0)
                    .padding(6.0)
                    .radius(if tok.dot_matrix_bars { 6.0 } else { 11.0 })
                    .fill(Color::WHITE)
                    .border(1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.35 })
                    .child(
                        el().w_full()
                            .h_full()
                            .pixels_fit(&qr.pixels, SurfaceFit::Fill),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .gap(5.0)
                    .child(
                        text("Scan with Phone Camera")
                            .font(theme::font_title())
                            .color(TEXT_PRIMARY),
                    )
                    .child(
                        text(share_summary)
                            .font(theme::font_caption())
                            .color(TEXT_SECONDARY)
                            .truncate(),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(
                                el().grow(1.0).clip_rounded(0.0).child(
                                    text(format!("http://{}:{}", qr.lan_ip, qr.port))
                                        .font(theme::font_mono())
                                        .color(accent)
                                        .truncate(),
                                ),
                            )
                            .child(
                                el().key("qr-copy-url")
                                    .role("button")
                                    .label("Copy LAN URL")
                                    .hit()
                                    .h(20.0)
                                    .px(8.0)
                                    .radius(btn_r)
                                    .fill(accent.alpha(0.18))
                                    .hover_fill(accent.alpha(0.30))
                                    .center()
                                    .on_press_tx(move |s: &mut IslandState, tx| {
                                        tx.copy(url_copy.clone());
                                        s.toast = Some(Toast {
                                            title: "Copied QR LAN Link".into(),
                                            body: String::new(),
                                            expires_at: std::time::Instant::now()
                                                + std::time::Duration::from_secs(2),
                                        });
                                    })
                                    .child(text("Copy Link").font(theme::font_caption()).color(accent)),
                            ),
                    )
                    .child(
                        text("Local Wi-Fi only · Auto-expires after transfer or 10 min")
                            .font(theme::font_caption())
                            .color(TEXT_MUTED),
                    ),
            )
    } else if s.shelf_items.is_empty() || s.drag_hovering {
        let border_col = if s.drag_hovering {
            accent
        } else {
            Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 }
        };
        let fill_col = if s.drag_hovering {
            accent.alpha(0.14)
        } else {
            tok.card
        };
        col()
            .key("shelf-drop-zone")
            .w_full()
            .grow(1.0)
            .radius(if tok.dot_matrix_bars { 10.0 } else { 15.0 })
            .fill(fill_col)
            .border(1.0, border_col)
            .border_dash(5.0, 4.0)
            .center()
            .gap(4.0)
            .child(
                text(if s.drag_hovering {
                    "Release to hold files in Shelf"
                } else {
                    "Drop files here or press Win+Shift+S"
                })
                .font(theme::font_body())
                .color(TEXT_PRIMARY),
            )
            .child(
                text("Drag thumbnails back out into Discord, Chrome, or VS Code")
                    .font(theme::font_caption())
                    .color(TEXT_MUTED),
            )
    } else {
        let mut tiles = row().w_full().grow(1.0).gap(8.0);
        let count = s.shelf_items.len().min(3);
        for (idx, item) in s.shelf_items.iter().take(3).enumerate() {
            tiles = tiles.child(shelf_tile(
                idx,
                item,
                s.dragging_out_idx == Some(idx),
                s.shelf_drag_mode,
                &tok,
            ));
        }
        if count < 3 {
            tiles = tiles.child(
                col()
                    .grow(1.0)
                    .h_full()
                    .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
                    .fill(Color::TRANSPARENT)
                    .border(1.0, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.08 })
                    .border_dash(4.0, 4.0)
                    .center()
                    .child(text("+ Drop").font(theme::font_caption()).color(TEXT_MUTED)),
            );
        }
        tiles
    };

    col()
        .w_full()
        .h_full()
        .gap(8.0)
        .child(header)
        .child(body)
}

fn shelf_tile(
    idx: usize,
    item: &ShelfItem,
    is_dragging: bool,
    drag_mode: ShelfDragMode,
    tok: &theme::SurfaceTokens,
) -> El {
    let accent = tok.accent_primary;
    let path_for_drag = item.path.clone();
    let path_for_end = item.path.clone();
    let path_for_reveal = item.path.clone();
    let path_str = item.path.to_string_lossy().into_owned();

    let preview = if let Some(img) = item.thumb.as_ref().filter(|i| i.size().is_some()) {
        el().size(36.0, 36.0)
            .radius(8.0)
            .fill(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.35 })
            .border(1.0, tok.card_border)
            .clip_rounded(8.0)
            .pixels_fit(img.pixels(), SurfaceFit::Fit)
    } else {
        el().size(36.0, 36.0)
            .radius(8.0)
            .fill(accent.alpha(0.16))
            .center()
            .child(text(item.ext.clone()).font(theme::font_caption()).color(accent))
    };

    let mut tile = col()
        .key(format!("shelf-tile-{idx}"))
        .role("button")
        .label(item.name.clone())
        .hit()
        .grow(1.0)
        .h_full()
        .padding(8.5)
        .gap(5.0)
        .radius(if tok.dot_matrix_bars { 8.0 } else { 13.0 })
        .fill(if tok.cardless { tok.chip } else { tok.card })
        .hover_fill(tok.card_hover)
        .cursor(Cursor::Grab)
        .opacity(if is_dragging { 0.35 } else { 1.0 })
        .drag_out(move |_: &IslandState| {
            let mut di = DragItem::new().file(&path_for_drag).opaque(NOTCH_BG);
            if drag_mode == ShelfDragMode::Move {
                di = di.allow_move().operation(DragOperation::Move);
            }
            Some(di)
        })
        .on_drag_start(move |s: &mut IslandState, _| s.dragging_out_idx = Some(idx))
        .on_drag_end(move |s: &mut IslandState, outcome, _| {
            s.dragging_out_idx = None;
            if drag_mode == ShelfDragMode::Move
                && (outcome == DragOutcome::Moved || !path_for_end.exists())
            {
                s.remove_shelf_item_by_path(&path_for_end);
                s.toast = Some(Toast {
                    title: "Moved from Shelf".into(),
                    body: String::new(),
                    expires_at: std::time::Instant::now() + std::time::Duration::from_secs(2),
                });
            }
        })
        .child(
            row()
                .w_full()
                .items_start()
                .gap(4.0)
                .child(preview)
                .child(spacer())
                .child(
                    el()
                        .key(format!("shelf-del-{idx}"))
                        .role("button")
                        .label("Remove from shelf")
                        .hit()
                        .size(18.0, 18.0)
                        .radius(9.0)
                        .fill(tok.chip)
                        .hover_fill(tok.chip_hover)
                        .center()
                        .on_press(move |s: &mut IslandState| s.remove_shelf_item(idx))
                        .child(icon(&theme::ICON_CLOSE, 9.0).color(TEXT_SECONDARY)),
                ),
        )
        .child(spacer())
        .child(
            el().w_full().clip_rounded(0.0).child(
                text(item.name.clone())
                    .font(theme::font_body())
                    .color(TEXT_PRIMARY)
                    .truncate(),
            ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .items_center()
                .child(
                    el()
                        .key(format!("shelf-copy-{idx}"))
                        .role("button")
                        .label("Copy file path")
                        .hit()
                        .on_press_tx(move |s: &mut IslandState, tx| {
                            tx.copy(path_str.clone());
                            s.toast = Some(Toast {
                                title: "Copied file path".into(),
                                body: String::new(),
                                expires_at: std::time::Instant::now()
                                    + std::time::Duration::from_secs(2),
                            });
                        })
                        .child(text("Path").font(theme::font_caption()).color(accent)),
                )
                .child(text("·").font(theme::font_caption()).color(TEXT_MUTED))
                .child(
                    el()
                        .key(format!("shelf-reveal-{idx}"))
                        .role("button")
                        .label("Reveal in Explorer")
                        .hit()
                        .on_press_tx(move |_: &mut IslandState, tx| {
                            let _ = tx.reveal_path(&path_for_reveal);
                        })
                        .child(text("Show").font(theme::font_caption()).color(TEXT_SECONDARY)),
                ),
        );

    tile = tile.border(
        1.0,
        if tok.cardless {
            tok.divider
        } else {
            tok.card_border
        },
    );
    tile
}
