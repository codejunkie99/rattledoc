// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, Document, FontId, SignatureParty, TextSlice, clamp_u32};
use crate::rt_core::layout::cursor::{
    LayoutCtx, max_u32, min_u32, min_usize, pct_of, push_u32_ascii, sub_sat_u32,
};
use crate::rt_core::layout::text::{draw_wrapped_text, wrap_plain_slice};

/// Renders `:::progress` — horizontal progress / OKR / quota meter bars inside a subtle card.
pub fn layout_progress(
    ctx: &mut LayoutCtx,
    doc: &Document,
    title: TextSlice,
    items_start: u32,
    items_len: u32,
) {
    let total = doc.progress_items.len();
    let st = min_usize(items_start as usize, total);
    let count = min_usize(items_len as usize, total - st);
    if count == 0 {
        return;
    }

    let pad_x: u32 = 1200;
    let pad_y: u32 = 1000;
    let title_h: u32 = if !title.is_empty() { 1600 } else { 0 };
    let row_h: u32 = 2500;
    let card_h = pad_y * 2 + title_h + (count as u32) * row_h;

    ctx.ensure_space(card_h + 600);
    let card_x = ctx.region_x;
    let card_w = ctx.region_w;
    let card_y = ctx.cursor_y + if ctx.cursor_y > ctx.content_top { 400 } else { 0 };

    ctx.emit_fill_rounded(card_x, card_y, card_w, card_h, 450, ctx.theme.surface, 255);
    ctx.emit_stroke_rounded(card_x, card_y, card_w, card_h, 450, 60, ctx.theme.border);

    let ix = card_x + pad_x;
    let inner_w = max_u32(sub_sat_u32(card_w, pad_x * 2), 2000);
    let mut cy = card_y + pad_y;

    if !title.is_empty() {
        let tfs: u32 = clamp_u32(pct_of(ctx.base_fs, 105), 900, 1400);
        let tbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, tfs, 1300);
        ctx.emit_doc_slice(doc, ix, tbase, FontId::SansBold, tfs, ctx.theme.primary, title);
        cy += title_h;
    }

    let lfs: u32 = clamp_u32(pct_of(ctx.base_fs, 90), 800, 1200);
    let track_h: u32 = 560;
    let mut i: usize = 0;
    while i < count {
        let item = doc.progress_items[st + i];
        let lbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, lfs, 1200);
        ctx.emit_doc_slice(doc, ix, lbase, FontId::SansBold, lfs, ctx.theme.text, item.label);

        let max_v = if item.max_val > 0 { item.max_val } else { 100 };
        let pct_num: u32 = min_u32((((item.value as u64) * 100 + (max_v as u64) / 2) / (max_v as u64)) as u32, 100);

        if !item.right_label.is_empty() {
            let rb = doc.text.slice(item.right_label);
            let rw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, rb, lfs);
            let rx = ix + sub_sat_u32(inner_w, rw);
            ctx.emit_text(rx, lbase, FontId::SansBold, lfs, ctx.theme.muted, rb);
        } else {
            let mut pct_buf = Vec::new();
            push_u32_ascii(&mut pct_buf, pct_num);
            pct_buf.push(b'%');
            let rw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, pct_buf.as_slice(), lfs);
            let rx = ix + sub_sat_u32(inner_w, rw);
            ctx.emit_text(rx, lbase, FontId::SansBold, lfs, ctx.theme.muted, pct_buf.as_slice());
        }

        let bar_y = cy + 1350;
        ctx.emit_fill_rounded(ix, bar_y, inner_w, track_h, track_h / 2, ctx.theme.border, 160);
        let fill_w = (((inner_w as u64) * (pct_num as u64)) / 100) as u32;
        if fill_w > 0 {
            let bar_col = if item.has_color { item.color } else { ctx.theme.accent };
            let eff_w = max_u32(fill_w, min_u32(track_h, inner_w));
            ctx.emit_fill_rounded(ix, bar_y, min_u32(eff_w, inner_w), track_h, track_h / 2, bar_col, 255);
        }
        cy += row_h;
        i += 1;
    }

    ctx.cursor_y = min_u32(card_y + card_h + 700, ctx.content_bottom);
}

/// Renders `:::timeline` — vertical roadmap / milestone timeline with accent spine & nodes.
pub fn layout_timeline(
    ctx: &mut LayoutCtx,
    doc: &Document,
    title: TextSlice,
    items_start: u32,
    items_len: u32,
) {
    let total = doc.timeline_items.len();
    let st = min_usize(items_start as usize, total);
    let count = min_usize(items_len as usize, total - st);
    if count == 0 {
        return;
    }

    let sp_before: u32 = if ctx.cursor_y > ctx.content_top { 500 } else { 0 };
    ctx.ensure_space(sp_before + 5000);
    let mut cy = ctx.cursor_y + if ctx.cursor_y > ctx.content_top { sp_before } else { 0 };

    if !title.is_empty() {
        let tfs: u32 = clamp_u32(pct_of(ctx.base_fs, 115), 950, 1500);
        let tbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, tfs, 1450);
        ctx.emit_doc_slice(doc, ctx.region_x, tbase, FontId::SansBold, tfs, ctx.theme.primary, title);
        cy += 1750;
    }

    let date_col_w = min_u32(max_u32(pct_of(ctx.region_w, 18), 6400), 10000);
    let spine_x = ctx.region_x + date_col_w + 900;
    let body_x = spine_x + 1200;
    let body_w = max_u32(sub_sat_u32(ctx.region_x + ctx.region_w, body_x), 4000);

    let date_fs: u32 = clamp_u32(pct_of(ctx.base_fs, 82), 750, 1100);
    let head_fs: u32 = clamp_u32(pct_of(ctx.base_fs, 100), 850, 1350);
    let det_fs: u32 = clamp_u32(pct_of(ctx.base_fs, 88), 780, 1200);
    let head_lh = pct_of(head_fs, 132);
    let det_lh = pct_of(det_fs, 135);

    let mut i: usize = 0;
    while i < count {
        let item = doc.timeline_items[st + i];
        let wt_head = wrap_plain_slice(doc, item.title, FontId::SansBold, body_w, head_fs);
        let wt_det = wrap_plain_slice(doc, item.detail, FontId::Sans, body_w, det_fs);
        let item_h = max_u32((wt_head.line_count() as u32) * head_lh, 1350)
            + (wt_det.line_count() as u32) * det_lh
            + 750;

        if cy + item_h > ctx.content_bottom && cy > ctx.content_top {
            ctx.break_page();
            cy = ctx.cursor_y;
        }

        let node_cy = cy + head_lh / 2;
        if i + 1 < count {
            let line_end = min_u32(cy + item_h, ctx.content_bottom);
            ctx.emit_line(spine_x, node_cy + 300, spine_x, line_end, 110, ctx.theme.border);
        }
        ctx.emit_circle(spine_x, node_cy, 320, ctx.theme.accent);
        ctx.emit_circle(spine_x, node_cy, 140, ctx.theme.bg);

        let dbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, date_fs, head_lh);
        ctx.emit_doc_slice(doc, ctx.region_x, dbase, FontId::SansBold, date_fs, ctx.theme.accent, item.date);

        let after_head = draw_wrapped_text(
            ctx, doc, &wt_head, body_x, body_w, cy, head_lh, head_fs, ctx.theme.primary, Align::Left,
        );
        let after_det = if wt_det.line_count() > 0 {
            draw_wrapped_text(
                ctx, doc, &wt_det, body_x, body_w, after_head + 120, det_lh, det_fs, ctx.theme.muted, Align::Left,
            )
        } else {
            after_head
        };
        cy = min_u32(max_u32(after_det + 650, cy + item_h), ctx.content_bottom);
        i += 1;
    }

    ctx.cursor_y = min_u32(cy + 300, ctx.content_bottom);
}

fn draw_sig_party(
    ctx: &mut LayoutCtx,
    doc: &Document,
    party: SignatureParty,
    x: u32,
    y: u32,
    w: u32,
) {
    let line_y = y + 2600;
    ctx.emit_line(x, line_y, x + w, line_y, 75, ctx.theme.border);

    let nfs: u32 = 950;
    let rfs: u32 = 820;
    let nbase = line_y + 300 + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, nfs, 1250);
    ctx.emit_doc_slice(doc, x, nbase, FontId::SansBold, nfs, ctx.theme.primary, party.name);

    let mut next_y = line_y + 1550;
    if !party.role.is_empty() {
        let rbase = next_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, rfs, 1150);
        ctx.emit_doc_slice(doc, x, rbase, FontId::Sans, rfs, ctx.theme.muted, party.role);
        next_y += 1150;
    }
    if !party.date.is_empty() {
        let dbase = next_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, rfs, 1150);
        ctx.emit_doc_slice(doc, x, dbase, FontId::Sans, rfs, ctx.theme.muted, party.date);
    }
}

/// Renders `:::signature` — formal single- or dual-column contract/invoice signatory block.
pub fn layout_signature(
    ctx: &mut LayoutCtx,
    doc: &Document,
    left: SignatureParty,
    right: SignatureParty,
    has_right: bool,
) {
    let block_h: u32 = 7600;
    ctx.ensure_space(block_h + 600);
    let y = ctx.cursor_y + if ctx.cursor_y > ctx.content_top { 600 } else { 0 };
    let pad: u32 = 1000;

    ctx.emit_fill_rounded(ctx.region_x, y, ctx.region_w, block_h, 400, ctx.theme.surface, 160);
    ctx.emit_stroke_rounded(ctx.region_x, y, ctx.region_w, block_h, 400, 60, ctx.theme.border);

    let inner_x = ctx.region_x + pad;
    let inner_w = max_u32(sub_sat_u32(ctx.region_w, pad * 2), 4000);
    let inner_y = y + 600;

    if has_right {
        let gap: u32 = 2400;
        let col_w = max_u32(sub_sat_u32(inner_w, gap) / 2, 2000);
        draw_sig_party(ctx, doc, left, inner_x, inner_y, col_w);
        draw_sig_party(ctx, doc, right, inner_x + col_w + gap, inner_y, col_w);
    } else {
        let col_w = min_u32(inner_w, 22000);
        draw_sig_party(ctx, doc, left, inner_x, inner_y, col_w);
    }

    ctx.cursor_y = min_u32(y + block_h + 700, ctx.content_bottom);
}

/// Renders `:::media` — reserves exact verified space in pagination/columns and emits `DisplayOp::MediaBox`.
pub fn layout_media_slot(
    ctx: &mut LayoutCtx,
    doc: &Document,
    slot_id: u32,
    width_cpt: u32,
    height_cpt: u32,
    align: Align,
    caption: TextSlice,
) {
    let max_w = ctx.region_w;
    let mut w = min_u32(width_cpt, max_w);
    let mut h = if width_cpt > 0 && w < width_cpt {
        (((height_cpt as u64) * (w as u64)) / (width_cpt as u64)) as u32
    } else {
        height_cpt
    };
    let max_h = sub_sat_u32(ctx.content_bottom, ctx.content_top);
    let cap_reserve: u32 = if !caption.is_empty() { 1900 } else { 400 };
    let usable_h = max_u32(sub_sat_u32(max_h, cap_reserve + 600), 2400);
    if h > usable_h && h > 0 {
        w = (((w as u64) * (usable_h as u64)) / (h as u64)) as u32;
        h = usable_h;
    }
    w = max_u32(w, 1200);
    h = max_u32(h, 1200);

    let cap_fs: u32 = 820;
    let cap_lh: u32 = 1150;
    let wt_cap = wrap_plain_slice(doc, caption, FontId::SansItalic, ctx.region_w, cap_fs);
    let cap_h: u32 = if wt_cap.line_count() > 0 {
        350 + (wt_cap.line_count() as u32) * cap_lh
    } else {
        0
    };
    let sp_before: u32 = if ctx.cursor_y > ctx.content_top { 500 } else { 0 };
    ctx.ensure_space(sp_before + h + cap_h + 500);
    let box_y = ctx.cursor_y + if ctx.cursor_y > ctx.content_top { sp_before } else { 0 };

    let box_x = match align {
        Align::Left => ctx.region_x,
        Align::Right => ctx.region_x + sub_sat_u32(ctx.region_w, w),
        Align::Center => ctx.region_x + sub_sat_u32(ctx.region_w, w) / 2,
    };

    ctx.emit_media_box(box_x, box_y, w, h, slot_id);
    let mut end_y = box_y + h;
    if wt_cap.line_count() > 0 {
        end_y = draw_wrapped_text(
            ctx, doc, &wt_cap, ctx.region_x, ctx.region_w, end_y + 320, cap_lh, cap_fs, ctx.theme.muted, align,
        );
    }
    ctx.cursor_y = min_u32(end_y + 650, ctx.content_bottom);
}
