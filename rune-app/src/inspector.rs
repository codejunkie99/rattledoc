//! Left Workbench Pane for RattleDoc v2.7 Obsidian IDE Studio.
//! Renders the active left-rail section while keeping the glowing white live paper canvas
//! visible on the right half of the split workbench:
//! - `Documents`: Tabbed line-numbered monospace code editor + optional inline AI Writer strip
//! - `Outline`: Live Document Outline Tree (headings, blocks, and page jump cards)
//! - `Templates`: 15 Universal Document Templates grid with category filter
//! - `MathSvg`: Instant HTML5 Canvas, Chart.js, 3D WebGL, LaTeX math, Vector SVG, charts, KPIs, code, tables, QR & signatures
//! - `LockSign`: PDF/A-3b archival, Auto-TOC, AES-128 password encryption & page presets
//! - `McpAi`: Built-in AI Agent Writer (Claude/OpenAI/Gemini/Ollama) + External MCP Sync (`rattledoc mcp`)

use rattledoc::templates::TEMPLATES;
use rune::{Color, El, ScrollSpec, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Kit, TextArea, TextInput};

use crate::agent_bridge::{claude_code_mcp_command, cursor_mcp_json, AgentProvider};
use crate::desktop::{open_logo_dialog, open_rdoc_dialog};
use crate::state::{AppState, RailSection, SourceFormat, WorkspaceView};
use crate::theme::{
    IC_CHECK, IC_COPY, IC_DOC, IC_FOLDER, IC_LOCK, IC_REDO, IC_SIGMA, IC_SPARKLE, IC_SPLIT,
    IC_UNDO, OB, TY_HEADING, TY_MONO, TY_MONO_TINY, TY_SMALL, TY_SMALL_SEMI, TY_TINY, TY_TITLE,
    TY_UI_SEMI, rgb, rgba,
};

fn pane_header(title: &str, subtitle: &str, badge: Option<&str>) -> El {
    col()
        .w_full()
        .child(
            row()
                .w_full()
                .h(45.0)
                .px(16.0)
                .items_center()
                .justify_between()
                .fill(OB.bg_chrome)
                .child(
                    col()
                        .gap(1.0)
                        .child(text(title.to_string()).font(TY_TITLE).color(OB.ink))
                        .child(text(subtitle.to_string()).font(TY_TINY).color(OB.ink_muted)),
                )
                .child(if let Some(b) = badge {
                    row()
                        .px(8.0)
                        .py(3.0)
                        .radius(6.0)
                        .fill(OB.blue_tint)
                        .border(1.0, OB.blue_border)
                        .child(text(b.to_string()).font(TY_TINY).color(OB.blue_bright))
                } else {
                    row()
                        .key("btn-back-editor")
                        .h(26.0)
                        .px(9.0)
                        .radius(6.0)
                        .center()
                        .fill(OB.bg_surface)
                        .border(1.0, OB.border)
                        .hover(OB.bg_surface_hi)
                        .press_scale(0.96)
                        .hit()
                        .on_press(|st: &mut AppState| st.active_rail = RailSection::Documents)
                        .child(text("Back to Editor").font(TY_TINY).color(OB.ink_secondary))
                }),
        )
        .child(el().w_full().h(1.0).fill(OB.border))
}

fn chip_btn(key: &str, label: &str, active: bool) -> El {
    row()
        .key(key.to_string())
        .h(26.0)
        .px(10.0)
        .radius(6.0)
        .center()
        .fill(if active { OB.blue_tint } else { OB.bg_surface })
        .border(1.0, if active { OB.blue_border } else { OB.border })
        .hover(if active { OB.blue_tint } else { OB.bg_surface_hi })
        .press_scale(0.97)
        .hit()
        .child(
            text(label.to_string())
                .font(TY_SMALL_SEMI)
                .color(if active { OB.blue_bright } else { OB.ink_secondary }),
        )
}

fn tab_icon_btn(key: &str, ic: &'static rune::Icon, disabled: bool, help: &str) -> El {
    let mut b = row()
        .key(key.to_string())
        .size(24.0, 24.0)
        .radius(5.0)
        .center()
        .role("button")
        .label(help.to_string())
        .help(help.to_string());
    if disabled {
        b = b.opacity(0.32);
    } else {
        b = b.hover(OB.bg_hover).press_scale(0.94).hit();
    }
    b.child(icon(ic, 13.0).color(OB.ink_secondary))
}

/// Primary Obsidian Code Editor pane (file tab bar + optional inline AI bar + line-numbered source).
fn code_editor_pane(s: &AppState, k: &Kit) -> El {
    let filename = s.document_filename();
    let fmt = s.source_format;

    let fmt_chip = |key: &str, f: SourceFormat| {
        let active = fmt == f;
        row()
            .key(key.to_string())
            .h(20.0)
            .px(6.0)
            .radius(4.0)
            .center()
            .fill(if active { OB.bg_surface_hi } else { Color::TRANSPARENT })
            .hover(OB.bg_hover)
            .hit()
            .on_press(move |st: &mut AppState| st.set_source_format(f))
            .child(
                text(f.short_label())
                    .font(TextStyle::new(9.5, 600.0))
                    .color(if active { OB.ink } else { OB.ink_muted }),
            )
    };

    let tab_bar = col()
        .key("editor-tab-bar")
        .w_full()
        .child(
            row()
                .w_full()
                .h(35.0)
                .fill(OB.bg_chrome)
                .items_center()
                .justify_between()
                .child(
                    row()
                        .h_full()
                        .items_center()
                        .child(
                            row()
                                .h_full()
                                .px(12.0)
                                .items_center()
                                .gap(7.0)
                                .fill(OB.bg_editor)
                                .child(icon(&IC_DOC, 13.0).color(OB.ink_muted))
                                .child(text(filename).font(TY_SMALL_SEMI).color(OB.ink))
                                .child(
                                    row()
                                        .ml(4.0)
                                        .px(4.0)
                                        .py(1.0)
                                        .radius(4.0)
                                        .fill(OB.bg_surface)
                                        .gap(1.0)
                                        .child(fmt_chip("fmt-md", SourceFormat::Markdown))
                                        .child(fmt_chip("fmt-html", SourceFormat::Html))
                                        .child(fmt_chip("fmt-rdoc", SourceFormat::Rdoc)),
                                ),
                        )
                        .child(el().w(1.0).h_full().fill(OB.border)),
                )
                .child(
                    row()
                        .pr(10.0)
                        .items_center()
                        .gap(4.0)
                        .child(
                            row()
                                .key("btn-inline-ai")
                                .h(24.0)
                                .px(8.0)
                                .radius(5.0)
                                .center()
                                .gap(4.0)
                                .fill(if s.ai_bar_open || s.agent_busy {
                                    OB.blue_tint
                                } else {
                                    OB.bg_surface
                                })
                                .border(
                                    1.0,
                                    if s.ai_bar_open || s.agent_busy {
                                        OB.blue_border
                                    } else {
                                        OB.border
                                    },
                                )
                                .hover(OB.blue_tint)
                                .press_scale(0.96)
                                .hit()
                                .on_press(|st: &mut AppState| st.ai_bar_open = !st.ai_bar_open)
                                .child(icon(&IC_SPARKLE, 11.5).color(OB.blue_bright))
                                .child(
                                    text(if s.agent_busy { "Writing…" } else { "Ask AI" })
                                        .font(TY_TINY)
                                        .color(OB.blue_bright),
                                ),
                        )
                        .child(
                            tab_icon_btn("ed-undo", &IC_UNDO, !s.can_undo(), "Undo (⌘Z)")
                                .on_press(|st: &mut AppState| st.undo()),
                        )
                        .child(
                            tab_icon_btn("ed-redo", &IC_REDO, !s.can_redo(), "Redo (⇧⌘Z)")
                                .on_press(|st: &mut AppState| st.redo()),
                        )
                        .child(
                            tab_icon_btn("ed-focus-review", &IC_SPLIT, false, "Full Canvas Review")
                                .on_press(|st: &mut AppState| st.workspace_view = WorkspaceView::Review),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(OB.border));

    // Optional inline AI Agent Writer strip right beneath the tab bar
    let ai_strip = if s.ai_bar_open {
        Some(
            col()
                .key("inline-ai-bar")
                .w_full()
                .child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(8.0)
                        .items_center()
                        .gap(8.0)
                        .fill(rgb(16, 21, 31))
                        .child(icon(&IC_SPARKLE, 13.0).color(OB.blue_bright))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    TextInput::new(&s.prompt_edit)
                                        .plain()
                                        .width(None)
                                        .placeholder("Ask AI Agent to write or rewrite this document (Claude / OpenAI / Gemini / Ollama)…")
                                        .on_edit(|st: &mut AppState| &mut st.prompt_edit)
                                        .on_submit(|st: &mut AppState, _| st.run_ai_agent())
                                        .build(k)
                                        .key("inline-ai-input"),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-inline-ai-run")
                                .h(26.0)
                                .px(10.0)
                                .radius(6.0)
                                .center()
                                .fill(OB.blue)
                                .hover(OB.blue_hover)
                                .press_scale(0.96)
                                .hit()
                                .on_press(|st: &mut AppState| st.run_ai_agent())
                                .child(
                                    text(if s.agent_busy { "Writing…" } else { "Generate" })
                                        .font(TY_TINY)
                                        .color(Color::WHITE),
                                ),
                        ),
                )
                .child(el().w_full().h(1.0).fill(OB.blue_border)),
        )
    } else {
        None
    };

    // Line-number gutter synchronized with the scrollable code editor
    let line_count = s.code_edit.text.lines().count().max(38);
    let mut gutter = col()
        .w(42.0)
        .pt(12.0)
        .pr(10.0)
        .items_end()
        .gap(0.0);
    for n in 1..=line_count.min(400) {
        gutter = gutter.child(
            row()
                .h(18.0)
                .items_center()
                .child(text(format!("{n}")).font(TY_MONO_TINY).color(OB.ink_gutter)),
        );
    }

    let editor_scroll = col()
        .key("code-editor-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(OB.bg_editor)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            row()
                .w_full()
                .items_start()
                .child(gutter)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .pt(6.0)
                        .pr(14.0)
                        .pb(32.0)
                        .child(
                            TextArea::new(&s.code_edit)
                                .placeholder("Write Markdown, HTML+CSS, or RattleDoc source…")
                                .width(None)
                                .auto_grow(34, 420)
                                .return_inserts_newline(true)
                                .on_edit(|st: &mut AppState| &mut st.code_edit)
                                .on_change(|st: &mut AppState, _| st.sync_from_code_edit())
                                .build(k)
                                .key("source-editor"),
                        ),
                ),
        );

    let mut pane = col()
        .key("pane-documents")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(tab_bar);
    if let Some(bar) = ai_strip {
        pane = pane.child(bar);
    }
    pane.child(editor_scroll)
}

/// Document Outline Tree + Page Navigator pane.
fn outline_pane(s: &AppState) -> El {
    let outline = s.document_outline();
    let mut heading_list = col().w_full().gap(4.0);
    for (i, (lvl, title, line_no)) in outline.iter().enumerate() {
        let indent = match lvl {
            1 => 0.0,
            2 => 14.0,
            _ => 28.0,
        };
        heading_list = heading_list.child(
            row()
                .key(format!("out-h-{i}"))
                .w_full()
                .pl(10.0 + indent)
                .pr(10.0)
                .py(7.0)
                .radius(7.0)
                .items_center()
                .justify_between()
                .fill(OB.bg_surface)
                .border(1.0, OB.border)
                .hover(OB.bg_surface_hi)
                .hit()
                .on_press(|st: &mut AppState| st.active_rail = RailSection::Documents)
                .child(
                    text(title.clone())
                        .font(if *lvl == 1 { TY_UI_SEMI } else { TY_SMALL })
                        .color(if *lvl == 1 { OB.ink } else { OB.ink_secondary })
                        .truncate(),
                )
                .child(text(format!("L{line_no}")).font(TY_MONO_TINY).color(OB.ink_gutter)),
        );
    }

    let mut pages_list = row().w_full().gap(6.0);
    for (i, lbl) in s.page_labels.iter().enumerate() {
        let active = i == s.active_page;
        pages_list = pages_list.child(
            chip_btn(&format!("out-pg-{i}"), lbl, active)
                .on_press(move |st: &mut AppState| st.active_page = i),
        );
    }

    col()
        .key("pane-outline")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(pane_header("Document Outline Tree", "Headings, structured blocks & page jumps", None))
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
                        .child(text("RENDERED PAGES").font(TY_TINY).color(OB.ink_muted))
                        .child(pages_list),
                )
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text(format!("SECTIONS & BLOCKS ({})", outline.len()))
                                .font(TY_TINY)
                                .color(OB.ink_muted),
                        )
                        .child(heading_list),
                ),
        )
}

fn template_category_group(cat: &str) -> &'static str {
    match cat {
        "Research" | "Publication" | "Editorial" => "Publishing",
        "Legal" | "Credential" | "Personal" => "Legal & Docs",
        "Engineering" | "Analytics & Graphics" => "Engineering",
        "Deck" => "Decks",
        _ => "Business",
    }
}

fn template_accent(cat: &str) -> Color {
    match cat {
        "Research" | "Publication" => rgb(59, 130, 246),
        "Engineering" => rgb(139, 92, 246),
        "Analytics & Graphics" => rgb(16, 185, 129),
        "Legal" | "Credential" => rgb(20, 184, 166),
        "Deck" => rgb(14, 165, 233),
        "Editorial" => rgb(245, 158, 11),
        _ => rgb(100, 116, 139),
    }
}

/// 15 Universal Templates Grid docked inside the left Obsidian workbench pane.
fn templates_pane(s: &AppState) -> El {
    let cats = ["All", "Publishing", "Business", "Legal & Docs", "Engineering", "Decks"];
    let mut cat_bar = row().w_full().gap(5.0).items_center();
    for c in cats {
        let active = s.template_category == c;
        cat_bar = cat_bar.child(
            chip_btn(&format!("tcat-{c}"), c, active).on_press(move |st: &mut AppState| {
                st.template_category = c.to_string();
            }),
        );
    }

    let filtered: Vec<_> = TEMPLATES
        .iter()
        .filter(|t| {
            s.template_category == "All"
                || template_category_group(t.category) == s.template_category
        })
        .collect();

    let mut grid = col().w_full().gap(8.0);
    for chunk in filtered.chunks(2) {
        let mut r = row().w_full().gap(8.0);
        for t in chunk {
            let tid = t.id;
            let active = s.active_template_id == tid;
            let acc = template_accent(t.category);
            r = r.child(
                row()
                    .key(format!("tcard-{tid}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(68.0)
                    .padding(11.0)
                    .radius(9.0)
                    .items_center()
                    .gap(10.0)
                    .fill(if active { OB.blue_tint } else { OB.bg_surface })
                    .border(1.0, if active { OB.blue_border } else { OB.border })
                    .hover(OB.bg_surface_hi)
                    .press_scale(0.985)
                    .hit()
                    .on_press(move |st: &mut AppState| st.load_template(tid))
                    .child(el().w(3.5).h(38.0).radius(2.0).fill(acc))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text(t.name)
                                    .font(TY_UI_SEMI)
                                    .color(if active { OB.blue_bright } else { OB.ink })
                                    .truncate(),
                            )
                            .child(
                                text(format!("{} · {}", t.category, t.badge))
                                    .font(TY_TINY)
                                    .color(OB.ink_muted)
                                    .truncate(),
                            ),
                    )
                    .child(if active {
                        icon(&IC_CHECK, 13.0).color(OB.blue_bright)
                    } else {
                        el()
                    }),
            );
        }
        if chunk.len() == 1 {
            r = r.child(el().grow(1.0));
        }
        grid = grid.child(r);
    }

    col()
        .key("pane-templates")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(pane_header("Templates Grid", "15 publication-grade templates · 1-click live load", None))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(14.0)
                .gap(12.0)
                .child(cat_bar)
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .child(grid),
                ),
        )
}

/// Math, Vector SVG, HTML5 Canvas, Chart.js & 3D WebGL Block Inserter pane.
fn math_svg_pane() -> El {
    let blocks = [
        ("/canvas", "HTML5 Canvas 2D Script", "Zero-V8 JS radial gauge & harmonic waveform compiled to PDF vectors"),
        ("/chartjs", "Chart.js Multi-Series Chart", "Native Chart.js JSON/JS smooth line, bar, doughnut, radar & polarArea"),
        ("/3d", "3D WebGL Shaded Surface", "Painter-sorted Phong-lit 3D surface, helix, terrain & globe vectors"),
        ("/math", "LaTeX Display Equation", "2D vector fractions, roots, sums, matrices & equation tags"),
        ("/svg", "Inline Vector SVG Diagram", "Resolution-independent architecture boxes & flow arrows"),
        ("/chart", "Vector Bar / Line / Pie Chart", "Data-driven vector charts with clean legends"),
        ("/kpi", "KPI Metric Cards", "Executive latency, throughput & delta stat row"),
        ("/code", "Syntax-Highlighted Code", "14-language colored Rust, Python, TS, Go & SQL blocks"),
        ("/table", "Styled Data Table", "Aligned numeric columns with repeating headers"),
        ("/toc", "2-Pass Auto Table of Contents", "Exact rendered page numbers + clickable /GoTo links"),
        ("/callout", "Callout / Abstract Box", "Highlighted info, tip, or warning card"),
        ("/qr", "Vector QR Code Badge", "High-DPI scannable URL / verification QR"),
        ("/signature", "Signature Block", "Dual signatory lines for contracts & approvals"),
        ("/page", "Page Break (===)", "Start a fresh crisp page on the canvas"),
    ];

    let mut list = col().w_full().gap(7.0);
    for (cmd, title, desc) in blocks {
        list = list.child(
            row()
                .key(format!("ins-{cmd}"))
                .w_full()
                .px(12.0)
                .py(10.0)
                .radius(9.0)
                .items_center()
                .justify_between()
                .gap(10.0)
                .fill(OB.bg_surface)
                .border(1.0, OB.border)
                .hover(OB.bg_surface_hi)
                .press_scale(0.985)
                .hit()
                .on_press(move |st: &mut AppState| {
                    st.insert_slash_snippet(cmd);
                    st.active_rail = RailSection::Documents;
                })
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .items_center()
                        .gap(10.0)
                        .child(
                            row()
                                .size(30.0, 30.0)
                                .radius(7.0)
                                .center()
                                .fill(OB.blue_tint)
                                .child(icon(&IC_SIGMA, 13.0).color(OB.blue_bright)),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(1.5)
                                .child(text(title).font(TY_UI_SEMI).color(OB.ink))
                                .child(text(desc).font(TY_SMALL).color(OB.ink_muted).truncate()),
                        ),
                )
                .child(
                    row()
                        .px(7.0)
                        .py(3.0)
                        .radius(5.0)
                        .fill(OB.bg_chrome)
                        .border(1.0, OB.border)
                        .child(text(cmd).font(TY_MONO_TINY).color(OB.blue_bright)),
                ),
        );
    }

    col()
        .key("pane-math-svg")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(pane_header("Math, Vector, Canvas & 3D", "Click any block to insert straight into your document", None))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(14.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list),
        )
}

/// Lock / Sign / Archival Compliance & Document Style pane.
fn lock_sign_pane(s: &AppState, k: &Kit) -> El {
    let toggle_card = |key: &str, title: &str, sub: &str, on: bool| {
        row()
            .key(key.to_string())
            .w_full()
            .px(12.0)
            .py(10.0)
            .radius(9.0)
            .items_center()
            .justify_between()
            .gap(10.0)
            .fill(if on { OB.blue_tint } else { OB.bg_surface })
            .border(1.0, if on { OB.blue_border } else { OB.border })
            .hover(OB.bg_surface_hi)
            .press_scale(0.985)
            .hit()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(text(title.to_string()).font(TY_UI_SEMI).color(if on { OB.blue_bright } else { OB.ink }))
                    .child(text(sub.to_string()).font(TY_SMALL).color(OB.ink_muted)),
            )
            .child(
                row()
                    .px(8.0)
                    .py(3.0)
                    .radius(5.0)
                    .fill(if on { OB.blue } else { OB.bg_chrome })
                    .child(text(if on { "ON" } else { "OFF" }).font(TY_TINY).color(if on { Color::WHITE } else { OB.ink_muted })),
            )
    };

    let cur_page = s
        .brand
        .page
        .as_deref()
        .or_else(|| s.doc.fm.get("page").map(|v| v.as_str()))
        .unwrap_or("a4");

    col()
        .key("pane-lock-sign")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(pane_header("Lock, Sign & Archival", "PDF/A-3b, AES-128 encryption, Auto-TOC & Brand Kit", None))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(12.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(
                    toggle_card(
                        "sec-pdfa3",
                        "PDF/A-3b Archival Compliance",
                        "Embeds sRGB ICC profile & ISO 19005-3 XMP metadata",
                        s.brand.pdfa3,
                    )
                    .on_press(|st: &mut AppState| st.toggle_pdfa3()),
                )
                .child(
                    toggle_card(
                        "sec-toc",
                        "Auto Table of Contents (--toc)",
                        "2-pass exact page numbers + clickable PDF /Outlines bookmarks",
                        s.auto_toc,
                    )
                    .on_press(|st: &mut AppState| st.toggle_auto_toc()),
                )
                .child(
                    col()
                        .w_full()
                        .padding(12.0)
                        .radius(9.0)
                        .gap(6.0)
                        .fill(OB.bg_surface)
                        .border(1.0, OB.border)
                        .child(
                            row()
                                .items_center()
                                .gap(6.0)
                                .child(icon(&IC_LOCK, 13.0).color(OB.blue_bright))
                                .child(text("AES-128 PDF PASSWORD ENCRYPTION").font(TY_TINY).color(OB.ink_muted)),
                        )
                        .child(
                            TextInput::new(&s.password_edit)
                                .placeholder("Leave blank for unencrypted PDF…")
                                .width(None)
                                .on_edit(|st: &mut AppState| &mut st.password_edit)
                                .on_change(|st: &mut AppState, _| st.sync_password_edit())
                                .build(k)
                                .key("in-pdf-password"),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .padding(12.0)
                        .radius(9.0)
                        .gap(8.0)
                        .fill(OB.bg_surface)
                        .border(1.0, OB.border)
                        .child(text("PAGE FORMAT & BRAND LOGO").font(TY_TINY).color(OB.ink_muted))
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .child(
                                    chip_btn("ls-a4", "A4 Portrait", cur_page.eq_ignore_ascii_case("a4"))
                                        .grow(1.0)
                                        .on_press(|st: &mut AppState| st.set_page_preset("a4")),
                                )
                                .child(
                                    chip_btn("ls-letter", "US Letter", cur_page.eq_ignore_ascii_case("letter"))
                                        .grow(1.0)
                                        .on_press(|st: &mut AppState| st.set_page_preset("letter")),
                                )
                                .child(
                                    chip_btn("ls-16x9", "16:9 Slide", cur_page.eq_ignore_ascii_case("16x9"))
                                        .grow(1.0)
                                        .on_press(|st: &mut AppState| st.set_page_preset("16x9")),
                                ),
                        )
                        .child(
                            row()
                                .key("ls-upload-logo")
                                .w_full()
                                .h(32.0)
                                .px(10.0)
                                .radius(7.0)
                                .center()
                                .gap(6.0)
                                .fill(OB.bg_chrome)
                                .border(1.0, OB.border)
                                .hover(OB.bg_surface_hi)
                                .hit()
                                .on_press(|_: &mut AppState, tx: &mut Tx| open_logo_dialog(tx))
                                .child(icon(&IC_FOLDER, 13.0).color(OB.blue_bright))
                                .child(
                                    text(
                                        s.logo_name
                                            .as_deref()
                                            .map(|n| format!("Logo: {n}"))
                                            .unwrap_or_else(|| "Attach Company Logo (PNG / JPEG)…".to_string()),
                                    )
                                    .font(TY_SMALL_SEMI)
                                    .color(OB.ink),
                                ),
                        ),
                ),
        )
}

/// Native MCP & AI Agents Studio pane (Built-in AI Document Writer + External MCP Live Sync).
fn mcp_ai_pane(s: &AppState, k: &Kit) -> El {
    let providers = [
        AgentProvider::Anthropic,
        AgentProvider::OpenAI,
        AgentProvider::Gemini,
        AgentProvider::Ollama,
    ];
    let mut prov_row = row().w_full().gap(6.0);
    for prov in providers {
        let active = s.agent_provider == prov;
        prov_row = prov_row.child(
            chip_btn(&format!("ag-prov-{}", prov.label()), prov.label(), active)
                .grow(1.0)
                .on_press(move |st: &mut AppState| st.set_agent_provider(prov)),
        );
    }

    let key_box = if s.agent_provider == AgentProvider::Ollama {
        row()
            .w_full()
            .px(10.0)
            .py(8.0)
            .radius(7.0)
            .fill(OB.success_tint)
            .border(1.0, rgba(52, 211, 153, 0.28))
            .child(
                text("Local Ollama at 127.0.0.1:11434 — zero API key required.")
                    .font(TY_SMALL)
                    .color(OB.success),
            )
    } else {
        let env_hint = s.agent_provider.env_key_name().unwrap_or("API_KEY");
        col()
            .w_full()
            .gap(4.0)
            .child(text(format!("API KEY (OR SET {env_hint})")).font(TY_TINY).color(OB.ink_muted))
            .child(
                TextInput::new(&s.agent_key_edit)
                    .placeholder("Paste key or leave blank to read from environment…")
                    .width(None)
                    .on_edit(|st: &mut AppState| &mut st.agent_key_edit)
                    .build(k)
                    .key("in-agent-key"),
            )
    };

    col()
        .key("pane-mcp-ai")
        .w_full()
        .h_full()
        .fill(OB.bg_editor)
        .child(pane_header(
            "MCP API & AI Agents",
            "Connect Claude Code / Cursor MCP or generate documents directly with AI",
            None,
        ))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(16.0)
                .gap(14.0)
                .scroll(ScrollSpec { stick_bottom: false })
                // Card 1: Built-in AI Document Writer
                .child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .radius(10.0)
                        .gap(10.0)
                        .fill(OB.bg_surface)
                        .border(1.0, OB.border_hi)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .child(
                                    row()
                                        .items_center()
                                        .gap(6.0)
                                        .child(icon(&IC_SPARKLE, 14.0).color(OB.blue_bright))
                                        .child(text("Built-in AI Document Writer").font(TY_HEADING).color(OB.ink)),
                                )
                                .child(
                                    text(if s.agent_busy { "Generating…" } else { s.agent_provider.label() })
                                        .font(TY_TINY)
                                        .color(OB.blue_bright),
                                ),
                        )
                        .child(
                            TextInput::new(&s.prompt_edit)
                                .placeholder("Describe the document to write or edit (e.g. 'Write a 3-page Series A Architecture Whitepaper')…")
                                .width(None)
                                .on_edit(|st: &mut AppState| &mut st.prompt_edit)
                                .on_submit(|st: &mut AppState, _| st.run_ai_agent())
                                .build(k)
                                .key("mcp-ai-prompt"),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .child(
                                    row()
                                        .key("btn-mcp-ai-write")
                                        .h(32.0)
                                        .px(14.0)
                                        .radius(7.0)
                                        .center()
                                        .gap(6.0)
                                        .fill(OB.blue)
                                        .hover(OB.blue_hover)
                                        .press_scale(0.97)
                                        .hit()
                                        .on_press(|st: &mut AppState| st.run_ai_agent())
                                        .child(icon(&IC_SPARKLE, 13.0).color(Color::WHITE))
                                        .child(
                                            text(if s.agent_busy { "Writing Document…" } else { "Write Document" })
                                                .font(TY_UI_SEMI)
                                                .color(Color::WHITE),
                                        ),
                                )
                                .child(
                                    chip_btn("ag-preset-rfc", "Architecture RFC", false).on_press(|st: &mut AppState| {
                                        st.run_agent_preset("Write a 3-page Architecture Whitepaper with KPI metrics, latency math equations, vector chart, and Rust reference implementation.");
                                    }),
                                )
                                .child(
                                    chip_btn("ag-preset-memo", "Investor Memo", false).on_press(|st: &mut AppState| {
                                        st.run_agent_preset("Write a crisp 3-page Series A Investor Memo with cover, KPI strip, ARR bar chart, and comparison table.");
                                    }),
                                ),
                        )
                        .child(prov_row)
                        .child(
                            col()
                                .w_full()
                                .gap(4.0)
                                .child(text("MODEL").font(TY_TINY).color(OB.ink_muted))
                                .child(
                                    TextInput::new(&s.agent_model_edit)
                                        .placeholder("claude-sonnet-4-20250514")
                                        .width(None)
                                        .on_edit(|st: &mut AppState| &mut st.agent_model_edit)
                                        .build(k)
                                        .key("in-agent-model"),
                                ),
                        )
                        .child(key_box),
                )
                // Card 2: External MCP Server & Live Studio Sync
                .child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .radius(10.0)
                        .gap(10.0)
                        .fill(OB.bg_surface)
                        .border(1.0, OB.border)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .child(text("External MCP Agents (10 Tools · Stdio)").font(TY_HEADING).color(OB.ink))
                                .child(
                                    row()
                                        .key("btn-toggle-mcp-sync")
                                        .px(8.0)
                                        .py(3.0)
                                        .radius(6.0)
                                        .items_center()
                                        .gap(5.0)
                                        .fill(if s.live_mcp_watch { OB.success_tint } else { OB.bg_chrome })
                                        .border(1.0, if s.live_mcp_watch { rgba(52, 211, 153, 0.30) } else { OB.border })
                                        .hit()
                                        .on_press(|st: &mut AppState| st.toggle_live_mcp_watch())
                                        .child(el().size(5.5, 5.5).radius(3.0).fill(if s.live_mcp_watch { OB.success } else { OB.ink_muted }))
                                        .child(
                                            text(if s.live_mcp_watch { "Live Sync ON" } else { "Live Sync OFF" })
                                                .font(TY_TINY)
                                                .color(if s.live_mcp_watch { OB.success } else { OB.ink_muted }),
                                        ),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .px(10.0)
                                .py(8.0)
                                .radius(7.0)
                                .items_center()
                                .justify_between()
                                .gap(8.0)
                                .fill(OB.bg_canvas)
                                .border(1.0, OB.border)
                                .child(
                                    text("claude mcp add rattledoc -- rattledoc mcp")
                                        .font(TY_MONO)
                                        .color(OB.ink_code)
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .key("copy-claude-mcp")
                                        .h(24.0)
                                        .px(8.0)
                                        .radius(5.0)
                                        .center()
                                        .gap(4.0)
                                        .fill(OB.blue_tint)
                                        .hover(OB.blue)
                                        .hit()
                                        .on_press(|st: &mut AppState, tx: &mut Tx| {
                                            tx.copy(&claude_code_mcp_command());
                                            st.push_toast("Copied Claude Code MCP command", None, None);
                                        })
                                        .child(icon(&IC_COPY, 11.0).color(OB.blue_bright))
                                        .child(text("Copy").font(TY_TINY).color(OB.ink)),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(8.0)
                                .child(
                                    row()
                                        .key("copy-cursor-mcp-json")
                                        .grow(1.0)
                                        .h(30.0)
                                        .px(10.0)
                                        .radius(7.0)
                                        .center()
                                        .gap(6.0)
                                        .fill(OB.bg_chrome)
                                        .border(1.0, OB.border)
                                        .hover(OB.bg_surface_hi)
                                        .hit()
                                        .on_press(|st: &mut AppState, tx: &mut Tx| {
                                            tx.copy(&cursor_mcp_json());
                                            st.push_toast(
                                                "Copied mcp.json",
                                                Some("Paste into Cursor, Claude Desktop, or Windsurf".into()),
                                                None,
                                            );
                                        })
                                        .child(icon(&IC_COPY, 12.0).color(OB.blue_bright))
                                        .child(text("Copy Cursor / Desktop mcp.json").font(TY_SMALL_SEMI).color(OB.ink)),
                                )
                                .child(
                                    row()
                                        .key("mcp-open-file")
                                        .h(30.0)
                                        .px(10.0)
                                        .radius(7.0)
                                        .center()
                                        .gap(6.0)
                                        .fill(OB.bg_chrome)
                                        .border(1.0, OB.border)
                                        .hover(OB.bg_surface_hi)
                                        .hit()
                                        .on_press(|_: &mut AppState, tx: &mut Tx| open_rdoc_dialog(tx))
                                        .child(icon(&IC_FOLDER, 12.0).color(OB.ink_secondary))
                                        .child(text("Open File…").font(TY_SMALL_SEMI).color(OB.ink_secondary)),
                                ),
                        )
                        .child(
                            text("Any external MCP agent calling `open_in_studio` streams live into this editor via ~/.rattledoc/live-studio.rdoc.")
                                .font(TY_TINY)
                                .color(OB.ink_muted)
                                .wrap(),
                        ),
                ),
        )
}

/// Dispatch the left workbench pane based on the active far-left rail icon.
pub fn left_workbench_pane(s: &AppState, k: &Kit) -> El {
    match s.active_rail {
        RailSection::Documents => code_editor_pane(s, k),
        RailSection::Outline => outline_pane(s),
        RailSection::Templates => templates_pane(s),
        RailSection::MathSvg => math_svg_pane(),
        RailSection::LockSign => lock_sign_pane(s, k),
        RailSection::McpAi => mcp_ai_pane(s, k),
    }
}
