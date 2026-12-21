//! Native OS integrations for RattleDoc: macOS/Windows menus, file dialogs, and keyboard shortcuts.

use rune::{FileDialogOptions, Key, KeyEvent, MenuItem, Shortcut, Tx};

use crate::state::{ActiveModal, AppState};

fn with_accel(item: MenuItem<AppState>, accel: &str) -> MenuItem<AppState> {
    match accel.parse::<Shortcut>() {
        Ok(sc) => item.key_equivalent(sc),
        Err(_) => item,
    }
}

pub fn open_rdoc_dialog(tx: &mut Tx) {
    let opts = FileDialogOptions {
        title: "Open Document (Markdown, HTML, RattleDoc)".into(),
        ..FileDialogOptions::default()
    }
    .filter("Documents", &["md", "markdown", "html", "htm", "rdoc", "txt"]);
    tx.open_files(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(paths)) => {
            if let Some(p) = paths.into_iter().next() {
                s.load_rdoc_file(p);
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Open dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn open_logo_dialog(tx: &mut Tx) {
    let opts = FileDialogOptions {
        title: "Choose Company Logo (JPEG / PNG)".into(),
        ..FileDialogOptions::default()
    }
    .filter("Image", &["jpg", "jpeg", "png"]);
    tx.open_files(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(paths)) => {
            if let Some(p) = paths.into_iter().next() {
                s.load_logo_file(p);
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Logo picker unavailable", Some(e.to_string()), None),
    });
}

pub fn export_pdf_dialog(s: &AppState, tx: &mut Tx) {
    let stem = s.safe_filename_stem();
    let opts = FileDialogOptions {
        title: "Export Vector PDF".into(),
        file_name: Some(format!("{stem}.pdf")),
        ..FileDialogOptions::default()
    }
    .filter("PDF Document", &["pdf"]);
    tx.save_file(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(path)) => {
            let (bytes, ms) = s.export_pdf_bytes();
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    let kb = (bytes.len() as f64) / 1024.0;
                    let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("document.pdf");
                    s.popover = None;
                    s.push_toast(
                        format!("Exported {name}"),
                        Some(format!("{kb:.1} KB · {ms:.1} ms")),
                        None,
                    );
                }
                Err(e) => s.push_toast("PDF export failed", Some(e.to_string()), None),
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Save dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn export_pptx_dialog(s: &AppState, tx: &mut Tx) {
    let stem = s.safe_filename_stem();
    let opts = FileDialogOptions {
        title: "Export PowerPoint Deck (.pptx)".into(),
        file_name: Some(format!("{stem}.pptx")),
        ..FileDialogOptions::default()
    }
    .filter("PowerPoint Presentation", &["pptx"]);
    tx.save_file(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(path)) => {
            let (bytes, ms) = s.export_pptx_bytes();
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    let kb = (bytes.len() as f64) / 1024.0;
                    let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("deck.pptx");
                    s.popover = None;
                    s.push_toast(
                        format!("Exported {name}"),
                        Some(format!("{kb:.1} KB · {ms:.1} ms")),
                        None,
                    );
                }
                Err(e) => s.push_toast("PPTX export failed", Some(e.to_string()), None),
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Save dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn export_bundle_zip_dialog(s: &AppState, tx: &mut Tx) {
    let stem = s.safe_filename_stem();
    let opts = FileDialogOptions {
        title: "Export PDF + PNG Slide Bundle".into(),
        file_name: Some(format!("{stem}-bundle.zip")),
        ..FileDialogOptions::default()
    }
    .filter("ZIP Archive", &["zip"]);
    tx.save_file(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(path)) => {
            let bytes = s.export_bundle_zip_bytes();
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    let kb = (bytes.len() as f64) / 1024.0;
                    let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("bundle.zip");
                    s.popover = None;
                    s.push_toast(
                        format!("Exported {name}"),
                        Some(format!("{kb:.1} KB (PDF + PNGs + .rdoc)")),
                        None,
                    );
                }
                Err(e) => s.push_toast("ZIP export failed", Some(e.to_string()), None),
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Save dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn export_png_zip_dialog(s: &AppState, tx: &mut Tx) {
    let stem = s.safe_filename_stem();
    let opts = FileDialogOptions {
        title: "Export Retina PNG Slides (.zip)".into(),
        file_name: Some(format!("{stem}-slides.zip")),
        ..FileDialogOptions::default()
    }
    .filter("ZIP Archive", &["zip"]);
    tx.save_file(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(path)) => {
            let bytes = s.export_png_zip_bytes();
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    let kb = (bytes.len() as f64) / 1024.0;
                    let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("slides.zip");
                    s.popover = None;
                    s.push_toast(format!("Exported {name}"), Some(format!("{kb:.1} KB")), None);
                }
                Err(e) => s.push_toast("PNG ZIP export failed", Some(e.to_string()), None),
            }
        }
        Ok(None) => {}
        Err(e) => s.push_toast("Save dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn save_rdoc_dialog(s: &AppState, tx: &mut Tx) {
    let stem = s.safe_filename_stem();
    let opts = FileDialogOptions {
        title: "Save .rdoc Source".into(),
        file_name: Some(format!("{stem}.rdoc")),
        ..FileDialogOptions::default()
    }
    .filter("RattleDoc Source", &["rdoc"]);
    tx.save_file(opts, |s: &mut AppState, res, _| match res {
        Ok(Some(path)) => match std::fs::write(&path, s.code_edit.text.as_bytes()) {
            Ok(()) => {
                s.file_path = Some(path.clone());
                s.dirty = false;
                s.popover = None;
                let name = path.file_name().and_then(|v| v.to_str()).unwrap_or("document.rdoc");
                s.push_toast(format!("Saved {name}"), None, None);
            }
            Err(e) => s.push_toast("Save failed", Some(e.to_string()), None),
        },
        Ok(None) => {}
        Err(e) => s.push_toast("Save dialog unavailable", Some(e.to_string()), None),
    });
}

pub fn native_menu_items() -> Vec<MenuItem<AppState>> {
    vec![
        with_accel(
            MenuItem::new("New Pitch Deck", |s: &mut AppState, _| s.load_template("pitch-deck"))
                .id("file-new-deck")
                .menu("File"),
            "mod+n",
        ),
        MenuItem::new("New Client Invoice", |s: &mut AppState, _| s.load_template("invoice"))
            .id("file-new-invoice")
            .menu("File"),
        with_accel(
            MenuItem::new("Open .rdoc…", |_: &mut AppState, tx: &mut Tx| open_rdoc_dialog(tx))
                .id("file-open")
                .menu("File"),
            "mod+o",
        ),
        MenuItem::separator().menu("File"),
        with_accel(
            MenuItem::new("Save to Library", |s: &mut AppState, _| s.save_to_library())
                .id("file-save-lib")
                .menu("File"),
            "mod+s",
        ),
        MenuItem::new("Save .rdoc As…", |s: &mut AppState, tx: &mut Tx| save_rdoc_dialog(s, tx))
            .id("file-save-as")
            .menu("File"),
        MenuItem::separator().menu("File"),
        with_accel(
            MenuItem::new("Export Vector PDF…", |s: &mut AppState, tx: &mut Tx| export_pdf_dialog(s, tx))
                .id("file-export-pdf")
                .menu("File"),
            "mod+e",
        ),
        with_accel(
            MenuItem::new("Export PDF + PNG Bundle (.zip)…", |s: &mut AppState, tx: &mut Tx| {
                export_bundle_zip_dialog(s, tx)
            })
            .id("file-export-zip")
            .menu("File"),
            "mod+shift+e",
        ),
        MenuItem::new("Export PNG Slides (.zip)…", |s: &mut AppState, tx: &mut Tx| {
            export_png_zip_dialog(s, tx)
        })
        .id("file-export-png")
        .menu("File"),
        with_accel(
            MenuItem::new("Undo", |s: &mut AppState, _| s.undo())
                .id("edit-undo")
                .menu("Edit"),
            "mod+z",
        ),
        with_accel(
            MenuItem::new("Redo", |s: &mut AppState, _| s.redo())
                .id("edit-redo")
                .menu("Edit"),
            "mod+shift+z",
        ),
        MenuItem::separator().menu("Edit"),
        MenuItem::new("Copy .rdoc Source", |s: &mut AppState, tx: &mut Tx| {
            tx.copy(&s.code_edit.text);
            s.push_toast("Copied .rdoc source to clipboard", None, None);
        })
        .id("edit-copy-rdoc")
        .menu("Edit"),
        with_accel(
            MenuItem::new("Toggle Inline AI Writer", |s: &mut AppState, _| {
                s.workspace_view = crate::state::WorkspaceView::EditorCanvas;
                s.active_rail = crate::state::RailSection::Documents;
                s.ai_bar_open = !s.ai_bar_open;
            })
            .id("view-inline-ai")
            .menu("View"),
            "mod+j",
        ),
        with_accel(
            MenuItem::new("Command Palette…", |s: &mut AppState, _| {
                s.popover = None;
                s.modal = Some(ActiveModal::CommandPalette);
                s.palette_query.text.clear();
                s.palette_selected = 0;
            })
            .id("view-palette")
            .menu("View"),
            "mod+k",
        ),
        MenuItem::separator().menu("View"),
        MenuItem::new("Editor + Canvas", |s: &mut AppState, _| {
            s.workspace_view = crate::state::WorkspaceView::EditorCanvas;
        })
        .id("view-editor-canvas")
        .menu("View"),
        MenuItem::new("Full Canvas Review", |s: &mut AppState, _| {
            s.workspace_view = crate::state::WorkspaceView::Review;
        })
        .id("view-review")
        .menu("View"),
        MenuItem::new("Revision History", |s: &mut AppState, _| {
            s.workspace_view = crate::state::WorkspaceView::History;
        })
        .id("view-history")
        .menu("View"),
        MenuItem::separator().menu("View"),
        MenuItem::new("MCP API & AI Agents", |s: &mut AppState, _| {
            s.select_rail(crate::state::RailSection::McpAi);
        })
        .id("view-agents")
        .menu("View"),
        MenuItem::new("Present Fullscreen", |s: &mut AppState, _| {
            s.popover = None;
            s.modal = Some(ActiveModal::Present);
        })
        .id("view-present")
        .menu("View"),
        MenuItem::separator().menu("View"),
        with_accel(
            MenuItem::new("Zoom In", |s: &mut AppState, _| s.zoom_in())
                .id("view-zoom-in")
                .menu("View"),
            "mod+=",
        ),
        with_accel(
            MenuItem::new("Zoom Out", |s: &mut AppState, _| s.zoom_out())
                .id("view-zoom-out")
                .menu("View"),
            "mod+-",
        ),
        with_accel(
            MenuItem::new("Zoom to Fit", |s: &mut AppState, _| s.zoom_reset())
                .id("view-zoom-fit")
                .menu("View"),
            "mod+0",
        ),
    ]
}

pub fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        if s.modal.is_some() {
            s.modal = None;
            return true;
        }
        if s.popover.is_some() {
            s.popover = None;
            return true;
        }
        if s.ai_bar_open {
            s.ai_bar_open = false;
            return true;
        }
        return false;
    }

    if s.modal == Some(ActiveModal::Present) {
        match ev.key {
            Key::Left | Key::Up => {
                s.active_page = s.active_page.saturating_sub(1);
                return true;
            }
            Key::Right | Key::Down => {
                if s.active_page + 1 < s.pages.len() {
                    s.active_page += 1;
                }
                return true;
            }
            Key::Text(ref t) if t == " " => {
                if s.active_page + 1 < s.pages.len() {
                    s.active_page += 1;
                }
                return true;
            }
            _ => {}
        }
    }

    match ev.key {
        Key::Command('k') => {
            s.popover = None;
            if s.modal == Some(ActiveModal::CommandPalette) {
                s.modal = None;
            } else {
                s.modal = Some(ActiveModal::CommandPalette);
                s.palette_query.text.clear();
                s.palette_selected = 0;
            }
            return true;
        }
        Key::Command('j') => {
            s.workspace_view = crate::state::WorkspaceView::EditorCanvas;
            s.active_rail = crate::state::RailSection::Documents;
            s.ai_bar_open = !s.ai_bar_open;
            return true;
        }
        Key::Command('\\') => {
            s.workspace_view = if s.workspace_view == crate::state::WorkspaceView::Review {
                crate::state::WorkspaceView::EditorCanvas
            } else {
                crate::state::WorkspaceView::Review
            };
            return true;
        }
        Key::Command('z') if ev.mods.shift => {
            s.redo();
            return true;
        }
        Key::Command('z') => {
            s.undo();
            return true;
        }
        Key::Command('s') => {
            s.save_to_library();
            return true;
        }
        Key::Command('o') => {
            open_rdoc_dialog(tx);
            return true;
        }
        Key::Command('e') if ev.mods.shift => {
            export_bundle_zip_dialog(s, tx);
            return true;
        }
        Key::Command('e') => {
            export_pdf_dialog(s, tx);
            return true;
        }
        Key::Command('=') | Key::Command('+') => {
            s.zoom_in();
            return true;
        }
        Key::Command('-') => {
            s.zoom_out();
            return true;
        }
        Key::Command('0') => {
            s.zoom_reset();
            return true;
        }
        Key::Left if !tx.text_focused() && s.modal.is_none() => {
            s.active_page = s.active_page.saturating_sub(1);
            return true;
        }
        Key::Right if !tx.text_focused() && s.modal.is_none() => {
            if s.active_page + 1 < s.pages.len() {
                s.active_page += 1;
            }
            return true;
        }
        _ => false,
    }
}
