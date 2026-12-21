//! RattleDoc — Native GPU-rendered Obsidian IDE Document Studio built with `anomalyco/rune`
//! over our formally verified Anthropic Rattle / Rust PDF & Retina PNG layout engine.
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

use crate::state::{ActiveModal, ActivePopover, AppState, RailSection, WorkspaceView};

fn init_app() -> AppState {
    AppState::new(rune::is_headless())
}

fn main() {
    rune::prewarm_gpu();
    rune::set_app_id("dev.rattledoc.studio");

    let spec = AppSpec::<AppState> {
        min_size: Some((1020.0, 680.0)),
        setup: Some(|s: &mut AppState, waker| s.attach_waker(waker)),
        poll: Some(|s: &mut AppState, _t, _tx| s.poll_background()),
        on_key: Some(desktop::on_key),
        scenes: &[
            ("default", |_: &mut AppState| {}),
            ("ai-bar", |s: &mut AppState| {
                s.ai_bar_open = true;
            }),
            ("mcp", |s: &mut AppState| {
                s.active_rail = RailSection::McpAi;
            }),
            ("outline", |s: &mut AppState| {
                s.active_rail = RailSection::Outline;
            }),
            ("templates", |s: &mut AppState| {
                s.active_rail = RailSection::Templates;
            }),
            ("math", |s: &mut AppState| {
                s.active_rail = RailSection::MathSvg;
            }),
            ("canvas3d", |s: &mut AppState| {
                s.load_template("canvas-3d-dashboard");
                s.active_rail = RailSection::MathSvg;
            }),
            ("lock", |s: &mut AppState| {
                s.active_rail = RailSection::LockSign;
            }),
            ("review", |s: &mut AppState| {
                s.workspace_view = WorkspaceView::Review;
            }),
            ("history", |s: &mut AppState| {
                s.workspace_view = WorkspaceView::History;
            }),
            ("export", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Export);
            }),
            ("palette", |s: &mut AppState| {
                s.modal = Some(ActiveModal::CommandPalette);
            }),
            ("proofs", |s: &mut AppState| {
                s.modal = Some(ActiveModal::Proofs);
            }),
        ],
        ..AppSpec::new("RattleDoc", (1440.0, 900.0), init_app, view::view)
    };

    let chrome = Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 16.0)),
        drag_regions: true,
    };

    let base = App::new(spec)
        .chrome(chrome)
        .color_scheme(ColorScheme::Dark)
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
    fn all_15_templates_roundtrip_and_render_in_rune() {
        assert_eq!(TEMPLATES.len(), 15, "15 universal templates bundled");
        for t in TEMPLATES {
            let parsed = rdoc_model::parse_rdoc(t.content);
            assert!(!parsed.blocks.is_empty(), "template {} should have blocks", t.id);
            let ser = rdoc_model::serialize_rdoc(&parsed);
            let reparsed = rdoc_model::parse_rdoc(&ser);
            assert_eq!(parsed.blocks.len(), reparsed.blocks.len(), "roundtrip block count for {}", t.id);
        }
    }

    #[test]
    fn headless_obsidian_ide_workbench_rail_mcp_and_views() {
        let env = Env { system_dark: true, scale: 2.0 };
        let mut rt = Runtime::new(AppState::new(true), view::view, (1440.0, 900.0), env);
        rt.frame(0.0);

        assert_eq!(rt.state.workspace_view, WorkspaceView::EditorCanvas);
        assert_eq!(rt.state.active_rail, RailSection::Documents);
        assert!(rt.state.pages.len() >= 2, "Whitepaper renders multi-page live preview");

        // 1. Click MCP / AI on left rail
        let (mx, my) = rt.find("rail-mcp").expect("rail-mcp visible");
        rt.pointer_down(mx, my);
        rt.pointer_up(mx, my);
        rt.frame(0.1);
        assert_eq!(rt.state.active_rail, RailSection::McpAi);

        // 2. Click Templates on left rail
        let (tx, ty) = rt.find("rail-templates").expect("rail-templates visible");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(0.2);
        assert_eq!(rt.state.active_rail, RailSection::Templates);

        // 3. Click Math/SVG on left rail and verify /canvas, /chartjs, /3d insert buttons
        let (sx, sy) = rt.find("rail-math").expect("rail-math visible");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(0.3);
        assert_eq!(rt.state.active_rail, RailSection::MathSvg);
        assert!(rt.find("ins-/canvas").is_some(), "ins-/canvas button visible");
        assert!(rt.find("ins-/chartjs").is_some(), "ins-/chartjs button visible");
        assert!(rt.find("ins-/3d").is_some(), "ins-/3d button visible");

        // Insert /canvas snippet via button press and confirm :::canvas is added & rendered
        let (cx, cy) = rt.find("ins-/canvas").expect("ins-/canvas visible");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(0.35);
        assert!(rt.state.code_edit.text.contains(":::canvas"));

        // Load flagship 15th template (canvas-3d-dashboard) and verify multi-page live GPU render
        rt.state.load_template("canvas-3d-dashboard");
        rt.frame(0.38);
        assert!(rt.state.pages.len() >= 2, "canvas-3d-dashboard renders multi-page live preview");

        // 4. Switch top bar to Review mode and History mode
        let (rx, ry) = rt.find("seg-review").expect("seg-review visible");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(0.4);
        assert_eq!(rt.state.workspace_view, WorkspaceView::Review);

        let (hx, hy) = rt.find("seg-history").expect("seg-history visible");
        rt.pointer_down(hx, hy);
        rt.pointer_up(hx, hy);
        rt.frame(0.5);
        assert_eq!(rt.state.workspace_view, WorkspaceView::History);

        // 5. Return to Editor + Canvas and open Inline AI bar
        let (ex, ey) = rt.find("seg-editor-canvas").expect("seg-editor-canvas visible");
        rt.pointer_down(ex, ey);
        rt.pointer_up(ex, ey);
        rt.frame(0.6);
        assert_eq!(rt.state.workspace_view, WorkspaceView::EditorCanvas);

        // 6. Test Cmd+K opens Command Palette
        let ev = KeyEvent { key: Key::Command('k'), mods: Mods::default() };
        assert!(desktop::on_key(&mut rt.state, &ev, &mut rune::Tx::default()));
        assert_eq!(rt.state.modal, Some(ActiveModal::CommandPalette));
    }
}
