//! Root Emil Kowalski + macOS Tahoe Liquid Glass Studio view for RattleDoc (native GPU Rune UI).
//!
//! Layout hierarchy:
//! - Luminous light ambient studio canvas with subtle radial depth
//! - Top dedicated `.window_drag()` titlebar band with macOS traffic-light inset + 3 floating glass capsules
//! - Main workspace: collapsible floating Liquid Glass Inspector (left) + GPU Retina Live Stage (center)
//! - Bottom floating Dynamic Dock capsule: mipmapped slide filmstrip + pinned `+`, Canvas|Grid, Zoom, Present
//! - Root-mounted Popovers, Modals (⌘K, Present, Proofs), and Sonner Toast stack

use rune::{Color, Cx, El, ScrollSpec, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::inspector::inspector_panel;
use crate::overlays::{active_modal_layer, active_popover_layer, toast_stack};
use crate::state::{ActiveModal, ActivePopover, AppState, EditorMode, StageMode};
use crate::theme::{
    G, IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_CLOSE, IC_CODE, IC_EXPORT, IC_FOLDER, IC_MINUS,
    IC_PALETTE, IC_PLAY, IC_PLUS, IC_REDO, IC_SEARCH, IC_SIDEBAR, IC_TEMPLATES, IC_UNDO,
    SPRING_SNAPPY, TY_SMALL_SEMI, TY_TINY, TY_UI, TY_UI_SEMI, glass_capsule, rgb, rgba,
    studio_kit,
};

fn glass_icon_btn(key: &str, ic: &'static rune::Icon, active: bool, disabled: bool, help: &str) -> El {
    let mut b = row()
        .key(key.to_string())
        .size(28.0, 28.0)
        .radius(8.0)
        .center()
        .role("button")
        .label(help.to_string())
        .help(help.to_string())
        .fill(if active { G.blue_tint } else { Color::TRANSPARENT });
    if disabled {
        b = b.opacity(0.36);
    } else {
        b = b
            .hover(if active { rgba(37, 99, 235, 0.14) } else { G.glass_subtle })
            .press_scale(0.95)
            .hit();
    }
    b.child(icon(ic, 14.0).color(if active { G.blue } else { G.ink_secondary }))
}

fn glass_text_btn(key: &str, ic: &'static rune::Icon, label: &str, active: bool) -> El {
    row()
        .key(key.to_string())
        .h(28.0)
        .px(9.0)
        .radius(8.0)
        .center()
        .gap(5.0)
        .role("button")
        .label(label.to_string())
        .fill(if active { G.blue_tint } else { Color::TRANSPARENT })
        .hover(if active { rgba(37, 99, 235, 0.14) } else { G.glass_subtle })
        .press_scale(0.97)
        .hit()
        .child(icon(ic, 13.0).color(if active { G.blue } else { G.ink_secondary }))
        .child(
            text(label.to_string())
                .font(TY_UI)
                .color(if active { G.blue } else { G.ink }),
        )
}

/// Signature BLUE RattleDoc app icon badge (renders decoded PNG if ready, or crisp electric-blue vector squircle).
fn blue_app_badge(s: &AppState) -> El {
    if let Some(ref img) = s.app_icon {
        if img.pixels().size().0 > 0 {
            return el()
                .key("app-icon-img")
                .size(22.0, 22.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .shadow(2.0, 6.0, rgba(37, 99, 235, 0.28))
                .pixels_fit(img.pixels(), SurfaceFit::Fill);
        }
    }
    // Instant crisp blue squircle fallback on frame 0 before async PNG decode completes
    row()
        .key("app-icon-vec")
        .size(22.0, 22.0)
        .radius(6.0)
        .center()
        .fill(G.blue)
        .border(1.0, rgba(255, 255, 255, 0.35))
        .shadow(2.0, 8.0, rgba(37, 99, 235, 0.34))
        .child(text("R").font(TextStyle::new(12.0, 750.0)).color(Color::WHITE))
}

/// Top floating Liquid Glass bar: 3 distinct capsules separated by `.window_drag()` airspace.
fn top_bar(s: &AppState, k: &Kit, titlebar_inset: f32) -> El {
    let left_pad = if titlebar_inset > 16.0 { titlebar_inset + 8.0 } else { 14.0 };

    // Left capsule: Inspector toggle, Undo/Redo, Blue App Icon, Inline Title, Templates
    let left_capsule = glass_capsule(
        row()
            .key("capsule-left")
            .h(38.0)
            .px(6.0)
            .items_center()
            .gap(4.0)
            .child(
                glass_icon_btn("btn-inspector", &IC_SIDEBAR, s.inspector_open, false, "Toggle Inspector (⌘\\)")
                    .on_press(|st: &mut AppState| st.inspector_open = !st.inspector_open),
            )
            .child(
                glass_icon_btn("btn-undo", &IC_UNDO, false, !s.can_undo(), "Undo (⌘Z)")
                    .on_press(|st: &mut AppState| st.undo()),
            )
            .child(
                glass_icon_btn("btn-redo", &IC_REDO, false, !s.can_redo(), "Redo (⇧⌘Z)")
                    .on_press(|st: &mut AppState| st.redo()),
            )
            .child(el().w(1.0).h(16.0).mx(2.0).fill(G.glass_border))
            .child(blue_app_badge(s))
            .child(
                col()
                    .w(178.0)
                    .child(
                        TextInput::new(&s.title_edit)
                            .plain()
                            .placeholder("Document title…")
                            .width(None)
                            .on_edit(|st: &mut AppState| &mut st.title_edit)
                            .on_change(|st: &mut AppState, _| st.sync_title_edit())
                            .build(k)
                            .key("doc-title-input"),
                    ),
            )
            .child(el().w(1.0).h(16.0).mx(2.0).fill(G.glass_border))
            .child(
                glass_text_btn(
                    "btn-templates",
                    &IC_TEMPLATES,
                    "Templates",
                    s.popover == Some(ActivePopover::Templates),
                )
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Templates)),
            ),
        13.0,
    );

    // Center capsule: Emil Kowalski matched-in-place spring-gliding Visual | Code segmented control
    let is_visual = s.editor_mode == EditorMode::Visual;
    let center_capsule = glass_capsule(
        row()
            .key("capsule-mode")
            .h(38.0)
            .padding(4.0)
            .items_center()
            .child(
                el().key("mode-seg-wrap")
                    .w(152.0)
                    .h(30.0)
                    .radius(9.0)
                    .fill(G.glass_subtle)
                    .child(
                        // Sliding active pill layer (matched_in_place flights smoothly on SPRING_SNAPPY)
                        row()
                            .key("mode-pill-track")
                            .absolute(2.0, 2.0)
                            .size(148.0, 26.0)
                            .child(
                                el().key("mode-slot-0").grow(1.0).h_full().children(is_visual.then(|| {
                                    el().key("mode-pill-vis")
                                        .matched("mode-pill")
                                        .matched_in_place()
                                        .w_full()
                                        .h_full()
                                        .radius(7.0)
                                        .fill(Color::WHITE)
                                        .border(1.0, rgba(15, 23, 42, 0.06))
                                        .shadow(2.0, 6.0, rgba(15, 23, 42, 0.07))
                                        .motion(SPRING_SNAPPY)
                                })),
                            )
                            .child(
                                el().key("mode-slot-1").grow(1.0).h_full().children((!is_visual).then(|| {
                                    el().key("mode-pill-code")
                                        .matched("mode-pill")
                                        .matched_in_place()
                                        .w_full()
                                        .h_full()
                                        .radius(7.0)
                                        .fill(Color::WHITE)
                                        .border(1.0, rgba(15, 23, 42, 0.06))
                                        .shadow(2.0, 6.0, rgba(15, 23, 42, 0.07))
                                        .motion(SPRING_SNAPPY)
                                })),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h_full()
                            .child(
                                row()
                                    .key("seg-visual")
                                    .grow(1.0)
                                    .h_full()
                                    .center()
                                    .hit()
                                    .role("tab")
                                    .label("Visual")
                                    .on_press(|st: &mut AppState| {
                                        st.inspector_open = true;
                                        st.set_editor_mode(EditorMode::Visual);
                                    })
                                    .child(
                                        text("Visual")
                                            .font(TY_UI)
                                            .color(if is_visual { G.ink } else { G.ink_muted }),
                                    ),
                            )
                            .child(
                                row()
                                    .key("seg-code")
                                    .grow(1.0)
                                    .h_full()
                                    .center()
                                    .hit()
                                    .role("tab")
                                    .label("Code")
                                    .on_press(|st: &mut AppState| {
                                        st.inspector_open = true;
                                        st.set_editor_mode(EditorMode::Code);
                                    })
                                    .child(
                                        text("Code")
                                            .font(TY_UI)
                                            .color(if !is_visual { G.ink } else { G.ink_muted }),
                                    ),
                            ),
                    ),
            ),
        13.0,
    );

    // Right capsule: Style, Saved, ⌘K, Primary Blue Export, </> Proofs
    let export_btn = row()
        .key("btn-export")
        .h(28.0)
        .px(11.0)
        .radius(8.0)
        .center()
        .gap(5.0)
        .role("button")
        .label("Export")
        .fill(G.blue)
        .hover(G.blue_hover)
        .press(G.blue_pressed)
        .press_scale(0.97)
        .shadow(3.0, 10.0, rgba(37, 99, 235, 0.28))
        .hit()
        .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Export))
        .child(icon(&IC_EXPORT, 13.0).color(Color::WHITE))
        .child(text("Export").font(TY_UI_SEMI).color(Color::WHITE));

    let right_capsule = glass_capsule(
        row()
            .key("capsule-right")
            .h(38.0)
            .px(6.0)
            .items_center()
            .gap(3.0)
            .child(
                glass_text_btn(
                    "btn-style",
                    &IC_PALETTE,
                    "Style",
                    s.popover == Some(ActivePopover::Style),
                )
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Style)),
            )
            .child(
                glass_text_btn(
                    "btn-saved",
                    &IC_FOLDER,
                    "Saved",
                    s.popover == Some(ActivePopover::Saved),
                )
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Saved)),
            )
            .child(
                row()
                    .key("btn-cmdk")
                    .h(28.0)
                    .px(8.0)
                    .radius(8.0)
                    .center()
                    .gap(4.0)
                    .role("button")
                    .label("Command Palette")
                    .fill(G.glass_subtle)
                    .hover(rgba(15, 23, 42, 0.08))
                    .press_scale(0.97)
                    .hit()
                    .on_press(|st: &mut AppState| {
                        st.popover = None;
                        st.modal = Some(ActiveModal::CommandPalette);
                        st.palette_query.text.clear();
                    })
                    .child(icon(&IC_SEARCH, 12.0).color(G.ink_muted))
                    .child(text("⌘K").font(TY_SMALL_SEMI).color(G.ink_muted)),
            )
            .child(el().w(1.0).h(16.0).mx(2.0).fill(G.glass_border))
            .child(export_btn)
            .child(
                glass_icon_btn("btn-proofs", &IC_CODE, s.modal == Some(ActiveModal::Proofs), false, "Benchmarks & 86 Formal Proofs")
                    .on_press(|st: &mut AppState| {
                        st.popover = None;
                        st.modal = Some(ActiveModal::Proofs);
                    }),
            ),
        13.0,
    );

    row()
        .key("top-bar")
        .w_full()
        .h(54.0)
        .pl(left_pad)
        .pr(14.0)
        .items_center()
        .child(left_capsule)
        .child(el().key("drag-gap-l").grow(1.0).h_full().hit().window_drag())
        .child(center_capsule)
        .child(el().key("drag-gap-r").grow(1.0).h_full().hit().window_drag())
        .child(right_capsule)
}

/// Center GPU Retina Live Stage (`Canvas` or `Grid` overview).
fn live_stage(s: &AppState) -> El {
    match s.stage_mode {
        StageMode::Canvas => {
            let cur = s.active_page.min(s.pages.len().saturating_sub(1));
            let Some(px) = s.pages.get(cur) else {
                return col().grow(1.0).h_full().center().child(text("Empty document").font(TY_UI).color(G.ink_muted));
            };
            let (pw, ph) = s.page_dims.get(cur).copied().unwrap_or((1280, 720));
            let aspect = (pw as f32) / (ph.max(1) as f32);

            let stage_card = if s.zoom_pct == 0 {
                // Crisp Fit mode: responsive container preserving aspect cleanly
                let (max_w, max_h) = if aspect >= 1.2 {
                    (920.0, 560.0)
                } else {
                    (520.0, 680.0)
                };
                let (w, h) = if max_w / aspect <= max_h {
                    (max_w, max_w / aspect)
                } else {
                    (max_h * aspect, max_h)
                };
                el().key("canvas-paper")
                    .size(w, h)
                    .radius(12.0)
                    .clip_rounded(12.0)
                    .fill(Color::WHITE)
                    .border(1.0, rgba(15, 23, 42, 0.08))
                    .shadow(16.0, 44.0, G.paper_shadow)
                    .pixels_fit(px, SurfaceFit::Fill)
            } else {
                let scale = (s.zoom_pct as f32) / 100.0;
                let base_w = if aspect >= 1.2 { 860.0 } else { 540.0 };
                let w = base_w * scale;
                let h = w / aspect;
                el().key("canvas-paper-zoom")
                    .size(w, h)
                    .radius(12.0)
                    .clip_rounded(12.0)
                    .fill(Color::WHITE)
                    .border(1.0, rgba(15, 23, 42, 0.08))
                    .shadow(16.0, 44.0, G.paper_shadow)
                    .pixels_fit(px, SurfaceFit::Fill)
            };

            let inner = col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .center()
                .padding(20.0)
                .child(stage_card);

            if s.zoom_pct > 100 {
                col()
                    .key("stage-canvas-scroll")
                    .grow(1.0)
                    .h_full()
                    .min_w(0.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .child(inner)
            } else {
                col()
                    .key("stage-canvas")
                    .grow(1.0)
                    .h_full()
                    .min_w(0.0)
                    .min_h(0.0)
                    .center()
                    .child(inner)
            }
        }
        StageMode::Grid => {
            let mut rows_col = col().w_full().padding(20.0).gap(16.0);
            let per_row = 3usize;
            for chunk_start in (0..s.pages.len()).step_by(per_row) {
                let mut r = row().w_full().gap(16.0);
                for idx in chunk_start..(chunk_start + per_row).min(s.pages.len()) {
                    let active = idx == s.active_page;
                    let (pw, ph) = s.page_dims.get(idx).copied().unwrap_or((1280, 720));
                    let thumb_h = if pw >= ph { 164.0 } else { 220.0 };
                    r = r.child(
                        col()
                            .key(format!("grid-card-{idx}"))
                            .grow(1.0)
                            .min_w(0.0)
                            .padding(8.0)
                            .gap(6.0)
                            .radius(14.0)
                            .fill(G.glass_card)
                            .border(if active { 2.0 } else { 1.0 }, if active { G.blue } else { G.glass_border })
                            .shadow(6.0, 20.0, rgba(15, 23, 42, 0.06))
                            .press_scale(0.985)
                            .hit()
                            .on_press(move |st: &mut AppState| {
                                st.active_page = idx;
                                st.stage_mode = StageMode::Canvas;
                            })
                            .child(
                                el().w_full()
                                    .h(thumb_h)
                                    .radius(8.0)
                                    .clip_rounded(8.0)
                                    .fill(Color::WHITE)
                                    .pixels_fit(&s.pages[idx], SurfaceFit::Fit),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .px(4.0)
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        text(format!("Page {}", idx + 1))
                                            .font(TY_SMALL_SEMI)
                                            .color(if active { G.blue } else { G.ink }),
                                    )
                                    .child(
                                        text(if active { "Active" } else { "Open" })
                                            .font(TY_TINY)
                                            .color(G.ink_muted),
                                    ),
                            ),
                    );
                }
                rows_col = rows_col.child(r);
            }
            col()
                .key("stage-grid")
                .grow(1.0)
                .h_full()
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(rows_col)
        }
    }
}

/// Floating bottom Liquid Glass Dynamic Dock: slide filmstrip + pinned `+`, Canvas|Grid, Zoom, latency, Present.
fn bottom_dock(s: &AppState) -> El {
    let total = s.pages.len();
    let mut strip = row().items_center().gap(6.0);

    for idx in 0..total {
        let active = idx == s.active_page;
        let (pw, ph) = s.page_dims.get(idx).copied().unwrap_or((1280, 720));
        let (tw, th) = if pw >= ph { (66.0, 38.0) } else { (32.0, 42.0) };

        let mut thumb = el()
            .key(format!("thumb-{idx}"))
            .size(tw, th)
            .radius(7.0)
            .clip_rounded(7.0)
            .fill(Color::WHITE)
            .border(if active { 2.0 } else { 1.0 }, if active { G.blue } else { G.glass_border })
            .shadow(2.0, 8.0, rgba(15, 23, 42, 0.08))
            .press_scale(0.96)
            .hit()
            .on_press(move |st: &mut AppState| st.active_page = idx)
            .child(el().w_full().h_full().pixels_fit(&s.pages[idx], SurfaceFit::Fill))
            .child(
                row()
                    .absolute(3.0, th - 15.0)
                    .px(4.0)
                    .h(12.0)
                    .radius(4.0)
                    .center()
                    .fill(if active { G.blue } else { rgba(15, 23, 42, 0.62) })
                    .child(text(format!("{}", idx + 1)).font(TextStyle::new(8.5, 650.0)).color(Color::WHITE)),
            );

        // Inset micro-actions on the active thumbnail when > 1 slide
        if active && total > 1 {
            let mut ops = row()
                .gap(1.0)
                .padding(1.0)
                .radius(4.0)
                .fill(rgba(255, 255, 255, 0.92));
            if idx > 0 {
                ops = ops.child(
                    row()
                        .key(format!("mv-l-{idx}"))
                        .size(13.0, 13.0)
                        .radius(3.0)
                        .center()
                        .hover(G.blue_tint)
                        .hit()
                        .on_press(move |st: &mut AppState| st.move_slide(idx, idx - 1))
                        .child(icon(&IC_CHEVRON_LEFT, 9.0).color(G.ink)),
                );
            }
            if idx + 1 < total {
                ops = ops.child(
                    row()
                        .key(format!("mv-r-{idx}"))
                        .size(13.0, 13.0)
                        .radius(3.0)
                        .center()
                        .hover(G.blue_tint)
                        .hit()
                        .on_press(move |st: &mut AppState| st.move_slide(idx, idx + 1))
                        .child(icon(&IC_CHEVRON_RIGHT, 9.0).color(G.ink)),
                );
            }
            ops = ops.child(
                row()
                    .key(format!("del-s-{idx}"))
                    .size(13.0, 13.0)
                    .radius(3.0)
                    .center()
                    .hover(G.danger_tint)
                    .hit()
                    .on_press(move |st: &mut AppState| st.delete_slide(idx))
                    .child(icon(&IC_CLOSE, 8.5).color(G.danger)),
            );
            thumb = thumb.child(
                row()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .padding(2.0)
                    .justify_end()
                    .items_start()
                    .child(ops),
            );
        }

        strip = strip.child(thumb);
    }

    // Pinned + Add Slide button (outside filmstrip overflow so never clipped)
    let add_slide_btn = row()
        .key("dock-add-slide")
        .size(32.0, 36.0)
        .radius(8.0)
        .center()
        .role("button")
        .label("Add Slide")
        .help("Add Slide")
        .fill(G.glass_subtle)
        .border(1.0, G.glass_border)
        .hover(G.blue_tint)
        .press_scale(0.95)
        .hit()
        .on_press(|st: &mut AppState| st.add_slide())
        .child(icon(&IC_PLUS, 14.0).color(G.blue));

    let stage_switch = row()
        .padding(2.0)
        .radius(9.0)
        .fill(G.glass_subtle)
        .gap(2.0)
        .child(
            row()
                .key("dock-canvas")
                .h(26.0)
                .px(9.0)
                .radius(7.0)
                .center()
                .fill(if s.stage_mode == StageMode::Canvas { Color::WHITE } else { Color::TRANSPARENT })
                .hit()
                .on_press(|st: &mut AppState| st.stage_mode = StageMode::Canvas)
                .child(
                    text("Canvas")
                        .font(TY_SMALL_SEMI)
                        .color(if s.stage_mode == StageMode::Canvas { G.ink } else { G.ink_muted }),
                ),
        )
        .child(
            row()
                .key("dock-grid")
                .h(26.0)
                .px(9.0)
                .radius(7.0)
                .center()
                .fill(if s.stage_mode == StageMode::Grid { Color::WHITE } else { Color::TRANSPARENT })
                .hit()
                .on_press(|st: &mut AppState| st.stage_mode = StageMode::Grid)
                .child(
                    text("Grid")
                        .font(TY_SMALL_SEMI)
                        .color(if s.stage_mode == StageMode::Grid { G.ink } else { G.ink_muted }),
                ),
        );

    let zoom_label = if s.zoom_pct == 0 {
        "Fit".to_string()
    } else {
        format!("{}%", s.zoom_pct)
    };
    let zoom_pill = row()
        .h(30.0)
        .px(4.0)
        .radius(9.0)
        .items_center()
        .gap(2.0)
        .fill(G.glass_subtle)
        .child(
            row()
                .key("zoom-out")
                .size(22.0, 22.0)
                .radius(6.0)
                .center()
                .hover(Color::WHITE)
                .press_scale(0.94)
                .hit()
                .on_press(|st: &mut AppState| st.zoom_out())
                .child(icon(&IC_MINUS, 11.0).color(G.ink_secondary)),
        )
        .child(
            row()
                .key("zoom-reset")
                .h(22.0)
                .px(6.0)
                .radius(6.0)
                .center()
                .hover(Color::WHITE)
                .hit()
                .on_press(|st: &mut AppState| st.zoom_reset())
                .child(text(zoom_label).font(TY_TINY).color(G.ink)),
        )
        .child(
            row()
                .key("zoom-in")
                .size(22.0, 22.0)
                .radius(6.0)
                .center()
                .hover(Color::WHITE)
                .press_scale(0.94)
                .hit()
                .on_press(|st: &mut AppState| st.zoom_in())
                .child(icon(&IC_PLUS, 11.0).color(G.ink_secondary)),
        );

    let latency_pill = row()
        .h(26.0)
        .px(8.0)
        .radius(7.0)
        .items_center()
        .gap(5.0)
        .fill(G.success_tint)
        .child(el().size(6.0, 6.0).radius(3.0).fill(G.success))
        .child(
            text(format!("{:.1} ms · {}p", s.render_ms, total))
                .font(TY_TINY)
                .color(G.success),
        );

    let present_btn = row()
        .key("dock-present")
        .h(30.0)
        .px(11.0)
        .radius(9.0)
        .center()
        .gap(5.0)
        .fill(G.ink)
        .hover(rgb(30, 41, 59))
        .press_scale(0.97)
        .hit()
        .on_press(|st: &mut AppState| {
            st.popover = None;
            st.modal = Some(ActiveModal::Present);
        })
        .child(icon(&IC_PLAY, 10.0).color(Color::WHITE))
        .child(text("Present").font(TY_SMALL_SEMI).color(Color::WHITE));

    row()
        .key("dock-row")
        .w_full()
        .pb(12.0)
        .px(16.0)
        .justify_center()
        .child(glass_capsule(
            row()
                .key("bottom-dock")
                .h(54.0)
                .px(10.0)
                .items_center()
                .gap(8.0)
                .child(strip)
                .child(add_slide_btn)
                .child(el().w(1.0).h(24.0).mx(2.0).fill(G.glass_border))
                .child(stage_switch)
                .child(zoom_pill)
                .child(latency_pill)
                .child(present_btn),
            16.0,
        ))
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let k = studio_kit();
    let titlebar_inset = cx.titlebar_inset();

    let mut workspace = row()
        .key("workspace")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .pb(8.0)
        .gap(12.0);

    if s.inspector_open {
        workspace = workspace.child(inspector_panel(s, &k));
    }
    workspace = workspace.child(
        col()
            .key("stage-column")
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .child(live_stage(s))
            .child(bottom_dock(s)),
    );

    // Luminous light Liquid Glass backdrop with soft top-left blue and bottom-right sky ambient auras
    let mut root = el()
        .key("rattledoc-root")
        .w_full()
        .h_full()
        .fill(G.canvas_bg)
        .on_drop_files(|st: &mut AppState, paths, _| {
            if let Some(p) = paths.into_iter().next() {
                st.load_rdoc_file(p.to_path_buf());
            }
        })
        .child(
            el().key("aura-tl")
                .absolute(-120.0, -140.0)
                .size(560.0, 560.0)
                .radius(280.0)
                .fill(G.canvas_aura_blue),
        )
        .child(
            el().key("aura-br")
                .absolute(980.0, 440.0)
                .size(540.0, 540.0)
                .radius(270.0)
                .fill(G.canvas_aura_sky),
        )
        .child(
            col()
                .key("app-shell")
                .w_full()
                .h_full()
                .child(top_bar(s, &k, titlebar_inset))
                .child(workspace),
        );

    if let Some(pop) = active_popover_layer(s, &k) {
        root = root.child(pop);
    }
    if let Some(modal) = active_modal_layer(s, &k) {
        root = root.child(modal);
    }
    if !s.toasts.is_empty() {
        root = root.child(toast_stack(s));
    }

    root
}
