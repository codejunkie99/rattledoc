// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, Document, FontId, TextSlice, clamp_u32};
use crate::rt_core::layout::cursor::{
    LayoutCtx, contrast_on, max_u32, min_u32, min_usize, pct_of, sub_sat_u32,
};
use crate::rt_core::layout::text::{draw_wrapped_text, wrap_plain_slice};

fn collect_addr_slices(doc: &Document, start: u32, len: u32) -> Vec<TextSlice> {
    let mut out = Vec::new();
    let total = doc.addr_lines.len();
    let st = min_usize(start as usize, total);
    let en = min_usize(st + len as usize, total);
    let mut i = st;
    while i < en {
        let ts = doc.addr_lines[i];
        let bytes = doc.text.slice(ts);
        let mut seg_st: usize = 0;
        let mut pos: usize = 0;
        while pos <= bytes.len() {
            let is_end = pos == bytes.len();
            let is_semi = !is_end && bytes[pos] == b';';
            if is_end || is_semi {
                let mut a = seg_st;
                let mut b = pos;
                while a < b && bytes[a] == b' ' {
                    a += 1;
                }
                while b > a && bytes[b - 1] == b' ' {
                    b -= 1;
                }
                if b > a {
                    out.push(TextSlice::new(ts.start + a as u32, (b - a) as u32));
                }
                seg_st = pos + 1;
            }
            pos += 1;
        }
        i += 1;
    }
    out
}

fn draw_meta_kv_row(
    ctx: &mut LayoutCtx,
    doc: &Document,
    x: u32,
    w: u32,
    y: u32,
    row_h: u32,
    label: &[u8],
    val: TextSlice,
    val_bold: bool,
) {
    let lfs: u32 = 800;
    let mut vfs: u32 = 900;
    let lbase = y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, lfs, row_h);
    ctx.emit_text(x, lbase, FontId::SansBold, lfs, ctx.theme.muted, label);
    let lw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, label, lfs);
    let vbytes = doc.text.slice(val);
    if !vbytes.is_empty() {
        let font = if val_bold { FontId::SansBold } else { FontId::Sans };
        let avail_vw = sub_sat_u32(w, lw + 500);
        let mut vw = crate::rt_core::metrics::measure_text_cpt(font, vbytes, vfs);
        while vw > avail_vw && vfs > 650 {
            vfs -= 50;
            vw = crate::rt_core::metrics::measure_text_cpt(font, vbytes, vfs);
        }
        let vx = x + max_u32(sub_sat_u32(w, vw), lw + 400);
        let vbase = y + crate::rt_core::metrics::baseline_offset_cpt(font, vfs, row_h);
        let vcol = if val_bold { ctx.theme.primary } else { ctx.theme.text };
        ctx.emit_text(vx, vbase, font, vfs, vcol, vbytes);
    }
}

fn draw_invoice_meta_card(
    ctx: &mut LayoutCtx,
    doc: &Document,
    card_x: u32,
    card_y: u32,
    card_w: u32,
    number: TextSlice,
    issued: TextSlice,
    due: TextSlice,
    terms: TextSlice,
) -> u32 {
    let pad_x: u32 = 950;
    let pad_top: u32 = 850;
    let pad_bot: u32 = 750;
    let row_h: u32 = 1500;
    let inner_w = max_u32(sub_sat_u32(card_w, 2 * pad_x), 1000);

    let terms_fs: u32 = 820;
    let terms_lh: u32 = 1120;
    let wt_terms = wrap_plain_slice(doc, terms, FontId::Sans, inner_w, terms_fs);

    let mut body_h: u32 = 0;
    if !number.is_empty() {
        body_h += row_h;
    }
    if !issued.is_empty() {
        body_h += row_h;
    }
    if !due.is_empty() {
        body_h += row_h;
    }
    if wt_terms.line_count() > 0 {
        body_h += 350 + 1050 + (wt_terms.line_count() as u32) * terms_lh;
    }
    let card_h = max_u32(pad_top + body_h + pad_bot, 3200);

    ctx.emit_fill_rounded(card_x, card_y, card_w, card_h, 450, ctx.theme.surface, 255);
    ctx.emit_fill_rounded(card_x + 50, card_y + 50, sub_sat_u32(card_w, 100), 260, 130, ctx.theme.accent, 255);
    ctx.emit_stroke_rounded(card_x, card_y, card_w, card_h, 450, 70, ctx.theme.border);

    let ix = card_x + pad_x;
    let mut cy = card_y + pad_top;
    let title_bytes = doc.text.slice(doc.meta.title);
    let mut is_credit = false;
    if title_bytes.len() >= 6 {
        let mut ti: usize = 0;
        while ti + 6 <= title_bytes.len() {
            if title_bytes[ti] == b'C'
                && title_bytes[ti + 1] == b'R'
                && title_bytes[ti + 2] == b'E'
                && title_bytes[ti + 3] == b'D'
                && title_bytes[ti + 4] == b'I'
                && title_bytes[ti + 5] == b'T'
            {
                is_credit = true;
                break;
            }
            ti += 1;
        }
    }
    if !number.is_empty() {
        let num_lbl: &[u8] = if is_credit { b"CREDIT NOTE #" } else { b"INVOICE #" };
        draw_meta_kv_row(ctx, doc, ix, inner_w, cy, row_h, num_lbl, number, true);
        cy += row_h;
    }
    if !issued.is_empty() {
        draw_meta_kv_row(ctx, doc, ix, inner_w, cy, row_h, b"ISSUED", issued, false);
        cy += row_h;
    }
    if !due.is_empty() {
        draw_meta_kv_row(ctx, doc, ix, inner_w, cy, row_h, b"DUE DATE", due, true);
        cy += row_h;
    }
    if wt_terms.line_count() > 0 {
        ctx.emit_line(ix, cy + 120, ix + inner_w, cy + 120, 45, ctx.theme.border);
        cy += 350;
        let lbl_base = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, 760, 1050);
        ctx.emit_text(ix, lbl_base, FontId::SansBold, 760, ctx.theme.muted, b"TERMS");
        cy += 1050;
        draw_wrapped_text(ctx, doc, &wt_terms, ix, inner_w, cy, terms_lh, terms_fs, ctx.theme.text, Align::Left);
    }
    card_y + card_h
}

fn draw_addr_column(
    ctx: &mut LayoutCtx,
    doc: &Document,
    heading: &[u8],
    lines: &[TextSlice],
    x: u32,
    y: u32,
    w: u32,
) -> u32 {
    if lines.is_empty() {
        return y;
    }
    let mut cy = y;
    let hfs: u32 = 760;
    let hlh: u32 = 1100;
    let hbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, hfs, hlh);
    ctx.emit_text(x, hbase, FontId::SansBold, hfs, ctx.theme.accent, heading);
    cy += hlh + 180;

    let mut i: usize = 0;
    while i < lines.len() {
        let is_first = i == 0;
        let fs: u32 = if is_first { 1000 } else { 900 };
        let lh: u32 = if is_first { 1380 } else { 1280 };
        let font = if is_first { FontId::SansBold } else { FontId::Sans };
        let col = if is_first { ctx.theme.primary } else { ctx.theme.text };
        let wt = wrap_plain_slice(doc, lines[i], font, w, fs);
        cy = draw_wrapped_text(ctx, doc, &wt, x, w, cy, lh, fs, col, Align::Left);
        i += 1;
    }
    cy
}

pub fn layout_invoice_header(
    ctx: &mut LayoutCtx,
    doc: &Document,
    number: TextSlice,
    issued: TextSlice,
    due: TextSlice,
    _currency: TextSlice,
    from_start: u32,
    from_len: u32,
    to_start: u32,
    to_len: u32,
    terms: TextSlice,
) {
    ctx.ensure_space(15000);
    let start_y = ctx.cursor_y;
    let gap: u32 = 1600;
    let left_w = pct_of(ctx.region_w, 50);
    let right_w = max_u32(sub_sat_u32(ctx.region_w, left_w + gap), 4000);
    let right_x = ctx.region_x + left_w + gap;

    // Left top: bold invoice title (auto-fitted & wrapped strictly within left_w — never clips into meta card)
    let mut title_fs = clamp_u32(pct_of(ctx.base_fs, 270), 2000, 3200);
    let after_title_y = if !doc.meta.title.is_empty() {
        let tb = doc.text.slice(doc.meta.title);
        let mut tw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, tb, title_fs);
        while tw > left_w && title_fs > 1700 {
            title_fs -= 100;
            tw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, tb, title_fs);
        }
        let title_lh = pct_of(title_fs, 118);
        let wt_title = wrap_plain_slice(doc, doc.meta.title, FontId::SansBold, left_w, title_fs);
        draw_wrapped_text(ctx, doc, &wt_title, ctx.region_x, left_w, start_y, title_lh, title_fs, ctx.theme.primary, Align::Left)
    } else {
        let title_lh = pct_of(title_fs, 115);
        let tbase = start_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, title_fs, title_lh);
        ctx.emit_text(ctx.region_x, tbase, FontId::SansBold, title_fs, ctx.theme.primary, b"INVOICE");
        start_y + title_lh
    };
    let bar_y = after_title_y + 260;
    ctx.emit_fill_rounded(ctx.region_x, bar_y, min_u32(4200, left_w), 260, 130, ctx.theme.accent, 255);

    let from_lines = collect_addr_slices(doc, from_start, from_len);
    let to_lines = collect_addr_slices(doc, to_start, to_len);

    let card_end_y = draw_invoice_meta_card(ctx, doc, right_x, start_y, right_w, number, issued, due, terms);
    let left_title_end = bar_y + 1000;
    let addr_y = max_u32(left_title_end, card_end_y + 700);

    let from_end = draw_addr_column(ctx, doc, b"FROM", from_lines.as_slice(), ctx.region_x, addr_y, left_w);
    let to_end = draw_addr_column(ctx, doc, b"BILL TO", to_lines.as_slice(), right_x, addr_y, right_w);

    let end_y = max_u32(from_end, to_end);
    ctx.cursor_y = min_u32(end_y + 1000, ctx.content_bottom);
}

pub fn layout_totals_box(ctx: &mut LayoutCtx, doc: &Document, rows_start: u32, rows_len: u32) {
    let total = doc.total_rows.len();
    let st = min_usize(rows_start as usize, total);
    let count = min_usize(rows_len as usize, total - st);
    if count == 0 {
        return;
    }

    let mut any_grand = false;
    let mut i: usize = 0;
    while i < count {
        if doc.total_rows[st + i].is_grand {
            any_grand = true;
        }
        i += 1;
    }

    let reg_h: u32 = 1850;
    let grand_h: u32 = 2400;
    let mut box_h: u32 = 500;
    i = 0;
    while i < count {
        let is_g = doc.total_rows[st + i].is_grand || (!any_grand && i + 1 == count);
        box_h += if is_g { grand_h } else { reg_h };
        i += 1;
    }

    ctx.ensure_space(box_h);
    let box_w = min_u32(max_u32(pct_of(ctx.region_w, 46), 19000), ctx.region_w);
    let box_x = ctx.region_x + sub_sat_u32(ctx.region_w, box_w);
    let box_y = ctx.cursor_y;

    ctx.emit_fill_rounded(box_x, box_y, box_w, box_h, 400, ctx.theme.surface, 255);
    ctx.emit_stroke_rounded(box_x, box_y, box_w, box_h, 400, 70, ctx.theme.border);

    let pad_x: u32 = 950;
    let inner_w = max_u32(sub_sat_u32(box_w, 2 * pad_x), 1000);
    let mut cy = box_y + 250;

    i = 0;
    while i < count {
        let row = doc.total_rows[st + i];
        let is_g = row.is_grand || (!any_grand && i + 1 == count);
        let rh = if is_g { grand_h } else { reg_h };
        let lbytes = doc.text.slice(row.label);
        let abytes = doc.text.slice(row.amount);

        if is_g {
            ctx.emit_fill_rounded(box_x + 120, cy + 100, sub_sat_u32(box_w, 240), sub_sat_u32(rh, 160), 300, ctx.theme.primary, 255);
            let fg = contrast_on(ctx.theme.primary);
            let lfs: u32 = 1020;
            let afs: u32 = 1120;
            let lbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, lfs, rh);
            let abase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, afs, rh);
            ctx.emit_text(box_x + pad_x, lbase, FontId::SansBold, lfs, fg, lbytes);
            let aw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, abytes, afs);
            ctx.emit_text(box_x + pad_x + sub_sat_u32(inner_w, aw), abase, FontId::SansBold, afs, fg, abytes);
        } else {
            let lfs: u32 = 920;
            let afs: u32 = 940;
            let lbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, lfs, rh);
            let abase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, afs, rh);
            ctx.emit_text(box_x + pad_x, lbase, FontId::Sans, lfs, ctx.theme.muted, lbytes);
            let aw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, abytes, afs);
            ctx.emit_text(box_x + pad_x + sub_sat_u32(inner_w, aw), abase, FontId::SansBold, afs, ctx.theme.text, abytes);
            if i + 1 < count {
                ctx.emit_line(box_x + pad_x, cy + rh, box_x + box_w - pad_x, cy + rh, 45, ctx.theme.border);
            }
        }
        cy += rh;
        i += 1;
    }

    ctx.advance_y(box_h + 1100);
}
