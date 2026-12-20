// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::theme::{Rgb, Theme};
use crate::rt_core::model::{Align, CalloutKind, ChartKind, DocMode, FontId, KpiTone, PageDims, TextArena, TextSlice};

#[derive(Clone, Copy)]
pub struct Meta {
    pub mode: DocMode,
    pub dims: PageDims,
    pub theme: Theme,
    pub title: TextSlice,
    pub subtitle: TextSlice,
    pub author: TextSlice,
    pub date: TextSlice,
    pub header: TextSlice,
    pub footer: TextSlice,
    pub watermark: TextSlice,
}

impl Meta {
    pub fn default_report() -> Meta {
        Meta {
            mode: DocMode::Report,
            dims: PageDims::a4(),
            theme: Theme::slate(),
            title: TextSlice::EMPTY,
            subtitle: TextSlice::EMPTY,
            author: TextSlice::EMPTY,
            date: TextSlice::EMPTY,
            header: TextSlice::EMPTY,
            footer: TextSlice::EMPTY,
            watermark: TextSlice::EMPTY,
        }
    }
}

#[derive(Clone, Copy)]
pub struct InlineSpan {
    pub font: FontId,
    pub text: TextSlice,
    pub is_code: bool,
}

#[derive(Clone, Copy)]
pub struct SpanRange {
    pub start: u32,
    pub len: u32,
}

impl SpanRange {
    pub const EMPTY: SpanRange = SpanRange { start: 0, len: 0 };
}

#[derive(Clone, Copy)]
pub struct KpiItem {
    pub label: TextSlice,
    pub value: TextSlice,
    pub delta: TextSlice,
    pub tone: KpiTone,
}

#[derive(Clone, Copy)]
pub struct ChartBar {
    pub label: TextSlice,
    pub value: u32,
    pub has_color: bool,
    pub color: Rgb,
}

#[derive(Clone, Copy)]
pub struct TotalRow {
    pub label: TextSlice,
    pub amount: TextSlice,
    pub is_grand: bool,
}

#[derive(Clone, Copy)]
pub struct ProgressItem {
    pub label: TextSlice,
    pub value: u32,
    pub max_val: u32,
    pub right_label: TextSlice,
    pub has_color: bool,
    pub color: Rgb,
}

#[derive(Clone, Copy)]
pub struct TimelineItem {
    pub date: TextSlice,
    pub title: TextSlice,
    pub detail: TextSlice,
}

#[derive(Clone, Copy)]
pub struct SignatureParty {
    pub name: TextSlice,
    pub role: TextSlice,
    pub date: TextSlice,
}

#[derive(Clone, Copy)]
pub struct ColSpec {
    pub blocks_start: u32,
    pub blocks_len: u32,
}

/// Non-recursive block IR; nested containers index flat side-tables in `Document`.
#[derive(Clone, Copy)]
pub enum Block {
    PageBreak,
    Divider,
    Heading {
        level: u8,
        spans_start: u32,
        spans_len: u32,
    },
    Paragraph {
        spans_start: u32,
        spans_len: u32,
    },
    BulletList {
        items_start: u32,
        items_len: u32,
    },
    NumberedList {
        items_start: u32,
        items_len: u32,
    },
    Cover {
        badge: TextSlice,
        title: TextSlice,
        subtitle: TextSlice,
        meta: TextSlice,
    },
    Columns {
        cols_start: u32,
        cols_len: u32,
    },
    KpiRow {
        start: u32,
        len: u32,
    },
    Table {
        cols: u32,
        rows: u32,
        cells_start: u32,
        aligns_start: u32,
        aligns_len: u32,
    },
    Callout {
        kind: CalloutKind,
        title: TextSlice,
        spans_start: u32,
        spans_len: u32,
    },
    CodeBlock {
        lang: TextSlice,
        lines_start: u32,
        lines_len: u32,
    },
    Chart {
        kind: ChartKind,
        title: TextSlice,
        unit: TextSlice,
        max_val: u32,
        bars_start: u32,
        bars_len: u32,
    },
    InvoiceHeader {
        number: TextSlice,
        issued: TextSlice,
        due: TextSlice,
        currency: TextSlice,
        from_start: u32,
        from_len: u32,
        to_start: u32,
        to_len: u32,
        terms: TextSlice,
    },
    TotalsBox {
        rows_start: u32,
        rows_len: u32,
    },
    Progress {
        title: TextSlice,
        items_start: u32,
        items_len: u32,
    },
    Timeline {
        title: TextSlice,
        items_start: u32,
        items_len: u32,
    },
    Signature {
        left: SignatureParty,
        right: SignatureParty,
        has_right: bool,
    },
    MediaSlot {
        slot_id: u32,
        width_cpt: u32,
        height_cpt: u32,
        align: Align,
        caption: TextSlice,
    },
}


pub struct Document {
    pub meta: Meta,
    pub text: TextArena,
    pub blocks: Vec<Block>,
    pub col_specs: Vec<ColSpec>,
    pub col_blocks: Vec<Block>,
    pub spans: Vec<InlineSpan>,
    pub list_items: Vec<SpanRange>,
    pub kpi_items: Vec<KpiItem>,
    pub table_cells: Vec<SpanRange>,
    pub table_aligns: Vec<Align>,
    pub code_lines: Vec<TextSlice>,
    pub chart_bars: Vec<ChartBar>,
    pub addr_lines: Vec<TextSlice>,
    pub total_rows: Vec<TotalRow>,
    pub progress_items: Vec<ProgressItem>,
    pub timeline_items: Vec<TimelineItem>,
}

impl Document {
    pub fn new() -> Document {
        Document {
            meta: Meta::default_report(),
            text: TextArena::new(),
            blocks: Vec::new(),
            col_specs: Vec::new(),
            col_blocks: Vec::new(),
            spans: Vec::new(),
            list_items: Vec::new(),
            kpi_items: Vec::new(),
            table_cells: Vec::new(),
            table_aligns: Vec::new(),
            code_lines: Vec::new(),
            chart_bars: Vec::new(),
            addr_lines: Vec::new(),
            total_rows: Vec::new(),
            progress_items: Vec::new(),
            timeline_items: Vec::new(),
        }
    }
}
