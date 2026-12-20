// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, Document, FontId, SpanRange, clamp_u32};
use crate::rt_core::layout::cursor::{
    LayoutCtx, contrast_on, is_deck, max_u32, min_u32, min_usize, pct_of, sub_sat_u32,
};
use crate::rt_core::layout::text::{draw_wrapped_text, wrap_spans};

fn cell_at(doc: &Document, cells_start: u32, cols: u32, r: u32, c: u32) -> SpanRange {
    let idx = (cells_start as usize) + (r as usize) * (cols as usize) + (c as usize);
    if idx < doc.table_cells.len() {
        doc.table_cells[idx]
    } else {
        SpanRange::EMPTY
    }
}

fn align_at(doc: &Document, aligns_start: u32, aligns_len: u32, c: u32) -> Align {
    if c < aligns_len {
        let idx = (aligns_start as usize) + (c as usize);
        if idx < doc.table_aligns.len() {
            return doc.table_aligns[idx];
        }
    }
    Align::Left
}

fn measure_cell_single_line(
    doc: &Document,
    sr: SpanRange,
    font_size: u32,
    is_header: bool,
) -> u32 {
    let total = doc.spans.len();
    let st = min_usize(sr.start as usize, total);
    let en = min_usize(st + sr.len as usize, total);
    let mut sum_w: u32 = 0;
    let mut i = st;
    while i < en {
        let sp = doc.spans[i];
        let font = if is_header {
            FontId::SansBold
        } else if sp.is_code {
            FontId::Mono
        } else {
            sp.font
        };
        let bytes = doc.text.slice(sp.text);
        sum_w += crate::rt_core::metrics::measure_text_cpt(font, bytes, font_size);
        i += 1;
    }
    sum_w
}

fn measure_cell_max_word(
    doc: &Document,
    sr: SpanRange,
    font_size: u32,
    is_header: bool,
) -> u32 {
    let total = doc.spans.len();
    let st = min_usize(sr.start as usize, total);
    let en = min_usize(st + sr.len as usize, total);
    let mut best_w: u32 = 0;
    let mut cur_w: u32 = 0;
    let mut i = st;
    while i < en {
        let sp = doc.spans[i];
        let font = if is_header {
            FontId::SansBold
        } else if sp.is_code {
            FontId::Mono
        } else {
            sp.font
        };
        let bytes = doc.text.slice(sp.text);
        let mut pos: usize = 0;
        while pos < bytes.len() {
            if bytes[pos] == b' ' {
                if cur_w > best_w {
                    best_w = cur_w;
                }
                cur_w = 0;
                pos += 1;
            } else {
                let ws = pos;
                while pos < bytes.len() && bytes[pos] != b' ' {
                    pos += 1;
                }
                cur_w += crate::rt_core::metrics::measure_text_cpt(font, &bytes[ws..pos], font_size);
            }
        }
        i += 1;
    }
    if cur_w > best_w {
        best_w = cur_w;
    }
    best_w
}

fn scan_col_metrics(
    doc: &Document,
    cols: u32,
    rows: u32,
    cells_start: u32,
    cell_fs: u32,
) -> (Vec<u32>, Vec<u32>) {
    let mut max_w = Vec::new();
    let mut min_w = Vec::new();
    let mut c: u32 = 0;
    while c < cols {
        max_w.push(0u32);
        min_w.push(0u32);
        c += 1;
    }
    let mut r: u32 = 0;
    while r < rows {
        let mut col: u32 = 0;
        while col < cols {
            let sr = cell_at(doc, cells_start, cols, r, col);
            let w = measure_cell_single_line(doc, sr, cell_fs, r == 0);
            if w > max_w[col as usize] {
                max_w[col as usize] = w;
            }
            let mw = measure_cell_max_word(doc, sr, cell_fs, r == 0);
            if mw > min_w[col as usize] {
                min_w[col as usize] = mw;
            }
            col += 1;
        }
        r += 1;
    }
    (max_w, min_w)
}

/// Computes proportional column widths satisfying exact conservation:
/// `result.len() == cols`, every `col_w >= 1`, and `sum(result) == avail_w`.
pub fn compute_col_widths(
    doc: &Document,
    cols: u32,
    rows: u32,
    cells_start: u32,
    avail_w: u32,
    pad_x: u32,
    cell_fs: u32,
) -> Vec<u32>
{
    let n = cols as usize;
    let (max_w, min_word_w) = scan_col_metrics(doc, cols, rows, cells_start, cell_fs);
    let base_min = max_u32(min_u32(2000, avail_w / cols), 1);
    let word_cap = max_u32(pct_of(avail_w, 28), base_min);

    let mut floors = Vec::new();
    let mut sum_floors: u64 = 0;
    let mut i: usize = 0;
    while i < n {
        let capped_word = min_u32(min_word_w[i], word_cap);
        let fl = clamp_u32(capped_word + 2 * pad_x + 160, base_min, avail_w);
        floors.push(fl);
        sum_floors += fl as u64;
        i += 1;
    }

    let mut widths = Vec::new();
    let mut used: u32 = 0;
    if sum_floors <= (avail_w as u64) {
        let pool = sub_sat_u32(avail_w, sum_floors as u32);
        let mut extras = Vec::new();
        let mut sum_ex: u64 = 0;
        i = 0;
        while i < n {
            let want = clamp_u32(max_w[i] + 2 * pad_x, floors[i], avail_w);
            let ex = sub_sat_u32(want, floors[i]);
            extras.push(ex);
            sum_ex += ex as u64;
            i += 1;
        }
        i = 0;
        while i < n {
            let share = if sum_ex > 0 {
                (((extras[i] as u64) * (pool as u64)) / sum_ex) as u32
            } else {
                0
            };
            let w = floors[i] + share;
            widths.push(w);
            used += w;
            i += 1;
        }
    } else {
        let dist_pool = sub_sat_u32(avail_w, cols);
        i = 0;
        while i < n {
            let share = (((floors[i] as u64) * (dist_pool as u64)) / sum_floors) as u32;
            let w = 1 + share;
            widths.push(w);
            used += w;
            i += 1;
        }
    }

    // Exact remainder absorption matching `verification/src/Layout.antt`:
    let rem = sub_sat_u32(avail_w, used);
    let q = rem / cols;
    let r_mod = (rem % cols) as usize;
    i = 0;
    while i < n {
        widths[i] = widths[i] + q + if i < r_mod { 1 } else { 0 };
        i += 1;
    }
    widths
}

fn measure_row_height(
    doc: &Document,
    cols: u32,
    cells_start: u32,
    col_widths: &[u32],
    row_idx: u32,
    pad_x: u32,
    pad_y: u32,
    cell_fs: u32,
    line_h: u32,
) -> u32 {
    let is_hdr = row_idx == 0;
    let mut max_lines: u32 = 1;
    let mut c: u32 = 0;
    while c < cols {
        let sr = cell_at(doc, cells_start, cols, row_idx, c);
        let inner_w = max_u32(sub_sat_u32(col_widths[c as usize], 2 * pad_x), 400);
        let wt = wrap_spans(doc, sr.start, sr.len, inner_w, cell_fs, is_hdr, FontId::SansBold);
        let lc = wt.line_count() as u32;
        if lc > max_lines {
            max_lines = lc;
        }
        c += 1;
    }
    max_lines * line_h + 2 * pad_y
}

fn emit_table_row(
    ctx: &mut LayoutCtx,
    doc: &Document,
    cols: u32,
    cells_start: u32,
    aligns_start: u32,
    aligns_len: u32,
    col_widths: &[u32],
    row_idx: u32,
    row_h: u32,
    pad_x: u32,
    pad_y: u32,
    cell_fs: u32,
    line_h: u32,
) {
    let is_hdr = row_idx == 0;
    let y = ctx.cursor_y;
    let bg = if is_hdr {
        ctx.theme.primary
    } else if row_idx % 2 == 0 {
        ctx.theme.surface
    } else {
        ctx.theme.bg
    };
    let fg = if is_hdr {
        contrast_on(ctx.theme.primary)
    } else {
        ctx.theme.text
    };

    ctx.emit_fill_rect(ctx.region_x, y, ctx.region_w, row_h, bg, 255);

    let mut cx = ctx.region_x;
    let mut c: u32 = 0;
    while c < cols {
        let cw = col_widths[c as usize];
        let sr = cell_at(doc, cells_start, cols, row_idx, c);
        let inner_w = max_u32(sub_sat_u32(cw, 2 * pad_x), 400);
        let wt = wrap_spans(doc, sr.start, sr.len, inner_w, cell_fs, is_hdr, FontId::SansBold);
        let align = align_at(doc, aligns_start, aligns_len, c);
        draw_wrapped_text(
            ctx,
            doc,
            &wt,
            cx + pad_x,
            inner_w,
            y + pad_y,
            line_h,
            cell_fs,
            fg,
            align,
        );
        cx += cw;
        c += 1;
    }

    let line_col = if is_hdr { ctx.theme.primary } else { ctx.theme.border };
    ctx.emit_line(
        ctx.region_x,
        y + row_h,
        ctx.region_x + ctx.region_w,
        y + row_h,
        50,
        line_col,
    );
    ctx.advance_y(row_h);
}

fn close_table_segment_frame(ctx: &mut LayoutCtx, seg_top_y: u32) {
    if ctx.cursor_y > seg_top_y {
        let seg_h = ctx.cursor_y - seg_top_y;
        ctx.emit_stroke_rect(ctx.region_x, seg_top_y, ctx.region_w, seg_h, 60, ctx.theme.border);
    }
}

fn emit_table_body_rows(
    ctx: &mut LayoutCtx,
    doc: &Document,
    cols: u32,
    rows: u32,
    cells_start: u32,
    aligns_start: u32,
    aligns_len: u32,
    col_widths: &[u32],
    hdr_h: u32,
    pad_x: u32,
    pad_y: u32,
    cell_fs: u32,
    line_h: u32,
    mut seg_top_y: u32,
) -> u32 {
    let deck = is_deck(ctx.mode);
    let mut r: u32 = 1;
    while r < rows {
        let row_h = measure_row_height(doc, cols, cells_start, col_widths, r, pad_x, pad_y, cell_fs, line_h);
        if !deck && ctx.cursor_y > ctx.content_top && ctx.cursor_y + row_h > ctx.content_bottom {
            close_table_segment_frame(ctx, seg_top_y);
            ctx.break_page();
            seg_top_y = ctx.cursor_y;
            emit_table_row(ctx, doc, cols, cells_start, aligns_start, aligns_len, col_widths, 0, hdr_h, pad_x, pad_y, cell_fs, line_h);
        } else if deck && ctx.cursor_y + row_h > ctx.content_bottom {
            break;
        }
        emit_table_row(ctx, doc, cols, cells_start, aligns_start, aligns_len, col_widths, r, row_h, pad_x, pad_y, cell_fs, line_h);
        r += 1;
    }
    seg_top_y
}

pub fn layout_table(
    ctx: &mut LayoutCtx,
    doc: &Document,
    cols: u32,
    rows: u32,
    cells_start: u32,
    aligns_start: u32,
    aligns_len: u32,
) {
    if cols == 0 || rows == 0 || ctx.region_w < cols {
        return;
    }
    let deck = is_deck(ctx.mode);
    let pad_x: u32 = if cols >= 10 {
        220
    } else if cols >= 8 {
        300
    } else if cols >= 6 {
        380
    } else if deck {
        750
    } else {
        550
    };
    let pad_y: u32 = if cols >= 10 {
        250
    } else if cols >= 8 {
        300
    } else if deck {
        520
    } else {
        380
    };
    let cell_fs = if cols >= 10 {
        clamp_u32(pct_of(ctx.base_fs, 60), 540, 820)
    } else if cols >= 8 {
        clamp_u32(pct_of(ctx.base_fs, 70), 600, 960)
    } else if cols >= 6 {
        clamp_u32(pct_of(ctx.base_fs, 78), 650, 1120)
    } else {
        clamp_u32(pct_of(ctx.base_fs, 88), 700, 1400)
    };
    let line_h = pct_of(cell_fs, 132);

    let col_widths = compute_col_widths(doc, cols, rows, cells_start, ctx.region_w, pad_x, cell_fs);
    let hdr_h = measure_row_height(doc, cols, cells_start, col_widths.as_slice(), 0, pad_x, pad_y, cell_fs, line_h);
    let first_needed = if rows >= 2 {
        hdr_h + measure_row_height(doc, cols, cells_start, col_widths.as_slice(), 1, pad_x, pad_y, cell_fs, line_h)
    } else {
        hdr_h
    };
    ctx.ensure_space(first_needed);

    let seg_top_y = ctx.cursor_y;
    emit_table_row(ctx, doc, cols, cells_start, aligns_start, aligns_len, col_widths.as_slice(), 0, hdr_h, pad_x, pad_y, cell_fs, line_h);
    let final_seg_top = emit_table_body_rows(
        ctx,
        doc,
        cols,
        rows,
        cells_start,
        aligns_start,
        aligns_len,
        col_widths.as_slice(),
        hdr_h,
        pad_x,
        pad_y,
        cell_fs,
        line_h,
        seg_top_y,
    );
    close_table_segment_frame(ctx, final_seg_top);
    ctx.advance_y(if deck { 1200 } else { 1000 });
}
