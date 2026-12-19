//! Complete reactive application state for RattleDoc Studio (native Rune GPU app).

use std::collections::HashMap;
use std::path::PathBuf;

use rattledoc::media::{base64_encode, BrandKit};
use rattledoc::server::{render_pages_rgba, render_pdf_native, render_pngs_compressed, ICON_256};
use rattledoc::templates::{find_template, TEMPLATES};
use rattledoc::zip::{build_zip, ZipEntry};
use rune::{Image, ImageCache, Pixels, TextEdit, Waker};

use crate::rdoc_model::{
    auto_sum_totals, parse_rdoc, serialize_rdoc, switch_currency_in_rdoc, Block, ChartBar,
    KpiItem, RdocDoc, TotalRow,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorMode {
    Visual,
    Code,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StageMode {
    Canvas,
    Grid,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InspectorScope {
    ThisPage,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivePopover {
    Templates,
    Style,
    Export,
    Saved,
    AddBlock,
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
    // Document & two-way visual/code model
    pub doc: RdocDoc,
    pub active_template_id: String,
    pub title_edit: TextEdit,
    pub code_edit: TextEdit,
    pub footer_edit: TextEdit,
    pub block_edits: HashMap<String, TextEdit>,
    pub fallback_edit: TextEdit,
    pub file_path: Option<PathBuf>,
    pub dirty: bool,

    // Undo / Redo history
    pub undo_stack: Vec<String>,
    pub redo_stack: Vec<String>,

    // Brand Kit overrides
    pub brand: BrandKit,
    pub logo_name: Option<String>,

    // Rendered Retina Inter 4.1 pages (direct GPU Pixels)
    pub pages: Vec<Pixels>,
    pub page_dims: Vec<(u32, u32)>,
    pub active_page: usize,
    pub render_ms: f64,

    // Native icon & image cache
    pub image_cache: Option<ImageCache>,
    pub app_icon: Option<Image>,

    // UI chrome & panels
    pub editor_mode: EditorMode,
    pub stage_mode: StageMode,
    pub inspector_open: bool,
    pub inspector_scope: InspectorScope,
    pub zoom_pct: u16, // 0 = Fit, otherwise 75..=200
    pub popover: Option<ActivePopover>,
    pub modal: Option<ActiveModal>,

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
        let initial = &TEMPLATES[0];
        let mut s = Self {
            doc: parse_rdoc(initial.content),
            active_template_id: initial.id.to_string(),
            title_edit: TextEdit::new(""),
            code_edit: TextEdit::new(initial.content),
            footer_edit: TextEdit::new(""),
            block_edits: HashMap::new(),
            fallback_edit: TextEdit::new(""),
            file_path: None,
            dirty: false,
            undo_stack: vec![initial.content.to_string()],
            redo_stack: Vec::new(),
            brand: BrandKit::default(),
            logo_name: None,
            pages: Vec::new(),
            page_dims: Vec::new(),
            active_page: 0,
            render_ms: 0.0,
            image_cache: None,
            app_icon: None,
            editor_mode: EditorMode::Visual,
            stage_mode: StageMode::Canvas,
            inspector_open: true,
            inspector_scope: InspectorScope::ThisPage,
            zoom_pct: 0, // Fit
            popover: None,
            modal: None,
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
        let cache = ImageCache::new(waker);
        let icon = cache.load(ICON_256);
        self.app_icon = Some(icon);
        self.image_cache = Some(cache);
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
        self.brand = BrandKit::default();
        self.logo_name = None;
        self.file_path = None;
        self.dirty = false;
        self.active_page = 0;
        self.popover = None;
        self.modal = None;
        self.restore_raw(t.content);
        self.undo_stack = vec![t.content.to_string()];
        self.redo_stack.clear();
        self.push_toast(
            format!("Loaded {}", t.name),
            Some(format!("{} · {:.1} ms", t.badge, self.render_ms)),
            None,
        );
    }

    pub fn load_rdoc_file(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(content) => {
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
                self.push_toast(format!("Opened {name}"), None, None);
            }
            Err(e) => {
                self.push_toast("Could not open file", Some(e.to_string()), None);
            }
        }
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

    pub fn rerender(&mut self) {
        let (rendered, ms) = render_pages_rgba(&self.code_edit.text, &self.brand);
        self.render_ms = ms;
        let count = rendered.len();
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
        render_pdf_native(&self.code_edit.text, &self.brand)
    }

    pub fn export_png_zip_bytes(&self) -> Vec<u8> {
        let (slides, _) = render_pngs_compressed(&self.code_edit.text, &self.brand);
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
        let (pdf_bytes, _) = render_pdf_native(&self.code_edit.text, &self.brand);
        let (slides, _) = render_pngs_compressed(&self.code_edit.text, &self.brand);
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
