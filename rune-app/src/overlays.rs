//! Floating Liquid Glass popovers (MCP & AI Agents, Style, Security, Export, Saved, SlashMenu)
//! and modals (14-Template Visual Gallery, ⌘K Command Palette, Fullscreen Present, Benchmarks & Proofs).
//! Adapts seamlessly between Light Table and Obsidian Dark Glass modes.

use rattledoc::templates::TEMPLATES;
use rune::{Align, Color, El, ScrollSpec, Side, SurfaceFit, TextStyle, Tx, col, el, icon, row, text};
use rune_kit::{Kit, TextInput};

use crate::agent_bridge::{claude_code_mcp_command, cursor_mcp_json, AgentProvider};
use crate::desktop::{
    export_bundle_zip_dialog, export_pdf_dialog, export_png_zip_dialog, export_pptx_dialog,
    open_logo_dialog, open_rdoc_dialog, save_rdoc_dialog,
};
use crate::state::{ActiveModal, ActivePopover, AppState, EditorMode, StageMode};
use crate::theme::{
    IC_CHECK, IC_CHEVRON_LEFT, IC_CHEVRON_RIGHT, IC_CLOSE, IC_COPY, IC_FOLDER, IC_LOCK, IC_SEARCH,
    IC_SHIELD, IC_SPARKLE, IC_TRASH, SPRING_SNAPPY, TY_HEADING, TY_MONO, TY_MONO_TINY, TY_SMALL,
    TY_SMALL_SEMI, TY_TINY, TY_TITLE, TY_UI_SEMI, glass_panel_for, palette, rgb, rgba,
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

fn menu_row(key: &str, title: &str, subtitle: &str, shortcut: &str, active: bool, dark: bool) -> El {
    let p = palette(dark);
    row()
        .key(key.to_string())
        .w_full()
        .px(10.0)
        .py(8.0)
        .radius(9.0)
        .items_center()
        .justify_between()
        .gap(8.0)
        .fill(if active { p.blue_tint } else { Color::TRANSPARENT })
        .hover(p.glass_subtle)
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
                        .color(if active { p.blue } else { p.ink })
                        .truncate(),
                )
                .child(
                    text(subtitle.to_string())
                        .font(TY_SMALL)
                        .color(p.ink_muted)
                        .truncate(),
                ),
        )
        .child(if active {
            icon(&IC_CHECK, 14.0).color(p.blue)
        } else if !shortcut.is_empty() {
            row()
                .px(6.0)
                .py(2.0)
                .radius(5.0)
                .fill(p.glass_subtle)
                .child(text(shortcut.to_string()).font(TY_TINY).color(p.ink_muted))
        } else {
            el()
        })
}

fn choice_chip(key: &str, label: &str, active: bool, dark: bool) -> El {
    let p = palette(dark);
    row()
        .key(key.to_string())
        .h(26.0)
        .px(10.0)
        .radius(7.0)
        .center()
        .fill(if active { p.blue_tint } else { p.glass_subtle })
        .border(1.0, if active { p.blue_border } else { p.glass_border })
        .hover(p.blue_tint)
        .press_scale(0.97)
        .hit()
        .child(
            text(label.to_string())
                .font(TY_SMALL_SEMI)
                .color(if active { p.blue } else { p.ink_secondary }),
        )
}

pub fn active_popover_layer(s: &AppState, k: &Kit) -> Option<El> {
    let dark = s.dark_mode;
    let p = palette(dark);
    let pop = s.popover?;

    let card = match pop {
        ActivePopover::Agents => {
            let providers = [
                AgentProvider::Anthropic,
                AgentProvider::OpenAI,
                AgentProvider::Gemini,
                AgentProvider::Ollama,
            ];
            let mut prov_row = row().w_full().gap(5.0);
            for prov in providers {
                let active = s.agent_provider == prov;
                prov_row = prov_row.child(
                    choice_chip(&format!("ag-prov-{}", prov.label()), prov.label(), active, dark)
                        .grow(1.0)
                        .on_press(move |st: &mut AppState| st.set_agent_provider(prov)),
                );
            }

            let key_section = if s.agent_provider == AgentProvider::Ollama {
                row()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(8.0)
                    .fill(p.success_tint)
                    .border(1.0, rgba(22, 163, 74, 0.25))
                    .child(
                        text("Local Ollama at 127.0.0.1:11434 — zero API key required.")
                            .font(TY_SMALL)
                            .color(p.success),
                    )
            } else {
                let env_hint = s.agent_provider.env_key_name().unwrap_or("API_KEY");
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(format!("API KEY (OR SET {env_hint})"))
                            .font(TY_TINY)
                            .color(p.ink_muted),
                    )
                    .child(
                        TextInput::new(&s.agent_key_edit)
                            .placeholder("Paste key or leave blank to use environment variable…")
                            .width(None)
                            .on_edit(|st: &mut AppState| &mut st.agent_key_edit)
                            .build(k)
                            .key("in-agent-key"),
                    )
            };

            let mcp_cmd_display = "claude mcp add rattledoc -- rattledoc mcp";

            glass_panel_for(
                col()
                    .key("pop-agents")
                    .anchored_fit("btn-agents", Side::Bottom, Align::End, 8.0)
                    .w(410.0)
                    .padding(14.0)
                    .gap(11.0)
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
                                    .gap(6.0)
                                    .child(icon(&IC_SPARKLE, 15.0).color(p.blue))
                                    .child(text("MCP & AI Agents").font(TY_TITLE).color(p.ink)),
                            )
                            .child(
                                row()
                                    .key("btn-toggle-mcp-sync")
                                    .px(8.0)
                                    .py(3.0)
                                    .radius(6.0)
                                    .items_center()
                                    .gap(5.0)
                                    .fill(if s.live_mcp_watch { p.success_tint } else { p.glass_subtle })
                                    .border(1.0, if s.live_mcp_watch { rgba(22, 163, 74, 0.28) } else { p.glass_border })
                                    .press_scale(0.96)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.toggle_live_mcp_watch())
                                    .child(
                                        el().size(5.5, 5.5)
                                            .radius(3.0)
                                            .fill(if s.live_mcp_watch { p.success } else { p.ink_faint }),
                                    )
                                    .child(
                                        text(if s.live_mcp_watch { "Live Sync ON" } else { "Live Sync OFF" })
                                            .font(TY_TINY)
                                            .color(if s.live_mcp_watch { p.success } else { p.ink_muted }),
                                    ),
                            ),
                    )
                    // Section 1: External MCP Agents (Claude Code, Cursor, Claude Desktop)
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(
                                text("CONNECT EXTERNAL MCP AGENTS (10 TOOLS · ZERO-CHROME)")
                                    .font(TY_TINY)
                                    .color(p.ink_muted),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .px(10.0)
                                    .py(8.0)
                                    .radius(9.0)
                                    .items_center()
                                    .justify_between()
                                    .gap(8.0)
                                    .fill(rgb(13, 17, 25))
                                    .border(1.0, rgba(255, 255, 255, 0.08))
                                    .child(
                                        text(mcp_cmd_display)
                                            .font(TY_MONO_TINY)
                                            .color(rgb(203, 213, 225))
                                            .truncate(),
                                    )
                                    .child(
                                        row()
                                            .key("copy-claude-mcp")
                                            .h(24.0)
                                            .px(8.0)
                                            .radius(6.0)
                                            .center()
                                            .gap(4.0)
                                            .fill(rgba(59, 130, 246, 0.24))
                                            .hover(rgba(59, 130, 246, 0.38))
                                            .press_scale(0.95)
                                            .hit()
                                            .on_press(|st: &mut AppState, tx: &mut Tx| {
                                                tx.copy(&claude_code_mcp_command());
                                                st.push_toast(
                                                    "Copied Claude Code MCP command",
                                                    Some("Run in terminal to connect RattleDoc MCP".into()),
                                                    None,
                                                );
                                            })
                                            .child(icon(&IC_COPY, 11.0).color(rgb(147, 197, 253)))
                                            .child(text("Copy").font(TY_TINY).color(rgb(219, 234, 254))),
                                    ),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        row()
                                            .key("copy-cursor-mcp-json")
                                            .grow(1.0)
                                            .h(28.0)
                                            .px(9.0)
                                            .radius(8.0)
                                            .center()
                                            .gap(5.0)
                                            .fill(p.glass_subtle)
                                            .border(1.0, p.glass_border)
                                            .hover(p.blue_tint)
                                            .press_scale(0.97)
                                            .hit()
                                            .on_press(|st: &mut AppState, tx: &mut Tx| {
                                                tx.copy(&cursor_mcp_json());
                                                st.push_toast(
                                                    "Copied mcp.json",
                                                    Some("Paste into Cursor, Claude Desktop, or Windsurf".into()),
                                                    None,
                                                );
                                            })
                                            .child(icon(&IC_COPY, 12.0).color(p.blue))
                                            .child(text("Copy Cursor / Desktop mcp.json").font(TY_SMALL_SEMI).color(p.ink)),
                                    ),
                            )
                            .child(
                                text("Agents calling open_in_studio stream live into this window (~/.rattledoc/live-studio.rdoc).")
                                    .font(TY_TINY)
                                    .color(p.ink_muted)
                                    .wrap(),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(p.glass_border))
                    // Section 2: Built-in AI Document Writer
                    .child(
                        col()
                            .w_full()
                            .gap(7.0)
                            .child(text("BUILT-IN AI DOCUMENT WRITER").font(TY_TINY).color(p.ink_muted))
                            .child(prov_row)
                            .child(
                                col()
                                    .w_full()
                                    .gap(4.0)
                                    .child(text("MODEL").font(TY_TINY).color(p.ink_muted))
                                    .child(
                                        TextInput::new(&s.agent_model_edit)
                                            .placeholder("claude-sonnet-4-20250514")
                                            .width(None)
                                            .on_edit(|st: &mut AppState| &mut st.agent_model_edit)
                                            .build(k)
                                            .key("in-agent-model"),
                                    ),
                            )
                            .child(key_section)
                            .child(
                                col()
                                    .w_full()
                                    .gap(5.0)
                                    .pt(2.0)
                                    .child(text("1-CLICK AI STARTERS").font(TY_TINY).color(p.ink_muted))
                                    .child(
                                        row()
                                            .w_full()
                                            .gap(5.0)
                                            .child(
                                                choice_chip("ag-preset-rfc", "Architecture RFC", false, dark)
                                                    .grow(1.0)
                                                    .on_press(|st: &mut AppState| {
                                                        st.run_agent_preset("Write a 3-page distributed systems Architecture RFC with KPI cards, math latency bounds, and Rust code blocks.");
                                                    }),
                                            )
                                            .child(
                                                choice_chip("ag-preset-memo", "Investor Memo", false, dark)
                                                    .grow(1.0)
                                                    .on_press(|st: &mut AppState| {
                                                        st.run_agent_preset("Write a crisp 3-page Series A Investor Memo with cover page, KPI metrics, ARR bar chart, and market table.");
                                                    }),
                                            )
                                            .child(
                                                choice_chip("ag-preset-spec", "API Spec", false, dark)
                                                    .grow(1.0)
                                                    .on_press(|st: &mut AppState| {
                                                        st.run_agent_preset("Write a clean REST API specification with authentication callout, endpoint table, and curl/JSON examples.");
                                                    }),
                                            ),
                                    ),
                            ),
                    ),
                15.0,
                dark,
            )
        }
        ActivePopover::Security => {
            let toggle_row = |key: &str, title: &str, subtitle: &str, on: bool| {
                row()
                    .key(key.to_string())
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(10.0)
                    .items_center()
                    .justify_between()
                    .gap(8.0)
                    .fill(if on { p.blue_tint } else { p.glass_subtle })
                    .border(1.0, if on { p.blue_border } else { p.glass_border })
                    .hover(p.blue_tint)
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
                                    .color(if on { p.blue } else { p.ink }),
                            )
                            .child(text(subtitle.to_string()).font(TY_SMALL).color(p.ink_muted)),
                    )
                    .child(
                        row()
                            .px(7.0)
                            .py(2.5)
                            .radius(6.0)
                            .fill(if on { p.blue } else { p.glass_subtle })
                            .child(
                                text(if on { "ON" } else { "OFF" })
                                    .font(TY_TINY)
                                    .color(if on { Color::WHITE } else { p.ink_muted }),
                            ),
                    )
            };

            let enc_active = s.brand.encrypt.is_some();
            glass_panel_for(
                col()
                    .key("pop-security")
                    .anchored_fit("btn-security", Side::Bottom, Align::End, 8.0)
                    .w(328.0)
                    .padding(12.0)
                    .gap(9.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .px(2.0)
                            .items_center()
                            .justify_between()
                            .child(
                                row()
                                    .items_center()
                                    .gap(6.0)
                                    .child(icon(&IC_LOCK, 14.0).color(p.blue))
                                    .child(text("Security & Archival").font(TY_TITLE).color(p.ink)),
                            )
                            .child(
                                text(if enc_active { "AES-128 Armed" } else { "Open PDF" })
                                    .font(TY_TINY)
                                    .color(if enc_active { p.blue } else { p.ink_muted }),
                            ),
                    )
                    .child(
                        toggle_row(
                            "sec-pdfa3",
                            "PDF/A-3b Archival Compliance",
                            "Embeds sRGB ICC profile & XMP archival metadata",
                            s.brand.pdfa3,
                        )
                        .on_press(|st: &mut AppState| st.toggle_pdfa3()),
                    )
                    .child(
                        toggle_row(
                            "sec-toc",
                            "Auto Table of Contents (--toc)",
                            "2-pass exact page numbers + PDF /Outlines sidebar",
                            s.auto_toc,
                        )
                        .on_press(|st: &mut AppState| st.toggle_auto_toc()),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .pt(2.0)
                            .child(text("AES-128 PDF PASSWORD (OPTIONAL)").font(TY_TINY).color(p.ink_muted))
                            .child(
                                TextInput::new(&s.password_edit)
                                    .placeholder("Leave blank for unencrypted PDF…")
                                    .width(None)
                                    .on_edit(|st: &mut AppState| &mut st.password_edit)
                                    .on_change(|st: &mut AppState, _| st.sync_password_edit())
                                    .build(k)
                                    .key("in-pdf-password"),
                            ),
                    ),
                14.0,
                dark,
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
                .unwrap_or("a4");
            let cur_mode = s.doc.fm.get("mode").map(|v| v.as_str()).unwrap_or("report");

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
                        .fill(if active { p.blue_tint } else { p.glass_subtle })
                        .border(1.0, if active { p.blue_border } else { p.glass_border })
                        .press_scale(0.96)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_theme(tid))
                        .child(el().size(9.0, 9.0).radius(4.5).fill(sw))
                        .child(text(lbl).font(TY_TINY).color(if active { p.blue } else { p.ink })),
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
                        .border(if active { 2.5 } else { 1.0 }, if active { Color::WHITE } else { p.glass_border })
                        .press_scale(0.92)
                        .hit()
                        .on_press(move |st: &mut AppState| st.set_accent_color(hex)),
                );
            }

            let logo_label = s
                .logo_name
                .as_deref()
                .map(|n| format!("Logo: {n}"))
                .unwrap_or_else(|| "Upload Company Logo (JPEG / PNG)…".to_string());

            glass_panel_for(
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
                            .child(text("Style & Brand Kit").font(TY_TITLE).color(p.ink))
                            .child(
                                row()
                                    .key("btn-reset-brand")
                                    .px(7.0)
                                    .py(3.0)
                                    .radius(6.0)
                                    .hover(p.glass_subtle)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.reset_brand_colors())
                                    .child(text("Reset").font(TY_TINY).color(p.ink_muted)),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("DOCUMENT THEME").font(TY_TINY).color(p.ink_muted))
                            .child(theme_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("PAGE SIZE").font(TY_TINY).color(p.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("pg-16x9", "16:9 Slide", cur_page.eq_ignore_ascii_case("16x9"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("16x9")),
                                    )
                                    .child(
                                        choice_chip("pg-a4", "A4 Portrait", cur_page.eq_ignore_ascii_case("a4"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("a4")),
                                    )
                                    .child(
                                        choice_chip("pg-letter", "US Letter", cur_page.eq_ignore_ascii_case("letter"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_page_preset("letter")),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("LAYOUT MODE").font(TY_TINY).color(p.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .gap(6.0)
                                    .child(
                                        choice_chip("md-deck", "Deck", cur_mode.eq_ignore_ascii_case("deck"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("deck")),
                                    )
                                    .child(
                                        choice_chip("md-report", "Report", cur_mode.eq_ignore_ascii_case("report"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("report")),
                                    )
                                    .child(
                                        choice_chip("md-invoice", "Invoice", cur_mode.eq_ignore_ascii_case("invoice"), dark)
                                            .grow(1.0)
                                            .on_press(|st: &mut AppState| st.set_doc_mode("invoice")),
                                    ),
                            ),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(5.0)
                            .child(text("BRAND ACCENT OVERRIDE").font(TY_TINY).color(p.ink_muted))
                            .child(accent_row),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(text("PAGE FOOTER").font(TY_TINY).color(p.ink_muted))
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
                            .fill(p.glass_subtle)
                            .border(1.0, p.glass_border)
                            .hover(p.blue_tint)
                            .press_scale(0.98)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_logo_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(p.blue))
                            .child(text(logo_label).font(TY_SMALL_SEMI).color(p.ink)),
                    ),
                14.0,
                dark,
            )
        }
        ActivePopover::Export => glass_panel_for(
            col()
                .key("pop-export")
                .anchored_fit("btn-export", Side::Bottom, Align::End, 8.0)
                .w(290.0)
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
                        .child(text("Export Document").font(TY_TITLE).color(p.ink))
                        .child(
                            text(format!("{:.1} ms", s.pdf_ms))
                                .font(TY_MONO_TINY)
                                .color(p.blue),
                        ),
                )
                .child(
                    menu_row(
                        "exp-pdf",
                        "Export Vector PDF",
                        if s.brand.encrypt.is_some() {
                            "AES-128 Encrypted PDF 1.7 · Bookmarks"
                        } else if s.brand.pdfa3 {
                            "PDF/A-3b Archival · HarfBuzz + Vector Math"
                        } else {
                            "Print-ready PDF · Bookmarks & Vector Math"
                        },
                        "⌘E",
                        false,
                        dark,
                    )
                    .on_press(|st: &mut AppState, tx: &mut Tx| export_pdf_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-pptx", "Export PowerPoint (.pptx)", "Native OOXML slide deck", "", false, dark)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_pptx_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-bundle", "Export PDF + PNG Bundle", "ZIP with PDF, Retina PNGs & source", "⇧⌘E", false, dark)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_bundle_zip_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-png", "Export PNG Pages (.zip)", "Retina Inter 4.1 compressed PNGs", "", false, dark)
                        .on_press(|st: &mut AppState, tx: &mut Tx| export_png_zip_dialog(st, tx)),
                )
                .child(el().w_full().h(1.0).my(2.0).fill(p.glass_border))
                .child(
                    menu_row("exp-rdoc", "Save Source File…", "Portable plain-text Markdown / .rdoc", "", false, dark)
                        .on_press(|st: &mut AppState, tx: &mut Tx| save_rdoc_dialog(st, tx)),
                )
                .child(
                    menu_row("exp-copy", "Copy Source to Clipboard", "Copy current document text", "", false, dark)
                        .on_press(|st: &mut AppState, tx: &mut Tx| {
                            tx.copy(&st.code_edit.text);
                            st.popover = None;
                            st.push_toast("Copied source to clipboard", None, None);
                        }),
                ),
            14.0,
            dark,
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
                        .fill(p.glass_subtle)
                        .child(text("No saved documents yet").font(TY_UI_SEMI).color(p.ink))
                        .child(
                            text("Press ⌘S to keep documents in ~/.rattledoc/library.")
                                .font(TY_SMALL)
                                .color(p.ink_muted)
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
                            .hover(p.glass_subtle)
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
                                    .child(text(d.title.clone()).font(TY_UI_SEMI).color(p.ink).truncate())
                                    .child(text(format!("{} pages", d.pages)).font(TY_TINY).color(p.ink_muted)),
                            )
                            .child(
                                row()
                                    .key(format!("saved-del-{i}"))
                                    .size(22.0, 22.0)
                                    .radius(6.0)
                                    .center()
                                    .hover(p.danger_tint)
                                    .hit()
                                    .on_press(move |st: &mut AppState| {
                                        if let Some(pos) = st.saved_docs.iter().position(|x| x.id == doc_id) {
                                            if let Some(path) = st.saved_docs[pos].path.clone() {
                                                let _ = std::fs::remove_file(path);
                                            }
                                            st.saved_docs.remove(pos);
                                        }
                                    })
                                    .child(icon(&IC_TRASH, 12.0).color(p.ink_muted)),
                            ),
                    );
                }
            }

            glass_panel_for(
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
                            .child(text("Library & Files").font(TY_TITLE).color(p.ink))
                            .child(
                                row()
                                    .key("btn-save-now")
                                    .h(24.0)
                                    .px(9.0)
                                    .radius(7.0)
                                    .center()
                                    .fill(p.blue)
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
                            .fill(p.glass_subtle)
                            .hover(p.blue_tint)
                            .hit()
                            .on_press(|_: &mut AppState, tx: &mut Tx| open_rdoc_dialog(tx))
                            .child(icon(&IC_FOLDER, 13.0).color(p.blue))
                            .child(text("Open File from Disk…").font(TY_SMALL_SEMI).color(p.ink)),
                    )
                    .child(list),
                14.0,
                dark,
            )
        }
        ActivePopover::SlashMenu => {
            let items = [
                ("/math", "LaTeX Equation", "2D vector fractions, roots, sums & matrices"),
                ("/code", "Syntax Code Block", "14-language highlighted Rust/Python/TS/SQL"),
                ("/toc", "Auto Table of Contents", "2-pass exact page numbers + clickable links"),
                ("/chart", "Vector Data Chart", "Crisp bar, line, or donut chart"),
                ("/kpi", "KPI Metric Strip", "Executive stat cards with trend badges"),
                ("/table", "Styled Data Table", "Aligned columns with repeating headers"),
                ("/callout", "Callout Box", "Info, tip, or warning highlight box"),
                ("/qr", "Vector QR Code", "Scannable high-DPI QR badge"),
                ("/signature", "Signature Block", "Dual signatory lines for contracts & certs"),
                ("/page", "New Page / Slide", "Append a clean page break (===)"),
            ];
            let mut list = col().w_full().gap(2.0);
            for (cmd, title, desc) in items {
                list = list.child(
                    menu_row(&format!("slash-{cmd}"), title, desc, cmd, false, dark)
                        .on_press(move |st: &mut AppState| st.insert_slash_snippet(cmd)),
                );
            }
            glass_panel_for(
                col()
                    .key("pop-slash-menu")
                    .anchored_fit("bottom-composer-bar", Side::Top, Align::Center, 10.0)
                    .w(420.0)
                    .h(390.0)
                    .padding(10.0)
                    .gap(6.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .px(8.0)
                            .py(2.0)
                            .items_center()
                            .justify_between()
                            .child(text("Insert Block").font(TY_TITLE).color(p.ink))
                            .child(text("Type / in composer").font(TY_MONO_TINY).color(p.ink_muted)),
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
                dark,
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
    PaletteCommand { id: "agents", title: "MCP & AI Agents Setup", subtitle: "Connect Claude Code / Cursor MCP or built-in AI writer", shortcut: "" },
    PaletteCommand { id: "toggle-theme", title: "Toggle Light Table / Obsidian Dark Glass", subtitle: "Switch studio appearance instantly", shortcut: "⇧⌘D" },
    PaletteCommand { id: "templates", title: "Open 14-Template Visual Gallery", subtitle: "Papers, whitepapers, NDAs, pitch decks, certificates & invoices", shortcut: "" },
    PaletteCommand { id: "exp-pdf", title: "Export Vector PDF", subtitle: "Save print-ready PDF (~3.4 ms)", shortcut: "⌘E" },
    PaletteCommand { id: "exp-pptx", title: "Export PowerPoint (.pptx)", subtitle: "Native OOXML slide deck", shortcut: "" },
    PaletteCommand { id: "exp-zip", title: "Export PDF + PNG Slide Bundle (.zip)", subtitle: "Full archive with PDF, PNGs, and source", shortcut: "⇧⌘E" },
    PaletteCommand { id: "tpl-paper", title: "Template: Academic Research Paper", subtitle: "LaTeX math, syntax-highlighted code & benchmarks", shortcut: "" },
    PaletteCommand { id: "tpl-whitepaper", title: "Template: Technical Whitepaper", subtitle: "Multi-page executive systems architecture whitepaper", shortcut: "" },
    PaletteCommand { id: "tpl-pitch", title: "Template: Series A Pitch Deck", subtitle: "16:9 investor deck", shortcut: "" },
    PaletteCommand { id: "tpl-invoice", title: "Template: Client Invoice", subtitle: "A4 invoice with line items & totals", shortcut: "" },
    PaletteCommand { id: "cur-usd", title: "Switch Document Currency → $ USD", subtitle: "Format monetary amounts in US Dollars", shortcut: "" },
    PaletteCommand { id: "cur-eur", title: "Switch Document Currency → € EUR", subtitle: "Format monetary amounts in Euros", shortcut: "" },
    PaletteCommand { id: "add-slide", title: "Add New Page / Slide", subtitle: "Append a new sheet to the spread", shortcut: "" },
    PaletteCommand { id: "mode-code", title: "Toggle Floating Source Drawer", subtitle: "Edit Markdown, HTML+CSS, or .rdoc live", shortcut: "⌘\\" },
    PaletteCommand { id: "stage-grid", title: "Switch Light Table Spread / Focus View", subtitle: "Inspect all sheets side-by-side or single page", shortcut: "" },
    PaletteCommand { id: "present", title: "Present Fullscreen Deck", subtitle: "Clean distraction-free presentation mode", shortcut: "" },
    PaletteCommand { id: "proofs", title: "View Benchmarks & Formal Proofs", subtitle: "177x faster than Chrome · 86 verified theorems", shortcut: "" },
];

fn run_palette_cmd(s: &mut AppState, tx: &mut Tx, id: &str) {
    s.modal = None;
    match id {
        "agents" => s.popover = Some(ActivePopover::Agents),
        "toggle-theme" => s.toggle_dark_mode(),
        "templates" => s.modal = Some(ActiveModal::Templates),
        "exp-pdf" => export_pdf_dialog(s, tx),
        "exp-pptx" => export_pptx_dialog(s, tx),
        "exp-zip" => export_bundle_zip_dialog(s, tx),
        "tpl-paper" => s.load_template("academic-paper"),
        "tpl-whitepaper" => s.load_template("technical-whitepaper"),
        "tpl-pitch" => s.load_template("pitch-deck"),
        "tpl-invoice" => s.load_template("invoice"),
        "cur-usd" => s.switch_currency("$", "USD"),
        "cur-eur" => s.switch_currency("€", "EUR"),
        "add-slide" => s.add_slide(),
        "mode-code" => {
            s.inspector_open = !s.inspector_open;
            s.set_editor_mode(EditorMode::Code);
        }
        "stage-grid" => {
            s.stage_mode = if s.stage_mode == StageMode::Spread {
                StageMode::Focus
            } else {
                StageMode::Spread
            };
        }
        "present" => s.modal = Some(ActiveModal::Present),
        "proofs" => s.modal = Some(ActiveModal::Proofs),
        _ => {}
    }
}

fn template_category_group(cat: &str) -> &'static str {
    match cat {
        "Research" | "Publication" | "Editorial" => "Publishing",
        "Legal" | "Credential" | "Personal" => "Legal & Docs",
        "Engineering" => "Engineering",
        "Deck" => "Decks",
        _ => "Business",
    }
}

fn template_accent(cat: &str) -> Color {
    match cat {
        "Research" | "Publication" => rgb(37, 99, 235),
        "Engineering" => rgb(124, 58, 237),
        "Legal" | "Credential" => rgb(15, 118, 110),
        "Deck" => rgb(2, 132, 199),
        "Editorial" => rgb(217, 119, 6),
        _ => rgb(71, 85, 105),
    }
}

pub fn active_modal_layer(s: &AppState, k: &Kit) -> Option<El> {
    let dark = s.dark_mode;
    let p = palette(dark);
    let modal = s.modal?;

    match modal {
        ActiveModal::Templates => {
            let cats = ["All", "Publishing", "Business", "Legal & Docs", "Engineering", "Decks"];
            let mut cat_bar = row().w_full().gap(6.0).items_center();
            for c in cats {
                let active = s.template_category == c;
                cat_bar = cat_bar.child(
                    choice_chip(&format!("tcat-{c}"), c, active, dark).on_press(move |st: &mut AppState| {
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

            let mut grid = col().w_full().gap(10.0);
            for chunk in filtered.chunks(2) {
                let mut r = row().w_full().gap(10.0);
                for t in chunk {
                    let tid = t.id;
                    let active = s.active_template_id == tid;
                    let acc = template_accent(t.category);
                    let card = row()
                        .key(format!("tcard-{tid}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .h(76.0)
                        .padding(12.0)
                        .radius(12.0)
                        .items_center()
                        .gap(12.0)
                        .fill(if active { p.blue_tint } else { p.glass_card })
                        .border(1.0, if active { p.blue_border } else { p.glass_border })
                        .hover(p.blue_tint)
                        .press_scale(0.985)
                        .hit()
                        .on_press(move |st: &mut AppState| st.load_template(tid))
                        .child(el().w(4.0).h(44.0).radius(2.0).fill(acc))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(4.0)
                                .child(
                                    text(t.name)
                                        .font(TY_UI_SEMI)
                                        .color(if active { p.blue } else { p.ink })
                                        .truncate(),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(6.0)
                                        .child(
                                            row()
                                                .px(6.0)
                                                .py(2.0)
                                                .radius(5.0)
                                                .fill(p.glass_subtle)
                                                .child(text(t.category).font(TY_TINY).color(p.ink_secondary)),
                                        )
                                        .child(text(t.badge).font(TY_TINY).color(p.ink_muted)),
                                ),
                        )
                        .child(if active {
                            icon(&IC_CHECK, 14.0).color(p.blue)
                        } else {
                            el()
                        });
                    r = r.child(card);
                }
                if chunk.len() == 1 {
                    r = r.child(el().grow(1.0));
                }
                grid = grid.child(r);
            }

            let panel = glass_panel_for(
                col()
                    .key("modal-templates-gallery")
                    .w(740.0)
                    .h(560.0)
                    .padding(18.0)
                    .gap(14.0)
                    .hit()
                    .on_press(|_: &mut AppState| {})
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                col()
                                    .gap(2.0)
                                    .child(text("Universal Document Templates").font(TY_HEADING).color(p.ink))
                                    .child(
                                        text("14 publication-grade templates — papers, whitepapers, NDAs, decks, certificates, API docs & invoices")
                                            .font(TY_SMALL)
                                            .color(p.ink_muted),
                                    ),
                            )
                            .child(
                                row()
                                    .key("tpl-gallery-close")
                                    .size(28.0, 28.0)
                                    .radius(8.0)
                                    .center()
                                    .hover(p.glass_subtle)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.modal = None)
                                    .child(icon(&IC_CLOSE, 14.0).color(p.ink_secondary)),
                            ),
                    )
                    .child(cat_bar)
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .min_h(0.0)
                            .scroll(ScrollSpec { stick_bottom: false })
                            .child(grid),
                    ),
                18.0,
                dark,
            );

            Some(
                row()
                    .key("modal-templates-backdrop")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .center()
                    .fill(if dark { rgba(0, 0, 0, 0.52) } else { rgba(15, 23, 42, 0.22) })
                    .hit()
                    .on_press(|st: &mut AppState| st.modal = None)
                    .child(panel.motion(SPRING_SNAPPY)),
            )
        }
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
                    menu_row(&format!("cmd-{id}"), cmd.title, cmd.subtitle, cmd.shortcut, false, dark)
                        .on_press(move |st: &mut AppState, tx: &mut Tx| run_palette_cmd(st, tx, id)),
                );
            }

            let panel = glass_panel_for(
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
                            .child(icon(&IC_SEARCH, 15.0).color(p.blue))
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
                                    .fill(p.glass_subtle)
                                    .child(text("ESC").font(TY_TINY).color(p.ink_muted)),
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
                dark,
            );

            Some(
                col()
                    .key("modal-backdrop-palette")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pt(88.0)
                    .items_center()
                    .fill(if dark { rgba(0, 0, 0, 0.52) } else { rgba(15, 23, 42, 0.20) })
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
                    .fill(rgb(11, 14, 20))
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
                    .fill(if highlight { p.blue_tint } else { p.glass_subtle })
                    .border(1.0, if highlight { p.blue_border } else { Color::TRANSPARENT })
                    .child(
                        col()
                            .w(200.0)
                            .child(
                                text(name.to_string())
                                    .font(TY_UI_SEMI)
                                    .color(if highlight { p.blue } else { p.ink }),
                            )
                            .child(text(ram.to_string()).font(TY_TINY).color(p.ink_muted)),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(8.0)
                            .radius(4.0)
                            .fill(p.glass_subtle)
                            .child(
                                el().grow(pct.max(0.03))
                                    .h_full()
                                    .radius(4.0)
                                    .fill(if highlight { p.blue } else { p.ink_faint }),
                            )
                            .child(el().grow((1.0 - pct.max(0.03)).max(0.0)).h_full()),
                    )
                    .child(
                        text(ms.to_string())
                            .font(TY_UI_SEMI)
                            .color(if highlight { p.blue } else { p.ink_secondary }),
                    )
            };

            let panel = glass_panel_for(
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
                                    .child(icon(&IC_SHIELD, 18.0).color(p.blue))
                                    .child(text("Formal Proofs, Benchmarks & Agent CLI").font(TY_HEADING).color(p.ink)),
                            )
                            .child(
                                row()
                                    .key("proofs-close")
                                    .size(28.0, 28.0)
                                    .radius(8.0)
                                    .center()
                                    .hover(p.glass_subtle)
                                    .hit()
                                    .on_press(|st: &mut AppState| st.modal = None)
                                    .child(icon(&IC_CLOSE, 14.0).color(p.ink_muted)),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(10.0)
                            .child(stat_tile("86 Theorems", "0 holes · 0 axioms · AnTT", p.success, dark))
                            .child(stat_tile("177× Faster", "vs Headless Chrome & Playwright", p.blue, dark))
                            .child(stat_tile("100% Native", "Rune GPU + HarfBuzz + Vector Math", p.ink, dark)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("UNIVERSAL DOCUMENT COLD-START BENCHMARK").font(TY_TINY).color(p.ink_muted))
                            .child(bench_row("RattleDoc Native (v2.6)", "~3.4 ms", "4 MB RSS · Zero Browser", 0.04, true))
                            .child(bench_row("Typst (Rust CLI)", "208 ms", "27 MB RSS", 0.18, false))
                            .child(bench_row("WeasyPrint (Python + Cairo)", "412 ms", "145 MB RSS", 0.36, false))
                            .child(bench_row("Playwright / Headless Chrome", "1,494 ms", "380+ MB RSS", 1.0, false)),
                    )
                    .child(
                        col()
                            .w_full()
                            .gap(6.0)
                            .child(text("AI AGENT CLI & MCP SERVER").font(TY_TINY).color(p.ink_muted))
                            .child(
                                row()
                                    .w_full()
                                    .padding(10.0)
                                    .radius(10.0)
                                    .items_center()
                                    .justify_between()
                                    .fill(rgb(13, 17, 25))
                                    .child(
                                        text("rattledoc paper.md paper.pdf --toc   # 3.4 ms · zero Chromium")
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
                                                tx.copy("rattledoc paper.md paper.pdf --toc");
                                                st.push_toast("Copied CLI command", None, None);
                                            })
                                            .child(text("Copy").font(TY_TINY).color(Color::WHITE)),
                                    ),
                            ),
                    ),
                18.0,
                dark,
            );

            Some(
                col()
                    .key("modal-backdrop-proofs")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .center()
                    .fill(if dark { rgba(0, 0, 0, 0.52) } else { rgba(15, 23, 42, 0.22) })
                    .backdrop_blur(4.0)
                    .hit()
                    .on_press(|st: &mut AppState| st.modal = None)
                    .child(panel),
            )
        }
    }
}

fn stat_tile(value: &str, subtitle: &str, color: Color, dark: bool) -> El {
    let p = palette(dark);
    col()
        .grow(1.0)
        .padding(12.0)
        .gap(3.0)
        .radius(12.0)
        .fill(p.glass_card)
        .border(1.0, p.glass_border)
        .child(text(value.to_string()).font(TextStyle::new(16.0, 650.0)).color(color))
        .child(text(subtitle.to_string()).font(TY_TINY).color(p.ink_muted))
}

/// Sonner-style stacked floating toast notifications with 1-click Undo support.
pub fn toast_stack(s: &AppState) -> El {
    let dark = s.dark_mode;
    let p = palette(dark);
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
        let mut toast_row = glass_panel_for(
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
                        .child(text(t.title.clone()).font(TY_UI_SEMI).color(p.ink))
                        .children(
                            t.detail
                                .as_ref()
                                .map(|d| text(d.clone()).font(TY_SMALL).color(p.ink_muted)),
                        ),
                ),
            12.0,
            dark,
        );

        if let Some(snap) = undo_snap {
            toast_row = toast_row.child(
                row()
                    .key(format!("toast-undo-{tid}"))
                    .h(24.0)
                    .px(9.0)
                    .radius(6.0)
                    .center()
                    .fill(p.blue_tint)
                    .border(1.0, p.blue_border)
                    .press_scale(0.95)
                    .hit()
                    .on_press(move |st: &mut AppState| {
                        st.restore_raw(&snap);
                        st.dismiss_toast(tid);
                        st.push_toast("Restored previous state", None, None);
                    })
                    .child(text("Undo").font(TY_TINY).color(p.blue)),
            );
        }

        toast_row = toast_row.child(
            row()
                .key(format!("toast-x-{tid}"))
                .size(20.0, 20.0)
                .radius(6.0)
                .center()
                .hover(p.glass_subtle)
                .hit()
                .on_press(move |st: &mut AppState| st.dismiss_toast(tid))
                .child(icon(&IC_CLOSE, 11.0).color(p.ink_muted)),
        );

        stack = stack.child(toast_row);
    }
    stack
}
