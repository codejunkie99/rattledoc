// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, Block, Document, FontId, clamp_u32};
use crate::rt_core::layout::cards::{layout_callout, layout_code_block, layout_cover, layout_kpi_row};
use crate::rt_core::layout::chart::layout_chart;
use crate::rt_core::layout::cursor::{
    LayoutCtx, body_line_h, is_deck, max_u32, min_u32, min_usize, pct_of, push_u32_ascii,
    sub_sat_u32,
};
use crate::rt_core::layout::invoice::{layout_invoice_header, layout_totals_box};
use crate::rt_core::layout::rich::{layout_media_slot, layout_progress, layout_signature, layout_timeline};
use crate::rt_core::layout::table::layout_table;
use crate::rt_core::layout::text::{draw_wrapped_line, draw_wrapped_text, wrap_spans, wrap_spans_skip4};

fn layout_divider(ctx: &mut LayoutCtx) {
    let sp_before: u32 = if ctx.cursor_y > ctx.content_top { 500 } else { 0 };
    let sp_after: u32 = 700;
    ctx.ensure_space(sp_before + 200 + sp_after);
    let y = ctx.cursor_y + if ctx.cursor_y > ctx.content_top { sp_before } else { 0 };
    ctx.emit_line(ctx.region_x, y, ctx.region_x + ctx.region_w, y, 75, ctx.theme.border);
    ctx.cursor_y = min_u32(y + sp_after, ctx.content_bottom);
}

fn layout_heading(
    ctx: &mut LayoutCtx,
    doc: &Document,
    level: u8,
    spans_start: u32,
    spans_len: u32,
    suppress_top_space: bool,
) {
    let deck = is_deck(ctx.mode);
    let fs = if level <= 1 {
        let pct = if deck { 180 } else { 200 };
        clamp_u32(pct_of(ctx.base_fs, pct), 1400, 3600)
    } else if level == 2 {
        clamp_u32(pct_of(ctx.base_fs, 145), 1100, 2600)
    } else {
        clamp_u32(pct_of(ctx.base_fs, 120), 950, 2200)
    };
    let lh = pct_of(fs, 122);
    let sp_before: u32 = if suppress_top_space || ctx.cursor_y == ctx.content_top {
        0
    } else if level <= 1 {
        if deck { 400 } else { 1500 }
    } else if level == 2 {
        if deck { 500 } else { 1150 }
    } else {
        850
    };
    let underline_h: u32 = if level <= 1 { 560 } else { 0 };
    let sp_after: u32 = if level <= 1 {
        if deck { 1100 } else { 750 }
    } else if level == 2 {
        550
    } else {
        400
    };

    let wt = wrap_spans(doc, spans_start, spans_len, ctx.region_w, fs, true, FontId::SansBold);
    if wt.line_count() == 0 {
        return;
    }
    let text_h = (wt.line_count() as u32) * lh;
    let head_h = text_h + underline_h;
    let keep_with_next = head_h + sp_after + 2 * body_line_h(ctx.base_fs);

    if !deck && ctx.cursor_y > ctx.content_top {
        if ctx.cursor_y + sp_before + keep_with_next > ctx.content_bottom {
            ctx.break_page();
        }
    }

    let eff_before = if ctx.cursor_y == ctx.content_top || suppress_top_space {
        0
    } else {
        sp_before
    };
    let y = ctx.cursor_y + eff_before;
    let color = if level >= 3 { ctx.theme.accent } else { ctx.theme.primary };
    let after_text_y = draw_wrapped_text(ctx, doc, &wt, ctx.region_x, ctx.region_w, y, lh, fs, color, Align::Left);

    if level <= 1 {
        let rule_y = after_text_y + 320;
        ctx.emit_line(ctx.region_x, rule_y, ctx.region_x + ctx.region_w, rule_y, 50, ctx.theme.border);
        let accent_w = min_u32(if deck { 7200 } else { 4800 }, ctx.region_w);
        ctx.emit_fill_rounded(ctx.region_x, sub_sat_u32(rule_y, 80), accent_w, 200, 100, ctx.theme.accent, 255);
    }

    ctx.cursor_y = min_u32(after_text_y + underline_h + sp_after, ctx.content_bottom);
}

fn emit_paragraph_lines(
    ctx: &mut LayoutCtx,
    doc: &Document,
    wt: &crate::rt_core::layout::text::WrappedText,
    pos: usize,
    take: usize,
    lh: u32,
    fs: u32,
) {
    let mut k: usize = 0;
    while k < take {
        draw_wrapped_line(
            ctx,
            doc,
            wt,
            pos + k,
            ctx.region_x,
            ctx.region_w,
            ctx.cursor_y,
            lh,
            fs,
            ctx.theme.text,
            Align::Left,
        );
        ctx.advance_y(lh);
        k += 1;
    }
}

fn layout_paragraph(ctx: &mut LayoutCtx, doc: &Document, spans_start: u32, spans_len: u32) {
    let fs = ctx.base_fs;
    let lh = body_line_h(fs);
    let wt = wrap_spans(doc, spans_start, spans_len, ctx.region_w, fs, false, FontId::Sans);
    let total_lines = wt.line_count();
    if total_lines == 0 {
        return;
    }

    let deck = is_deck(ctx.mode);
    // Paragraph orphan guard: never leave a 1-line orphan at bottom of page.
    if !deck && total_lines >= 2 && ctx.cursor_y > ctx.content_top {
        if ctx.cursor_y + 2 * lh > ctx.content_bottom {
            ctx.break_page();
        }
    }

    let mut pos: usize = 0;
    while pos < total_lines {
        let rem_lines = total_lines - pos;
        let mut fit = (ctx.remaining_h() / max_u32(lh, 1)) as usize;
        if deck {
            if fit > 0 {
                emit_paragraph_lines(ctx, doc, &wt, pos, min_usize(fit, rem_lines), lh, fs);
            }
            break;
        }
        if fit == 0 {
            if ctx.cursor_y > ctx.content_top {
                ctx.break_page();
                continue;
            }
            fit = 1;
        }
        // Widow guard: avoid leaving a lone 1-line widow on the next page.
        if rem_lines > fit && rem_lines - fit == 1 && fit >= 3 {
            fit -= 1;
        }
        let take = min_usize(fit, rem_lines);
        emit_paragraph_lines(ctx, doc, &wt, pos, take, lh, fs);
        pos += take;
        if pos < total_lines {
            ctx.break_page();
        }
    }
    ctx.advance_y(if deck { 850 } else { 700 });
}

/// Checks if a bullet list item starts with `[x]`/`[X]` (2) or `[ ]` (1) GFM task prefix.
fn detect_task_prefix(doc: &Document, sr: crate::rt_core::model::SpanRange) -> u8 {
    if sr.len == 0 || (sr.start as usize) >= doc.spans.len() {
        return 0;
    }
    let sp = doc.spans[sr.start as usize];
    if sp.is_code {
        return 0;
    }
    let b = doc.text.slice(sp.text);
    if b.len() >= 4 && b[0] == b'[' && b[2] == b']' && b[3] == b' ' {
        if b[1] == b'x' || b[1] == b'X' {
            return 2;
        }
        if b[1] == b' ' {
            return 1;
        }
    }
    0
}

fn layout_list(
    ctx: &mut LayoutCtx,
    doc: &Document,
    items_start: u32,
    items_len: u32,
    numbered: bool,
) {
    let total = doc.list_items.len();
    let st = min_usize(items_start as usize, total);
    let count = min_usize(items_len as usize, total - st);
    if count == 0 {
        return;
    }

    let deck = is_deck(ctx.mode);
    let fs = ctx.base_fs;
    let lh = body_line_h(fs);
    let indent: u32 = if numbered {
        if deck { 2400 } else { 1800 }
    } else if deck {
        1900
    } else {
        1450
    };
    let text_x = ctx.region_x + indent;
    let text_w = max_u32(sub_sat_u32(ctx.region_w, indent), 800);
    let item_gap: u32 = if deck { 480 } else { 320 };

    let mut i: usize = 0;
    while i < count {
        let sr = doc.list_items[st + i];
        let task_kind: u8 = if numbered { 0 } else { detect_task_prefix(doc, sr) };
        let wt = if task_kind > 0 {
            wrap_spans_skip4(doc, sr.start, sr.len, text_w, fs, false, FontId::Sans)
        } else {
            wrap_spans(doc, sr.start, sr.len, text_w, fs, false, FontId::Sans)
        };
        let lc = wt.line_count();
        if lc > 0 {
            let item_h = (lc as u32) * lh;
            let min_need = if lc >= 2 { 2 * lh } else { lh };
            if !deck && ctx.cursor_y > ctx.content_top {
                if ctx.cursor_y + min_need > ctx.content_bottom {
                    ctx.break_page();
                }
            } else if deck && ctx.cursor_y + lh > ctx.content_bottom {
                break;
            }

            let y0 = ctx.cursor_y;
            if numbered {
                let mut nbuf = Vec::new();
                push_u32_ascii(&mut nbuf, (i as u32) + 1);
                nbuf.push(b'.');
                let base = y0 + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, fs, lh);
                ctx.emit_text(ctx.region_x, base, FontId::SansBold, fs, ctx.theme.accent, nbuf.as_slice());
            } else if task_kind > 0 {
                let bsz = clamp_u32(pct_of(fs, 88), 700, 1150);
                let bx = ctx.region_x + 150;
                let by = y0 + sub_sat_u32(lh, bsz) / 2;
                if task_kind == 2 {
                    ctx.emit_fill_rounded(bx, by, bsz, bsz, 180, ctx.theme.success, 255);
                    let x1 = bx + pct_of(bsz, 22);
                    let y1 = by + pct_of(bsz, 54);
                    let x2 = bx + pct_of(bsz, 42);
                    let y2 = by + pct_of(bsz, 74);
                    let x3 = bx + pct_of(bsz, 78);
                    let y3 = by + pct_of(bsz, 28);
                    ctx.emit_line(x1, y1, x2, y2, 110, crate::rt_core::model::Rgb::WHITE);
                    ctx.emit_line(x2, y2, x3, y3, 110, crate::rt_core::model::Rgb::WHITE);
                } else {
                    ctx.emit_fill_rounded(bx, by, bsz, bsz, 180, ctx.theme.bg, 255);
                    ctx.emit_stroke_rounded(bx, by, bsz, bsz, 180, 90, ctx.theme.muted);
                }
            } else {
                let rad = clamp_u32(fs / 6, 150, 260);
                let cx = ctx.region_x + min_u32(520, indent / 2);
                let cy = y0 + lh / 2;
                ctx.emit_circle(cx, cy, rad, ctx.theme.accent);
            }

            if !deck && y0 + item_h > ctx.content_bottom {
                let mut k: usize = 0;
                while k < lc {
                    if ctx.cursor_y + lh > ctx.content_bottom && ctx.cursor_y > ctx.content_top {
                        ctx.break_page();
                    }
                    draw_wrapped_line(ctx, doc, &wt, k, text_x, text_w, ctx.cursor_y, lh, fs, ctx.theme.text, Align::Left);
                    ctx.advance_y(lh);
                    k += 1;
                }
            } else {
                let end_y = draw_wrapped_text(ctx, doc, &wt, text_x, text_w, y0, lh, fs, ctx.theme.text, Align::Left);
                ctx.cursor_y = min_u32(end_y, ctx.content_bottom);
            }
            ctx.advance_y(item_gap);
        }
        i += 1;
    }

    ctx.advance_y(if deck { 600 } else { 450 });
}

fn layout_leaf_block(ctx: &mut LayoutCtx, doc: &Document, blk: Block, suppress_top: bool) {
    match blk {
        Block::PageBreak => {}
        Block::Columns {
            cols_start: _,
            cols_len: _,
        } => {}
        Block::Divider => layout_divider(ctx),
        Block::Heading {
            level,
            spans_start,
            spans_len,
        } => layout_heading(ctx, doc, level, spans_start, spans_len, suppress_top),
        Block::Paragraph {
            spans_start,
            spans_len,
        } => layout_paragraph(ctx, doc, spans_start, spans_len),
        Block::BulletList {
            items_start,
            items_len,
        } => layout_list(ctx, doc, items_start, items_len, false),
        Block::NumberedList {
            items_start,
            items_len,
        } => layout_list(ctx, doc, items_start, items_len, true),
        Block::Cover {
            badge,
            title,
            subtitle,
            meta,
        } => layout_cover(ctx, doc, badge, title, subtitle, meta),
        Block::KpiRow { start, len } => layout_kpi_row(ctx, doc, start, len),
        Block::Table {
            cols,
            rows,
            cells_start,
            aligns_start,
            aligns_len,
        } => layout_table(ctx, doc, cols, rows, cells_start, aligns_start, aligns_len),
        Block::Callout {
            kind,
            title,
            spans_start,
            spans_len,
        } => layout_callout(ctx, doc, kind, title, spans_start, spans_len),
        Block::CodeBlock {
            lang,
            lines_start,
            lines_len,
        } => layout_code_block(ctx, doc, lang, lines_start, lines_len),
        Block::Chart {
            kind,
            title,
            unit,
            max_val,
            bars_start,
            bars_len,
        } => layout_chart(ctx, doc, kind, title, unit, max_val, bars_start, bars_len),
        Block::InvoiceHeader {
            number,
            issued,
            due,
            currency,
            from_start,
            from_len,
            to_start,
            to_len,
            terms,
        } => layout_invoice_header(
            ctx, doc, number, issued, due, currency, from_start, from_len, to_start, to_len, terms,
        ),
        Block::TotalsBox {
            rows_start,
            rows_len,
        } => layout_totals_box(ctx, doc, rows_start, rows_len),
        Block::Progress {
            title,
            items_start,
            items_len,
        } => layout_progress(ctx, doc, title, items_start, items_len),
        Block::Timeline {
            title,
            items_start,
            items_len,
        } => layout_timeline(ctx, doc, title, items_start, items_len),
        Block::Signature {
            left,
            right,
            has_right,
        } => layout_signature(ctx, doc, left, right, has_right),
        Block::MediaSlot {
            slot_id,
            width_cpt,
            height_cpt,
            align,
            caption,
        } => layout_media_slot(ctx, doc, slot_id, width_cpt, height_cpt, align, caption),
    }
}

fn layout_columns(ctx: &mut LayoutCtx, doc: &Document, cols_start: u32, cols_len: u32) {
    let total = doc.col_specs.len();
    let st = min_usize(cols_start as usize, total);
    let avail_cnt = min_usize(cols_len as usize, total - st);
    let count = min_usize(avail_cnt, 3);
    if count == 0 {
        return;
    }

    if !is_deck(ctx.mode) && !ctx.in_column && ctx.cursor_y > ctx.content_top && ctx.remaining_h() < 8000 {
        ctx.break_page();
    }

    let gutter: u32 = 1600;
    let total_gutters = ((count - 1) as u32) * gutter;
    let usable_w = sub_sat_u32(ctx.region_w, total_gutters);
    let base_w = max_u32(usable_w / (count as u32), 1);
    let rem = usable_w - base_w * (count as u32);

    let saved_x = ctx.region_x;
    let saved_w = ctx.region_w;
    let saved_in_col = ctx.in_column;
    let start_page = ctx.cur_page;
    let start_y = ctx.cursor_y;
    let mut max_end_page = start_page;
    let mut max_end_y = start_y;

    ctx.in_column = true;
    let mut cx = saved_x;
    let mut c: usize = 0;
    while c < count {
        let cw = base_w + if (c as u32) < rem { 1 } else { 0 };
        ctx.region_x = cx;
        ctx.region_w = cw;
        ctx.cur_page = start_page;
        ctx.cursor_y = start_y;

        let spec = doc.col_specs[st + c];
        let b_total = doc.col_blocks.len();
        let b_st = min_usize(spec.blocks_start as usize, b_total);
        let b_en = min_usize(b_st + spec.blocks_len as usize, b_total);
        let mut bi = b_st;
        while bi < b_en {
            layout_leaf_block(ctx, doc, doc.col_blocks[bi], bi == b_st);
            bi += 1;
        }
        if ctx.cur_page > max_end_page || (ctx.cur_page == max_end_page && ctx.cursor_y > max_end_y) {
            max_end_page = ctx.cur_page;
            max_end_y = ctx.cursor_y;
        }
        cx += cw + gutter;
        c += 1;
    }

    ctx.region_x = saved_x;
    ctx.region_w = saved_w;
    ctx.in_column = saved_in_col;
    ctx.cur_page = max_end_page;
    ctx.cursor_y = min_u32(max_end_y + 300, ctx.content_bottom);
}

pub fn layout_block(ctx: &mut LayoutCtx, doc: &Document, blk: Block) {
    match blk {
        Block::PageBreak => {
            ctx.break_page();
        }
        Block::Columns {
            cols_start,
            cols_len,
        } => {
            layout_columns(ctx, doc, cols_start, cols_len);
        }
        _ => {
            layout_leaf_block(ctx, doc, blk, false);
        }
    }
}
