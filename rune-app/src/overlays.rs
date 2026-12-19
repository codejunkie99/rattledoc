//! Floating Liquid Glass popovers (Templates, Brand Kit / Style, Export, Saved, Add Block)
//! and modals (⌘K Command Palette, Fullscreen Present Lightbox, Benchmarks & 86 AnTT Proofs).

use rattledoc::templates::TEMPLATES;
use rune::{Align, Color, El, ScrollSpec, Side, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::desktop::{
    export_bundle_zip_dialog, export_pdf_dialog, export_png_zip_dialog, open_logo_dialog,
    open_rdoc_dialog, save_rdoc_dialog,
};
use crate::state::{ActiveModal, ActivePopover, AppState, EditorMode, StageMode};
use crate::theme::{
    G, IC_CHECK, IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_CLOSE, IC_FOLDER, IC_SEARCH, IC_SHIELD,
    IC_TRASH, SPRING_SNAPPY, TY_HEADING, TY_MONO, TY_SMALL, TY_SMALL_SEMI, TY_TINY, TY_TITLE,
    TY_UI_SEMI, glass_panel, rgb, rgba,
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
        .radius(9.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .fill(if active { G.blue_tint } else { Color::TRANSPARENT })
        .hover(rgba(15, 23, 42, 0.05))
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
                        .color(if active { G.blue } else { G.ink })
                        .truncate(),
                )
                .child(
                    text(subtitle.to_string())
                        .font(TY_SMALL)
                        .color(G.ink_muted)
                        .truncate(),
                ),
        )
        .child(if active {
            icon(&IC_CHECK, 14.0).color(G.blue)
        } else if !shortcut.is_empty() {
            row()
                .px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(G.glass_subtle)
                .child(text(shortcut.to_string()).font(TY_TINY).color(G.ink_muted))
        } else {
            el()
        })
}

fn choice_chip(key: &str, label: &str, active: bool) -> El {
    row()
        .key(key.to_string())
        .h(26.0)
        .px(10.0)
        .radius(7.0)
        .center()
        .fill(if active { G.blue_tint } else { G.glass_subtle })
        .border(1.0, if active { G.blue_border } else { G.glass_border })
        .hover(rgba(37, 99, 235, 0.10))
        .press_scale(0.97)
        .hit()
        .child(
            text(label.to_string())
                .font(TY_SMALL_SEMI)
                .color(if active { G.blue } else { G.ink_secondary }),
        )
}

pub fn active_popover_layer(s: &AppState, k: &Kit) -> Option<El> {
    let pop = s.popover?;
    let card = match pop {
        ActivePopover::Templates => {
            let mut list = col().w_full().gap(3.0);
            for t in TEMPLATES {
                let tid = t.id;
                let active = s.active_template_id == tid;
                list = list.child(
                    menu_row(
                        &format!("tpl-{tid}"),
                        t.name,
                        &format!("{} · {}", t.category, t.badge),
                        "",
                        active,
                    )
                    .on_press(move |st: &mut AppState| st.load_template(tid)),
                );
            }
            glass_panel(
                col()
                    .key("pop-templates")
                    .anchored_fit("btn-templates", Side::Bottom, Align::Start, 8.0)
                    .w(316.0)
                    .h(448.0)
                    .padding(10.0)
                    .gap(6.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .px(6.0)
                            .py(2.0)
                            .items_center()
                            .justify_between()
                            .child(text("Templates").font(TY_TITLE).color(G.ink))
                            .child(text("8 built-in").font(TY_TINY).color(G.ink_muted)),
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
            )
        }
        ActivePopover::Style => {
            let cur_theme = s
                .brand
                .theme
                .as_deref()
                .or_else(|| s.doc.fm.get("theme").map(|v| v.as_str()))
                .unwrap_or("slate");
            let cur_page = s
                .brand
                .page
                .as_deref()
                .or_else(|| s.doc.fm.get("page").map(|v| v.as_str()))
                .unwrap_or("16x9");
            let cur_mode = s.doc.fm.get("mode").map(|v| v.as_str()).unwrap_or("deck");

            let themes = [
                ("slate", "Slate", rgb(15, 23, 42)),
                ("ocean", "Ocean", rgb(2, 132, 199)),
                ("forest", "Forest", rgb(22, 163, 74)),
                ("warm", "Warm", rgb(217, 119, 6)),
                ("dark", "Dark", rgb(30, 41, 59)),
            ];
            let mut theme_row = row().w_full().gap(5.0);
            for (tid, lbl, sw) in themes {
                let active = cur_theme.eq_ignore_ascii_case(tid);
                theme_row = theme_row.child(
                    row()
                        .key(format!("thm-{tid}"))
                        .grow(1.0)
                        .h(30.0)
                        .radius(8.0)
                        .center()
                        .gap(5.0)
                        .fill(if active { G.blue_tint } else { G.glass_subtle })
                        .border(1.0, if active { G.blue_border } else { G.glass_border })
                        .press_scale(0.96)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_theme(tid))
                        .child(el().size(9.0, 9.0).radius(4.5).fill(sw))
                        .child(text(lbl).font(TY_TINY).color(if active { G.blue } else { G.ink })),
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
                        .size(22.0, 22.0)
                        .radius(11.0)
                        .fill(col_val)
                        .border(if active { 2.5 } else { 1.0 }, if active { Color::WHITE } else { rgba(0, 0, 0, 0.14) })
                        .press_scale(0.92)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_accent_color(hex)),
                );
            }

            let logo_label = s
                .logo_name
                .as_deref()
                .map(|n| format!("Logo: {n}"))
                .unwrap_or_else(|| "Upload Company Logo (JPEG)…".to_string());

            glass_panel(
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
                            .child(text("Style & Brand Kit").font(TY_TITLE).color(G.ink))
                            .child(
                                row()
                                    .key("btn-reset-brand")
                                    .px(7.0)
                                    .py(3.0)
                                    .radius(6.0)
                                    .hover(G.glass_subtle)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.reset_brand_colors())
                                    .child(text("Reset").font(TY_TINY).color(G.ink_muted)),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("DOCUMENT THEME").font(TY_TINY).color(G.ink_muted))
                            .child(theme_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("PAGE SIZE").font(TY_TINY).color(G.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("pg-16x9", "16:9 Slide", cur_page.eq_ignore_ascii_case("16x9"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("16x9")),
                                    )
                                    .child(
                                        choice_chip("pg-a4", "A4 Portrait", cur_page.eq_ignore_ascii_case("a4"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("a4")),
                                    )
                                    .child(
                                        choice_chip("pg-letter", "US Letter", cur_page.eq_ignore_ascii_case("letter"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("letter")),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("LAYOUT MODE").font(TY_TINY).color(G.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("md-deck", "Deck", cur_mode.eq_ignore_ascii_case("deck"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("deck")),
                                    )
                                    .child(
                                        choice_chip("md-report", "Report", cur_mode.eq_ignore_ascii_case("report"))
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("report")),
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
                            .child(text("BRAND ACCENT OVERRIDE").font(TY_TINY).color(G.ink_muted))
                            .child(accent_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("PAGE FOOTER").font(TY_TINY).color(G.ink_muted))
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
                            .h(32.0)
                            .px(10.0)
                            .radius(8.0)
                            .center()
                            .gap(6.0)
                            .fill(G.glass_subtle)
                            .border(1.0, G.glass_border)
                            .hover(G.blue_tint)
                            .press_scale(0.98)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_logo_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(G.blue))
                            .child(text(logo_label).font(TY_SMALL_SEMI).color(G.ink)),
                    ),
                14.0,
            )
        }
        ActivePopover::Export => glass_panel(
            col()
                .key("pop-export")
                .anchored_fit("btn-export", Side::Bottom, Align::End, 8.0)
                .w(276.0)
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
                        .child(text("Export Document").font(TY_TITLE).color(G.ink))
                        .child(
                            text(format!("{:.1} ms", s.render_ms))
                                .font(TY_TINY)
                                .color(G.blue),
                        ),
                )
                .child(
                    menu_row("exp-pdf", "Export Vector PDF", "Print-ready PDF 1.4 · Zero Chrome", "⌘E", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_pdf_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-bundle", "Export PDF + PNG Bundle", "ZIP with PDF, PNG slides & .rdoc", "⇧⌘E", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_bundle_zip_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-png", "Export PNG Slides (.zip)", "Retina Inter 4.1 compressed PNGs", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_png_zip_dialog(st, tx)),
                )
                .child(el().w_full().h(1.0).my(2.0).fill(G.glass_border))
                .child(
                    menu_row("exp-rdoc", "Save .rdoc File…", "Portable plain-text source file", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| save_rdoc_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-copy", "Copy .rdoc Source", "Copy markup to clipboard", "", false)
                        .on_press(|st: &mut AppState, tx: &mut Tx| {
                            tx.copy(&st.code_edit.text);
                            st.popover = None;
                            st.push_toast("Copied .rdoc source to clipboard", None, None);
                        }),
                ),
            14.0,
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
                        .radius(10.0)
                        .fill(G.glass_subtle)
                        .child(text("No saved documents yet").font(TY_UI_SEMI).color(G.ink))
                        .child(
                            text("Click Save Current to keep documents in ~/.rattledoc/library.")
                                .font(TY_SMALL)
                                .color(G.ink_muted)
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
                            .radius(9.0)
                            .items_center()
                            .justify_between()
                            .gap(6.0)
                            .hover(G.glass_subtle)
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
                                    .child(text(d.title.clone()).font(TY_UI_SEMI).color(G.ink).truncate())
                                    .child(text(format!("{} pages", d.pages)).font(TY_TINY).color(G.ink_muted)),
                            )
                            .child(
                                row()
                                    .key(format!("saved-del-{i}"))
                                    .size(22.0, 22.0)
                                    .radius(6.0)
                                    .center()
                                    .hover(G.danger_tint)
                                    .hit()
                                    .on_press(move |st: &mut AppState| {
                                        if let Some(pos) = st.saved_docs.iter().position(|x| x.id == doc_id) {
                                            if let Some(p) = st.saved_docs[pos].path.clone() {
                                                let _ = std::fs::remove_file(p);
                                            }
                                            st.saved_docs.remove(pos);
                                        }
                                    })
                                    .child(icon(&IC_TRASH, 12.0).color(G.ink_muted)),
                            ),
                    );
                }
            }

            glass_panel(
                col()
                    .key("pop-saved")
                    .anchored_fit("btn-saved", Side::Bottom, Align::End, 8.0)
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
                            .child(text("Library & Files").font(TY_TITLE).color(G.ink))
                            .child(
                                row()
                                    .key("btn-save-now")
                                    .h(24.0)
                                    .px(9.0)
                                    .radius(7.0)
                                    .center()
                                    .fill(G.blue)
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
                            .radius(8.0)
                            .items_center()
                            .gap(7.0)
                            .fill(G.glass_subtle)
                            .hover(G.blue_tint)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_rdoc_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(G.blue))
                            .child(text("Open .rdoc File from Disk…").font(TY_SMALL_SEMI).color(G.ink)),
                    )
                    .child(list),
                14.0,
            )
        }
        ActivePopover::AddBlock => {
            let presets = [
                ("cover", "Cover Hero", "Full-bleed title slide with badge & meta"),
                ("heading", "Heading", "Section title (H1 / H2 / H3)"),
                ("kpi", "KPI Metric Grid", "4 executive stat tiles with trend badges"),
                ("table", "Data Table", "Editable spreadsheet rows & columns"),
                ("chart", "Bar Chart", "Vector data chart with custom colors"),
                ("callout", "Callout Banner", "Info, success, warning, or alert box"),
                ("bullets", "Bullet List", "Crisp bulleted takeaways"),
                ("columns", "Two Columns", "Side-by-side comparison layout"),
                ("invoice", "Invoice Details", "Invoice #, terms, USD/INR/EUR/GBP"),
                ("totals", "Invoice Totals", "Auto-sum subtotal, tax & total due"),
                ("code", "Code Block", "Monospace code snippet box"),
                ("paragraph", "Paragraph", "Body narrative with **bold** emphasis"),
            ];
            let mut list = col().w_full().gap(2.0);
            for (kind, name, desc) in presets {
                list = list.child(
                    menu_row(&format!("ins-{kind}"), name, desc, "", false)
                        .on_press(move |st: &mut AppState| st.insert_block(kind)),
                );
            }
            glass_panel(
                col()
                    .key("pop-add-block")
                    .anchored_fit("btn-add-block", Side::Bottom, Align::End, 6.0)
                    .w(300.0)
                    .h(420.0)
                    .padding(10.0)
                    .gap(6.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .px(6.0)
                            .items_center()
                            .justify_between()
                            .child(text("Insert Block").font(TY_TITLE).color(G.ink))
                            .child(text("Shortcut: /").font(TY_TINY).color(G.ink_muted)),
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
    PaletteCommand { id: "exp-pdf", title: "Export Vector PDF", subtitle: "Save print-ready PDF 1.4 (~3 ms)", shortcut: "⌘E" },
    PaletteCommand { id: "exp-zip", title: "Export PDF + PNG Slide Bundle (.zip)", subtitle: "Full archive with PDF, PNGs, and .rdoc", shortcut: "⇧⌘E" },
    PaletteCommand { id: "tpl-pitch", title: "Template: Series A Pitch Deck", subtitle: "6-slide 16:9 investor deck", shortcut: "" },
    PaletteCommand { id: "tpl-invoice", title: "Template: Client Invoice", subtitle: "A4 invoice with line items & totals", shortcut: "" },
    PaletteCommand { id: "tpl-board", title: "Template: Quarterly Board Report", subtitle: "Executive KPI & chart report", shortcut: "" },
    PaletteCommand { id: "tpl-onepager", title: "Template: Startup One-Pager", subtitle: "Concise executive summary", shortcut: "" },
    PaletteCommand { id: "cur-inr", title: "Switch Document Currency → ₹ INR", subtitle: "Convert invoice prices to Indian Rupees", shortcut: "" },
    PaletteCommand { id: "cur-usd", title: "Switch Document Currency → $ USD", subtitle: "Convert invoice prices to US Dollars", shortcut: "" },
    PaletteCommand { id: "add-slide", title: "Add New Slide", subtitle: "Append a new page to the deck", shortcut: "" },
    PaletteCommand { id: "mode-code", title: "Switch to Code Editor (.rdoc)", subtitle: "Edit raw markup with 0ms live preview", shortcut: "" },
    PaletteCommand { id: "mode-visual", title: "Switch to Visual Block Editor", subtitle: "Structured drag-free block inspector", shortcut: "" },
    PaletteCommand { id: "stage-grid", title: "Toggle Slide Grid Overview", subtitle: "View all slides at once", shortcut: "" },
    PaletteCommand { id: "present", title: "Present Fullscreen Deck", subtitle: "Clean distraction-free presentation view", shortcut: "" },
    PaletteCommand { id: "proofs", title: "View Benchmarks & 86 AnTT Proofs", subtitle: "294x faster than Playwright · Formal verification", shortcut: "" },
];

fn run_palette_cmd(s: &mut AppState, tx: &mut Tx, id: &str) {
    s.modal = None;
    match id {
        "exp-pdf" => export_pdf_dialog(s, tx),
        "exp-zip" => export_bundle_zip_dialog(s, tx),
        "tpl-pitch" => s.load_template("pitch-deck"),
        "tpl-invoice" => s.load_template("invoice"),
        "tpl-board" => s.load_template("board-report"),
        "tpl-onepager" => s.load_template("one-pager"),
        "cur-inr" => s.switch_currency("₹", "INR"),
        "cur-usd" => s.switch_currency("$", "USD"),
        "add-slide" => s.add_slide(),
        "mode-code" => {
            s.inspector_open = true;
            s.set_editor_mode(EditorMode::Code);
        }
        "mode-visual" => {
            s.inspector_open = true;
            s.set_editor_mode(EditorMode::Visual);
        }
        "stage-grid" => {
            s.stage_mode = if s.stage_mode == StageMode::Grid {
                StageMode::Canvas
            } else {
                StageMode::Grid
            };
        }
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

            let panel = glass_panel(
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
                            .child(icon(&IC_SEARCH, 15.0).color(G.blue))
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(
                                        TextInput::new(&s.palette_query)
                                            .placeholder("Type a command, template, or export action…")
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
                                    .radius(6.0)
                                    .fill(G.glass_subtle)
                                    .child(text("ESC").font(TY_TINY).color(G.ink_muted)),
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
                16.0,
            );

            Some(
                col()
                    .key("modal-backdrop-palette")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pt(88.0)
                    .items_center()
                    .fill(rgba(15, 23, 42, 0.20))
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
                    .radius(12.0)
                    .clip_rounded(12.0)
                    .shadow(20.0, 56.0, rgba(0, 0, 0, 0.55))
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
                .fill(rgba(255, 255, 255, 0.14))
                .border(1.0, rgba(255, 255, 255, 0.22))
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
                .child(
                    text(format!("{} / {}", cur + 1, total))
                        .font(TY_UI_SEMI)
                        .color(Color::WHITE),
                )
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
                    .fill(rgb(11, 16, 28))
                    .hit()
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .center()
                            .child(slide_el),
                    )
                    .child(controls),
            )
        }
        ActiveModal::Proofs => {
            let bench_row = |name: &str, ms: &str, ram: &str, pct: f32, highlight: bool| {
                row()
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .radius(10.0)
                    .items_center()
                    .justify_between()
                    .gap(12.0)
                    .fill(if highlight { G.blue_tint } else { G.glass_subtle })
                    .border(1.0, if highlight { G.blue_border } else { Color::TRANSPARENT })
                    .child(
                        col()
                            .w(190.0)
                            .child(
                                text(name.to_string())
                                    .font(TY_UI_SEMI)
                                    .color(if highlight { G.blue } else { G.ink }),
                            )
                            .child(text(ram.to_string()).font(TY_TINY).color(G.ink_muted)),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(8.0)
                            .radius(4.0)
                            .fill(rgba(15, 23, 42, 0.07))
                            .child(
                                el().grow(pct.max(0.03))
                                    .h_full()
                                    .radius(4.0)
                                    .fill(if highlight { G.blue } else { G.ink_faint }),
                            )
                            .child(el().grow((1.0 - pct.max(0.03)).max(0.0)).h_full()),
                    )
                    .child(
                        text(ms.to_string())
                            .font(TY_UI_SEMI)
                            .color(if highlight { G.blue } else { G.ink_secondary }),
                    )
            };

            let panel = glass_panel(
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
                                    .child(icon(&IC_SHIELD, 18.0).color(G.blue))
                                    .child(text("Formal Proofs, Benchmarks & Agent CLI").font(TY_HEADING).color(G.ink)),
                            )
                            .child(
                                row()
                                    .key("proofs-close")
                                    .size(28.0, 28.0)
                                    .radius(8.0)
                                    .center()
                                    .hover(G.glass_subtle)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.modal = None)
                                    .child(icon(&IC_CLOSE, 14.0).color(G.ink_muted)),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .child(stat_tile("86 Theorems", "0 holes · 0 axioms · AnTT", G.success))
                            .child(stat_tile("294.7× Faster", "vs Playwright headless Chrome", G.blue))
                            .child(stat_tile("100% Native", "Rune GPU + Rattle/Rust core", G.ink)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("INVOICE PDF COLD-START BENCHMARK").font(TY_TINY).color(G.ink_muted))
                            .child(bench_row("RattleDoc Native (This App)", "~2.9 ms", "4 MB RSS · Zero Browser", 0.04, true))
                            .child(bench_row("RattleDoc Verified ELF (.rt)", "5.07 ms", "1.64 MiB static-PIE", 0.06, false))
                            .child(bench_row("WeasyPrint (Python + Cairo)", "412 ms", "145 MB RSS", 0.32, false))
                            .child(bench_row("Playwright / Headless Chrome", "1,494 ms", "380+ MB RSS", 1.0, false)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("AI AGENT CLI & HEADLESS API").font(TY_TINY).color(G.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .padding(10.0)
                                    .radius(10.0)
                                    .items_center()
                                    .justify_between()
                                    .fill(rgb(15, 23, 42))
                                    .child(
                                        text("rattledoc --pdf invoice.rdoc out.pdf   # 3 ms · zero Chromium")
                                            .font(TY_MONO)
                                            .color(rgb(226, 232, 240)),
                                    )
                                    .child(
                                        row()
                                            .key("copy-cli-cmd")
                                            .px(8.0)
                                            .py(4.0)
                                            .radius(6.0)
                                            .fill(rgba(255, 255, 255, 0.14))
                                            .hover(rgba(255, 255, 255, 0.22))
                                            .hit()
                                            .on_press(|st: &mut AppState, tx: &mut Tx| {
                                                tx.copy("rattledoc --pdf invoice.rdoc out.pdf");
                                                st.push_toast("Copied CLI command", None, None);
                                            })
                                            .child(text("Copy").font(TY_TINY).color(Color::WHITE)),
                                    ),
                            ),
                    ),
                18.0,
            );

            Some(
                col()
                    .key("modal-backdrop-proofs")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .center()
                    .fill(rgba(15, 23, 42, 0.22))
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
        .radius(12.0)
        .fill(G.glass_card)
        .border(1.0, G.glass_border)
        .child(text(value.to_string()).font(TextStyle::new(16.0, 650.0)).color(color))
        .child(text(subtitle.to_string()).font(TY_TINY).color(G.ink_muted))
}

/// Sonner-style stacked floating toast notifications with 1-click Undo support.
pub fn toast_stack(s: &AppState) -> El {
    let mut stack = col()
        .key("toast-stack")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .pr(18.0)
        .pb(82.0)
        .gap(8.0)
        .justify_end()
        .items_end();

    for t in &s.toasts {
        let tid = t.id;
        let undo_snap = t.undo_snapshot.clone();
        let mut toast_row = glass_panel(
            row()
                .key(format!("toast-{tid}"))
                .min_w(220.0)
                .max_w(340.0)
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
                        .child(text(t.title.clone()).font(TY_UI_SEMI).color(G.ink))
                        .children(
                            t.detail
                                .as_ref()
                                .map(|d| text(d.clone()).font(TY_SMALL).color(G.ink_muted)),
                        ),
                ),
            12.0,
        );

        if let Some(snap) = undo_snap {
            toast_row = toast_row.child(
                row()
                    .key(format!("toast-undo-{tid}"))
                    .h(24.0)
                    .px(9.0)
                    .radius(6.0)
                    .center()
                    .fill(G.blue_tint)
                    .border(1.0, G.blue_border)
                    .press_scale(0.95)
                    .hit()
                    .on_press(move |st: &mut AppState| {
                        st.restore_raw(&snap);
                        st.dismiss_toast(tid);
                        st.push_toast("Restored previous state", None, None);
                    })
                    .child(text("Undo").font(TY_TINY).color(G.blue)),
            );
        }

        toast_row = toast_row.child(
            row()
                .key(format!("toast-x-{tid}"))
                .size(20.0, 20.0)
                .radius(6.0)
                .center()
                .hover(G.glass_subtle)
                .hit()
                .on_press(move |st: &mut AppState| st.dismiss_toast(tid))
                .child(icon(&IC_CLOSE, 11.0).color(G.ink_muted)),
        );

        stack = stack.child(toast_row);
    }
    stack
}
