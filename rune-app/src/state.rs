#![allow(dead_code)]
//! Complete reactive application state for RattleDoc Studio (native Rune GPU app).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use rattledoc::html_css::html_to_rdoc;
use rattledoc::markdown::markdown_to_rdoc;
use rattledoc::media::{base64_encode, BrandKit};
use rattledoc::pdf_crypto::PdfEncryptOptions;
use rattledoc::pptx::render_pptx_native;
use rattledoc::server::{render_pages_rgba, render_pdf_native, render_pngs_compressed, ICON_256};
use rattledoc::templates::{find_template, TEMPLATES};
use rattledoc::zip::{build_zip, ZipEntry};
use rune::{Image, ImageCache, Pixels, TextEdit, Waker};

use crate::agent_bridge::{
    live_studio_sync_path, spawn_agent_write, AgentProvider, SharedAgentSlot,
};
use crate::rdoc_model::{
    auto_sum_totals, parse_rdoc, serialize_rdoc, switch_currency_in_rdoc, Block, ChartBar,
    KpiItem, RdocDoc, TotalRow,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceFormat {
    Markdown,
    Html,
    Rdoc,
}

impl SourceFormat {
    pub fn short_label(self) -> &'static str {
        match self {
            SourceFormat::Markdown => "MD",
            SourceFormat::Html => "HTML",
            SourceFormat::Rdoc => "RDOC",
        }
    }
    pub fn full_label(self) -> &'static str {
        match self {
            SourceFormat::Markdown => "Markdown",
            SourceFormat::Html => "HTML + CSS",
            SourceFormat::Rdoc => "RattleDoc",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorMode {
    Visual,
    Code,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StageMode {
    Spread,
    Focus,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub enum InspectorScope {
    ThisPage,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkspaceView {
    EditorCanvas,
    Review,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RailSection {
    Documents,
    Outline,
    Templates,
    MathSvg,
    LockSign,
    McpAi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivePopover {
    Style,
    Export,
    Saved,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveModal {
    CommandPalette,
    Present,
    Proofs,
}

#[derive(Clone, Debug)]
pub struct SavedDoc {
    pub id: String,
    pub title: String,
    pub rdoc: String,
    pub pages: usize,
    pub path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub title: String,
    pub detail: Option<String>,
    pub undo_snapshot: Option<String>,
}

pub struct AppState {
    // Document & multi-format source model
    pub doc: RdocDoc,
    pub source_format: SourceFormat,
    pub active_template_id: String,
    pub title_edit: TextEdit,
    pub code_edit: TextEdit,
    pub footer_edit: TextEdit,
    pub prompt_edit: TextEdit,
    pub password_edit: TextEdit,
    pub block_edits: HashMap<String, TextEdit>,
    pub fallback_edit: TextEdit,
    pub file_path: Option<PathBuf>,
    pub dirty: bool,

    // Undo / Redo history
    pub undo_stack: Vec<String>,
    pub redo_stack: Vec<String>,

    // Brand Kit & security overrides
    pub brand: BrandKit,
    pub auto_toc: bool,
    pub logo_name: Option<String>,

    // Rendered Retina Inter 4.1 pages (direct GPU Pixels)
    pub pages: Vec<Pixels>,
    pub page_dims: Vec<(u32, u32)>,
    pub page_labels: Vec<String>,
    pub active_page: usize,
    pub render_ms: f64,
    pub pdf_ms: f64,
    pub pdf_size_kb: f64,

    // Native icon & image cache
    pub image_cache: Option<ImageCache>,
    pub app_icon: Option<Image>,
    pub waker: Option<Waker>,

    // Native AI Agent Writer & Live MCP Studio Sync
    pub agent_provider: AgentProvider,
    pub agent_model_edit: TextEdit,
    pub agent_key_edit: TextEdit,
    pub agent_busy: bool,
    pub agent_slot: SharedAgentSlot,
    pub live_mcp_watch: bool,
    pub last_mcp_mtime: Option<SystemTime>,
    pub ai_bar_open: bool,

    // Obsidian IDE Workbench navigation
    pub workspace_view: WorkspaceView,
    pub active_rail: RailSection,
    pub editor_mode: EditorMode,
    pub stage_mode: StageMode,
    pub inspector_open: bool,
    pub inspector_scope: InspectorScope,
    pub zoom_pct: u16, // 0 = Fit (100%), otherwise 75..=200
    pub popover: Option<ActivePopover>,
    pub modal: Option<ActiveModal>,
    pub template_category: String,

    // Command palette
    pub palette_query: TextEdit,
    pub palette_selected: usize,

    // Saved local library & Sonner toasts
    pub saved_docs: Vec<SavedDoc>,
    pub toasts: Vec<ToastItem>,
    pub next_toast_id: u64,
    pub headless: bool,
}

impl AppState {
    pub fn new(headless: bool) -> Self {
        let initial = find_template("whitepaper")
            .or_else(|| find_template("academic-paper"))
            .unwrap_or(&TEMPLATES[0]);
        let initial_mtime = if headless {
            None
        } else {
            live_studio_sync_path()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok())
        };
        let mut s = Self {
            doc: parse_rdoc(initial.content),
            source_format: SourceFormat::Rdoc,
            active_template_id: initial.id.to_string(),
            title_edit: TextEdit::new(""),
            code_edit: TextEdit::new(initial.content),
            footer_edit: TextEdit::new(""),
            prompt_edit: TextEdit::new(""),
            password_edit: TextEdit::new(""),
            block_edits: HashMap::new(),
            fallback_edit: TextEdit::new(""),
            file_path: None,
            dirty: false,
            undo_stack: vec![initial.content.to_string()],
            redo_stack: Vec::new(),
            brand: BrandKit::default(),
            auto_toc: false,
            logo_name: None,
            pages: Vec::new(),
            page_dims: Vec::new(),
            page_labels: Vec::new(),
            active_page: 0,
            render_ms: 0.0,
            pdf_ms: 0.0,
            pdf_size_kb: 0.0,
            image_cache: None,
            app_icon: None,
            waker: None,
            agent_provider: AgentProvider::Anthropic,
            agent_model_edit: TextEdit::new(AgentProvider::Anthropic.default_model()),
            agent_key_edit: TextEdit::new(""),
            agent_busy: false,
            agent_slot: Arc::new(Mutex::new(None)),
            live_mcp_watch: true,
            last_mcp_mtime: initial_mtime,
            ai_bar_open: false,
            workspace_view: WorkspaceView::EditorCanvas,
            active_rail: RailSection::Documents,
            editor_mode: EditorMode::Code,
            stage_mode: StageMode::Focus,
            inspector_open: true,
            inspector_scope: InspectorScope::ThisPage,
            zoom_pct: 0,
            popover: None,
            modal: None,
            template_category: "All".to_string(),
            palette_query: TextEdit::new(""),
            palette_selected: 0,
            saved_docs: Vec::new(),
            toasts: Vec::new(),
            next_toast_id: 1,
            headless,
        };
        s.sync_title_and_footer_from_doc();
        s.rebuild_block_edits();
        s.rerender();
        if !headless {
            s.load_saved_library();
        }
        s
    }

    pub fn attach_waker(&mut self, waker: Waker) {
        self.waker = Some(waker.clone());
        let cache = ImageCache::new(waker.clone());
        let icon = cache.load(ICON_256);
        self.app_icon = Some(icon);
        self.image_cache = Some(cache);

        // Lightweight background watcher for external MCP agents writing ~/.rattledoc/live-studio.rdoc
        if !self.headless {
            if let Some(sync_path) = live_studio_sync_path() {
                let mut seen = self.last_mcp_mtime;
                std::thread::spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(750));
                    if let Ok(meta) = std::fs::metadata(&sync_path) {
                        if let Ok(mtime) = meta.modified() {
                            if seen.map(|prev| mtime > prev).unwrap_or(true) {
                                seen = Some(mtime);
                                waker();
                            }
                        }
                    }
                });
            }
        }
    }

    /// Polled automatically by Rune when `waker.wake()` fires (AI Agent finish or Live MCP file update).
    pub fn poll_background(&mut self) -> bool {
        let mut changed = false;

        // 1. Drain completed AI Agent document generation
        let finished = self
            .agent_slot
            .lock()
            .ok()
            .and_then(|mut g| g.take());
        if let Some(res) = finished {
            self.agent_busy = false;
            changed = true;
            match res.content {
                Ok(generated) => {
                    self.push_undo_snapshot();
                    self.source_format = SourceFormat::Rdoc;
                    self.restore_raw(&generated);
                    self.dirty = true;
                    self.push_undo_snapshot();
                    self.active_page = 0;
                    self.push_toast(
                        format!("Generated by {}", res.provider_label),
                        Some(format!("{} pages · {:.1} ms", self.pages.len(), self.pdf_ms)),
                        None,
                    );
                }
                Err(err) => {
                    self.workspace_view = WorkspaceView::EditorCanvas;
                    self.active_rail = RailSection::McpAi;
                    self.push_toast("AI Agent Needs Setup", Some(err), None);
                }
            }
        }

        // 2. Check Live MCP Studio Sync file (~/.rattledoc/live-studio.rdoc)
        if self.live_mcp_watch && !self.headless {
            if let Some(sync_path) = live_studio_sync_path() {
                if let Ok(meta) = std::fs::metadata(&sync_path) {
                    if let Ok(mtime) = meta.modified() {
                        if self.last_mcp_mtime.map(|prev| mtime > prev).unwrap_or(true) {
                            self.last_mcp_mtime = Some(mtime);
                            if let Ok(content) = std::fs::read_to_string(&sync_path) {
                                if !content.trim().is_empty() && content != self.code_edit.text {
                                    self.push_undo_snapshot();
                                    self.source_format = SourceFormat::Rdoc;
                                    self.restore_raw(&content);
                                    self.dirty = false;
                                    self.active_page = 0;
                                    self.push_toast(
                                        "Synced from MCP Agent",
                                        Some(format!("{} pages · {:.1} ms", self.pages.len(), self.pdf_ms)),
                                        None,
                                    );
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }

        changed
    }

    pub fn select_rail(&mut self, rail: RailSection) {
        self.popover = None;
        self.workspace_view = WorkspaceView::EditorCanvas;
        if self.active_rail == rail && rail != RailSection::Documents {
            self.active_rail = RailSection::Documents;
        } else {
            self.active_rail = rail;
        }
    }

    pub fn document_filename(&self) -> String {
        if let Some(ref p) = self.file_path {
            if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                return name.to_string();
            }
        }
        let ext = match self.source_format {
            SourceFormat::Markdown => "md",
            SourceFormat::Html => "html",
            SourceFormat::Rdoc => "md",
        };
        let t = self.title_edit.text.trim();
        let base = if t.is_empty() {
            "Architecture Whitepaper".to_string()
        } else {
            let mut out = String::new();
            for word in t.split_whitespace() {
                if !out.is_empty() && out.len() + 1 + word.len() > 26 {
                    break;
                }
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(word);
            }
            if out.is_empty() {
                t.chars().take(24).collect()
            } else {
                out
            }
        };
        if base.ends_with(".md") || base.ends_with(".html") || base.ends_with(".rdoc") {
            base
        } else {
            format!("{base}.{ext}")
        }
    }

    pub fn page_format_label(&self) -> String {
        let pg = self
            .brand
            .page
            .as_deref()
            .or_else(|| self.doc.fm.get("page").map(|v| v.as_str()))
            .unwrap_or("a4");
        match pg.to_ascii_lowercase().as_str() {
            "16x9" => "16:9 Landscape".to_string(),
            "letter" => "US Letter".to_string(),
            "a4-landscape" => "A4 Landscape".to_string(),
            _ => "A4 Portrait".to_string(),
        }
    }

    pub fn document_outline(&self) -> Vec<(u8, String, usize)> {
        let mut items = Vec::new();
        let mut in_code = false;
        for (idx, line) in self.code_edit.text.lines().enumerate() {
            let t = line.trim();
            if t.starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                continue;
            }
            if let Some(h) = t.strip_prefix("### ") {
                items.push((3, h.trim().to_string(), idx + 1));
            } else if let Some(h) = t.strip_prefix("## ") {
                items.push((2, h.trim().to_string(), idx + 1));
            } else if let Some(h) = t.strip_prefix("# ") {
                items.push((1, h.trim().to_string(), idx + 1));
            } else if t.starts_with(":::cover") {
                items.push((1, "Cover Block".to_string(), idx + 1));
            } else if t.starts_with(":::kpi") {
                items.push((2, "KPI Metrics".to_string(), idx + 1));
            } else if t.starts_with(":::chartjs") {
                items.push((2, "Chart.js Vector Chart".to_string(), idx + 1));
            } else if t.starts_with(":::chart") {
                items.push((2, "Vector Chart".to_string(), idx + 1));
            } else if t.starts_with(":::canvas") {
                items.push((2, "HTML5 Canvas 2D".to_string(), idx + 1));
            } else if t.starts_with(":::3d") || t.starts_with(":::webgl") {
                items.push((2, "3D WebGL Surface".to_string(), idx + 1));
            } else if t.starts_with(":::svg") {
                items.push((2, "Vector SVG Diagram".to_string(), idx + 1));
            } else if t.starts_with("$$") || t.starts_with(":::math") {
                items.push((2, "LaTeX Equation".to_string(), idx + 1));
            }
        }
        items
    }

    pub fn set_agent_provider(&mut self, provider: AgentProvider) {
        self.agent_provider = provider;
        self.agent_model_edit = TextEdit::new(provider.default_model());
    }

    pub fn toggle_live_mcp_watch(&mut self) {
        self.live_mcp_watch = !self.live_mcp_watch;
        let msg = if self.live_mcp_watch {
            "Live MCP Studio Sync enabled"
        } else {
            "Live MCP Studio Sync paused"
        };
        self.push_toast(msg, None, None);
    }

    pub fn run_ai_agent(&mut self) {
        if self.agent_busy {
            return;
        }
        let raw = self.prompt_edit.text.trim().to_string();
        if raw.is_empty() {
            self.workspace_view = WorkspaceView::EditorCanvas;
            self.active_rail = RailSection::McpAi;
            self.push_toast(
                "Enter an AI prompt or connect MCP",
                Some("e.g. \"Write a 3-page Series A architecture whitepaper\"".into()),
                None,
            );
            return;
        }
        if raw.starts_with('/') {
            let cmd = raw.split_whitespace().next().unwrap_or("");
            self.insert_slash_snippet(cmd);
            self.prompt_edit = TextEdit::new("");
            return;
        }
        let model = {
            let m = self.agent_model_edit.text.trim();
            if m.is_empty() {
                self.agent_provider.default_model().to_string()
            } else {
                m.to_string()
            }
        };
        let api_key = self.agent_key_edit.text.trim().to_string();
        self.agent_busy = true;
        self.popover = None;
        self.prompt_edit = TextEdit::new("");
        self.push_toast(
            format!("Writing with {}…", self.agent_provider.label()),
            Some(model.clone()),
            None,
        );
        spawn_agent_write(
            self.agent_provider,
            model,
            api_key,
            raw,
            self.code_edit.text.clone(),
            Arc::clone(&self.agent_slot),
            self.waker.clone(),
        );
    }

    pub fn run_agent_preset(&mut self, prompt: &str) {
        self.prompt_edit = TextEdit::new(prompt);
        self.run_ai_agent();
    }

    pub fn field(&self, key: &str) -> &TextEdit {
        self.block_edits.get(key).unwrap_or(&self.fallback_edit)
    }

    pub fn field_mut(&mut self, key: &str) -> &mut TextEdit {
        self.block_edits
            .entry(key.to_string())
            .or_insert_with(|| TextEdit::new(""))
    }

    pub fn sync_title_and_footer_from_doc(&mut self) {
        self.title_edit = TextEdit::new(self.doc.title());
        let footer = self
            .brand
            .footer
            .clone()
            .or_else(|| self.doc.fm.get("footer").cloned())
            .unwrap_or_default();
        self.footer_edit = TextEdit::new(footer);
    }

    pub fn rebuild_block_edits(&mut self) {
        self.block_edits.clear();
        for (bi, b) in self.doc.blocks.iter().enumerate() {
            match b {
                Block::Cover { badge, title, subtitle, meta } => {
                    self.block_edits.insert(format!("b{bi}-badge"), TextEdit::new(badge.as_str()));
                    self.block_edits.insert(format!("b{bi}-title"), TextEdit::new(title.as_str()));
                    self.block_edits.insert(format!("b{bi}-sub"), TextEdit::new(subtitle.as_str()));
                    self.block_edits.insert(format!("b{bi}-meta"), TextEdit::new(meta.as_str()));
                }
                Block::Heading { text, .. } => {
                    self.block_edits.insert(format!("b{bi}-text"), TextEdit::new(text.as_str()));
                }
                Block::Paragraph { text } => {
                    self.block_edits.insert(format!("b{bi}-text"), TextEdit::new(text.as_str()));
                }
                Block::Bullets { items } | Block::Numbered { items } => {
                    for (ii, it) in items.iter().enumerate() {
                        self.block_edits.insert(format!("b{bi}-it{ii}"), TextEdit::new(it.as_str()));
                    }
                }
                Block::Kpi { items } => {
                    for (ii, it) in items.iter().enumerate() {
                        self.block_edits.insert(format!("b{bi}-k{ii}-l"), TextEdit::new(it.label.as_str()));
                        self.block_edits.insert(format!("b{bi}-k{ii}-v"), TextEdit::new(it.value.as_str()));
                        self.block_edits.insert(format!("b{bi}-k{ii}-d"), TextEdit::new(it.delta.as_str()));
                    }
                }
                Block::Table { rows, .. } => {
                    for (ri, r) in rows.iter().enumerate() {
                        for (ci, c) in r.iter().enumerate() {
                            self.block_edits.insert(format!("b{bi}-t{ri}-{ci}"), TextEdit::new(c.as_str()));
                        }
                    }
                }
                Block::Chart { title, unit, bars, .. } => {
                    self.block_edits.insert(format!("b{bi}-ctitle"), TextEdit::new(title.as_str()));
                    self.block_edits.insert(format!("b{bi}-cunit"), TextEdit::new(unit.as_str()));
                    for (ii, bar) in bars.iter().enumerate() {
                        self.block_edits.insert(format!("b{bi}-c{ii}-l"), TextEdit::new(bar.label.as_str()));
                        self.block_edits.insert(format!("b{bi}-c{ii}-v"), TextEdit::new(bar.value.as_str()));
                    }
                }
                Block::Callout { title, text, .. } => {
                    self.block_edits.insert(format!("b{bi}-ct"), TextEdit::new(title.as_str()));
                    self.block_edits.insert(format!("b{bi}-cx"), TextEdit::new(text.as_str()));
                }
                Block::Invoice { number, issued, due, terms, from, to, .. } => {
                    self.block_edits.insert(format!("b{bi}-num"), TextEdit::new(number.as_str()));
                    self.block_edits.insert(format!("b{bi}-iss"), TextEdit::new(issued.as_str()));
                    self.block_edits.insert(format!("b{bi}-due"), TextEdit::new(due.as_str()));
                    self.block_edits.insert(format!("b{bi}-trm"), TextEdit::new(terms.as_str()));
                    self.block_edits.insert(format!("b{bi}-frm"), TextEdit::new(from.as_str()));
                    self.block_edits.insert(format!("b{bi}-to"), TextEdit::new(to.as_str()));
                }
                Block::Totals { rows } => {
                    for (ri, r) in rows.iter().enumerate() {
                        self.block_edits.insert(format!("b{bi}-r{ri}-l"), TextEdit::new(r.label.as_str()));
                        self.block_edits.insert(format!("b{bi}-r{ri}-a"), TextEdit::new(r.amount.as_str()));
                    }
                }
                Block::Columns { left, right } => {
                    self.block_edits.insert(format!("b{bi}-left"), TextEdit::new(left.as_str()));
                    self.block_edits.insert(format!("b{bi}-right"), TextEdit::new(right.as_str()));
                }
                Block::Code { lang, text } => {
                    self.block_edits.insert(format!("b{bi}-lang"), TextEdit::new(lang.as_str()));
                    self.block_edits.insert(format!("b{bi}-code"), TextEdit::new(text.as_str()));
                }
                Block::Raw { text } => {
                    self.block_edits.insert(format!("b{bi}-raw"), TextEdit::new(text.as_str()));
                }
                Block::Slide => {}
            }
        }
    }

    /// Pull edited text from `block_edits` back into `self.doc`, serialize to `code_edit`, and rerender.
    pub fn sync_block_edits_to_doc(&mut self) {
        for (bi, b) in self.doc.blocks.iter_mut().enumerate() {
            let get = |k: String| -> Option<String> { self.block_edits.get(&k).map(|e| e.text.clone()) };
            match b {
                Block::Cover { badge, title, subtitle, meta } => {
                    if let Some(v) = get(format!("b{bi}-badge")) { *badge = v; }
                    if let Some(v) = get(format!("b{bi}-title")) { *title = v; }
                    if let Some(v) = get(format!("b{bi}-sub")) { *subtitle = v; }
                    if let Some(v) = get(format!("b{bi}-meta")) { *meta = v; }
                }
                Block::Heading { text, .. } | Block::Paragraph { text } => {
                    if let Some(v) = get(format!("b{bi}-text")) { *text = v; }
                }
                Block::Bullets { items } | Block::Numbered { items } => {
                    for (ii, it) in items.iter_mut().enumerate() {
                        if let Some(v) = get(format!("b{bi}-it{ii}")) { *it = v; }
                    }
                }
                Block::Kpi { items } => {
                    for (ii, it) in items.iter_mut().enumerate() {
                        if let Some(v) = get(format!("b{bi}-k{ii}-l")) { it.label = v; }
                        if let Some(v) = get(format!("b{bi}-k{ii}-v")) { it.value = v; }
                        if let Some(v) = get(format!("b{bi}-k{ii}-d")) { it.delta = v; }
                    }
                }
                Block::Table { rows, .. } => {
                    for (ri, r) in rows.iter_mut().enumerate() {
                        for (ci, c) in r.iter_mut().enumerate() {
                            if let Some(v) = get(format!("b{bi}-t{ri}-{ci}")) { *c = v; }
                        }
                    }
                }
                Block::Chart { title, unit, bars, .. } => {
                    if let Some(v) = get(format!("b{bi}-ctitle")) { *title = v; }
                    if let Some(v) = get(format!("b{bi}-cunit")) { *unit = v; }
                    for (ii, bar) in bars.iter_mut().enumerate() {
                        if let Some(v) = get(format!("b{bi}-c{ii}-l")) { bar.label = v; }
                        if let Some(v) = get(format!("b{bi}-c{ii}-v")) { bar.value = v; }
                    }
                }
                Block::Callout { title, text, .. } => {
                    if let Some(v) = get(format!("b{bi}-ct")) { *title = v; }
                    if let Some(v) = get(format!("b{bi}-cx")) { *text = v; }
                }
                Block::Invoice { number, issued, due, terms, from, to, .. } => {
                    if let Some(v) = get(format!("b{bi}-num")) { *number = v; }
                    if let Some(v) = get(format!("b{bi}-iss")) { *issued = v; }
                    if let Some(v) = get(format!("b{bi}-due")) { *due = v; }
                    if let Some(v) = get(format!("b{bi}-trm")) { *terms = v; }
                    if let Some(v) = get(format!("b{bi}-frm")) { *from = v; }
                    if let Some(v) = get(format!("b{bi}-to")) { *to = v; }
                }
                Block::Totals { rows } => {
                    for (ri, r) in rows.iter_mut().enumerate() {
                        if let Some(v) = get(format!("b{bi}-r{ri}-l")) { r.label = v; }
                        if let Some(v) = get(format!("b{bi}-r{ri}-a")) { r.amount = v; }
                    }
                }
                Block::Columns { left, right } => {
                    if let Some(v) = get(format!("b{bi}-left")) { *left = v; }
                    if let Some(v) = get(format!("b{bi}-right")) { *right = v; }
                }
                Block::Code { lang, text } => {
                    if let Some(v) = get(format!("b{bi}-lang")) { *lang = v; }
                    if let Some(v) = get(format!("b{bi}-code")) { *text = v; }
                }
                Block::Raw { text } => {
                    if let Some(v) = get(format!("b{bi}-raw")) { *text = v; }
                }
                Block::Slide => {}
            }
        }
        let serialized = serialize_rdoc(&self.doc);
        self.code_edit = TextEdit::new(serialized.as_str());
        self.dirty = true;
        self.push_undo_snapshot();
        self.rerender();
    }

    pub fn commit_doc_change(&mut self, rebuild_fields: bool) {
        let serialized = serialize_rdoc(&self.doc);
        self.code_edit = TextEdit::new(serialized.as_str());
        self.dirty = true;
        self.push_undo_snapshot();
        if rebuild_fields {
            self.rebuild_block_edits();
        }
        self.rerender();
    }

    pub fn sync_from_code_edit(&mut self) {
        self.doc = parse_rdoc(&self.code_edit.text);
        self.title_edit = TextEdit::new(self.doc.title());
        self.dirty = true;
        self.push_undo_snapshot();
        self.rerender();
    }

    pub fn sync_title_edit(&mut self) {
        let t = self.title_edit.text.trim().to_string();
        if !t.is_empty() {
            self.doc.set_fm("title", t);
            let serialized = serialize_rdoc(&self.doc);
            self.code_edit = TextEdit::new(serialized.as_str());
            self.dirty = true;
            self.push_undo_snapshot();
            self.rerender();
        }
    }

    pub fn sync_footer_edit(&mut self) {
        let f = self.footer_edit.text.trim().to_string();
        if f.is_empty() {
            self.brand.footer = None;
        } else {
            self.brand.footer = Some(f.clone());
            self.doc.set_fm("footer", f);
        }
        let serialized = serialize_rdoc(&self.doc);
        self.code_edit = TextEdit::new(serialized.as_str());
        self.dirty = true;
        self.rerender();
    }

    pub fn push_undo_snapshot(&mut self) {
        let cur = self.code_edit.text.clone();
        if self.undo_stack.last().is_some_and(|last| last == &cur) {
            return;
        }
        self.undo_stack.push(cur);
        if self.undo_stack.len() > 64 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.undo_stack.len() > 1
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self) {
        if self.undo_stack.len() <= 1 {
            return;
        }
        if let Some(cur) = self.undo_stack.pop() {
            self.redo_stack.push(cur);
        }
        if let Some(prev) = self.undo_stack.last().cloned() {
            self.restore_raw(&prev);
            self.push_toast("Undid last change", None, None);
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(next.clone());
            self.restore_raw(&next);
            self.push_toast("Redid change", None, None);
        }
    }

    pub fn restore_raw(&mut self, rdoc: &str) {
        self.code_edit = TextEdit::new(rdoc);
        self.doc = parse_rdoc(rdoc);
        self.sync_title_and_footer_from_doc();
        self.rebuild_block_edits();
        self.rerender();
    }

    pub fn load_template(&mut self, id: &str) {
        let Some(t) = find_template(id) else {
            return;
        };
        self.active_template_id = t.id.to_string();
        self.source_format = SourceFormat::Rdoc;
        self.brand = BrandKit::default();
        self.password_edit = TextEdit::new("");
        self.auto_toc = false;
        self.logo_name = None;
        self.file_path = None;
        self.dirty = false;
        self.active_page = 0;
        self.popover = None;
        self.modal = None;
        self.active_rail = RailSection::Documents;
        self.workspace_view = WorkspaceView::EditorCanvas;
        self.restore_raw(t.content);
        self.undo_stack = vec![t.content.to_string()];
        self.redo_stack.clear();
        self.push_toast(
            format!("Loaded {}", t.name),
            Some(format!("{} · {:.1} ms", t.badge, self.pdf_ms)),
            None,
        );
    }

    pub fn load_rdoc_file(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(content) => {
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                self.source_format = match ext.as_str() {
                    "md" | "markdown" | "mdx" => SourceFormat::Markdown,
                    "html" | "htm" => SourceFormat::Html,
                    _ => SourceFormat::Rdoc,
                };
                self.file_path = Some(path.clone());
                self.dirty = false;
                self.active_page = 0;
                self.popover = None;
                self.restore_raw(&content);
                self.undo_stack = vec![content];
                self.redo_stack.clear();
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("document.rdoc");
                self.push_toast(format!("Opened {name}"), Some(self.source_format.full_label().into()), None);
            }
            Err(e) => {
                self.push_toast("Could not open file", Some(e.to_string()), None);
            }
        }
    }

    /// Compile the active source (`MD`, `HTML`, or `RDOC`) into canonical `.rdoc` for rendering & export.
    pub fn effective_rdoc(&self) -> String {
        let src = self.code_edit.text.as_str();
        match self.source_format {
            SourceFormat::Markdown => markdown_to_rdoc(src, self.auto_toc),
            SourceFormat::Html => html_to_rdoc(src),
            SourceFormat::Rdoc => {
                if self.auto_toc && !src.contains(":::toc") {
                    format!("{src}\n")
                } else {
                    src.to_string()
                }
            }
        }
    }

    pub fn set_source_format(&mut self, fmt: SourceFormat) {
        if self.source_format == fmt {
            return;
        }
        self.source_format = fmt;
        match fmt {
            SourceFormat::Markdown if self.code_edit.text.contains(":::cover") => {
                let sample = "# Product Engineering Spec\n\n[TOC]\n\n> [!TIP]\n> Paste any GitHub Markdown here — RattleDoc renders Auto-TOC, PDF bookmarks, vector LaTeX math, and syntax-highlighted code in milliseconds.[^1]\n\n## 1. Core Formulation\n\n$$\\mathcal{L}(\\theta) = \\sum_{i=1}^{n} \\frac{\\sqrt{x_i^2 + \\epsilon}}{n} \\tag{1}$$\n\n## 2. Implementation\n\n```rust\npub fn render_fast(md: &str) -> Vec<u8> {\n    rattledoc::compile_markdown(md) // ~3.4 ms\n}\n```\n\n[^1]: Rendered with pure-Rust HarfBuzz and zero Chromium.\n";
                self.restore_raw(sample);
            }
            SourceFormat::Html if !self.code_edit.text.trim_start().starts_with('<') => {
                let sample = "<!DOCTYPE html>\n<html><head><title>HTML Print Brief</title>\n<style>\n@page { size: a4; margin: 16mm; @bottom-center { content: \"HTML Print Brief · Page \" counter(page) \" of \" counter(pages); } }\n.grid { display: flex; } .kpi { background: #f8fafc; }\n</style></head><body>\n<h1>Zero-Chrome HTML to PDF</h1>\n<p>Standard HTML5 + CSS with inline vector SVG and <strong>HarfBuzz</strong> typography.</p>\n<div class=\"grid\"><div class=\"kpi\"><h3>Latency</h3><p>3.4 ms</p></div><div class=\"kpi\"><h3>Memory</h3><p>4.3 MB</p></div><div class=\"kpi\"><h3>Speedup</h3><p>177x vs Chrome</p></div></div>\n<table><thead><tr><th>Metric</th><th>RattleDoc</th><th>Chrome</th></tr></thead><tbody><tr><td>Cold Start</td><td>6.5 ms</td><td>2,388 ms</td></tr><tr><td>Peak RAM</td><td>12 MB</td><td>142 MB</td></tr></tbody></table>\n</body></html>\n";
                self.restore_raw(sample);
            }
            _ => {
                self.rerender();
            }
        }
        self.push_toast(format!("Switched to {} mode", fmt.full_label()), None, None);
    }

    pub fn is_security_active(&self) -> bool {
        self.brand.pdfa3 || self.brand.encrypt.is_some() || self.auto_toc
    }

    pub fn toggle_pdfa3(&mut self) {
        self.brand.pdfa3 = !self.brand.pdfa3;
        let lbl = if self.brand.pdfa3 { "PDF/A-3b archival enabled" } else { "PDF/A-3b disabled" };
        self.push_toast(lbl, None, None);
    }

    pub fn toggle_auto_toc(&mut self) {
        self.auto_toc = !self.auto_toc;
        self.rerender();
        let lbl = if self.auto_toc { "Auto-TOC enabled" } else { "Auto-TOC disabled" };
        self.push_toast(lbl, None, None);
    }

    pub fn sync_password_edit(&mut self) {
        let pw = self.password_edit.text.trim().to_string();
        if pw.is_empty() {
            self.brand.encrypt = None;
        } else {
            self.brand.encrypt = Some(PdfEncryptOptions::with_passwords(&pw, None));
        }
    }

    pub fn submit_prompt(&mut self) {
        let raw = self.prompt_edit.text.trim().to_string();
        if raw.is_empty() {
            return;
        }
        if raw.starts_with('/') {
            let cmd = raw.split_whitespace().next().unwrap_or("");
            self.insert_slash_snippet(cmd);
            self.prompt_edit = TextEdit::new("");
            return;
        }
        self.push_undo_snapshot();
        let mut next = self.code_edit.text.clone();
        if !next.ends_with('\n') {
            next.push('\n');
        }
        next.push('\n');
        next.push_str(&raw);
        next.push('\n');
        self.prompt_edit = TextEdit::new("");
        self.popover = None;
        self.restore_raw(&next);
        self.dirty = true;
        self.push_undo_snapshot();
        self.push_toast("Added to document", Some(format!("{:.1} ms", self.pdf_ms)), None);
    }

    pub fn insert_slash_snippet(&mut self, cmd: &str) {
        let snippet = match cmd {
            "/canvas" | "canvas" => "\n:::canvas\nwidth: 460\nheight: 150\ncaption: HTML5 Canvas 2D Telemetry Waveform\nctx.fillStyle = '#0B0E14';\nctx.fillRect(0, 0, width, height);\nctx.strokeStyle = '#38BDF8';\nctx.lineWidth = 2.2;\nctx.beginPath();\nfor (let i = 0; i <= 44; i++) {\n  const x = 16 + i * 9.8;\n  const y = 78 + Math.sin(i * 0.32 + frame * 0.004) * 34;\n  if (i === 0) { ctx.moveTo(x, y); } else { ctx.lineTo(x, y); }\n}\nctx.stroke();\nctx.fillStyle = '#F8FAFC';\nctx.font = 'bold 11px Inter';\nctx.fillText('Live Canvas 2D Vector Signal', 16, 22);\n:::\n",
            "/chartjs" | "chartjs" => "\n:::chartjs\nwidth: 460\nheight: 175\ncaption: Multi-Series Chart.js Comparison\n{\n  type: 'line',\n  data: {\n    labels: ['Q1', 'Q2', 'Q3', 'Q4'],\n    datasets: [\n      { label: 'Actual ($K)', data: [180, 310, 490, 740], borderColor: '#2563EB', fill: true, tension: 0.4 },\n      { label: 'Target ($K)', data: [200, 290, 420, 610], borderColor: '#10B981', fill: false, tension: 0.35 }\n    ]\n  },\n  options: { plugins: { title: { text: 'Quarterly Growth Trajectory' } } }\n}\n:::\n",
            "/3d" | "3d" | "/webgl" | "webgl" => "\n:::3d\nwidth: 460\nheight: 200\nscene: surface\npalette: cobalt\ntitle: 3D Volatility & Loss Surface\nyaw: 38\npitch: 28\ngrid: 16\ncaption: Pure-Rust Painter-Sorted 3D WebGL Surface\n:::\n",
            "/math" | "math" => "\n$$\n\\mathcal{L}(\\theta) = \\sum_{i=1}^{n} \\frac{\\sqrt{x_i^2 + \\epsilon}}{n} \\tag{1}\n$$\n",
            "/code" | "code" => "\n```rust\npub fn render_fast(input: &str) -> Vec<u8> {\n    // Zero-Chrome vector layout (~3.4 ms)\n    rattledoc::compile(input)\n}\n```\n",
            "/toc" | "toc" => "\n:::toc\n:::\n",
            "/chart" | "chart" => "\n:::chart bar\ntitle: Quarterly Throughput\nunit: k/s\nQ1 | 240 | #2563EB\nQ2 | 410 | #0284C7\nQ3 | 680 | #0EA5E9\nQ4 | 920 | #2563EB\n:::\n",
            "/kpi" | "kpi" => "\n:::kpi\nLatency | 3.4 ms | -99.7% | up\nMemory | 4.3 MB | 33x leaner | up\nThroughput | 7.8k/s | Batch | up\n:::\n",
            "/table" | "table" => "\n:::table\nalign: l,r,r\nComponent | Latency | Footprint\nRattleDoc | 3.4 ms | 4.0 MB\nTypst | 208 ms | 27 MB\nChrome | 1,151 ms | 142 MB\n:::\n",
            "/callout" | "callout" => "\n:::callout info\ntitle: Key Insight\nDeterministic fixed-point layout guarantees identical page breaks across macOS, Linux, and Windows.\n:::\n",
            "/qr" | "qr" => "\n:::qr\ndata: https://github.com/codejunkie99/rattledoc\nsize: 84\nalign: right\ncaption: Scan to open\n:::\n",
            "/signature" | "/sig" | "signature" => "\n:::signature\nAlex Rivera | Principal Architect | 2026-12-21\nElena Vance | VP Engineering | 2026-12-21\n:::\n",
            "/svg" | "svg" => "\n:::svg\nwidth: 440\nheight: 110\ncaption: Vector Architecture Diagram\n<svg viewBox=\"0 0 440 110\" xmlns=\"http://www.w3.org/2000/svg\">\n  <rect x=\"10\" y=\"24\" width=\"110\" height=\"60\" rx=\"10\" fill=\"#EFF6FF\" stroke=\"#2563EB\" stroke-width=\"1.5\"/>\n  <rect x=\"164\" y=\"24\" width=\"112\" height=\"60\" rx=\"10\" fill=\"#F0FDF4\" stroke=\"#16A34A\" stroke-width=\"1.5\"/>\n  <rect x=\"320\" y=\"24\" width=\"110\" height=\"60\" rx=\"10\" fill=\"#FAF5FF\" stroke=\"#7C3AED\" stroke-width=\"1.5\"/>\n  <line x1=\"120\" y1=\"54\" x2=\"164\" y2=\"54\" stroke=\"#64748B\" stroke-width=\"1.5\"/>\n  <line x1=\"276\" y1=\"54\" x2=\"320\" y2=\"54\" stroke=\"#64748B\" stroke-width=\"1.5\"/>\n</svg>\n:::\n",
            "/page" | "/slide" | "page" => "\n===\n\n# New Page\n\nStart writing here or insert blocks from Math/SVG.\n",
            _ => {
                self.push_toast(format!("Unknown command {cmd}"), Some("Try /canvas, /chartjs, /3d, /math, /code, /toc, /chart, /kpi, /table, /qr, /sig, /page".into()), None);
                return;
            }
        };
        self.push_undo_snapshot();
        let mut next = self.code_edit.text.clone();
        if !next.ends_with('\n') {
            next.push('\n');
        }
        next.push_str(snippet);
        self.popover = None;
        self.restore_raw(&next);
        self.dirty = true;
        self.push_undo_snapshot();
        if !self.pages.is_empty() {
            self.active_page = self.pages.len() - 1;
        }
        self.push_toast(format!("Inserted {cmd}"), Some(format!("{:.1} ms", self.pdf_ms)), None);
    }

    pub fn load_logo_file(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.brand.logo_base64 = Some(base64_encode(&bytes));
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("logo.jpg")
                    .to_string();
                self.logo_name = Some(name.clone());
                self.rerender();
                self.push_toast("Brand logo attached", Some(name), None);
            }
            Err(e) => {
                self.push_toast("Failed to load logo", Some(e.to_string()), None);
            }
        }
    }

    fn compute_page_labels(effective_rdoc: &str, page_count: usize) -> Vec<String> {
        let mut headings: Vec<String> = Vec::new();
        let mut has_cover = false;
        let mut has_math = false;
        let mut has_code = false;
        let mut has_table_or_kpi = false;
        let mut in_code = false;
        for line in effective_rdoc.lines() {
            let t = line.trim();
            if t.starts_with("```") {
                in_code = !in_code;
                has_code = true;
                continue;
            }
            if in_code { continue; }
            if t.starts_with(":::cover") { has_cover = true; }
            if t.starts_with("$$") || t.starts_with(":::math") { has_math = true; }
            if t.starts_with(":::kpi") || t.starts_with(":::chart") || t.starts_with(":::table") { has_table_or_kpi = true; }
            if let Some(h) = t.strip_prefix("# ").or_else(|| t.strip_prefix("## ")) {
                let clean = h.trim().trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ').trim();
                if !clean.is_empty() && !clean.eq_ignore_ascii_case("table of contents") {
                    headings.push(clean.to_ascii_uppercase());
                }
            }
        }
        let mut labels = Vec::with_capacity(page_count);
        for i in 0..page_count {
            let num = format!("{:02}", i + 1);
            let tag = if i == 0 && has_cover {
                "COVER".to_string()
            } else if i == 1 && has_math && has_code {
                "MATH & CODE".to_string()
            } else if i + 1 == page_count && effective_rdoc.contains("Footnotes") {
                "EVALUATION".to_string()
            } else if i + 1 == page_count && has_table_or_kpi && headings.len() <= i {
                "METRICS".to_string()
            } else if let Some(h) = headings.get(i) {
                let mut short = String::new();
                for word in h.split_whitespace() {
                    if !short.is_empty() && short.len() + 1 + word.len() > 16 {
                        break;
                    }
                    if !short.is_empty() {
                        short.push(' ');
                    }
                    short.push_str(word);
                }
                if short.is_empty() {
                    h.chars().take(16).collect()
                } else {
                    short
                }
            } else {
                format!("PAGE {}", i + 1)
            };
            labels.push(format!("{num} / {tag}"));
        }
        labels
    }

    pub fn rerender(&mut self) {
        let effective = self.effective_rdoc();
        // Measure real vector PDF engine latency & exact output KB alongside Retina canvas preview
        let (pdf, pdf_ms) = render_pdf_native(&effective, &self.brand);
        self.pdf_ms = pdf_ms;
        self.pdf_size_kb = (pdf.len() as f64) / 1024.0;
        let (rendered, ms) = render_pages_rgba(&effective, &self.brand);
        self.render_ms = ms;
        let count = rendered.len();
        self.page_labels = Self::compute_page_labels(&effective, count);
        self.page_dims.clear();

        if self.pages.len() != count {
            self.pages = rendered
                .into_iter()
                .map(|pg| {
                    self.page_dims.push((pg.width, pg.height));
                    Pixels::from_rgba(pg.width, pg.height, pg.rgba)
                })
                .collect();
        } else {
            for (i, pg) in rendered.into_iter().enumerate() {
                self.page_dims.push((pg.width, pg.height));
                self.pages[i].set(pg.width, pg.height, pg.rgba);
            }
        }
        if self.active_page >= self.pages.len() && !self.pages.is_empty() {
            self.active_page = self.pages.len() - 1;
        }
    }

    pub fn set_editor_mode(&mut self, mode: EditorMode) {
        if self.editor_mode == mode {
            return;
        }
        if mode == EditorMode::Visual {
            self.doc = parse_rdoc(&self.code_edit.text);
            self.rebuild_block_edits();
        }
        self.editor_mode = mode;
    }

    pub fn toggle_popover(&mut self, pop: ActivePopover) {
        if self.popover == Some(pop) {
            self.popover = None;
        } else {
            self.popover = Some(pop);
        }
    }

    pub fn add_slide(&mut self) {
        self.push_undo_snapshot();
        let new_idx = self.doc.add_blank_page();
        self.active_page = new_idx;
        self.commit_doc_change(true);
        self.push_toast(format!("Added Slide {}", new_idx + 1), None, None);
    }

    pub fn delete_slide(&mut self, idx: usize) {
        if self.doc.page_count() <= 1 {
            self.push_toast("Cannot delete last slide", None, None);
            return;
        }
        let prev = self.code_edit.text.clone();
        self.push_undo_snapshot();
        if self.doc.delete_page(idx) {
            if self.active_page >= self.doc.page_count() {
                self.active_page = self.doc.page_count().saturating_sub(1);
            }
            self.commit_doc_change(true);
            self.push_toast(
                format!("Deleted Slide {}", idx + 1),
                Some("Click Undo to restore".into()),
                Some(prev),
            );
        }
    }

    pub fn move_slide(&mut self, from: usize, to: usize) {
        self.push_undo_snapshot();
        if self.doc.move_page(from, to) {
            self.active_page = to;
            self.commit_doc_change(true);
        }
    }

    pub fn insert_block(&mut self, kind: &str) {
        self.push_undo_snapshot();
        let block = RdocDoc::preset_block(kind);
        let label = block.kind_label();
        self.doc.insert_block_on_page(self.active_page, block);
        self.popover = None;
        self.commit_doc_change(true);
        self.push_toast(format!("Added {label}"), None, None);
    }

    pub fn delete_block(&mut self, idx: usize) {
        if idx >= self.doc.blocks.len() {
            return;
        }
        let prev = self.code_edit.text.clone();
        let label = self.doc.blocks[idx].kind_label();
        self.push_undo_snapshot();
        self.doc.blocks.remove(idx);
        self.commit_doc_change(true);
        self.push_toast(
            format!("Removed {label}"),
            Some("Click Undo to restore".into()),
            Some(prev),
        );
    }

    pub fn move_block(&mut self, idx: usize, delta: isize) {
        let next = idx as isize + delta;
        if next < 0 || next as usize >= self.doc.blocks.len() {
            return;
        }
        self.push_undo_snapshot();
        self.doc.blocks.swap(idx, next as usize);
        self.commit_doc_change(true);
    }

    pub fn switch_currency(&mut self, sym: &str, code: &str) {
        self.push_undo_snapshot();
        let updated = switch_currency_in_rdoc(&self.code_edit.text, sym, code);
        self.restore_raw(&updated);
        self.dirty = true;
        self.push_undo_snapshot();
        self.push_toast(
            format!("Currency switched to {code}"),
            Some(format!("Symbol: {}", sym.trim())),
            None,
        );
    }

    pub fn auto_sum_block(&mut self, totals_idx: usize) {
        self.push_undo_snapshot();
        if let Some(total) = auto_sum_totals(&mut self.doc, totals_idx) {
            self.commit_doc_change(true);
            self.push_toast("Recalculated invoice totals", Some(format!("Total: {total}")), None);
        } else {
            self.push_toast("No line-item table found to sum", None, None);
        }
    }

    pub fn add_kpi_item(&mut self, bi: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Kpi { items }) = self.doc.blocks.get_mut(bi) {
            items.push(KpiItem {
                label: "New Metric".into(),
                value: "100%".into(),
                delta: "+12%".into(),
                tone: "up".into(),
            });
            self.commit_doc_change(true);
        }
    }

    pub fn cycle_kpi_tone(&mut self, bi: usize, ii: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Kpi { items }) = self.doc.blocks.get_mut(bi) {
            if let Some(it) = items.get_mut(ii) {
                it.tone = match it.tone.as_str() {
                    "up" => "down".into(),
                    "down" => "neutral".into(),
                    _ => "up".into(),
                };
                self.commit_doc_change(false);
            }
        }
    }

    pub fn add_list_item(&mut self, bi: usize) {
        self.push_undo_snapshot();
        match self.doc.blocks.get_mut(bi) {
            Some(Block::Bullets { items }) | Some(Block::Numbered { items }) => {
                items.push("New item".into());
                self.commit_doc_change(true);
            }
            _ => {}
        }
    }

    pub fn add_table_row(&mut self, bi: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Table { rows, .. }) = self.doc.blocks.get_mut(bi) {
            let cols = rows.first().map(|r| r.len()).unwrap_or(2).max(1);
            rows.push(vec!["—".into(); cols]);
            self.commit_doc_change(true);
        }
    }

    pub fn add_table_col(&mut self, bi: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Table { rows, .. }) = self.doc.blocks.get_mut(bi) {
            for (ri, r) in rows.iter_mut().enumerate() {
                r.push(if ri == 0 { "Column".into() } else { "—".into() });
            }
            self.commit_doc_change(true);
        }
    }

    pub fn add_chart_bar(&mut self, bi: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Chart { bars, .. }) = self.doc.blocks.get_mut(bi) {
            bars.push(ChartBar {
                label: format!("Q{}", bars.len() + 1),
                value: "1000".into(),
                color: "#2563EB".into(),
            });
            self.commit_doc_change(true);
        }
    }

    pub fn add_total_row(&mut self, bi: usize) {
        self.push_undo_snapshot();
        if let Some(Block::Totals { rows }) = self.doc.blocks.get_mut(bi) {
            rows.push(TotalRow {
                label: "Adjustment".into(),
                amount: "$0.00".into(),
            });
            self.commit_doc_change(true);
        }
    }

    pub fn set_theme(&mut self, theme: &str) {
        self.brand.theme = Some(theme.to_string());
        self.doc.set_fm("theme", theme.to_string());
        self.commit_doc_change(false);
    }

    pub fn set_page_preset(&mut self, page: &str) {
        self.brand.page = Some(page.to_string());
        self.doc.set_fm("page", page.to_string());
        self.commit_doc_change(false);
    }

    pub fn set_doc_mode(&mut self, mode: &str) {
        self.doc.set_fm("mode", mode.to_string());
        self.commit_doc_change(false);
    }

    pub fn set_accent_color(&mut self, hex: &str) {
        self.brand.accent = Some(hex.to_string());
        self.rerender();
    }

    pub fn reset_brand_colors(&mut self) {
        self.brand.primary = None;
        self.brand.accent = None;
        self.brand.logo_base64 = None;
        self.logo_name = None;
        self.rerender();
        self.push_toast("Brand overrides reset", None, None);
    }

    pub fn zoom_in(&mut self) {
        self.zoom_pct = match self.zoom_pct {
            0 => 100,
            z => (z + 25).min(200),
        };
    }

    pub fn zoom_out(&mut self) {
        self.zoom_pct = match self.zoom_pct {
            0 => 75,
            z if z <= 75 => 0,
            z => z - 25,
        };
    }

    pub fn zoom_reset(&mut self) {
        self.zoom_pct = 0;
    }

    pub fn export_pdf_bytes(&self) -> (Vec<u8>, f64) {
        let eff = self.effective_rdoc();
        render_pdf_native(&eff, &self.brand)
    }

    pub fn export_pptx_bytes(&self) -> (Vec<u8>, f64) {
        let eff = self.effective_rdoc();
        let (bytes, _slides, ms) = render_pptx_native(&eff, &self.brand);
        (bytes, ms)
    }

    pub fn export_png_zip_bytes(&self) -> Vec<u8> {
        let eff = self.effective_rdoc();
        let (slides, _) = render_pngs_compressed(&eff, &self.brand);
        let entries: Vec<ZipEntry<'_>> = slides
            .iter()
            .map(|(n, d)| ZipEntry {
                name: n.as_str(),
                data: d.as_slice(),
            })
            .collect();
        build_zip(&entries)
    }

    pub fn export_bundle_zip_bytes(&self) -> Vec<u8> {
        let eff = self.effective_rdoc();
        let (pdf_bytes, _) = render_pdf_native(&eff, &self.brand);
        let (slides, _) = render_pngs_compressed(&eff, &self.brand);
        let mut entries: Vec<ZipEntry<'_>> = Vec::with_capacity(slides.len() + 2);
        entries.push(ZipEntry {
            name: "document.pdf",
            data: &pdf_bytes,
        });
        entries.push(ZipEntry {
            name: "source.rdoc",
            data: self.code_edit.text.as_bytes(),
        });
        for (n, d) in &slides {
            entries.push(ZipEntry {
                name: n.as_str(),
                data: d.as_slice(),
            });
        }
        build_zip(&entries)
    }

    pub fn safe_filename_stem(&self) -> String {
        let raw = self.doc.title();
        let slug: String = raw
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let trimmed = slug.trim_matches('-');
        if trimmed.is_empty() {
            "rattledoc".to_string()
        } else {
            trimmed.chars().take(48).collect()
        }
    }

    fn library_dir() -> Option<PathBuf> {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
        Some(PathBuf::from(home).join(".rattledoc").join("library"))
    }

    pub fn load_saved_library(&mut self) {
        self.saved_docs.clear();
        let Some(dir) = Self::library_dir() else { return };
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rdoc") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let parsed = parse_rdoc(&content);
                    let id = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("doc")
                        .to_string();
                    self.saved_docs.push(SavedDoc {
                        id,
                        title: parsed.title(),
                        pages: parsed.page_count(),
                        rdoc: content,
                        path: Some(path),
                    });
                }
            }
        }
        self.saved_docs.sort_by(|a, b| a.title.cmp(&b.title));
    }

    pub fn save_to_library(&mut self) {
        let stem = self.safe_filename_stem();
        let title = self.doc.title();
        let content = self.code_edit.text.clone();
        let pages = self.doc.page_count();
        let mut saved_path = None;
        if !self.headless {
            if let Some(dir) = Self::library_dir() {
                if std::fs::create_dir_all(&dir).is_ok() {
                    let p = dir.join(format!("{stem}.rdoc"));
                    if std::fs::write(&p, &content).is_ok() {
                        saved_path = Some(p);
                    }
                }
            }
        }
        if let Some(existing) = self.saved_docs.iter_mut().find(|d| d.id == stem) {
            existing.title = title.clone();
            existing.rdoc = content;
            existing.pages = pages;
            existing.path = saved_path;
        } else {
            self.saved_docs.push(SavedDoc {
                id: stem,
                title: title.clone(),
                rdoc: content,
                pages,
                path: saved_path,
            });
        }
        self.dirty = false;
        self.push_toast("Saved to Library", Some(title), None);
    }

    pub fn push_toast(
        &mut self,
        title: impl Into<String>,
        detail: Option<String>,
        undo_snapshot: Option<String>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            title: title.into(),
            detail,
            undo_snapshot,
        });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.retain(|t| t.id != id);
    }
}
