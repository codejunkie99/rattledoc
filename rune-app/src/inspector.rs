//! Floating Liquid Glass Inspector: Visual Block Editor (every `.rdoc` block editable live)
//! and full-height live `.rdoc` Code Editor.

use rune::{El, ScrollSpec, SystemMaterial, col, icon, row, text};
use rune_kit::{Kit, TextArea, TextInput};

use crate::rdoc_model::Block;
use crate::state::{ActivePopover, AppState, EditorMode, InspectorScope};
use crate::theme::{
    G, IC_DOWN, IC_PLUS, IC_TRASH, IC_UP, SPRING_SNAPPY, TY_BODY, TY_SMALL, TY_SMALL_SEMI, TY_TINY,
    TY_UI_SEMI, rgba,
};

fn field_label(label: &str) -> El {
    text(label.to_string()).font(TY_TINY).color(G.ink_muted)
}

fn single_input(s: &AppState, k: &Kit, field_key: String, placeholder: &str) -> El {
    let fk1 = field_key.clone();
    TextInput::new(s.field(&field_key))
        .placeholder(placeholder)
        .width(None)
        .on_edit(move |st: &mut AppState| st.field_mut(&fk1))
        .on_change(|st: &mut AppState, _| st.sync_block_edits_to_doc())
        .build(k)
        .key(format!("in-{field_key}"))
}

fn multi_input(s: &AppState, k: &Kit, field_key: String, placeholder: &str, rows: usize) -> El {
    let fk1 = field_key.clone();
    TextArea::new(s.field(&field_key))
        .placeholder(placeholder)
        .width(None)
        .rows(rows)
        .return_inserts_newline(true)
        .on_edit(move |st: &mut AppState| st.field_mut(&fk1))
        .on_change(|st: &mut AppState, _| st.sync_block_edits_to_doc())
        .build(k)
        .key(format!("ta-{field_key}"))
}

fn micro_pill(label: &str, active: bool) -> El {
    row()
        .h(22.0)
        .px(8.0)
        .radius(6.0)
        .center()
        .fill(if active { G.blue_tint } else { G.glass_subtle })
        .border(1.0, if active { G.blue_border } else { G.glass_border })
        .hover(rgba(37, 99, 235, 0.09))
        .press_scale(0.97)
        .hit()
        .child(
            text(label.to_string())
                .font(TY_TINY)
                .color(if active { G.blue } else { G.ink_secondary }),
        )
}

fn block_card_chrome(bi: usize, kind_label: &str, accent: rune::Color, body: El) -> El {
    let header = row()
        .w_full()
        .items_center()
        .justify_between()
        .pb(6.0)
        .child(
            row()
                .items_center()
                .gap(6.0)
                .child(
                    rune::el()
                        .size(6.0, 6.0)
                        .radius(3.0)
                        .fill(accent),
                )
                .child(
                    text(kind_label.to_ascii_uppercase())
                        .font(TY_TINY)
                        .color(G.ink_muted),
                ),
        )
        .child(
            row()
                .items_center()
                .gap(2.0)
                .child(
                    row()
                        .key(format!("blk-up-{bi}"))
                        .size(22.0, 22.0)
                        .radius(6.0)
                        .center()
                        .hover(G.glass_subtle)
                        .press_scale(0.95)
                        .hit()
                        .role("button")
                        .label("Move block up")
                        .on_press(move |s: &mut AppState| s.move_block(bi, -1))
                        .child(icon(&IC_UP, 12.0).color(G.ink_muted)),
                )
                .child(
                    row()
                        .key(format!("blk-dn-{bi}"))
                        .size(22.0, 22.0)
                        .radius(6.0)
                        .center()
                        .hover(G.glass_subtle)
                        .press_scale(0.95)
                        .hit()
                        .role("button")
                        .label("Move block down")
                        .on_press(move |s: &mut AppState| s.move_block(bi, 1))
                        .child(icon(&IC_DOWN, 12.0).color(G.ink_muted)),
                )
                .child(
                    row()
                        .key(format!("blk-del-{bi}"))
                        .size(22.0, 22.0)
                        .radius(6.0)
                        .center()
                        .hover(G.danger_tint)
                        .press_scale(0.95)
                        .hit()
                        .role("button")
                        .label("Remove block")
                        .on_press(move |s: &mut AppState| s.delete_block(bi))
                        .child(icon(&IC_TRASH, 12.0).color(G.ink_muted)),
                ),
        );

    col()
        .key(format!("block-card-{bi}"))
        .w_full()
        .padding(11.0)
        .gap(6.0)
        .radius(12.0)
        .fill(G.glass_card)
        .border(1.0, G.glass_border)
        .shadow(2.0, 10.0, rgba(15, 23, 42, 0.04))
        .child(header)
        .child(body)
}

fn render_block_card(s: &AppState, k: &Kit, bi: usize) -> Option<El> {
    let b = s.doc.blocks.get(bi)?;
    match b {
        Block::Slide => None,
        Block::Cover { .. } => {
            let body = col()
                .w_full()
                .gap(6.0)
                .child(field_label("BADGE"))
                .child(single_input(s, k, format!("b{bi}-badge"), "SERIES A | RAISE"))
                .child(field_label("HEADLINE"))
                .child(multi_input(s, k, format!("b{bi}-title"), "Cover title...", 2))
                .child(field_label("SUBTITLE"))
                .child(multi_input(s, k, format!("b{bi}-sub"), "Supporting subtitle...", 2))
                .child(field_label("META / AUTHOR"))
                .child(single_input(s, k, format!("b{bi}-meta"), "Name · Email · Date"));
            Some(block_card_chrome(bi, b.kind_label(), G.blue, body))
        }
        Block::Heading { level, .. } => {
            let lvl = *level;
            let body = col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .gap(4.0)
                        .child(
                            micro_pill("H1", lvl == 1)
                                .key(format!("h1-{bi}"))
                                .on_press(move |st: &mut AppState| {
                                    if let Some(Block::Heading { level, .. }) = st.doc.blocks.get_mut(bi) {
                                        *level = 1;
                                        st.commit_doc_change(false);
                                    }
                                }),
                        )
                        .child(
                            micro_pill("H2", lvl == 2)
                                .key(format!("h2-{bi}"))
                                .on_press(move |st: &mut AppState| {
                                    if let Some(Block::Heading { level, .. }) = st.doc.blocks.get_mut(bi) {
                                        *level = 2;
                                        st.commit_doc_change(false);
                                    }
                                }),
                        )
                        .child(
                            micro_pill("H3", lvl == 3)
                                .key(format!("h3-{bi}"))
                                .on_press(move |st: &mut AppState| {
                                    if let Some(Block::Heading { level, .. }) = st.doc.blocks.get_mut(bi) {
                                        *level = 3;
                                        st.commit_doc_change(false);
                                    }
                                }),
                        ),
                )
                .child(single_input(s, k, format!("b{bi}-text"), "Section heading..."));
            Some(block_card_chrome(bi, b.kind_label(), G.ink, body))
        }
        Block::Paragraph { .. } => {
            let body = multi_input(s, k, format!("b{bi}-text"), "Write paragraph...", 3);
            Some(block_card_chrome(bi, b.kind_label(), G.ink_muted, body))
        }
        Block::Bullets { items } | Block::Numbered { items } => {
            let mut body = col().w_full().gap(5.0);
            for ii in 0..items.len() {
                body = body.child(
                    row()
                        .w_full()
                        .items_center()
                        .gap(6.0)
                        .child(
                            text(if matches!(b, Block::Numbered { .. }) {
                                format!("{}.", ii + 1)
                            } else {
                                "•".into()
                            })
                            .font(TY_SMALL_SEMI)
                            .color(G.blue),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(single_input(s, k, format!("b{bi}-it{ii}"), "List item...")),
                        ),
                );
            }
            body = body.child(
                row().pt(2.0).child(
                    micro_pill("+ Add Item", false)
                        .key(format!("list-add-{bi}"))
                        .on_press(move |st: &mut AppState| st.add_list_item(bi)),
                ),
            );
            Some(block_card_chrome(bi, b.kind_label(), G.blue, body))
        }
        Block::Kpi { items } => {
            let mut body = col().w_full().gap(7.0);
            for (ii, it) in items.iter().enumerate() {
                let (tone_lbl, tone_col, tone_bg) = match it.tone.as_str() {
                    "up" => ("↗ Up", G.success, G.success_tint),
                    "down" => ("↘ Down", G.danger, G.danger_tint),
                    _ => ("• Flat", G.ink_muted, G.glass_subtle),
                };
                body = body.child(
                    col()
                        .w_full()
                        .padding(8.0)
                        .gap(5.0)
                        .radius(9.0)
                        .fill(rgba(248, 250, 252, 0.92))
                        .border(1.0, G.glass_border)
                        .child(
                            row()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap(6.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(single_input(s, k, format!("b{bi}-k{ii}-l"), "Metric label")),
                                )
                                .child(
                                    row()
                                        .key(format!("kpi-tone-{bi}-{ii}"))
                                        .h(24.0)
                                        .px(8.0)
                                        .radius(6.0)
                                        .center()
                                        .fill(tone_bg)
                                        .press_scale(0.96)
                                        .hit()
                                        .on_press(move |st: &mut AppState| st.cycle_kpi_tone(bi, ii))
                                        .child(text(tone_lbl).font(TY_TINY).color(tone_col)),
                                ),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(single_input(s, k, format!("b{bi}-k{ii}-v"), "$2.4M")),
                                )
                                .child(
                                    col()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(single_input(s, k, format!("b{bi}-k{ii}-d"), "+312% YoY")),
                                ),
                        ),
                );
            }
            body = body.child(
                row().pt(2.0).child(
                    micro_pill("+ Add Metric", false)
                        .key(format!("kpi-add-{bi}"))
                        .on_press(move |st: &mut AppState| st.add_kpi_item(bi)),
                ),
            );
            Some(block_card_chrome(bi, b.kind_label(), G.success, body))
        }
        Block::Table { rows, .. } => {
            let mut body = col().w_full().gap(5.0);
            for (ri, r) in rows.iter().enumerate() {
                let mut rrow = row().w_full().gap(4.0);
                for ci in 0..r.len() {
                    rrow = rrow.child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(single_input(
                                s,
                                k,
                                format!("b{bi}-t{ri}-{ci}"),
                                if ri == 0 { "Header" } else { "Value" },
                            )),
                    );
                }
                body = body.child(rrow);
            }
            body = body.child(
                row()
                    .pt(2.0)
                    .gap(6.0)
                    .child(
                        micro_pill("+ Row", false)
                            .key(format!("tbl-row-{bi}"))
                            .on_press(move |st: &mut AppState| st.add_table_row(bi)),
                    )
                    .child(
                        micro_pill("+ Column", false)
                            .key(format!("tbl-col-{bi}"))
                            .on_press(move |st: &mut AppState| st.add_table_col(bi)),
                    ),
            );
            Some(block_card_chrome(bi, b.kind_label(), G.blue, body))
        }
        Block::Chart { bars, .. } => {
            let mut body = col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(field_label("CHART TITLE"))
                                .child(single_input(s, k, format!("b{bi}-ctitle"), "Chart title")),
                        )
                        .child(
                            col()
                                .w(72.0)
                                .gap(3.0)
                                .child(field_label("UNIT"))
                                .child(single_input(s, k, format!("b{bi}-cunit"), "k")),
                        ),
                );
            for ii in 0..bars.len() {
                body = body.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(single_input(s, k, format!("b{bi}-c{ii}-l"), "Label")),
                        )
                        .child(
                            col()
                                .w(96.0)
                                .child(single_input(s, k, format!("b{bi}-c{ii}-v"), "Value")),
                        ),
                );
            }
            body = body.child(
                row().pt(2.0).child(
                    micro_pill("+ Add Bar", false)
                        .key(format!("chart-add-{bi}"))
                        .on_press(move |st: &mut AppState| st.add_chart_bar(bi)),
                ),
            );
            Some(block_card_chrome(bi, b.kind_label(), G.blue, body))
        }
        Block::Callout { kind, .. } => {
            let cur_kind = kind.clone();
            let mut tones = row().gap(4.0);
            for (k_id, lbl) in [("info", "Info"), ("success", "Success"), ("warn", "Warn"), ("danger", "Alert")] {
                let active = cur_kind.eq_ignore_ascii_case(k_id);
                tones = tones.child(
                    micro_pill(lbl, active)
                        .key(format!("cal-{bi}-{k_id}"))
                        .on_press(move |st: &mut AppState| {
                            if let Some(Block::Callout { kind, .. }) = st.doc.blocks.get_mut(bi) {
                                *kind = k_id.to_string();
                                st.commit_doc_change(false);
                            }
                        }),
                );
            }
            let body = col()
                .w_full()
                .gap(6.0)
                .child(tones)
                .child(single_input(s, k, format!("b{bi}-ct"), "Callout title"))
                .child(multi_input(s, k, format!("b{bi}-cx"), "Callout message...", 3));
            Some(block_card_chrome(bi, b.kind_label(), G.warn, body))
        }
        Block::Invoice { currency, .. } => {
            let cur = currency.clone();
            let curr_row = row()
                .w_full()
                .gap(4.0)
                .child(
                    micro_pill("$ USD", cur.contains('$'))
                        .key(format!("cur-usd-{bi}"))
                        .on_press(|st: &mut AppState| st.switch_currency("$", "USD")),
                )
                .child(
                    micro_pill("₹ INR", cur.contains('₹') || cur.contains("Rs"))
                        .key(format!("cur-inr-{bi}"))
                        .on_press(|st: &mut AppState| st.switch_currency("₹", "INR")),
                )
                .child(
                    micro_pill("€ EUR", cur.contains('€') || cur.contains("EUR"))
                        .key(format!("cur-eur-{bi}"))
                        .on_press(|st: &mut AppState| st.switch_currency("€", "EUR")),
                )
                .child(
                    micro_pill("£ GBP", cur.contains('£') || cur.contains("GBP"))
                        .key(format!("cur-gbp-{bi}"))
                        .on_press(|st: &mut AppState| st.switch_currency("£", "GBP")),
                );

            let body = col()
                .w_full()
                .gap(6.0)
                .child(field_label("1-CLICK CURRENCY"))
                .child(curr_row)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(field_label("INVOICE #"))
                                .child(single_input(s, k, format!("b{bi}-num"), "INV-2026-042")),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(field_label("TERMS"))
                                .child(single_input(s, k, format!("b{bi}-trm"), "Net 30")),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(field_label("ISSUED"))
                                .child(single_input(s, k, format!("b{bi}-iss"), "Dec 19, 2026")),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(field_label("DUE DATE"))
                                .child(single_input(s, k, format!("b{bi}-due"), "Jan 18, 2027")),
                        ),
                )
                .child(field_label("FROM (SENDER)"))
                .child(multi_input(s, k, format!("b{bi}-frm"), "Company | Address | Email", 2))
                .child(field_label("BILL TO (CLIENT)"))
                .child(multi_input(s, k, format!("b{bi}-to"), "Client | Address | Email", 2));
            Some(block_card_chrome(bi, b.kind_label(), G.success, body))
        }
        Block::Totals { rows } => {
            let mut body = col().w_full().gap(5.0);
            for ri in 0..rows.len() {
                body = body.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(single_input(s, k, format!("b{bi}-r{ri}-l"), "Subtotal")),
                        )
                        .child(
                            col()
                                .w(116.0)
                                .child(single_input(s, k, format!("b{bi}-r{ri}-a"), "$0.00")),
                        ),
                );
            }
            body = body.child(
                row()
                    .pt(3.0)
                    .gap(6.0)
                    .child(
                        micro_pill("Auto-Sum Table", true)
                            .key(format!("tot-sum-{bi}"))
                            .on_press(move |st: &mut AppState| st.auto_sum_block(bi)),
                    )
                    .child(
                        micro_pill("+ Row", false)
                            .key(format!("tot-add-{bi}"))
                            .on_press(move |st: &mut AppState| st.add_total_row(bi)),
                    ),
            );
            Some(block_card_chrome(bi, b.kind_label(), G.success, body))
        }
        Block::Columns { .. } => {
            let body = col()
                .w_full()
                .gap(6.0)
                .child(field_label("LEFT COLUMN"))
                .child(multi_input(s, k, format!("b{bi}-left"), "Left content...", 4))
                .child(field_label("RIGHT COLUMN"))
                .child(multi_input(s, k, format!("b{bi}-right"), "Right content...", 4));
            Some(block_card_chrome(bi, b.kind_label(), G.blue, body))
        }
        Block::Code { .. } => {
            let body = col()
                .w_full()
                .gap(6.0)
                .child(field_label("LANGUAGE"))
                .child(single_input(s, k, format!("b{bi}-lang"), "bash"))
                .child(field_label("SOURCE"))
                .child(multi_input(s, k, format!("b{bi}-code"), "Code snippet...", 4));
            Some(block_card_chrome(bi, b.kind_label(), G.ink_secondary, body))
        }
        Block::Raw { .. } => {
            let body = multi_input(s, k, format!("b{bi}-raw"), "Raw .rdoc markup...", 3);
            Some(block_card_chrome(bi, b.kind_label(), G.ink_muted, body))
        }
    }
}

pub fn inspector_panel(s: &AppState, k: &Kit) -> El {
    let header = match s.editor_mode {
        EditorMode::Visual => {
            let scope_toggle = row()
                .padding(2.0)
                .radius(8.0)
                .fill(G.glass_subtle)
                .gap(2.0)
                .child(
                    row()
                        .key("scope-page")
                        .h(22.0)
                        .px(9.0)
                        .radius(6.0)
                        .center()
                        .fill(if s.inspector_scope == InspectorScope::ThisPage {
                            rune::Color::WHITE
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hit()
                        .on_press(|st: &mut AppState| st.inspector_scope = InspectorScope::ThisPage)
                        .child(
                            text(format!("Page {}", s.active_page + 1))
                                .font(TY_SMALL_SEMI)
                                .color(if s.inspector_scope == InspectorScope::ThisPage {
                                    G.ink
                                } else {
                                    G.ink_muted
                                }),
                        ),
                )
                .child(
                    row()
                        .key("scope-all")
                        .h(22.0)
                        .px(9.0)
                        .radius(6.0)
                        .center()
                        .fill(if s.inspector_scope == InspectorScope::All {
                            rune::Color::WHITE
                        } else {
                            rune::Color::TRANSPARENT
                        })
                        .hit()
                        .on_press(|st: &mut AppState| st.inspector_scope = InspectorScope::All)
                        .child(
                            text("All")
                                .font(TY_SMALL_SEMI)
                                .color(if s.inspector_scope == InspectorScope::All {
                                    G.ink
                                } else {
                                    G.ink_muted
                                }),
                        ),
                );

            let add_btn = row()
                .key("btn-add-block")
                .h(26.0)
                .px(10.0)
                .radius(8.0)
                .center()
                .gap(4.0)
                .fill(G.blue_tint)
                .border(1.0, G.blue_border)
                .hover(rgba(37, 99, 235, 0.16))
                .press_scale(0.97)
                .hit()
                .role("button")
                .label("Add block")
                .on_press(|st: &mut AppState| st.toggle_popover(ActivePopover::AddBlock))
                .child(icon(&IC_PLUS, 12.0).color(G.blue))
                .child(text("Add Block").font(TY_SMALL_SEMI).color(G.blue));

            row()
                .w_full()
                .px(12.0)
                .py(10.0)
                .items_center()
                .justify_between()
                .border_sides([0.0, 0.0, 1.0, 0.0], G.glass_border)
                .child(scope_toggle)
                .child(add_btn)
        }
        EditorMode::Code => row()
            .w_full()
            .px(14.0)
            .py(10.0)
            .items_center()
            .justify_between()
            .border_sides([0.0, 0.0, 1.0, 0.0], G.glass_border)
            .child(
                row()
                    .items_center()
                    .gap(6.0)
                    .child(text(".rdoc Markup").font(TY_UI_SEMI).color(G.ink))
                    .child(
                        text(format!("{} lines", s.code_edit.text.lines().count()))
                            .font(TY_SMALL)
                            .color(G.ink_muted),
                    ),
            )
            .child(
                text("Live · 0ms sync")
                    .font(TY_TINY)
                    .color(G.blue),
            ),
    };

    let body = match s.editor_mode {
        EditorMode::Visual => {
            let page_map = s.doc.block_page_map();
            let mut list = col().w_full().padding(10.0).gap(9.0);
            let mut shown = 0usize;
            for bi in 0..s.doc.blocks.len() {
                if s.inspector_scope == InspectorScope::ThisPage && page_map[bi] != s.active_page {
                    continue;
                }
                if let Some(card) = render_block_card(s, k, bi) {
                    list = list.child(card);
                    shown += 1;
                }
            }
            if shown == 0 {
                list = list.child(
                    col()
                        .w_full()
                        .padding(20.0)
                        .center()
                        .gap(6.0)
                        .radius(12.0)
                        .fill(G.glass_card)
                        .border(1.0, G.glass_border)
                        .child(text("Blank page").font(TY_UI_SEMI).color(G.ink))
                        .child(
                            text("Press + Add Block or type / to insert a cover, KPI grid, table, or chart.")
                                .font(TY_BODY)
                                .color(G.ink_muted)
                                .wrap(),
                        ),
                );
            }
            col()
                .key("inspector-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(list)
        }
        EditorMode::Code => col()
            .key("code-editor-wrap")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(10.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(
                TextArea::new(&s.code_edit)
                    .placeholder("Write .rdoc markup...")
                    .width(None)
                    .auto_grow(24, 160)
                    .return_inserts_newline(true)
                    .on_edit(|st: &mut AppState| &mut st.code_edit)
                    .on_change(|st: &mut AppState, _| st.sync_from_code_edit())
                    .build(k)
                    .key("code-textarea"),
            ),
    };

    col()
        .key("inspector-shell")
        .w(372.0)
        .h_full()
        .min_h(0.0)
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(G.glass_surface)
        .border(1.0, G.glass_border)
        .backdrop_blur(20.0)
        .system_material(SystemMaterial::Sidebar)
        .shadow(10.0, 28.0, rgba(15, 23, 42, 0.08))
        .motion(SPRING_SNAPPY)
        .child(header)
        .child(body)
}
