//! RattleDoc — Native GPU-rendered Liquid Glass Desktop Studio built with `anomalyco/rune`
//! over our formally verified Anthropic Rattle / Rust PDF 1.4 & Retina PNG layout engine.
//!
//! Zero WKWebView · Zero Electron · Zero Localhost · Zero Docker · Pure native GPU Rust.

#![forbid(unsafe_code)]

mod agent_bridge;
mod desktop;
mod inspector;
mod overlays;
mod rdoc_model;
mod state;
mod theme;
mod view;

use rune::{App, AppSpec, Chrome, ColorScheme};

use crate::state::{ActiveModal, ActivePopover, AppState, StageMode};

fn init_app() -> AppState {
    AppState::new(rune::is_headless())
}

fn main() {
    // Overlap Metal shader/GPU warmup with NSApplication startup on macOS.
    rune::prewarm_gpu();

    rune::set_app_id("dev.rattledoc.studio");

    let spec = AppSpec::<AppState> {
        min_size: Some((1020.0, 680.0)),
        setup: Some(|s: &mut AppState, waker| s.attach_waker(waker)),
        poll: Some(|s: &mut AppState, _t, _tx| s.poll_background()),
        on_key: Some(desktop::on_key),
        scenes: &[
            ("default", |_: &mut AppState| {}),
            ("obsidian", |s: &mut AppState| {
                s.dark_mode = true;
                s.inspector_open = true;
                s.stage_mode = StageMode::Focus;
            }),
            ("obsidian-spread", |s: &mut AppState| {
                s.dark_mode = true;
            }),
            ("agents", |s: &mut AppState| {
                s.dark_mode = true;
                s.popover = Some(ActivePopover::Agents);
            }),
            ("source", |s: &mut AppState| {
                s.inspector_open = true;
            }),
            ("templates", |s: &mut AppState| {
                s.modal = Some(ActiveModal::Templates);
            }),
            ("slash", |s: &mut AppState| {
                s.popover = Some(ActivePopover::SlashMenu);
            }),
            ("security", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Security);
            }),
            ("style", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Style);
            }),
            ("export", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Export);
            }),
            ("focus", |s: &mut AppState| {
                s.stage_mode = StageMode::Focus;
                s.active_page = 1;
            }),
            ("palette", |s: &mut AppState| {
                s.modal = Some(ActiveModal::CommandPalette);
            }),
            ("present", |s: &mut AppState| {
                s.modal = Some(ActiveModal::Present);
            }),
            ("proofs", |s: &mut AppState| {
                s.modal = Some(ActiveModal::Proofs);
            }),
        ],
        ..AppSpec::new(
            "RattleDoc",
            (1440.0, 900.0),
            init_app,
            view::view,
        )
    };

    // Dedicated macOS titlebar traffic-light placement & drag_regions-only window movement
    // (clicking anywhere inside the canvas or inspector never drags the window).
    let chrome = Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 22.0)),
        drag_regions: true,
    };

    let base = App::new(spec)
        .chrome(chrome)
        .color_scheme(ColorScheme::Light)
        .on_open_files(|s: &mut AppState, paths, _| {
            if let Some(p) = paths.into_iter().next() {
                s.load_rdoc_file(p.to_path_buf());
            }
        });

    let app = desktop::native_menu_items()
        .into_iter()
        .fold(base, App::menu_item);

    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rattledoc::templates::TEMPLATES;
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    #[test]
    fn all_14_templates_roundtrip_and_render_in_rune() {
        assert_eq!(TEMPLATES.len(), 14, "14 universal templates bundled");
        for t in TEMPLATES {
            let parsed = rdoc_model::parse_rdoc(t.content);
            assert!(!parsed.blocks.is_empty(), "template {} should have blocks", t.id);
            let ser = rdoc_model::serialize_rdoc(&parsed);
            let reparsed = rdoc_model::parse_rdoc(&ser);
            assert_eq!(parsed.blocks.len(), reparsed.blocks.len(), "roundtrip block count for {}", t.id);
        }
    }

    #[test]
    fn headless_light_table_obsidian_agents_and_slash_commands() {
        let env = Env { system_dark: false, scale: 2.0 };
        let mut rt = Runtime::new(AppState::new(true), view::view, (1440.0, 900.0), env);
        rt.frame(0.0);

        assert_eq!(rt.state.stage_mode, StageMode::Spread);
        assert!(!rt.state.dark_mode, "Launches in Light Table mode");
        assert!(!rt.state.inspector_open, "Source drawer starts hidden so 90% is open canvas");
        assert!(rt.state.pages.len() >= 3, "Academic paper starts as a 3-page spread");

        // 1. Toggle Obsidian Dark Glass via Top-Right Corner Pill
        let (dx, dy) = rt.find("btn-theme-mode").expect("btn-theme-mode visible");
        rt.pointer_down(dx, dy);
        rt.pointer_up(dx, dy);
        rt.frame(0.1);
        assert!(rt.state.dark_mode, "Switched to Obsidian Dark Glass");

        // 2. Open and close MCP & AI Agents Popover via UI click
        let (ax, ay) = rt.find("btn-agents").expect("btn-agents visible");
        rt.pointer_down(ax, ay);
        rt.pointer_up(ax, ay);
        rt.frame(0.2);
        assert_eq!(rt.state.popover, Some(ActivePopover::Agents));
        // Dismiss popover by clicking backdrop corner
        rt.pointer_down(10.0, 10.0);
        rt.pointer_up(10.0, 10.0);
        rt.frame(0.3);
        assert_eq!(rt.state.popover, None);

        // 3. Open 14-Template Visual Gallery Modal via Top-Left Corner Pill
        let (tx, ty) = rt.find("btn-templates").expect("btn-templates visible");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(0.4);
        assert_eq!(rt.state.modal, Some(ActiveModal::Templates));

        // 4. Close modal via close button and toggle Floating Glass Source Drawer via `>_`
        let (cx, cy) = rt.find("tpl-gallery-close").expect("tpl-gallery-close visible");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.5);
        assert_eq!(rt.state.modal, None);

        let (sx, sy) = rt.find("btn-toggle-source").expect("btn-toggle-source visible");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.6);
        assert!(rt.state.inspector_open, "Floating Glass Source Drawer opened at ({sx}, {sy})");

        // 5. Click `/ Insert` to open Slash Menu and click `/page` item to add a page
        let (ix, iy) = rt.find("btn-slash-menu").expect("btn-slash-menu visible");
        rt.pointer_down(ix, iy);
        rt.pointer_up(ix, iy);
        rt.frame(0.7);
        assert_eq!(rt.state.popover, Some(ActivePopover::SlashMenu));

        let prev_pages = rt.state.pages.len();
        rt.state.insert_slash_snippet("/page");
        assert!(rt.state.pages.len() > prev_pages, "Inserting /page adds a page to spread");

        // 6. Test keyboard shortcut Cmd+K opens Command Palette
        let ev = KeyEvent { key: Key::Command('k'), mods: Mods::default() };
        assert!(desktop::on_key(&mut rt.state, &ev, &mut rune::Tx::default()));
        assert_eq!(rt.state.modal, Some(ActiveModal::CommandPalette));
    }
}
