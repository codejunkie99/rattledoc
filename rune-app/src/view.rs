//! RattleDoc v2.6 — Infinite Light-Table & Obsidian Dark Glass Spatial Canvas Studio.
//!
//! Layout philosophy:
//! - Dual flagship aesthetic: Luminous Light Table (#EEF2F7) ↔ Midnight Obsidian Dark Glass (#0B0E14)
//! - 90%+ open architectural drafting canvas with whisper-thin grid hairlines & ambient cobalt glow
//! - Only two floating Liquid Glass corner pills at top:
//!     Left:  Blue R icon + Inline Title + "14 Templates ▾"
//!     Right: MD · HTML · RDOC + ⚡ Agents + ☾/☀ Theme + Style + Lock + Cobalt Export ⌘E
//! - Panoramic multi-page Spread Canvas with floating crisp white sheets & editorial pills (`01 / COVER`, ...)
//! - Floating Raycast-style Glass Composer Bar at bottom center with `>_` Source Drawer, `✨ Ask AI`, `/ Insert`, and live ms pulse.

use rune::{Color, Cx, El, ScrollSpec, SurfaceFit, TextStyle, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::inspector::inspector_panel;
use crate::overlays::{active_modal_layer, active_popover_layer, toast_stack};
use crate::state::{ActiveModal, ActivePopover, AppState, SourceFormat, StageMode};
use crate::theme::{
    IC_CHEVRON_DOWN, IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_EXPORT, IC_FOCUS, IC_LOCK, IC_MINUS,
    IC_MOON, IC_PALETTE, IC_PLAY, IC_PLUS, IC_SPARKLE, IC_SPREAD, IC_SUN, IC_TERMINAL,
    SPRING_SNAPPY, TY_MONO_TINY, TY_SMALL_SEMI, TY_TINY, TY_UI, TY_UI_SEMI, glass_capsule_for,
    glass_composer_for, palette, rgb, rgba, studio_kit_for,
};

fn glass_icon_btn(key: &str, ic: &'static rune::Icon, active: bool, help: &str, dark: bool) -> El {
    let p = palette(dark);
    row()
        .key(key.to_string())
        .size(28.0, 28.0)
        .radius(8.0)
        .center()
        .role("button")
        .label(help.to_string())
        .help(help.to_string())
        .fill(if active { p.blue_tint } else { Color::TRANSPARENT })
        .border(1.0, if active { p.blue_border } else { Color::TRANSPARENT })
        .hover(if active { p.blue_tint } else { p.glass_subtle })
        .press_scale(0.95)
        .hit()
        .child(icon(ic, 14.0).color(if active { p.blue } else { p.ink_secondary }))
}

/// Signature Electric Blue RattleDoc app icon badge.
fn blue_app_badge(s: &AppState) -> El {
    if let Some(ref img) = s.app_icon {
        if img.pixels().size().0 > 0 {
            return el()
                .key("app-icon-img")
                .size(22.0, 22.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .shadow(2.0, 6.0, rgba(37, 99, 235, 0.34))
                .pixels_fit(img.pixels(), SurfaceFit::Fill);
        }
    }
    row()
        .key("app-icon-vec")
        .size(22.0, 22.0)
        .radius(6.0)
        .center()
        .fill(rgb(37, 99, 235))
        .border(1.0, rgba(255, 255, 255, 0.35))
        .shadow(2.0, 8.0, rgba(37, 99, 235, 0.40))
        .child(text("R").font(TextStyle::new(12.0, 750.0)).color(Color::WHITE))
}

/// Architectural drafting backdrop: whisper-thin grid hairlines (zero hard-edge artifacts).
fn canvas_backdrop(dark: bool) -> El {
    let p = palette(dark);
    let mut grid = el()
        .key("drafting-grid")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full();

    for ix in 1..24 {
        let x = (ix as f32) * 72.0;
        let col_line = if ix % 4 == 0 { p.grid_major } else { p.grid_line };
        grid = grid.child(
            el().key(format!("gv-{ix}"))
                .absolute(x, 0.0)
                .w(1.0)
                .h_full()
                .fill(col_line),
        );
    }
    for iy in 1..16 {
        let y = (iy as f32) * 72.0;
        let col_line = if iy % 4 == 0 { p.grid_major } else { p.grid_line };
        grid = grid.child(
            el().key(format!("gh-{iy}"))
                .absolute(0.0, y)
                .w_full()
                .h(1.0)
                .fill(col_line),
        );
    }

    grid
}

/// Top corner-only floating Liquid Glass pills separated by `.window_drag()` airspace.
fn top_corner_pills(s: &AppState, k: &Kit, titlebar_inset: f32) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let left_pad = if titlebar_inset > 16.0 { titlebar_inset + 8.0 } else { 18.0 };

    // Top-Left Corner Pill: Blue R Icon + Inline Editable Title + "14 Templates ▾"
    let left_pill = glass_capsule_for(
        row()
            .key("pill-top-left")
            .h(40.0)
            .pl(10.0)
            .pr(8.0)
            .items_center()
            .gap(8.0)
            .child(blue_app_badge(s))
            .child(
                col()
                    .w(206.0)
                    .child(
                        TextInput::new(&s.title_edit)
                            .plain()
                            .placeholder("RattleDoc Studio")
                            .width(None)
                            .on_edit(|st: &mut AppState| &mut st.title_edit)
                            .on_change(|st: &mut AppState, _| st.sync_title_edit())
                            .build(k)
                            .key("doc-title-input"),
                    ),
            )
            .child(el().size(3.5, 3.5).radius(2.0).fill(p.ink_faint))
            .child(
                row()
                    .key("btn-templates")
                    .h(28.0)
                    .px(9.0)
                    .radius(8.0)
                    .center()
                    .gap(4.0)
                    .role("button")
                    .label("Templates")
                    .fill(if s.modal == Some(ActiveModal::Templates) {
                        p.blue_tint
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(p.glass_subtle)
                    .press_scale(0.97)
                    .hit()
                    .on_press(|st: &mut AppState| {
                        st.popover = None;
                        st.modal = if st.modal == Some(ActiveModal::Templates) {
                            None
                        } else {
                            Some(ActiveModal::Templates)
                        };
                    })
                    .child(
                        text("14 Templates")
                            .font(TY_UI)
                            .color(if s.modal == Some(ActiveModal::Templates) {
                                p.blue
                            } else {
                                p.ink_secondary
                            }),
                    )
                    .child(icon(&IC_CHEVRON_DOWN, 12.0).color(p.ink_muted)),
            ),
        14.0,
        dark,
    );

    // Format segmented switcher inside Top-Right Pill: MD · HTML · RDOC
    let fmt = s.source_format;
    let fmt_btn = |key: &str, f: SourceFormat| {
        let active = fmt == f;
        let active_bg = if dark { rgba(255, 255, 255, 0.12) } else { Color::WHITE };
        row()
            .key(key.to_string())
            .h(26.0)
            .px(8.0)
            .radius(7.0)
            .center()
            .fill(if active { active_bg } else { Color::TRANSPARENT })
            .border(
                1.0,
                if active { p.glass_border } else { Color::TRANSPARENT },
            )
            .shadow(
                if active { 1.5 } else { 0.0 },
                if active { 4.0 } else { 0.0 },
                p.glass_shadow,
            )
            .hover(if active { active_bg } else { p.glass_subtle })
            .press_scale(0.96)
            .hit()
            .on_press(move |st: &mut AppState| st.set_source_format(f))
            .child(
                text(f.short_label())
                    .font(TY_SMALL_SEMI)
                    .color(if active { p.ink } else { p.ink_muted }),
            )
    };

    let format_strip = row()
        .padding(2.0)
        .radius(9.0)
        .fill(p.glass_subtle)
        .gap(2.0)
        .child(fmt_btn("fmt-md", SourceFormat::Markdown))
        .child(fmt_btn("fmt-html", SourceFormat::Html))
        .child(fmt_btn("fmt-rdoc", SourceFormat::Rdoc));

    let agents_active = s.popover == Some(ActivePopover::Agents) || s.agent_busy;
    let agents_btn = row()
        .key("btn-agents")
        .h(28.0)
        .px(9.0)
        .radius(8.0)
        .center()
        .gap(5.0)
        .role("button")
        .label("MCP & AI Agents")
        .help("Connect Claude Code / Cursor MCP or configure built-in AI Agent Writer")
        .fill(if agents_active { p.blue_tint } else { p.glass_subtle })
        .border(1.0, if agents_active { p.blue_border } else { p.glass_border })
        .hover(p.blue_tint)
        .press_scale(0.96)
        .hit()
        .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Agents))
        .child(icon(&IC_SPARKLE, 13.0).color(if agents_active { p.blue } else { p.ink_secondary }))
        .child(
            text(if s.agent_busy { "Writing…" } else { "MCP & AI" })
                .font(TY_SMALL_SEMI)
                .color(if agents_active { p.blue } else { p.ink_secondary }),
        );

    let sec_active = s.popover == Some(ActivePopover::Security) || s.is_security_active();

    let export_btn = row()
        .key("btn-export")
        .h(30.0)
        .px(12.0)
        .radius(9.0)
        .center()
        .gap(6.0)
        .role("button")
        .label("Export")
        .fill(p.blue)
        .hover(p.blue_hover)
        .press(p.blue_pressed)
        .press_scale(0.97)
        .shadow(3.0, 14.0, rgba(37, 99, 235, 0.36))
        .hit()
        .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Export))
        .child(icon(&IC_EXPORT, 13.0).color(Color::WHITE))
        .child(text("Export").font(TY_UI_SEMI).color(Color::WHITE))
        .child(text("⌘E").font(TY_TINY).color(rgba(255, 255, 255, 0.80)));

    let right_pill = glass_capsule_for(
        row()
            .key("pill-top-right")
            .h(40.0)
            .px(6.0)
            .items_center()
            .gap(5.0)
            .child(format_strip)
            .child(el().w(1.0).h(16.0).mx(1.0).fill(p.glass_border))
            .child(agents_btn)
            .child(
                glass_icon_btn(
                    "btn-theme-mode",
                    if dark { &IC_SUN } else { &IC_MOON },
                    false,
                    if dark {
                        "Switch to Light Table (⇧⌘D)"
                    } else {
                        "Switch to Obsidian Dark Glass (⇧⌘D)"
                    },
                    dark,
                )
                .on_press(|st: &mut AppState| st.toggle_dark_mode()),
            )
            .child(
                glass_icon_btn(
                    "btn-style",
                    &IC_PALETTE,
                    s.popover == Some(ActivePopover::Style),
                    "Theme & Page Style",
                    dark,
                )
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Style)),
            )
            .child(
                glass_icon_btn(
                    "btn-security",
                    &IC_LOCK,
                    sec_active,
                    "PDF/A-3b, AES-128 Password & Auto-TOC",
                    dark,
                )
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::Security)),
            )
            .child(export_btn),
        14.0,
        dark,
    );

    row()
        .key("top-bar-band")
        .w_full()
        .h(64.0)
        .pl(left_pad)
        .pr(18.0)
        .pt(14.0)
        .items_center()
        .child(left_pill)
        .child(el().key("drag-spacer").grow(1.0).h_full().window_drag())
        .child(right_pill)
}

/// Compute proportional rendered dimensions for a page card on the Light-Table Spread.
fn spread_card_dims(raw_w: u32, raw_h: u32, compact: bool) -> (f32, f32) {
    let aspect = (raw_w.max(1) as f32) / (raw_h.max(1) as f32);
    if aspect >= 1.15 {
        // Landscape (16x9 pitch deck or a4-landscape certificate)
        let target_w = if compact { 360.0 } else { 430.0 };
        (target_w, (target_w / aspect).clamp(205.0, 330.0))
    } else {
        // Portrait (A4 / Letter paper, report, NDA, resume, invoice)
        let target_h = if compact { 440.0 } else { 495.0 };
        ((target_h * aspect).clamp(275.0, 395.0), target_h)
    }
}

/// Panoramic Spatial Light-Table Spread: all pages laid out side-by-side like an art director's board.
fn spread_canvas(s: &AppState) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let total = s.pages.len();
    let compact = s.inspector_open;

    let mut cards = row()
        .key("spread-cards-row")
        .items_center()
        .gap(if compact { 24.0 } else { 30.0 })
        .px(if compact { 24.0 } else { 42.0 })
        .py(14.0);

    for (idx, px) in s.pages.iter().enumerate() {
        let (rw, rh) = s.page_dims.get(idx).copied().unwrap_or((893, 1263));
        let (cw, ch) = spread_card_dims(rw, rh, compact);
        let active = idx == s.active_page;
        let label = s
            .page_labels
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("{:02} / PAGE {}", idx + 1, idx + 1));

        let sheet_shadow_col = if dark {
            if active { rgba(59, 130, 246, 0.36) } else { rgba(37, 99, 235, 0.22) }
        } else if active {
            rgba(37, 99, 235, 0.16)
        } else {
            p.paper_shadow
        };

        let sheet = el()
            .key(format!("spread-sheet-{idx}"))
            .size(cw, ch)
            .radius(9.0)
            .fill(Color::WHITE)
            .border(
                if active { 2.0 } else { 1.0 },
                if active {
                    rgba(59, 130, 246, 0.65)
                } else if dark {
                    rgba(255, 255, 255, 0.18)
                } else {
                    rgba(15, 23, 42, 0.08)
                },
            )
            .shadow(
                if active { 22.0 } else { 14.0 },
                if active { 54.0 } else { 36.0 },
                sheet_shadow_col,
            )
            .press_scale(0.992)
            .hit()
            .on_press(move |st: &mut AppState| {
                if st.active_page == idx {
                    st.stage_mode = StageMode::Focus;
                } else {
                    st.active_page = idx;
                }
            })
            .child(
                el().w_full()
                    .h_full()
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .pixels_fit(px, SurfaceFit::Fill),
            );

        // Editorial uppercase glass pill beneath each floating sheet (`01 / COVER`, `02 / MATH & CODE`)
        let pill = row()
            .key(format!("spread-label-{idx}"))
            .h(26.0)
            .px(12.0)
            .radius(10.0)
            .center()
            .fill(if active {
                p.glass_surface_strong
            } else {
                p.glass_surface
            })
            .border(1.0, if active { p.blue_border } else { p.glass_border })
            .shadow(4.0, 14.0, p.glass_shadow)
            .hit()
            .on_press(move |st: &mut AppState| {
                st.active_page = idx;
                st.stage_mode = StageMode::Focus;
            })
            .child(
                text(label)
                    .font(TY_MONO_TINY)
                    .color(if active { p.blue } else { p.ink_secondary }),
            );

        cards = cards.child(
            col()
                .key(format!("spread-col-{idx}"))
                .items_center()
                .gap(13.0)
                .child(sheet)
                .child(pill),
        );
    }

    // Subtle ghost "+" sheet at the far right of the spread to add a page/slide in 1 click
    let add_ghost = col()
        .key("spread-add-ghost")
        .items_center()
        .gap(13.0)
        .child(
            col()
                .size(124.0, if compact { 190.0 } else { 226.0 })
                .radius(12.0)
                .center()
                .gap(8.0)
                .fill(if dark { rgba(255, 255, 255, 0.04) } else { rgba(255, 255, 255, 0.36) })
                .border(1.0, p.glass_border)
                .hover(if dark { rgba(255, 255, 255, 0.09) } else { rgba(255, 255, 255, 0.72) })
                .press_scale(0.97)
                .hit()
                .on_press(|st: &mut AppState| st.add_slide())
                .child(
                    row()
                        .size(34.0, 34.0)
                        .radius(17.0)
                        .center()
                        .fill(p.blue_tint)
                        .child(icon(&IC_PLUS, 15.0).color(p.blue)),
                )
                .child(text("New Page").font(TY_SMALL_SEMI).color(p.ink_secondary)),
        )
        .child(el().h(26.0));

    cards = cards.child(add_ghost);

    // Center the spread when 1–3 sheets fit comfortably, otherwise horizontally scroll effortlessly
    if total <= 3 && !compact {
        row()
            .key("spread-stage-centered")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .clip_x()
            .center()
            .child(cards)
    } else {
        row()
            .key("spread-stage-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .clip_x()
            .items_center()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(cards)
    }
}

/// Focused Single-Page Canvas Mode (with zoom, prev/next arrows, and 1-click return to Light Table Spread).
fn focus_canvas(s: &AppState) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let total = s.pages.len();
    let idx = s.active_page.min(total.saturating_sub(1));
    let (rw, rh) = s.page_dims.get(idx).copied().unwrap_or((893, 1263));
    let aspect = (rw.max(1) as f32) / (rh.max(1) as f32);

    let zoom_mult = if s.zoom_pct == 0 {
        1.0
    } else {
        (s.zoom_pct as f32) / 100.0
    };
    let (base_w, base_h) = if aspect >= 1.15 {
        let w = if s.inspector_open { 720.0 } else { 940.0 };
        (w, w / aspect)
    } else {
        let h = 590.0;
        (h * aspect, h)
    };
    let page_w = (base_w * zoom_mult).clamp(280.0, 1180.0);
    let page_h = (base_h * zoom_mult).clamp(240.0, 1240.0);

    let label = s
        .page_labels
        .get(idx)
        .cloned()
        .unwrap_or_else(|| format!("{:02} / PAGE {}", idx + 1, idx + 1));

    let page_card = if let Some(px) = s.pages.get(idx) {
        el().key(format!("focus-sheet-{idx}"))
            .size(page_w, page_h)
            .radius(9.0)
            .fill(Color::WHITE)
            .border(1.0, if dark { rgba(255, 255, 255, 0.16) } else { rgba(15, 23, 42, 0.08) })
            .shadow(24.0, 62.0, p.paper_shadow)
            .child(
                el().w_full()
                    .h_full()
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .pixels_fit(px, SurfaceFit::Fill),
            )
    } else {
        el().size(480.0, 600.0).radius(9.0).fill(Color::WHITE)
    };

    let nav_arrow = |key: &str, ic: &'static rune::Icon, enabled: bool| {
        let mut b = row()
            .key(key.to_string())
            .size(34.0, 34.0)
            .radius(17.0)
            .center()
            .fill(p.glass_surface_strong)
            .border(1.0, p.glass_border)
            .shadow(6.0, 18.0, p.glass_shadow);
        if enabled {
            b = b.hover(p.glass_card).press_scale(0.94).hit();
        } else {
            b = b.opacity(0.32);
        }
        b.child(icon(ic, 14.0).color(p.ink))
    };

    let zoom_label = if s.zoom_pct == 0 {
        "Fit".to_string()
    } else {
        format!("{}%", s.zoom_pct)
    };

    let focus_bar = glass_capsule_for(
        row()
            .h(30.0)
            .px(8.0)
            .items_center()
            .gap(6.0)
            .child(
                row()
                    .key("focus-back-spread")
                    .h(22.0)
                    .px(7.0)
                    .radius(6.0)
                    .center()
                    .gap(4.0)
                    .hover(p.glass_subtle)
                    .hit()
                    .on_press(|st: &mut AppState| st.stage_mode = StageMode::Spread)
                    .child(icon(&IC_SPREAD, 12.0).color(p.blue))
                    .child(text("All Pages").font(TY_TINY).color(p.blue)),
            )
            .child(el().w(1.0).h(14.0).fill(p.glass_border))
            .child(text(label).font(TY_MONO_TINY).color(p.ink_secondary))
            .child(el().w(1.0).h(14.0).fill(p.glass_border))
            .child(
                row()
                    .key("focus-zoom-out")
                    .size(20.0, 20.0)
                    .radius(5.0)
                    .center()
                    .hover(p.glass_subtle)
                    .hit()
                    .on_press(|st: &mut AppState| st.zoom_out())
                    .child(icon(&IC_MINUS, 10.0).color(p.ink_secondary)),
            )
            .child(
                row()
                    .key("focus-zoom-reset")
                    .px(5.0)
                    .h(20.0)
                    .radius(5.0)
                    .center()
                    .hover(p.glass_subtle)
                    .hit()
                    .on_press(|st: &mut AppState| st.zoom_reset())
                    .child(text(zoom_label).font(TY_TINY).color(p.ink)),
            )
            .child(
                row()
                    .key("focus-zoom-in")
                    .size(20.0, 20.0)
                    .radius(5.0)
                    .center()
                    .hover(p.glass_subtle)
                    .hit()
                    .on_press(|st: &mut AppState| st.zoom_in())
                    .child(icon(&IC_PLUS, 10.0).color(p.ink_secondary)),
            )
            .child(el().w(1.0).h(14.0).fill(p.glass_border))
            .child(
                row()
                    .key("focus-present")
                    .h(22.0)
                    .px(7.0)
                    .radius(6.0)
                    .center()
                    .gap(4.0)
                    .fill(p.blue)
                    .hover(p.blue_hover)
                    .hit()
                    .on_press(|st: &mut AppState| st.modal = Some(ActiveModal::Present))
                    .child(icon(&IC_PLAY, 9.0).color(Color::WHITE))
                    .child(text("Present").font(TY_TINY).color(Color::WHITE)),
            ),
        10.0,
        dark,
    );

    col()
        .key("focus-stage")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_x()
        .center()
        .gap(12.0)
        .child(
            row()
                .items_center()
                .gap(20.0)
                .child(
                    nav_arrow("focus-prev", &IC_CHEVRON_LEFT, idx > 0)
                        .on_press(|st: &mut AppState| st.active_page = st.active_page.saturating_sub(1)),
                )
                .child(page_card)
                .child(
                    nav_arrow("focus-next", &IC_CHEVRON_RIGHT, idx + 1 < total)
                        .on_press(|st: &mut AppState| {
                            if st.active_page + 1 < st.pages.len() {
                                st.active_page += 1;
                            }
                        }),
                ),
        )
        .child(focus_bar)
}

/// Raycast-inspired Bottom Floating Liquid Glass Command, AI Writer & Compose Bar.
fn bottom_composer_bar(s: &AppState, k: &Kit) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let slash_active = s.popover == Some(ActivePopover::SlashMenu);
    let is_spread = s.stage_mode == StageMode::Spread;

    let terminal_btn = row()
        .key("btn-toggle-source")
        .size(32.0, 32.0)
        .radius(9.0)
        .center()
        .role("button")
        .label("Toggle Floating Source Drawer (⌘\\)")
        .help("Open or hide full Markdown / HTML / .rdoc source drawer (⌘\\)")
        .fill(if s.inspector_open { p.blue_tint } else { p.glass_subtle })
        .border(1.0, if s.inspector_open { p.blue_border } else { Color::TRANSPARENT })
        .hover(if s.inspector_open { p.blue_tint } else { p.glass_subtle })
        .press_scale(0.95)
        .hit()
        .on_press(|st: &mut AppState| st.inspector_open = !st.inspector_open)
        .child(icon(&IC_TERMINAL, 15.0).color(if s.inspector_open { p.blue } else { p.ink_secondary }));

    let ask_ai_btn = row()
        .key("btn-ask-ai")
        .h(28.0)
        .px(10.0)
        .radius(8.0)
        .center()
        .gap(5.0)
        .role("button")
        .label("Write with AI Agent")
        .help("Ask built-in AI Agent (Claude, OpenAI, Gemini, or Ollama) to write or revise this document")
        .fill(if s.agent_busy { p.blue_pressed } else { p.blue })
        .hover(p.blue_hover)
        .press_scale(0.96)
        .shadow(2.0, 10.0, rgba(37, 99, 235, 0.30))
        .hit()
        .on_press(|st: &mut AppState| st.run_ai_agent())
        .child(icon(&IC_SPARKLE, 12.0).color(Color::WHITE))
        .child(
            text(if s.agent_busy { "Writing…" } else { "Ask AI" })
                .font(TY_SMALL_SEMI)
                .color(Color::WHITE),
        );

    let slash_btn = row()
        .key("btn-slash-menu")
        .h(28.0)
        .px(8.0)
        .radius(8.0)
        .center()
        .fill(if slash_active { p.blue_tint } else { p.glass_subtle })
        .border(1.0, if slash_active { p.blue_border } else { p.glass_border })
        .hover(p.blue_tint)
        .press_scale(0.96)
        .hit()
        .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::SlashMenu))
        .child(
            text("/ Insert")
                .font(TY_MONO_TINY)
                .color(if slash_active { p.blue } else { p.ink_secondary }),
        );

    let mode_toggle = row()
        .key("btn-stage-mode")
        .size(28.0, 28.0)
        .radius(8.0)
        .center()
        .hover(p.glass_subtle)
        .press_scale(0.95)
        .hit()
        .help(if is_spread { "Focus Single Page" } else { "Show All Pages Spread" })
        .on_press(|st: &mut AppState| {
            st.stage_mode = if st.stage_mode == StageMode::Spread {
                StageMode::Focus
            } else {
                StageMode::Spread
            };
        })
        .child(
            icon(if is_spread { &IC_FOCUS } else { &IC_SPREAD }, 14.0).color(p.ink_secondary),
        );

    let pulse_pill = row()
        .key("btn-engine-pulse")
        .h(28.0)
        .px(9.0)
        .radius(8.0)
        .center()
        .gap(5.0)
        .fill(p.success_tint)
        .border(1.0, rgba(22, 163, 74, 0.22))
        .hover(p.success_tint)
        .hit()
        .on_press(|st: &mut AppState| st.modal = Some(ActiveModal::Proofs))
        .child(el().size(6.0, 6.0).radius(3.0).fill(p.success))
        .child(
            text(format!("{:.1} ms", s.pdf_ms))
                .font(TY_MONO_TINY)
                .color(p.success),
        );

    row()
        .key("bottom-composer-row")
        .w_full()
        .h(68.0)
        .pb(18.0)
        .px(24.0)
        .justify_center()
        .child(glass_composer_for(
            row()
                .key("bottom-composer-bar")
                .w(760.0)
                .h(50.0)
                .px(9.0)
                .items_center()
                .gap(7.0)
                .child(terminal_btn)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            TextInput::new(&s.prompt_edit)
                                .plain()
                                .width(None)
                                .placeholder("Ask AI Agent to write a doc, paste Markdown, or type / to insert…")
                                .on_edit(|st: &mut AppState| &mut st.prompt_edit)
                                .on_change(|st: &mut AppState, _| {
                                    if st.prompt_edit.text.trim() == "/" {
                                        st.popover = Some(ActivePopover::SlashMenu);
                                    }
                                })
                                .on_submit(|st: &mut AppState, _| st.submit_prompt())
                                .build(k)
                                .key("composer-prompt-input"),
                        ),
                )
                .child(ask_ai_btn)
                .child(slash_btn)
                .child(mode_toggle)
                .child(pulse_pill),
            16.0,
            dark,
        ))
}

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let k = studio_kit_for(dark);
    let titlebar_inset = cx.titlebar_inset();

    let stage = match s.stage_mode {
        StageMode::Spread => spread_canvas(s),
        StageMode::Focus => focus_canvas(s),
    };

    let mut workspace = row()
        .key("workspace")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_x()
        .px(16.0)
        .gap(14.0);

    if s.inspector_open {
        workspace = workspace.child(
            col()
                .key("drawer-wrap")
                .h_full()
                .pb(10.0)
                .child(inspector_panel(s, &k))
                .motion(SPRING_SNAPPY),
        );
    }
    workspace = workspace.child(
        col()
            .key("stage-column")
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .child(stage),
    );

    let mut root = el()
        .key("rattledoc-root")
        .w_full()
        .h_full()
        .fill(p.canvas_bg)
        .on_drop_files(|st: &mut AppState, paths, _| {
            if let Some(p) = paths.into_iter().next() {
                st.load_rdoc_file(p.to_path_buf());
            }
        })
        .child(canvas_backdrop(dark))
        .child(
            col()
                .key("app-shell")
                .w_full()
                .h_full()
                .child(top_corner_pills(s, &k, titlebar_inset))
                .child(workspace)
                .child(bottom_composer_bar(s, &k)),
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
