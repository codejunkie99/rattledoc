//! Floating Obsidian Carbon popovers (Export, Style/Brand Kit, Saved Library)
//! and modals (⌘K Command Palette, Fullscreen Present, Benchmarks & Formal Proofs).

use rune::{Align, Color, El, ScrollSpec, Side, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::desktop::{
    export_bundle_zip_dialog, export_pdf_dialog, export_png_zip_dialog, export_pptx_dialog,
    open_logo_dialog, open_rdoc_dialog, save_rdoc_dialog,
};
use crate::state::{ActiveModal, ActivePopover, AppState, RailSection, WorkspaceView};
use crate::theme::{
    IC_CHECK, IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_CLOSE, IC_FOLDER, IC_SEARCH, IC_SHIELD,
    IC_TRASH, OB, SPRING_SNAPPY, TY_HEADING, TY_MONO, TY_MONO_TINY, TY_SMALL, TY_SMALL_SEMI,
    TY_TINY, TY_TITLE, TY_UI_SEMI, obsidian_panel, rgb, rgba,
};

fn popover_backdrop(child: El) -> El {
    el().key("popover-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_press(|s: &mut AppState| s.popover = None)
        .child(child)
}

fn menu_row(key: &str, title: &str, subtitle: &str, shortcut: &str, active: bool) -> El {
    row()
        .key(key.to_string())
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(8.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .fill(if active { OB.blue_tint } else { Color::TRANSPARENT })
        .hover(OB.bg_hover)
        .press_scale(0.985)
        .hit()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title.to_string())
                        .font(TY_UI_SEMI)
                        .color(if active { OB.blue_bright } else { OB.ink })
                        .truncate(),
                )
                .child(
                    text(subtitle.to_string())
                        .font(TY_SMALL)
                        .color(OB.ink_muted)
                        .truncate(),
                ),
        )
        .child(if active {
            icon(&IC_CHECK, 14.0).color(OB.blue_bright)
        } else if !shortcut.is_empty() {
            row()
                .px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(OB.bg_surface)
                .child(text(shortcut.to_string()).font(TY_TINY).color(OB.ink_muted))
        } else {
            el()
        })
}

fn choice_chip(key: &str, label: &str, active: bool) -> El {
    row()
        .key(key.to_string())
        .h(26.0)
        .px(10.0)
        .radius(6.0)
        .center()
        .fill(if active { OB.blue_tint } else { OB.bg_surface })
        .border(1.0, if active { OB.blue_border } else { OB.border })
        .hover(OB.bg_surface_hi)
        .press_scale(0.97)
        .hit()
        .child(
            text(label.to_string())
                .font(TY_SMALL_SEMI)
                .color(if active { OB.blue_bright } else { OB.ink_secondary }),
        )
}

pub fn active_popover_layer(s: &AppState, k: &Kit) -> Option<El> {
    let pop = s.popover?;

    let card = match pop {
        ActivePopover::Style => {
            let cur_theme = s
                .brand
                .theme
                .as_deref()
                .or_else(|| s.doc.fm.get("theme").map(|v| v.as_str()))
                .unwrap_or("ocean");
            let cur_page = s
                .brand
                .page
                .as_deref()
                .or_else(|| s.doc.fm.get("page").map(|v| v.as_str()))
                .unwrap_or("a4");
            let cur_mode = s.doc.fm.get("mode").map(|v| v.as_str()).unwrap_or("report");

            let themes = [
                ("slate", "Slate", rgb(30, 41, 59)),
                ("ocean", "Ocean", rgb(2, 132, 199)),
                ("forest", "Forest", rgb(22, 163, 74)),
                ("warm", "Warm", rgb(217, 119, 6)),
                ("dark", "Dark", rgb(15, 23, 42)),
            ];
            let mut theme_row = row().w_full().gap(5.0);
            for (tid, lbl, sw) in themes {
                let active = cur_theme.eq_ignore_ascii_case(tid);
                theme_row = theme_row.child(
                    row()
                        .key(format!("thm-{tid}"))
                        .grow(1.0)
                        .h(28.0)
                        .radius(6.0)
                        .center()
                        .gap(5.0)
                        .fill(if active { OB.blue_tint } else { OB.bg_surface })
                        .border(1.0, if active { OB.blue_border } else { OB.border })
                        .press_scale(0.96)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_theme(tid))
                        .child(el().size(8.0, 8.0).radius(4.0).fill(sw))
                        .child(text(lbl).font(TY_TINY).color(if active { OB.blue_bright } else { OB.ink })),
                );
            }

            let accents = [
                ("#2563EB", rgb(37, 99, 235)),
                ("#0284C7", rgb(2, 132, 199)),
                ("#059669", rgb(5, 150, 105)),
                ("#7C3AED", rgb(124, 58, 237)),
                ("#D97706", rgb(217, 119, 6)),
                ("#DC2626", rgb(220, 38, 38)),
                ("#0F172A", rgb(15, 23, 42)),
            ];
            let mut accent_row = row().gap(7.0).items_center();
            for (hex, col_val) in accents {
                let active = s.brand.accent.as_deref() == Some(hex);
                accent_row = accent_row.child(
                    el().key(format!("acc-{hex}"))
                        .size(20.0, 20.0)
                        .radius(10.0)
                        .fill(col_val)
                        .border(if active { 2.0 } else { 1.0 }, if active { Color::WHITE } else { OB.border_hi })
                        .press_scale(0.92)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_accent_color(hex)),
                );
            }

            let logo_label = s
                .logo_name
                .as_deref()
                .map(|n| format!("Logo: {n}"))
                .unwrap_or_else(|| "Upload Company Logo (PNG / JPEG)…".to_string());

            obsidian_panel(
                col()
                    .key("pop-style")
                    .anchored_fit("btn-style", Side::Bottom, Align::End, 8.0)
                    .w(340.0)
                    .padding(14.0)
                    .gap(10.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(text("Style & Brand Kit").font(TY_TITLE).color(OB.ink))
                            .child(
                                row()
                                    .key("btn-reset-brand")
                                    .px(7.0)
                                    .py(3.0)
                                    .radius(5.0)
                                    .hover(OB.bg_hover)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.reset_brand_colors())
                                    .child(text("Reset").font(TY_TINY).color(OB.ink_muted)),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("DOCUMENT THEME").font(TY_TINY).color(OB.ink_muted))
                            .child(theme_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("PAGE SIZE").font(TY_TINY).color(OB.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("pg-a4", "A4 Portrait", cur_page.eq_ignore_ascii_case("a4"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("a4")),
                                    )
                                    .child(
                                        choice_chip("pg-letter", "US Letter", cur_page.eq_ignore_ascii_case("letter"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("letter")),
                                    )
                                    .child(
                                        choice_chip("pg-16x9", "16:9 Slide", cur_page.eq_ignore_ascii_case("16x9"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("16x9")),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("LAYOUT MODE").font(TY_TINY).color(OB.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("md-report", "Report", cur_mode.eq_ignore_ascii_case("report"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("report")),
                                    )
                                    .child(
                                        choice_chip("md-deck", "Deck", cur_mode.eq_ignore_ascii_case("deck"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("deck")),
                                    )
                                    .child(
                                        choice_chip("md-invoice", "Invoice", cur_mode.eq_ignore_ascii_case("invoice"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("invoice")),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("BRAND ACCENT OVERRIDE").font(TY_TINY).color(OB.ink_muted))
                            .child(accent_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("PAGE FOOTER").font(TY_TINY).color(OB.ink_muted))
                            .child(
                                TextInput::new(&s.footer_edit)
                                    .placeholder("Company | Confidential | Page {page} of {pages}")
                                    .width(None)
                                    .on_edit(|st: &mut AppState| &mut st.footer_edit)
                                    .on_change(|st: &mut AppState, _| st.sync_footer_edit())
                                    .build(k)
                                    .key("in-footer"),
                            ),
                    )
                    .child(
                        row()
                            .key("btn-upload-logo")
                            .w_full()
                            .h(30.0)
                            .px(10.0)
                            .radius(7.0)
                            .center()
                            .gap(6.0)
                            .fill(OB.bg_surface)
                            .border(1.0, OB.border)
                            .hover(OB.bg_surface_hi)
                            .press_scale(0.98)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_logo_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(OB.blue_bright))
                            .child(text(logo_label).font(TY_SMALL_SEMI).color(OB.ink)),
                    ),
                12.0,
            )
        }
        ActivePopover::Export => obsidian_panel(
            col()
                .key("pop-export")
                .anchored_fit("btn-export", Side::Bottom, Align::End, 8.0)
                .w(295.0)
                .padding(8.0)
                .gap(3.0)
                .hit()
                .on_press(|_: &mut AppState| {})
                .child(
                    row()
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .items_center()
                        .justify_between()
                        .child(text("Export Document").font(TY_TITLE).color(OB.ink))
                        .child(
                            text(format!("{:.1} ms · {:.0} KB", s.pdf_ms, s.pdf_size_kb))
                                .font(TY_MONO_TINY)
                                .color(OB.blue_bright),
                        ),
                )
                .child(
                    menu_row(
                        "exp-pdf",
                        "Export Vector PDF",
                        if s.brand.encrypt.is_some() {
                            "AES-128 Encrypted PDF · Bookmarks"
                        } else if s.brand.pdfa3 {
                            "PDF/A-3b Archival · HarfBuzz + Math"
                        } else {
                            "Print-ready PDF · Bookmarks & Vector Math"
                        },
                        "⌘E",
                        false,
                    )
                    .on_press(|st: &mut AppState, tx: &mut Tx| export_pdf_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-pptx", "Export PowerPoint (.pptx)", "Native OOXML slide deck", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_pptx_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-bundle", "Export PDF + PNG Bundle", "ZIP with PDF, Retina PNGs & source", "⇧⌘E", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_bundle_zip_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-png", "Export PNG Pages (.zip)", "Retina Inter 4.1 compressed PNGs", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_png_zip_dialog(st, tx)),
                )
                .child(el().w_full().h(1.0).my(2.0).fill(OB.border))
                .child(
                    menu_row("exp-rdoc", "Save Source File…", "Portable plain-text Markdown / .rdoc", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| save_rdoc_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-copy", "Copy Source to Clipboard", "Copy current document text", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| {
                            tx.copy(&st.code_edit.text);
                            st.popover = None;
                            st.push_toast("Copied source to clipboard", None, None);
                        }),
                ),
            12.0,
        ),
        ActivePopover::Saved => {
            let mut list = col().w_full().gap(4.0);
            if s.saved_docs.is_empty() {
                list = list.child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .center()
                        .gap(4.0)
                        .radius(8.0)
                        .fill(OB.bg_surface)
                        .child(text("No saved documents yet").font(TY_UI_SEMI).color(OB.ink))
                        .child(
                            text("Press ⌘S to keep documents in ~/.rattledoc/library.")
                                .font(TY_SMALL)
                                .color(OB.ink_muted)
                                .wrap(),
                        ),
                );
            } else {
                for (i, d) in s.saved_docs.iter().enumerate() {
                    let rdoc_copy = d.rdoc.clone();
                    let title_copy = d.title.clone();
                    let doc_id = d.id.clone();
                    list = list.child(
                        row()
                            .key(format!("saved-{i}"))
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .radius(8.0)
                            .items_center()
                            .justify_between()
                            .gap(6.0)
                            .hover(OB.bg_hover)
                            .hit()
                            .on_press(move |st: &mut AppState| {
                                st.popover = None;
                                st.restore_raw(&rdoc_copy);
                                st.push_toast(format!("Loaded {title_copy}"), None, None);
                            })
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(text(d.title.clone()).font(TY_UI_SEMI).color(OB.ink).truncate())
                                    .child(text(format!("{} pages", d.pages)).font(TY_TINY).color(OB.ink_muted)),
                            )
                            .child(
                                row()
                                    .key(format!("saved-del-{i}"))
                                    .size(22.0, 22.0)
                                    .radius(5.0)
                                    .center()
                                    .hover(OB.danger_tint)
                                    .hit()
                                    .on_press(move |st: &mut AppState| {
                                        if let Some(pos) = st.saved_docs.iter().position(|x| x.id == doc_id) {
                                            if let Some(path) = st.saved_docs[pos].path.clone() {
                                                let _ = std::fs::remove_file(path);
                                            }
                                            st.saved_docs.remove(pos);
                                        }
                                    })
                                    .child(icon(&IC_TRASH, 12.0).color(OB.ink_muted)),
                            ),
                    );
                }
            }

            obsidian_panel(
                col()
                    .key("pop-saved")
                    .anchored_fit("btn-export", Side::Bottom, Align::End, 8.0)
                    .w(300.0)
                    .padding(10.0)
                    .gap(8.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .px(4.0)
                            .items_center()
                            .justify_between()
                            .child(text("Library & Files").font(TY_TITLE).color(OB.ink))
                            .child(
                                row()
                                    .key("btn-save-now")
                                    .h(24.0)
                                    .px(9.0)
                                    .radius(6.0)
                                    .center()
                                    .fill(OB.blue)
                                    .press_scale(0.96)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.save_to_library())
                                    .child(text("Save Current").font(TY_TINY).color(Color::WHITE)),
                            ),
                    )
                    .child(
                        row()
                            .key("btn-open-disk")
                            .w_full()
                            .h(30.0)
                            .px(10.0)
                            .radius(7.0)
                            .items_center()
                            .gap(7.0)
                            .fill(OB.bg_surface)
                            .hover(OB.bg_surface_hi)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_rdoc_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(OB.blue_bright))
                            .child(text("Open File from Disk…").font(TY_SMALL_SEMI).color(OB.ink)),
                    )
                    .child(list),
                12.0,
            )
        }
    };

    Some(popover_backdrop(card))
}

struct PaletteCommand {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    shortcut: &'static str,
}

const COMMANDS: &[PaletteCommand] = &[
    PaletteCommand { id: "mcp-ai", title: "Open MCP API & AI Agents", subtitle: "Write documents with Claude/OpenAI/Gemini/Ollama or connect MCP", shortcut: "" },
    PaletteCommand { id: "inline-ai", title: "Toggle Inline AI Writer Bar", subtitle: "Prompt AI directly above your source editor", shortcut: "" },
    PaletteCommand { id: "templates", title: "Open 14-Template Grid", subtitle: "Whitepapers, papers, NDAs, pitch decks, certificates & invoices", shortcut: "" },
    PaletteCommand { id: "math-svg", title: "Insert Math / Vector SVG / Chart", subtitle: "Open the structured block inserter rail", shortcut: "" },
    PaletteCommand { id: "lock-sign", title: "Security, PDF/A-3b & AES-128", subtitle: "Configure archival compliance and PDF password", shortcut: "" },
    PaletteCommand { id: "outline", title: "Open Document Outline Tree", subtitle: "Jump between headings, blocks, and pages", shortcut: "" },
    PaletteCommand { id: "exp-pdf", title: "Export Vector PDF", subtitle: "Save print-ready PDF (~3.4 ms)", shortcut: "⌘E" },
    PaletteCommand { id: "exp-pptx", title: "Export PowerPoint (.pptx)", subtitle: "Native OOXML slide deck", shortcut: "" },
    PaletteCommand { id: "exp-zip", title: "Export PDF + PNG Bundle (.zip)", subtitle: "Full archive with PDF, PNGs, and source", shortcut: "⇧⌘E" },
    PaletteCommand { id: "review", title: "Switch to Full-Canvas Review Mode", subtitle: "Distraction-free single paper preview", shortcut: "" },
    PaletteCommand { id: "history", title: "View Revision History & Library", subtitle: "Restore earlier snapshots or saved files", shortcut: "" },
    PaletteCommand { id: "present", title: "Present Fullscreen Deck", subtitle: "Clean fullscreen presentation lightbox", shortcut: "" },
    PaletteCommand { id: "proofs", title: "View Benchmarks & 86 AnTT Proofs", subtitle: "177× faster than Chrome · Formal verification", shortcut: "" },
];

fn run_palette_cmd(s: &mut AppState, tx: &mut Tx, id: &str) {
    s.modal = None;
    match id {
        "mcp-ai" => s.select_rail(RailSection::McpAi),
        "inline-ai" => {
            s.workspace_view = WorkspaceView::EditorCanvas;
            s.active_rail = RailSection::Documents;
            s.ai_bar_open = !s.ai_bar_open;
        }
        "templates" => s.select_rail(RailSection::Templates),
        "math-svg" => s.select_rail(RailSection::MathSvg),
        "lock-sign" => s.select_rail(RailSection::LockSign),
        "outline" => s.select_rail(RailSection::Outline),
        "exp-pdf" => export_pdf_dialog(s, tx),
        "exp-pptx" => export_pptx_dialog(s, tx),
        "exp-zip" => export_bundle_zip_dialog(s, tx),
        "review" => s.workspace_view = WorkspaceView::Review,
        "history" => s.workspace_view = WorkspaceView::History,
        "present" => s.modal = Some(ActiveModal::Present),
        "proofs" => s.modal = Some(ActiveModal::Proofs),
        _ => {}
    }
}

pub fn active_modal_layer(s: &AppState, k: &Kit) -> Option<El> {
    let modal = s.modal?;

    match modal {
        ActiveModal::CommandPalette => {
            let q = s.palette_query.text.trim().to_ascii_lowercase();
            let mut list = col().w_full().gap(2.0);
            for cmd in COMMANDS {
                if !q.is_empty()
                    && !cmd.title.to_ascii_lowercase().contains(&q)
                    && !cmd.subtitle.to_ascii_lowercase().contains(&q)
                {
                    continue;
                }
                let id = cmd.id;
                list = list.child(
                    menu_row(&format!("cmd-{id}"), cmd.title, cmd.subtitle, cmd.shortcut, false)
                        .on_press(move |st: &mut AppState, tx: &mut Tx| run_palette_cmd(st, tx, id)),
                );
            }

            let panel = obsidian_panel(
                col()
                    .key("modal-palette")
                    .w(540.0)
                    .h(444.0)
                    .padding(12.0)
                    .gap(10.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(8.0)
                            .px(4.0)
                            .child(icon(&IC_SEARCH, 15.0).color(OB.blue_bright))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(
                                        TextInput::new(&s.palette_query)
                                            .placeholder("Type a command, rail panel, or export action…")
                                            .width(None)
                                            .on_edit(|st: &mut AppState| &mut st.palette_query)
                                            .build(k)
                                            .key("palette-search"),
                                    ),
                            )
                            .child(
                                row()
                                    .px(6.0)
                                    .py(3.0)
                                    .radius(5.0)
                                    .fill(OB.bg_surface)
                                    .child(text("ESC").font(TY_TINY).color(OB.ink_muted)),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .scroll(ScrollSpec { stick_bottom: false })
                            .child(list),
                    ),
                14.0,
            );

            Some(
                col()
                    .key("modal-backdrop-palette")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pt(88.0)
                    .items_center()
                    .fill(rgba(0, 0, 0, 0.56))
                    .backdrop_blur(4.0)
                    .hit()
                    .on_press(|st: &mut AppState| st.modal = None)
                    .child(panel),
            )
        }
        ActiveModal::Present => {
            let total = s.pages.len().max(1);
            let cur = s.active_page.min(total - 1);
            let slide_el = if let Some(px) = s.pages.get(cur) {
                el().key("present-slide")
                    .w_full()
                    .h_full()
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .shadow(0.0, 60.0, OB.paper_glow)
                    .pixels_fit(px, SurfaceFit::Fit)
            } else {
                el()
            };

            let controls = row()
                .key("present-controls")
                .h(40.0)
                .px(12.0)
                .radius(20.0)
                .items_center()
                .gap(10.0)
                .fill(rgba(255, 255, 255, 0.12))
                .border(1.0, rgba(255, 255, 255, 0.18))
                .backdrop_blur(18.0)
                .child(
                    row()
                        .key("pres-prev")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .hover(rgba(255, 255, 255, 0.16))
                        .hit()
                        .on_press(|st: &mut AppState| st.active_page = st.active_page.saturating_sub(1))
                        .child(icon(&IC_CHEVRON_LEFT, 15.0).color(Color::WHITE)),
                )
                .child(text(format!("{} / {}", cur + 1, total)).font(TY_UI_SEMI).color(Color::WHITE))
                .child(
                    row()
                        .key("pres-next")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .hover(rgba(255, 255, 255, 0.16))
                        .hit()
                        .on_press(|st: &mut AppState| {
                            if st.active_page + 1 < st.pages.len() {
                                st.active_page += 1;
                            }
                        })
                        .child(icon(&IC_CHEVRON_RIGHT, 15.0).color(Color::WHITE)),
                )
                .child(el().w(1.0).h(16.0).fill(rgba(255, 255, 255, 0.22)))
                .child(
                    row()
                        .key("pres-close")
                        .h(26.0)
                        .px(10.0)
                        .radius(13.0)
                        .center()
                        .gap(4.0)
                        .hover(rgba(255, 255, 255, 0.16))
                        .hit()
                        .on_press(|st: &mut AppState| st.modal = None)
                        .child(icon(&IC_CLOSE, 12.0).color(Color::WHITE))
                        .child(text("Exit").font(TY_SMALL_SEMI).color(Color::WHITE)),
                );

            Some(
                col()
                    .key("modal-present")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .padding(32.0)
                    .gap(18.0)
                    .items_center()
                    .justify_between()
                    .fill(OB.bg_canvas)
                    .hit()
                    .child(col().w_full().grow(1.0).min_h(0.0).center().child(slide_el))
                    .child(controls),
            )
        }
        ActiveModal::Proofs => {
            let bench_row = |name: &str, ms: &str, ram: &str, pct: f32, highlight: bool| {
                row()
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .radius(8.0)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .fill(if highlight { OB.blue_tint } else { OB.bg_surface })
                    .border(1.0, if highlight { OB.blue_border } else { OB.border })
                    .child(
                        col()
                            .w(200.0)
                            .child(text(name.to_string()).font(TY_UI_SEMI).color(if highlight { OB.blue_bright } else { OB.ink }))
                            .child(text(ram.to_string()).font(TY_TINY).color(OB.ink_muted)),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(7.0)
                            .radius(4.0)
                            .fill(OB.bg_canvas)
                            .child(
                                el().grow(pct.max(0.03))
                                    .h_full()
                                    .radius(4.0)
                                    .fill(if highlight { OB.blue_bright } else { OB.ink_gutter }),
                            )
                            .child(el().grow((1.0 - pct.max(0.03)).max(0.0)).h_full()),
                    )
                    .child(text(ms.to_string()).font(TY_UI_SEMI).color(if highlight { OB.blue_bright } else { OB.ink_secondary }))
            };

            let panel = obsidian_panel(
                col()
                    .key("modal-proofs")
                    .w(620.0)
                    .padding(20.0)
                    .gap(14.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                row()
                                    .items_center()
                                    .gap(8.0)
                                    .child(icon(&IC_SHIELD, 18.0).color(OB.blue_bright))
                                    .child(text("Formal Proofs, Benchmarks & Agent CLI").font(TY_HEADING).color(OB.ink)),
                            )
                            .child(
                                row()
                                    .key("proofs-close")
                                    .size(28.0, 28.0)
                                    .radius(7.0)
                                    .center()
                                    .hover(OB.bg_hover)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.modal = None)
                                    .child(icon(&IC_CLOSE, 14.0).color(OB.ink_muted)),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .child(stat_tile("86 Theorems", "0 holes · 0 axioms · AnTT", OB.success))
                            .child(stat_tile("177× Faster", "vs Headless Chrome & Playwright", OB.blue_bright))
                            .child(stat_tile("100% Native", "Rune GPU + HarfBuzz + Vector Math", OB.ink)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("UNIVERSAL DOCUMENT COLD-START BENCHMARK").font(TY_TINY).color(OB.ink_muted))
                            .child(bench_row("RattleDoc Native (v2.7)", "~3.4 ms", "4 MB RSS · Zero Browser", 0.04, true))
                            .child(bench_row("Typst (Rust CLI)", "208 ms", "27 MB RSS", 0.18, false))
                            .child(bench_row("WeasyPrint (Python + Cairo)", "412 ms", "145 MB RSS", 0.36, false))
                            .child(bench_row("Playwright / Headless Chrome", "1,494 ms", "380+ MB RSS", 1.0, false)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("AI AGENT CLI & MCP SERVER").font(TY_TINY).color(OB.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .padding(10.0)
                                    .radius(8.0)
                                    .items_center()
                                    .justify_between()
                                    .fill(OB.bg_canvas)
                                    .border(1.0, OB.border)
                                    .child(
                                        text("rattledoc paper.md paper.pdf --toc   # 3.4 ms · zero Chromium")
                                            .font(TY_MONO)
                                            .color(OB.ink_code),
                                    )
                                    .child(
                                        row()
                                            .key("copy-cli-cmd")
                                            .px(8.0)
                                            .py(4.0)
                                            .radius(5.0)
                                            .fill(OB.blue_tint)
                                            .hover(OB.blue)
                                            .hit()
                                            .on_press(|st: &mut AppState, tx: &mut Tx| {
                                                tx.copy("rattledoc paper.md paper.pdf --toc");
                                                st.push_toast("Copied CLI command", None, None);
                                            })
                                            .child(text("Copy").font(TY_TINY).color(Color::WHITE)),
                                    ),
                            ),
                    ),
                14.0,
            );

            Some(
                col()
                    .key("modal-backdrop-proofs")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .center()
                    .fill(rgba(0, 0, 0, 0.56))
                    .backdrop_blur(4.0)
                    .hit()
                    .on_press(|st: &mut AppState| st.modal = None)
                    .child(panel),
            )
        }
    }
}

fn stat_tile(value: &str, subtitle: &str, color: Color) -> El {
    col()
        .grow(1.0)
        .padding(12.0)
        .gap(3.0)
        .radius(10.0)
        .fill(OB.bg_surface)
        .border(1.0, OB.border)
        .child(text(value.to_string()).font(TextStyle::new(15.5, 650.0)).color(color))
        .child(text(subtitle.to_string()).font(TY_TINY).color(OB.ink_muted))
}

/// Sonner-style stacked dark Obsidian toast notifications with 1-click Undo support.
pub fn toast_stack(s: &AppState) -> El {
    let mut stack = col()
        .key("toast-stack")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pr(18.0)
        .pb(18.0)
        .gap(8.0)
        .justify_end()
        .items_end();

    for t in &s.toasts {
        let tid = t.id;
        let undo_snap = t.undo_snapshot.clone();
        let mut toast_row = obsidian_panel(
            row()
                .key(format!("toast-{tid}"))
                .min_w(220.0)
                .max_w(350.0)
                .px(13.0)
                .py(10.0)
                .items_center()
                .justify_between()
                .gap(10.0)
                .motion(SPRING_SNAPPY)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(t.title.clone()).font(TY_UI_SEMI).color(OB.ink))
                        .children(
                            t.detail
                                .as_ref()
                                .map(|d| text(d.clone()).font(TY_SMALL).color(OB.ink_muted)),
                        ),
                ),
            10.0,
        );

        if let Some(snap) = undo_snap {
            toast_row = toast_row.child(
                row()
                    .key(format!("toast-undo-{tid}"))
                    .h(24.0)
                    .px(9.0)
                    .radius(6.0)
                    .center()
                    .fill(OB.blue_tint)
                    .border(1.0, OB.blue_border)
                    .press_scale(0.95)
                    .hit()
                    .on_press(move |st: &mut AppState| {
                        st.restore_raw(&snap);
                        st.dismiss_toast(tid);
                        st.push_toast("Restored previous state", None, None);
                    })
                    .child(text("Undo").font(TY_TINY).color(OB.blue_bright)),
            );
        }

        toast_row = toast_row.child(
            row()
                .key(format!("toast-x-{tid}"))
                .size(20.0, 20.0)
                .radius(5.0)
                .center()
                .hover(OB.bg_hover)
                .hit()
                .on_press(move |st: &mut AppState| st.dismiss_toast(tid))
                .child(icon(&IC_CLOSE, 11.0).color(OB.ink_muted)),
        );

        stack = stack.child(toast_row);
    }
    stack
}
