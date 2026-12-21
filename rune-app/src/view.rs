//! RattleDoc v2.7 — Pure Obsidian Carbon IDE Workbench (Native GPU Rune UI).
//!
//! Pixel-faithful split-pane Obsidian IDE layout:
//! - Top chrome bar: Blue R icon + `RattleDoc / <filename>` + `● ms · KB · Status` |
//!   `Editor + Canvas | Review | History` | Electric Cobalt `Export` + utility icons
//! - Far-left vertical icon rail (`Documents`, `Outline`, `Templates`, `Math/SVG`, `Lock/Sign`, `MCP API`)
//! - Left 50% pane: Tabbed line-numbered Obsidian code editor (or docked Outline / Templates / Math / Lock / MCP & AI panel)
//! - Right 50% pane: Deep carbon dot-matrix canvas (`#0B0E14`) + top-right `100% · A4 Portrait · Spatial Lock` HUD +
//!   single pure white paper sheet floating in a luminous Electric Cobalt Blue ambient glow.

use rune::{Color, Cx, El, ScrollSpec, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_kit::Kit;

use crate::inspector::left_workbench_pane;
use crate::overlays::{active_modal_layer, active_popover_layer, toast_stack};
use crate::state::{ActiveModal, ActivePopover, AppState, RailSection, WorkspaceView};
use crate::theme::{
    IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_DOC, IC_EXPORT, IC_GEAR, IC_GIT, IC_LINK, IC_LOCK,
    IC_OUTLINE, IC_PLAY, IC_SEARCH, IC_SIGMA, IC_SPARKLE, IC_TEMPLATES, OB, TY_HEADING,
    TY_MONO_TINY, TY_RAIL, TY_SMALL, TY_SMALL_SEMI, TY_TINY, TY_TITLE, TY_UI, TY_UI_SEMI,
    obsidian_kit, rgba,
};

fn top_icon_btn(key: &str, ic: &'static rune::Icon, active: bool, help: &str) -> El {
    row()
        .key(key.to_string())
        .size(28.0, 28.0)
        .radius(6.0)
        .center()
        .role("button")
        .label(help.to_string())
        .help(help.to_string())
        .fill(if active { OB.blue_tint } else { Color::TRANSPARENT })
        .border(1.0, if active { OB.blue_border } else { Color::TRANSPARENT })
        .hover(OB.bg_hover)
        .press_scale(0.95)
        .hit()
        .child(icon(ic, 14.0).color(if active { OB.blue_bright } else { OB.ink_secondary }))
}

/// Signature Electric Blue RattleDoc app icon badge.
fn blue_app_badge(s: &AppState) -> El {
    if let Some(ref img) = s.app_icon {
        if img.pixels().size().0 > 0 {
            return el()
                .key("app-icon-img")
                .size(22.0, 22.0)
                .radius(5.5)
                .clip_rounded(5.5)
                .shadow(2.0, 8.0, rgba(37, 99, 235, 0.40))
                .pixels_fit(img.pixels(), SurfaceFit::Fill);
        }
    }
    row()
        .key("app-icon-vec")
        .size(22.0, 22.0)
        .radius(5.5)
        .center()
        .fill(OB.blue)
        .border(1.0, rgba(255, 255, 255, 0.25))
        .shadow(2.0, 8.0, rgba(37, 99, 235, 0.45))
        .child(text("R").font(TextStyle::new(12.0, 750.0)).color(Color::WHITE))
}

/// Full-width Obsidian IDE top window chrome bar.
fn top_chrome_bar(s: &AppState, titlebar_inset: f32) -> El {
    let left_pad = if titlebar_inset > 16.0 { titlebar_inset + 8.0 } else { 16.0 };
    let filename = s.document_filename();

    let status_tag = if s.brand.encrypt.is_some() {
        "AES-128"
    } else if s.brand.pdfa3 {
        "PDF/A-3b"
    } else {
        "Verified"
    };

    let telemetry_pill = row()
        .key("btn-engine-pulse")
        .h(24.0)
        .px(9.0)
        .radius(12.0)
        .items_center()
        .gap(6.0)
        .fill(OB.bg_canvas)
        .border(1.0, OB.border)
        .hover(OB.bg_surface)
        .press_scale(0.97)
        .hit()
        .on_press(|st: &mut AppState| st.modal = Some(ActiveModal::Proofs))
        .child(el().size(6.0, 6.0).radius(3.0).fill(OB.blue_bright))
        .child(
            text(format!("{:.1} ms · {:.0} KB · {status_tag}", s.pdf_ms, s.pdf_size_kb))
                .font(TY_MONO_TINY)
                .color(OB.ink_secondary),
        );

    let left_group = row()
        .items_center()
        .gap(8.0)
        .child(blue_app_badge(s))
        .child(text("RattleDoc").font(TY_TITLE).color(OB.ink))
        .child(text("/").font(TY_UI).color(OB.ink_gutter))
        .child(
            text(filename)
                .font(TY_UI)
                .color(OB.ink_secondary)
                .truncate(),
        )
        .child(icon(&IC_GIT, 13.0).color(OB.ink_muted))
        .child(telemetry_pill);

    // Center 3-way segmented workbench switch: Editor + Canvas | Review | History
    let seg_btn = |key: &str, label: &str, target: WorkspaceView| {
        let active = s.workspace_view == target;
        row()
            .key(key.to_string())
            .h(26.0)
            .px(12.0)
            .radius(6.0)
            .center()
            .fill(if active { OB.bg_surface_hi } else { Color::TRANSPARENT })
            .border(1.0, if active { OB.border_hi } else { Color::TRANSPARENT })
            .hover(if active { OB.bg_surface_hi } else { OB.bg_hover })
            .press_scale(0.97)
            .hit()
            .on_press(move |st: &mut AppState| st.workspace_view = target)
            .child(
                text(label.to_string())
                    .font(if active { TY_SMALL_SEMI } else { TY_SMALL })
                    .color(if active { OB.ink } else { OB.ink_muted }),
            )
    };

    let center_segments = row()
        .key("top-mode-segments")
        .padding(2.0)
        .radius(8.0)
        .fill(OB.bg_canvas)
        .border(1.0, OB.border)
        .gap(2.0)
        .child(seg_btn("seg-editor-canvas", "Editor + Canvas", WorkspaceView::EditorCanvas))
        .child(seg_btn("seg-review", "Review", WorkspaceView::Review))
        .child(seg_btn("seg-history", "History", WorkspaceView::History));

    let export_btn = row()
        .key("btn-export")
        .h(28.0)
        .px(12.0)
        .radius(7.0)
        .center()
        .gap(6.0)
        .role("button")
        .label("Export")
        .fill(OB.blue)
        .hover(OB.blue_hover)
        .press(OB.blue_pressed)
        .press_scale(0.97)
        .shadow(2.0, 12.0, rgba(37, 99, 235, 0.38))
        .hit()
        .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Export))
        .child(icon(&IC_EXPORT, 13.0).color(Color::WHITE))
        .child(text("Export").font(TY_UI_SEMI).color(Color::WHITE));

    let right_group = row()
        .items_center()
        .gap(4.0)
        .child(export_btn)
        .child(el().w(4.0))
        .child(
            top_icon_btn("btn-cmd-palette", &IC_SEARCH, s.modal == Some(ActiveModal::CommandPalette), "Command Palette (⌘K)")
                .on_press(|st: &mut AppState| {
                    st.popover = None;
                    st.modal = Some(ActiveModal::CommandPalette);
                    st.palette_query.text.clear();
                }),
        )
        .child(
            top_icon_btn("btn-style", &IC_GEAR, s.popover == Some(ActivePopover::Style), "Document Theme & Brand Kit")
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Style)),
        )
        .child(
            top_icon_btn(
                "btn-top-ai",
                &IC_SPARKLE,
                s.active_rail == RailSection::McpAi || s.agent_busy,
                "MCP & AI Agents",
            )
            .on_press(|st: &mut AppState| st.select_rail(RailSection::McpAi)),
        );

    col()
        .key("top-chrome-bar")
        .w_full()
        .child(
            row()
                .w_full()
                .h(45.0)
                .pl(left_pad)
                .pr(14.0)
                .items_center()
                .fill(OB.bg_chrome)
                .child(left_group)
                .child(el().key("drag-left").grow(1.0).h_full().window_drag())
                .child(center_segments)
                .child(el().key("drag-right").grow(1.0).h_full().window_drag())
                .child(right_group),
        )
        .child(el().w_full().h(1.0).fill(OB.border))
}

/// Far-left 68px vertical icon rail matching the exact Obsidian IDE mockup.
fn left_icon_rail(s: &AppState) -> El {
    let rail_item = |key: &str, ic: &'static rune::Icon, label: &str, section: RailSection| {
        let active = s.workspace_view == WorkspaceView::EditorCanvas && s.active_rail == section;
        col()
            .key(key.to_string())
            .w(56.0)
            .py(7.0)
            .radius(8.0)
            .center()
            .gap(4.0)
            .role("button")
            .label(label.to_string())
            .fill(if active { OB.bg_surface } else { Color::TRANSPARENT })
            .border(1.0, if active { OB.border_hi } else { Color::TRANSPARENT })
            .hover(if active { OB.bg_surface } else { OB.bg_hover })
            .press_scale(0.96)
            .hit()
            .on_press(move |st: &mut AppState| st.select_rail(section))
            .child(
                icon(ic, 15.5).color(if active {
                    if section == RailSection::McpAi {
                        OB.blue_bright
                    } else {
                        OB.ink
                    }
                } else {
                    OB.ink_muted
                }),
            )
            .child(
                text(label.to_string())
                    .font(TY_RAIL)
                    .color(if active { OB.ink } else { OB.ink_muted }),
            )
    };

    row()
        .key("left-icon-rail")
        .w(68.0)
        .h_full()
        .child(
            col()
                .w(67.0)
                .h_full()
                .py(10.0)
                .items_center()
                .justify_between()
                .fill(OB.bg_rail)
                .child(
                    col()
                        .items_center()
                        .gap(5.0)
                        .child(rail_item("rail-documents", &IC_DOC, "Documents", RailSection::Documents))
                        .child(rail_item("rail-outline", &IC_OUTLINE, "Outline", RailSection::Outline))
                        .child(rail_item("rail-templates", &IC_TEMPLATES, "Templates", RailSection::Templates))
                        .child(rail_item("rail-math", &IC_SIGMA, "Math/SVG", RailSection::MathSvg))
                        .child(rail_item("rail-lock", &IC_LOCK, "Lock/Sign", RailSection::LockSign))
                        .child(rail_item("rail-mcp", &IC_LINK, "MCP / AI", RailSection::McpAi)),
                )
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            top_icon_btn("rail-gear", &IC_GEAR, s.popover == Some(ActivePopover::Style), "Style & Brand Kit")
                                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Style)),
                        )
                        .child(
                            top_icon_btn("rail-ai-spark", &IC_SPARKLE, s.ai_bar_open, "Toggle Inline AI Writer")
                                .on_press(|st: &mut AppState| {
                                    st.workspace_view = WorkspaceView::EditorCanvas;
                                    st.active_rail = RailSection::Documents;
                                    st.ai_bar_open = !st.ai_bar_open;
                                }),
                        ),
                ),
        )
        .child(el().w(1.0).h_full().fill(OB.border))
}

/// Subtle architectural dot-matrix grid for the deep carbon `#0B0E14` preview canvas.
fn dot_matrix_backdrop(cols: usize, rows: usize) -> El {
    let mut layer = el()
        .key("canvas-dot-grid")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();
    let step = 28.0;
    for ry in 0..rows {
        let y = 14.0 + (ry as f32) * step;
        for cx in 0..cols {
            let x = 14.0 + (cx as f32) * step;
            layer = layer.child(
                el().key(format!("d-{cx}-{ry}"))
                    .absolute(x, y)
                    .size(2.0, 2.0)
                    .radius(1.0)
                    .fill(OB.dot),
            );
        }
    }
    layer
}

/// Right Live Paper Preview Canvas: deep carbon dot-matrix void + cobalt-glowing crisp white sheet.
fn live_paper_canvas(s: &AppState, full_width: bool) -> El {
    let total = s.pages.len().max(1);
    let idx = s.active_page.min(total - 1);
    let (rw, rh) = s.page_dims.get(idx).copied().unwrap_or((893, 1263));
    let aspect = (rw.max(1) as f32) / (rh.max(1) as f32);

    let zoom_mult = if s.zoom_pct == 0 {
        1.0
    } else {
        (s.zoom_pct as f32) / 100.0
    };

    let (base_w, base_h) = if aspect >= 1.15 {
        let w = if full_width { 880.0 } else { 540.0 };
        (w, w / aspect)
    } else {
        let h = if full_width { 690.0 } else { 640.0 };
        (h * aspect, h)
    };
    let max_w = if full_width { 1140.0 } else { 590.0 };
    let max_h = if full_width { 760.0 } else { 710.0 };
    let page_w = (base_w * zoom_mult).clamp(260.0, max_w);
    let page_h = (base_h * zoom_mult).clamp(240.0, max_h);

    let zoom_text = if s.zoom_pct == 0 {
        "100%".to_string()
    } else {
        format!("{}%", s.zoom_pct)
    };

    // Top-right HUD badge (`100% · A4 Portrait · Page 1 of 4`) matching mockup's `100% · A4 Portrait · Spatial Lock`
    let hud_pill = row()
        .key("canvas-hud-pill")
        .h(28.0)
        .px(10.0)
        .radius(7.0)
        .items_center()
        .gap(7.0)
        .fill(rgba(20, 24, 33, 0.90))
        .border(1.0, OB.border)
        .child(
            row()
                .key("hud-zoom-cycle")
                .px(4.0)
                .py(2.0)
                .radius(4.0)
                .hover(OB.bg_hover)
                .hit()
                .on_press(|st: &mut AppState| {
                    st.zoom_pct = match st.zoom_pct {
                        0 | 100 => 125,
                        125 => 75,
                        _ => 0,
                    };
                })
                .child(text(zoom_text).font(TY_MONO_TINY).color(OB.ink_secondary)),
        )
        .child(text("·").font(TY_TINY).color(OB.ink_gutter))
        .child(text(s.page_format_label()).font(TY_TINY).color(OB.ink_muted))
        .child(text("·").font(TY_TINY).color(OB.ink_gutter))
        .child(
            row()
                .items_center()
                .gap(4.0)
                .child(
                    row()
                        .key("hud-prev-page")
                        .size(18.0, 18.0)
                        .radius(4.0)
                        .center()
                        .hover(OB.bg_hover)
                        .hit()
                        .on_press(|st: &mut AppState| st.active_page = st.active_page.saturating_sub(1))
                        .child(icon(&IC_CHEVRON_LEFT, 11.0).color(if idx > 0 { OB.ink_secondary } else { OB.ink_gutter })),
                )
                .child(
                    text(format!("Page {} of {}", idx + 1, total))
                        .font(TY_MONO_TINY)
                        .color(OB.ink_secondary),
                )
                .child(
                    row()
                        .key("hud-next-page")
                        .size(18.0, 18.0)
                        .radius(4.0)
                        .center()
                        .hover(OB.bg_hover)
                        .hit()
                        .on_press(|st: &mut AppState| {
                            if st.active_page + 1 < st.pages.len() {
                                st.active_page += 1;
                            }
                        })
                        .child(icon(&IC_CHEVRON_RIGHT, 11.0).color(if idx + 1 < total { OB.ink_secondary } else { OB.ink_gutter })),
                ),
        );

    let present_btn = if full_width {
        Some(
            row()
                .key("review-present-btn")
                .h(28.0)
                .px(10.0)
                .radius(7.0)
                .center()
                .gap(5.0)
                .fill(OB.bg_surface)
                .border(1.0, OB.border_hi)
                .hover(OB.bg_surface_hi)
                .hit()
                .on_press(|st: &mut AppState| st.modal = Some(ActiveModal::Present))
                .child(icon(&IC_PLAY, 10.0).color(OB.blue_bright))
                .child(text("Present").font(TY_TINY).color(OB.ink)),
        )
    } else {
        None
    };

    // Hero crisp white paper sheet floating in a luminous Electric Cobalt Blue ambient glow
    let paper_sheet = if let Some(px) = s.pages.get(idx) {
        el().key(format!("hero-paper-{idx}"))
            .size(page_w, page_h)
            .radius(8.0)
            .fill(Color::WHITE)
            .border(1.0, rgba(255, 255, 255, 0.24))
            .shadow(0.0, 56.0, OB.paper_glow)
            .child(
                el().w_full()
                    .h_full()
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .pixels_fit(px, SurfaceFit::Fill),
            )
    } else {
        el().size(440.0, 620.0)
            .radius(8.0)
            .fill(Color::WHITE)
            .shadow(0.0, 56.0, OB.paper_glow)
    };

    let dot_cols = if full_width { 48 } else { 26 };

    let mut top_hud_row = row()
        .w_full()
        .px(18.0)
        .pt(14.0)
        .items_center()
        .justify_end()
        .gap(8.0);
    if let Some(pbtn) = present_btn {
        top_hud_row = top_hud_row.child(pbtn);
    }
    top_hud_row = top_hud_row.child(hud_pill);

    el().key("live-canvas-pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .clip_x()
        .fill(OB.bg_canvas)
        .child(dot_matrix_backdrop(dot_cols, 30))
        .child(
            col()
                .w_full()
                .h_full()
                .child(top_hud_row)
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .center()
                        .pb(18.0)
                        .child(paper_sheet),
                ),
        )
}

/// History & Saved Library view (replaces left editor pane when `History` top tab is active).
fn history_pane(s: &AppState) -> El {
    let mut snap_list = col().w_full().gap(6.0);
    for (idx, snap) in s.undo_stack.iter().enumerate().rev() {
        let rev_num = idx + 1;
        let is_current = idx + 1 == s.undo_stack.len();
        let line_count = snap.lines().count();
        let snap_clone = snap.clone();
        snap_list = snap_list.child(
            row()
                .key(format!("hist-snap-{idx}"))
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(8.0)
                .items_center()
                .justify_between()
                .fill(if is_current { OB.blue_tint } else { OB.bg_surface })
                .border(1.0, if is_current { OB.blue_border } else { OB.border })
                .hover(OB.bg_surface_hi)
                .hit()
                .on_press(move |st: &mut AppState| {
                    st.restore_raw(&snap_clone);
                    st.push_toast(format!("Restored revision #{rev_num}"), None, None);
                })
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(if is_current {
                                format!("Revision #{rev_num} (Current)")
                            } else {
                                format!("Revision #{rev_num}")
                            })
                            .font(TY_UI_SEMI)
                            .color(if is_current { OB.blue_bright } else { OB.ink }),
                        )
                        .child(text(format!("{line_count} lines")).font(TY_TINY).color(OB.ink_muted)),
                )
                .child(
                    text(if is_current { "Active" } else { "Restore" })
                        .font(TY_TINY)
                        .color(if is_current { OB.blue_bright } else { OB.ink_secondary }),
                ),
        );
    }

    let mut lib_list = col().w_full().gap(6.0);
    if s.saved_docs.is_empty() {
        lib_list = lib_list.child(
            row()
                .w_full()
                .padding(12.0)
                .radius(8.0)
                .fill(OB.bg_surface)
                .border(1.0, OB.border)
                .child(
                    text("No saved library documents yet. Press ⌘S to snapshot to ~/.rattledoc/library.")
                        .font(TY_SMALL)
                        .color(OB.ink_muted)
                        .wrap(),
                ),
        );
    } else {
        for (i, d) in s.saved_docs.iter().enumerate() {
            let content = d.rdoc.clone();
            let title = d.title.clone();
            lib_list = lib_list.child(
                row()
                    .key(format!("hist-lib-{i}"))
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .radius(8.0)
                    .items_center()
                    .justify_between()
                    .fill(OB.bg_surface)
                    .border(1.0, OB.border)
                    .hover(OB.bg_surface_hi)
                    .hit()
                    .on_press(move |st: &mut AppState| {
                        st.restore_raw(&content);
                        st.workspace_view = WorkspaceView::EditorCanvas;
                        st.push_toast(format!("Loaded {title}"), None, None);
                    })
                    .child(
                        col()
                            .gap(2.0)
                            .child(text(d.title.clone()).font(TY_UI_SEMI).color(OB.ink).truncate())
                            .child(text(format!("{} pages", d.pages)).font(TY_TINY).color(OB.ink_muted)),
                    )
                    .child(text("Open").font(TY_TINY).color(OB.blue_bright)),
            );
        }
    }

    col()
        .key("pane-history")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(
            row()
                .w_full()
                .h(45.0)
                .px(16.0)
                .items_center()
                .justify_between()
                .fill(OB.bg_chrome)
                .child(text("Revision History & Saved Library").font(TY_HEADING).color(OB.ink))
                .child(
                    row()
                        .key("hist-save-btn")
                        .h(26.0)
                        .px(10.0)
                        .radius(6.0)
                        .center()
                        .fill(OB.blue)
                        .hover(OB.blue_hover)
                        .hit()
                        .on_press(|st: &mut AppState| st.save_to_library())
                        .child(text("Save Snapshot (⌘S)").font(TY_TINY).color(Color::WHITE)),
                ),
        )
        .child(el().w_full().h(1.0).fill(OB.border))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(14.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(text("SESSION REVISIONS").font(TY_TINY).color(OB.ink_muted))
                        .child(snap_list),
                )
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(text("LOCAL LIBRARY (~/.rattledoc/library)").font(TY_TINY).color(OB.ink_muted))
                        .child(lib_list),
                ),
        )
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let k: Kit = obsidian_kit();
    let titlebar_inset = cx.titlebar_inset();

    let workbench = match s.workspace_view {
        WorkspaceView::EditorCanvas => row()
            .key("split-workbench")
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .child(
                col()
                    .key("left-pane-half")
                    .grow(1.0)
                    .h_full()
                    .min_w(0.0)
                    .min_h(0.0)
                    .child(left_workbench_pane(s, &k)),
            )
            .child(el().w(1.0).h_full().fill(OB.border))
            .child(live_paper_canvas(s, false)),
        WorkspaceView::Review => live_paper_canvas(s, true),
        WorkspaceView::History => row()
            .key("history-workbench")
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .child(
                col()
                    .key("history-pane-half")
                    .grow(1.0)
                    .h_full()
                    .min_w(0.0)
                    .min_h(0.0)
                    .child(history_pane(s)),
            )
            .child(el().w(1.0).h_full().fill(OB.border))
            .child(live_paper_canvas(s, false)),
    };

    let main_body = row()
        .key("main-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(left_icon_rail(s))
        .child(workbench);

    let mut root = el()
        .key("rattledoc-root")
        .w_full()
        .h_full()
        .fill(OB.bg_canvas)
        .on_drop_files(|st: &mut AppState, paths, _| {
            if let Some(p) = paths.into_iter().next() {
                st.load_rdoc_file(p.to_path_buf());
            }
        })
        .child(
            col()
                .key("app-shell")
                .w_full()
                .h_full()
                .child(top_chrome_bar(s, titlebar_inset))
                .child(main_body),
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
