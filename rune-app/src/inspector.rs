//! Floating Liquid Glass Source Composer Sheet (hidden by default so 90% of the window is open canvas).
//! Adapts seamlessly between Light Table frosted glass and Midnight Obsidian Dark Glass.

use rune::{Color, El, ScrollSpec, TextStyle, col, el, icon, row, text};
use rune_kit::{Kit, TextArea};

use crate::state::AppState;
use crate::theme::{
    IC_CLOSE, IC_REDO, IC_UNDO, TY_MONO_TINY, TY_SMALL_SEMI, TY_TINY, glass_panel_for, palette,
    rgba,
};

fn quick_chip(key: &str, label: &str, cmd: &'static str, dark: bool) -> El {
    let p = palette(dark);
    row()
        .key(key.to_string())
        .h(24.0)
        .px(8.0)
        .radius(7.0)
        .center()
        .fill(p.glass_subtle)
        .border(1.0, p.glass_border)
        .hover(p.blue_tint)
        .press_scale(0.96)
        .hit()
        .on_press(move |st: &mut AppState| st.insert_slash_snippet(cmd))
        .child(text(label.to_string()).font(TY_MONO_TINY).color(p.ink_secondary))
}

fn mini_icon_btn(key: &str, ic: &'static rune::Icon, disabled: bool, help: &str, dark: bool) -> El {
    let p = palette(dark);
    let mut b = row()
        .key(key.to_string())
        .size(26.0, 26.0)
        .radius(7.0)
        .center()
        .role("button")
        .label(help.to_string())
        .help(help.to_string());
    if disabled {
        b = b.opacity(0.35);
    } else {
        b = b.hover(p.glass_subtle).press_scale(0.94).hit();
    }
    b.child(icon(ic, 13.0).color(p.ink_secondary))
}

/// Floating translucent Liquid Glass Source Composer drawer (left side, zero form boxes).
pub fn inspector_panel(s: &AppState, k: &Kit) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
    let line_count = s.code_edit.text.lines().count().max(1);
    let fmt_label = s.source_format.full_label();

    let header = row()
        .w_full()
        .px(14.0)
        .py(11.0)
        .items_center()
        .justify_between()
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(
                    row()
                        .px(7.0)
                        .py(2.0)
                        .radius(6.0)
                        .fill(p.blue_tint)
                        .border(1.0, p.blue_border)
                        .child(text(fmt_label).font(TY_TINY).color(p.blue)),
                )
                .child(
                    text(format!("{line_count} lines"))
                        .font(TY_SMALL_SEMI)
                        .color(p.ink_muted),
                ),
        )
        .child(
            row()
                .items_center()
                .gap(3.0)
                .child(
                    mini_icon_btn("src-undo", &IC_UNDO, !s.can_undo(), "Undo (⌘Z)", dark)
                        .on_press(|st: &mut AppState| st.undo()),
                )
                .child(
                    mini_icon_btn("src-redo", &IC_REDO, !s.can_redo(), "Redo (⇧⌘Z)", dark)
                        .on_press(|st: &mut AppState| st.redo()),
                )
                .child(el().w(1.0).h(14.0).mx(3.0).fill(p.glass_border))
                .child(
                    mini_icon_btn("src-close", &IC_CLOSE, false, "Hide Source Drawer (⌘\\)", dark)
                        .on_press(|st: &mut AppState| st.inspector_open = false),
                ),
        );

    let editor_body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(12.0)
        .py(8.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            TextArea::new(&s.code_edit)
                .placeholder("Write or paste Markdown, HTML+CSS, or .rdoc source…")
                .width(None)
                .auto_grow(24, 180)
                .return_inserts_newline(true)
                .on_edit(|st: &mut AppState| &mut st.code_edit)
                .on_change(|st: &mut AppState, _| st.sync_from_code_edit())
                .build(k)
                .key("source-editor"),
        );

    let quick_bar = col()
        .w_full()
        .px(12.0)
        .pb(12.0)
        .pt(4.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .justify_between()
                .child(text("QUICK INSERT").font(TextStyle::new(9.5, 650.0)).color(p.ink_faint))
                .child(
                    text(format!("Live · {:.1} ms", s.pdf_ms))
                        .font(TY_MONO_TINY)
                        .color(p.success),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(5.0)
                .child(quick_chip("qi-math", "/math", "/math", dark))
                .child(quick_chip("qi-code", "/code", "/code", dark))
                .child(quick_chip("qi-toc", "/toc", "/toc", dark))
                .child(quick_chip("qi-chart", "/chart", "/chart", dark))
                .child(quick_chip("qi-kpi", "/kpi", "/kpi", dark))
                .child(quick_chip("qi-table", "/table", "/table", dark))
                .child(quick_chip("qi-page", "/page", "/page", dark)),
        );

    glass_panel_for(
        col()
            .key("floating-source-drawer")
            .w(460.0)
            .h_full()
            .child(header)
            .child(el().w_full().h(1.0).fill(p.glass_border))
            .child(editor_body)
            .child(quick_bar),
        18.0,
        dark,
    )
    .border(1.0, if dark { rgba(255, 255, 255, 0.12) } else { rgba(255, 255, 255, 0.85) })
    .fill(if dark { rgba(17, 22, 33, 0.92) } else { rgba(255, 255, 255, 0.86) })
    .child(
        // Specular hairline accent at top
        el().absolute(18.0, 0.0)
            .w(424.0)
            .h(1.0)
            .fill(if dark { rgba(255, 255, 255, 0.16) } else { Color::WHITE }),
    )
}
