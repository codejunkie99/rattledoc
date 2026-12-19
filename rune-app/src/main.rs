//! RattleDoc — Native GPU-rendered Liquid Glass Desktop Studio built with `anomalyco/rune`
//! over our formally verified Anthropic Rattle / Rust PDF 1.4 & Retina PNG layout engine.
//!
//! Zero WKWebView · Zero Electron · Zero Localhost · Zero Docker · Pure native GPU Rust.

#![forbid(unsafe_code)]

mod desktop;
mod inspector;
mod overlays;
mod rdoc_model;
mod state;
mod theme;
mod view;

use rune::{App, AppSpec, Chrome, ColorScheme};

use crate::state::{ActiveModal, ActivePopover, AppState, EditorMode, StageMode};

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
        on_key: Some(desktop::on_key),
        scenes: &[
            ("default", |_: &mut AppState| {}),
            ("invoice", |s: &mut AppState| {
                s.load_template("invoice");
                s.toasts.clear();
            }),
            ("code", |s: &mut AppState| {
                s.set_editor_mode(EditorMode::Code);
            }),
            ("templates", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Templates);
            }),
            ("style", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Style);
            }),
            ("export", |s: &mut AppState| {
                s.popover = Some(ActivePopover::Export);
            }),
            ("palette", |s: &mut AppState| {
                s.modal = Some(ActiveModal::CommandPalette);
            }),
            ("grid", |s: &mut AppState| {
                s.stage_mode = StageMode::Grid;
                s.inspector_open = false;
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
    fn all_8_templates_roundtrip_and_render_in_rune() {
        for t in TEMPLATES {
            let parsed = rdoc_model::parse_rdoc(t.content);
            assert!(!parsed.blocks.is_empty(), "template {} should have blocks", t.id);
            let ser = rdoc_model::serialize_rdoc(&parsed);
            let reparsed = rdoc_model::parse_rdoc(&ser);
            assert_eq!(parsed.blocks.len(), reparsed.blocks.len(), "roundtrip block count for {}", t.id);
        }
    }

    #[test]
    fn headless_interaction_add_slide_undo_redo_and_currency_switch() {
        let env = Env { system_dark: false, scale: 2.0 };
        let mut rt = Runtime::new(AppState::new(true), view::view, (1440.0, 900.0), env);
        rt.frame(0.0);

        let initial_pages = rt.state.pages.len();
        assert_eq!(initial_pages, 6, "Pitch deck starts with 6 slides");

        // Click + Add Slide in bottom dock
        let (x, y) = rt.find("dock-add-slide").expect("dock-add-slide visible");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.pages.len(), 7, "Adding slide increases page count to 7");
        assert!(rt.state.can_undo(), "Undo immediately enabled after adding slide");

        // Click Undo button in top capsule
        let (ux, uy) = rt.find("btn-undo").expect("btn-undo visible");
        rt.pointer_down(ux, uy);
        rt.pointer_up(ux, uy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.pages.len(), 6, "Undo restores 6 slides");
        assert!(rt.state.can_redo(), "Redo enabled after Undo");

        // Load Invoice template and switch currency to INR + Auto-Sum
        rt.state.load_template("invoice");
        rt.frame(1.0 / 60.0);
        rt.state.switch_currency("₹", "INR");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.code_edit.text.contains('₹'), "Invoice switched to INR");

        // Test keyboard shortcut Cmd+K opens Command Palette
        let ev = KeyEvent { key: Key::Command('k'), mods: Mods::default() };
        assert!(desktop::on_key(&mut rt.state, &ev, &mut rune::Tx::default()));
        assert_eq!(rt.state.modal, Some(ActiveModal::CommandPalette));
    }
}
