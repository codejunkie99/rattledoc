# RattleDoc Foundation Crates API Cheat Sheet (`os`, `model`, `metrics`)

> Compiled & verified via `/home/antigravity/rattle-engine/tools/rattle-stage0-build.sh` (`core + global + alloc + bump` cached).
> All pure crates use `#![targets("x86_64-linux")]` and `#![total]`, no `String` (use `Vec<u8>`, `&[u8]`, `&str`), and `#[derive(Clone, Copy)]` or `#[derive(Drop)]`.

## 1. Crate `os` (`crates/os/src/lib.rt`, deps: `global alloc`)
```rattle
pub fn get_args() -> Vec<&'static [u8]>
pub fn write_all(fd: u32, data: &[u8]) -> bool
pub fn write_stdout(data: &[u8]) -> bool
pub fn write_stderr(data: &[u8]) -> bool
pub fn read_all_fd(fd: u32) -> Vec<u8>
pub fn read_stdin() -> Vec<u8>
pub fn read_file(path: &[u8]) -> Result<Vec<u8>, u32>
pub fn write_file(path: &[u8], data: &[u8]) -> Result<(), u32>
pub fn exit_group(status: u8) -> !
pub fn join_slide_path(dir: &[u8], slide_num: u32) -> Vec<u8> // "<dir>/slide_01.png"
```

## 2. Crate `model` (`crates/model/src/lib.rt`, deps: `global alloc`)
All types below are re-exported at crate root (`use model::{...};`).

```rattle
// Colors & Themes (0=slate, 1=ocean, 2=forest, 3=warm, 4=dark)
pub struct Rgb { pub r: u8, pub g: u8, pub b: u8 }
// Rgb::WHITE, Rgb::BLACK, Rgb::new(r, g, b), Rgb::is_white(self) -> bool
pub struct Theme {
    pub bg: Rgb, pub surface: Rgb, pub primary: Rgb, pub accent: Rgb,
    pub text: Rgb, pub muted: Rgb, pub border: Rgb,
    pub info: Rgb, pub info_tint: Rgb, pub success: Rgb, pub success_tint: Rgb,
    pub warn: Rgb, pub warn_tint: Rgb, pub danger: Rgb, pub danger_tint: Rgb,
}
// Theme::slate(), ocean(), forest(), warm(), dark(), by_id(id: u8) -> Theme

// Enums (all #[derive(Clone, Copy)], match on variants; FontId::as_u8(self) -> u8 = 0..=3)
pub enum DocMode { Report, Deck, Invoice }
pub enum FontId { Sans, SansBold, SansItalic, Mono }
pub enum Align { Left, Center, Right }
pub enum CalloutKind { Info, Warn, Success, Quote }
pub enum ChartKind { Bar, HBar }
pub enum KpiTone { Neutral, Up, Down }

// Arena & Text Slices
pub struct TextSlice { pub start: u32, pub len: u32 } // TextSlice::EMPTY, new(), is_empty()
pub struct TextArena { pub bytes: Vec<u8> }
// TextArena::new(), push_bytes(&mut self, &[u8]) -> TextSlice,
// push_ascii_sanitized(&mut self, &[u8]) -> TextSlice, slice(&self, TextSlice) -> &[u8]

// PageDims (centipoints: 1 pt = 100 cpt; A4=59528x84189, Letter=61200x79200, 16x9=96000x54000)
pub struct PageDims { pub width: u32, pub height: u32, pub margin: u32, pub font_size: u32 }
// PageDims::new(raw_w, raw_h, raw_margin, raw_font_size), a4(), letter(), deck_16x9(),
// content_width(self) -> u32, content_height(self) -> u32

// Flat Arena-Indexed Document IR
pub struct Meta {
    pub mode: DocMode, pub dims: PageDims, pub theme: Theme,
    pub title: TextSlice, pub subtitle: TextSlice, pub author: TextSlice,
    pub date: TextSlice, pub header: TextSlice, pub footer: TextSlice,
}
pub struct InlineSpan { pub font: FontId, pub text: TextSlice, pub is_code: bool }
pub struct SpanRange { pub start: u32, pub len: u32 } // SpanRange::EMPTY
pub struct KpiItem { pub label: TextSlice, pub value: TextSlice, pub delta: TextSlice, pub tone: KpiTone }
pub struct ChartBar { pub label: TextSlice, pub value: u32, pub has_color: bool, pub color: Rgb }
pub struct TotalRow { pub label: TextSlice, pub amount: TextSlice, pub is_grand: bool }
pub struct ColSpec { pub blocks_start: u32, pub blocks_len: u32 }
pub enum Block {
    PageBreak, Divider,
    Heading { level: u8, spans_start: u32, spans_len: u32 },
    Paragraph { spans_start: u32, spans_len: u32 },
    BulletList { items_start: u32, items_len: u32 },
    NumberedList { items_start: u32, items_len: u32 },
    Cover { badge: TextSlice, title: TextSlice, subtitle: TextSlice, meta: TextSlice },
    Columns { cols_start: u32, cols_len: u32 },
    KpiRow { start: u32, len: u32 },
    Table { cols: u32, rows: u32, cells_start: u32, aligns_start: u32, aligns_len: u32 },
    Callout { kind: CalloutKind, title: TextSlice, spans_start: u32, spans_len: u32 },
    CodeBlock { lang: TextSlice, lines_start: u32, lines_len: u32 },
    Chart { kind: ChartKind, title: TextSlice, unit: TextSlice, max_val: u32, bars_start: u32, bars_len: u32 },
    InvoiceHeader { number: TextSlice, issued: TextSlice, due: TextSlice, currency: TextSlice,
                    from_start: u32, from_len: u32, to_start: u32, to_len: u32, terms: TextSlice },
    TotalsBox { rows_start: u32, rows_len: u32 },
}
pub struct Document {
    pub meta: Meta, pub text: TextArena, pub blocks: Vec<Block>,
    pub col_specs: Vec<ColSpec>, pub col_blocks: Vec<Block>, pub spans: Vec<InlineSpan>,
    pub list_items: Vec<SpanRange>, pub kpi_items: Vec<KpiItem>,
    pub table_cells: Vec<SpanRange>, pub table_aligns: Vec<Align>,
    pub code_lines: Vec<TextSlice>, pub chart_bars: Vec<ChartBar>,
    pub addr_lines: Vec<TextSlice>, pub total_rows: Vec<TotalRow>,
} // Document::new()

// Shared DisplayList IR + Verified Geometry Combinators
pub struct Rect { pub x: u32, pub y: u32, pub w: u32, pub h: u32 }
pub fn clamp_u32(val: u32, lo: u32, hi: u32) -> u32
pub fn clamp_rect(page_w: u32, page_h: u32, r: Rect) -> Rect
pub fn clamp_radius(radius: u32, w: u32, h: u32) -> u32
pub fn bezier_k(r: u32) -> u32
pub enum DisplayOp {
    FillRect { x: u32, y: u32, w: u32, h: u32, color: Rgb, alpha: u8 },
    StrokeRect { x: u32, y: u32, w: u32, h: u32, stroke_w: u32, color: Rgb },
    FillRoundedRect { x: u32, y: u32, w: u32, h: u32, radius: u32, color: Rgb, alpha: u8 },
    StrokeRoundedRect { x: u32, y: u32, w: u32, h: u32, radius: u32, stroke_w: u32, color: Rgb },
    Line { x1: u32, y1: u32, x2: u32, y2: u32, stroke_w: u32, color: Rgb },
    FillCircle { cx: u32, cy: u32, r: u32, color: Rgb },
    DrawText { x: u32, baseline_y: u32, font: FontId, font_size_cpt: u32, color: Rgb, text: TextSlice },
}
pub struct PageScene { pub width: u32, pub height: u32, pub bg: Rgb, pub ops: Vec<DisplayOp> } // PageScene::new()
pub struct DisplayList { pub pages: Vec<PageScene>, pub text: TextArena } // DisplayList::new()
```

## 3. Crate `metrics` (`crates/metrics/src/lib.rt`, deps: `global alloc model`)
```rattle
pub const HELVETICA_WIDTHS: [u16; 95]
pub const HELVETICA_BOLD_WIDTHS: [u16; 95]
pub const COURIER_WIDTH: u32 = 600
pub fn ascender_afm(font: FontId) -> u32
pub fn descender_afm(font: FontId) -> u32
pub fn baseline_offset_cpt(font: FontId, font_size_cpt: u32, line_h_cpt: u32) -> u32
pub fn afm_width(font: FontId, byte: u8) -> u32
pub fn afm_to_cpt(afm: u32, font_size_cpt: u32) -> u32
pub fn afm_sum_to_cpt(afm_sum: u64, font_size_cpt: u32) -> u32
pub fn char_width_cpt(font: FontId, byte: u8, font_size_cpt: u32) -> u32
pub fn sum_afm_widths(font: FontId, bytes: &[u8]) -> u64
pub fn measure_text_cpt(font: FontId, bytes: &[u8], font_size_cpt: u32) -> u32
pub fn next_wrap_end(font: FontId, bytes: &[u8], start: usize, max_w_cpt: u32, font_size_cpt: u32) -> usize
```
