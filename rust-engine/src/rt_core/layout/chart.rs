// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{ChartBar, ChartKind, Document, FontId, Rgb, TextSlice, clamp_u32};
use crate::rt_core::layout::cursor::{
    LayoutCtx, is_deck, max_u32, min_u32, min_usize, pct_of, push_bytes_vec, push_u32_ascii,
    sub_sat_u32,
};

/// Exact verified bar scaling matching `verification/src/Layout.antt`.
pub fn scale_bar(val: u32, max_bar_len: u32, max_val: u32) -> u32
{
    (((val as u64) * (max_bar_len as u64)) / (max_val as u64)) as u32
}

fn nice_axis_max(raw: u32) -> u32 {
    if raw <= 4 {
        return max_u32(raw, 4);
    }
    let mut step: u32 = 1;
    while step <= 100000000 && step * 40 < raw {
        step *= 10;
    }
    let unit = step * 4;
    let q = (raw + unit - 1) / unit;
    let nice_q = if q <= 1 {
        1
    } else if q <= 2 {
        2
    } else if q <= 3 {
        3
    } else if q <= 5 {
        5
    } else if q <= 8 {
        8
    } else if q <= 10 {
        10
    } else if q <= 20 {
        20
    } else if q <= 25 {
        25
    } else {
        q
    };
    let cand = nice_q * unit;
    if cand >= raw { cand } else { raw }
}

fn format_val_unit(val: u32, unit: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if unit.is_empty() {
        push_u32_ascii(&mut out, val);
    } else if unit[0] == b'$' {
        push_bytes_vec(&mut out, unit);
        push_u32_ascii(&mut out, val);
    } else if unit[0] == b'%' {
        push_u32_ascii(&mut out, val);
        push_bytes_vec(&mut out, unit);
    } else {
        push_u32_ascii(&mut out, val);
        out.push(b' ');
        push_bytes_vec(&mut out, unit);
    }
    out
}

fn bar_color(ctx: &LayoutCtx, bar: ChartBar, idx: usize) -> Rgb {
    if bar.has_color {
        return bar.color;
    }
    if idx % 3 == 0 {
        ctx.theme.accent
    } else if idx % 3 == 1 {
        ctx.theme.primary
    } else {
        ctx.theme.info
    }
}

fn compute_eff_max(doc: &Document, st: usize, count: usize, explicit_max: u32) -> u32 {
    let mut max_bar: u32 = 0;
    let mut i: usize = 0;
    while i < count {
        let v = doc.chart_bars[st + i].value;
        if v > max_bar {
            max_bar = v;
        }
        i += 1;
    }
    if explicit_max > 0 && explicit_max >= max_bar {
        return explicit_max;
    }
    let raw = max_u32(explicit_max, max_u32(max_bar, 1));
    nice_axis_max(raw)
}

fn fit_label_fs(font: FontId, bytes: &[u8], max_w: u32, pref: u32, min_fs: u32) -> u32 {
    if bytes.is_empty() || max_w == 0 {
        return pref;
    }
    let w = crate::rt_core::metrics::measure_text_cpt(font, bytes, pref);
    if w <= max_w || w == 0 {
        return pref;
    }
    let sc = (((pref as u64) * (max_w as u64)) / (w as u64)) as u32;
    clamp_u32(sc, min_fs, pref)
}

fn measure_u32_cpt(val: u32, fs: u32) -> u32 {
    let mut tbuf = Vec::new();
    push_u32_ascii(&mut tbuf, val);
    crate::rt_core::metrics::measure_text_cpt(FontId::Sans, tbuf.as_slice(), fs)
}

fn draw_hbar_grid(
    ctx: &mut LayoutCtx,
    plot_x: u32,
    plot_w: u32,
    plot_top: u32,
    plot_bot: u32,
    eff_max: u32,
) {
    let tick_fs = clamp_u32(pct_of(ctx.base_fs, 78), 650, 1100);
    let tick_lh = pct_of(tick_fs, 125);
    let max_tw = measure_u32_cpt(eff_max, tick_fs);
    let quarter_w = plot_w / 4;
    let skip_odd = max_tw + 400 > quarter_w;
    let skip_mid = max_tw + 400 > plot_w / 2;

    let mut g: u32 = 0;
    while g <= 4 {
        let gx = plot_x + (((plot_w as u64) * (g as u64)) / 4) as u32;
        let sw: u32 = if g == 0 { 80 } else { 45 };
        let col = if g == 0 { ctx.theme.muted } else { ctx.theme.border };
        ctx.emit_line(gx, plot_top, gx, plot_bot, sw, col);

        let hide_tick = (skip_odd && (g == 1 || g == 3)) || (skip_mid && g == 2);
        if !hide_tick {
            let tick_val = (((eff_max as u64) * (g as u64)) / 4) as u32;
            let mut tbuf = Vec::new();
            push_u32_ascii(&mut tbuf, tick_val);
            let tw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, tbuf.as_slice(), tick_fs);
            let tx = if g == 0 {
                gx
            } else if g == 4 {
                sub_sat_u32(gx, tw)
            } else {
                sub_sat_u32(gx, tw / 2)
            };
            let ty = plot_bot + 200 + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, tick_fs, tick_lh);
            ctx.emit_text(tx, ty, FontId::Sans, tick_fs, ctx.theme.muted, tbuf.as_slice());
        }
        g += 1;
    }
}

fn layout_hbar_chart(
    ctx: &mut LayoutCtx,
    doc: &Document,
    title: TextSlice,
    unit: TextSlice,
    eff_max: u32,
    st: usize,
    count: usize,
) {
    let deck = is_deck(ctx.mode);
    let pad: u32 = if deck { 1500 } else { 1150 };
    let title_fs = pct_of(ctx.base_fs, 112);
    let title_lh = pct_of(title_fs, 130);
    let title_h: u32 = if !title.is_empty() { title_lh + 700 } else { 0 };
    let bar_h: u32 = if deck { 2200 } else { 1550 };
    let row_gap: u32 = if deck { 950 } else { 700 };
    let plot_h = (count as u32) * bar_h + ((count - 1) as u32) * row_gap;
    let axis_h: u32 = if deck { 1500 } else { 1200 };
    let card_h = pad + title_h + plot_h + 400 + axis_h + pad;

    ctx.ensure_space(card_h);
    let card_y = ctx.cursor_y;
    ctx.emit_fill_rounded(ctx.region_x, card_y, ctx.region_w, card_h, 450, ctx.theme.bg, 255);
    ctx.emit_stroke_rounded(ctx.region_x, card_y, ctx.region_w, card_h, 450, 70, ctx.theme.border);

    let ix = ctx.region_x + pad;
    let iw = max_u32(sub_sat_u32(ctx.region_w, 2 * pad), 2000);
    let mut y = card_y + pad;
    if !title.is_empty() {
        let base = y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, title_fs, title_lh);
        ctx.emit_doc_slice(doc, ix, base, FontId::SansBold, title_fs, ctx.theme.primary, title);
        y += title_h;
    }

    let label_w = pct_of(iw, 29);
    let val_w = max_u32(pct_of(iw, 14), if deck { 5500 } else { 4200 });
    let gap_l: u32 = 750;
    let gap_r: u32 = 650;
    let plot_x = ix + label_w + gap_l;
    let plot_w = max_u32(sub_sat_u32(iw, label_w + gap_l + gap_r + val_w), 1200);
    draw_hbar_grid(ctx, plot_x, plot_w, y, y + plot_h + 250, eff_max);

    let lbl_fs_pref = pct_of(ctx.base_fs, 90);
    let val_fs_pref = pct_of(ctx.base_fs, 90);
    let unit_bytes = doc.text.slice(unit);
    let mut i: usize = 0;
    while i < count {
        let bar = doc.chart_bars[st + i];
        let row_y = y + (i as u32) * (bar_h + row_gap);
        let lb = doc.text.slice(bar.label);
        let lfs = fit_label_fs(FontId::Sans, lb, label_w, lbl_fs_pref, 620);
        let lw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, lb, lfs);
        let lbase = row_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, lfs, bar_h);
        ctx.emit_text(ix + sub_sat_u32(label_w, lw), lbase, FontId::Sans, lfs, ctx.theme.text, lb);

        let mut bw = scale_bar(min_u32(bar.value, eff_max), plot_w, eff_max);
        if bar.value > 0 && bw < 280 {
            bw = min_u32(280, plot_w);
        }
        if bw > 0 {
            ctx.emit_fill_rounded(plot_x, row_y, bw, bar_h, 250, bar_color(ctx, bar, i), 255);
        }

        let vbuf = format_val_unit(bar.value, unit_bytes);
        let vfs = fit_label_fs(FontId::SansBold, vbuf.as_slice(), val_w, val_fs_pref, 620);
        let vbase = row_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, vfs, bar_h);
        ctx.emit_text(plot_x + plot_w + gap_r, vbase, FontId::SansBold, vfs, ctx.theme.primary, vbuf.as_slice());
        i += 1;
    }
    ctx.advance_y(card_h + if deck { 1200 } else { 1000 });
}

fn draw_vbar_grid(
    ctx: &mut LayoutCtx,
    ix: u32,
    y_axis_w: u32,
    plot_x: u32,
    plot_w: u32,
    plot_bot: u32,
    plot_h: u32,
    eff_max: u32,
) {
    let pref_fs = clamp_u32(pct_of(ctx.base_fs, 78), 650, 1100);
    let mut g: u32 = 0;
    while g <= 4 {
        let gy = plot_bot - (((plot_h as u64) * (g as u64)) / 4) as u32;
        let sw: u32 = if g == 0 { 85 } else { 45 };
        let col = if g == 0 { ctx.theme.muted } else { ctx.theme.border };
        ctx.emit_line(plot_x, gy, plot_x + plot_w, gy, sw, col);

        let tick_val = (((eff_max as u64) * (g as u64)) / 4) as u32;
        let mut tbuf = Vec::new();
        push_u32_ascii(&mut tbuf, tick_val);
        let tick_fs = fit_label_fs(FontId::Sans, tbuf.as_slice(), y_axis_w, pref_fs, 520);
        let tick_lh = pct_of(tick_fs, 120);
        let tw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, tbuf.as_slice(), tick_fs);
        let ty = sub_sat_u32(gy, tick_lh / 2) + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, tick_fs, tick_lh);
        ctx.emit_text(ix + sub_sat_u32(y_axis_w, tw), ty, FontId::Sans, tick_fs, ctx.theme.muted, tbuf.as_slice());
        g += 1;
    }
}

fn layout_vbar_chart(
    ctx: &mut LayoutCtx,
    doc: &Document,
    title: TextSlice,
    unit: TextSlice,
    eff_max: u32,
    st: usize,
    count: usize,
) {
    let deck = is_deck(ctx.mode);
    let pad: u32 = if deck { 1600 } else { 1200 };
    let title_fs = pct_of(ctx.base_fs, 112);
    let title_lh = pct_of(title_fs, 130);
    let title_h: u32 = if !title.is_empty() { title_lh + 900 } else { 0 };
    let val_top_h: u32 = if deck { 1600 } else { 1200 };
    let cat_bot_h: u32 = if deck { 2200 } else { 1700 };
    let overhead = 2 * pad + title_h + val_top_h + cat_bot_h;
    let max_fit_plot = sub_sat_u32(ctx.content_bottom - ctx.content_top, overhead + 600);
    let plot_h = min_u32(if deck { 20000 } else { 14500 }, max_u32(max_fit_plot, 4000));
    let card_h = overhead + plot_h;

    ctx.ensure_space(card_h);
    let card_y = ctx.cursor_y;
    ctx.emit_fill_rounded(ctx.region_x, card_y, ctx.region_w, card_h, 450, ctx.theme.bg, 255);
    ctx.emit_stroke_rounded(ctx.region_x, card_y, ctx.region_w, card_h, 450, 70, ctx.theme.border);

    let ix = ctx.region_x + pad;
    let iw = max_u32(sub_sat_u32(ctx.region_w, 2 * pad), 2000);
    let mut y = card_y + pad;
    if !title.is_empty() {
        let base = y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, title_fs, title_lh);
        ctx.emit_doc_slice(doc, ix, base, FontId::SansBold, title_fs, ctx.theme.primary, title);
        y += title_h;
    }

    let tick_fs = clamp_u32(pct_of(ctx.base_fs, 78), 650, 1100);
    let base_y_w: u32 = if deck { 4800 } else { 3600 };
    let dyn_y_w = max_u32(base_y_w, measure_u32_cpt(eff_max, tick_fs) + 500);
    let y_axis_w = min_u32(dyn_y_w, pct_of(iw, 35));
    let plot_x = ix + y_axis_w + 600;
    let plot_w = max_u32(sub_sat_u32(iw, y_axis_w + 600), 1200);
    let plot_bot = y + val_top_h + plot_h;
    draw_vbar_grid(ctx, ix, y_axis_w, plot_x, plot_w, plot_bot, plot_h, eff_max);

    let slot_w = max_u32(plot_w / (count as u32), 1);
    let bar_w = max_u32(min_u32(pct_of(slot_w, 54), 8400), min_u32(300, slot_w));
    let val_fs_pref = pct_of(ctx.base_fs, 88);
    let cat_fs_pref = pct_of(ctx.base_fs, 90);
    let unit_bytes = doc.text.slice(unit);

    let mut i: usize = 0;
    while i < count {
        let bar = doc.chart_bars[st + i];
        let slot_x = plot_x + (i as u32) * slot_w;
        let bx = slot_x + sub_sat_u32(slot_w, bar_w) / 2;
        let mut bh = scale_bar(min_u32(bar.value, eff_max), plot_h, eff_max);
        if bar.value > 0 && bh < 280 {
            bh = min_u32(280, plot_h);
        }
        let by = plot_bot - bh;
        if bh > 0 {
            ctx.emit_fill_rounded(bx, by, bar_w, bh, 250, bar_color(ctx, bar, i), 255);
        }

        let vbuf = format_val_unit(bar.value, unit_bytes);
        let vfs = fit_label_fs(FontId::SansBold, vbuf.as_slice(), slot_w, val_fs_pref, 620);
        let vw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, vbuf.as_slice(), vfs);
        ctx.emit_text(slot_x + sub_sat_u32(slot_w, vw) / 2, sub_sat_u32(by, 320), FontId::SansBold, vfs, ctx.theme.primary, vbuf.as_slice());

        let lb = doc.text.slice(bar.label);
        let lfs = fit_label_fs(FontId::Sans, lb, max_u32(sub_sat_u32(slot_w, 200), 400), cat_fs_pref, 620);
        let lw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, lb, lfs);
        let lbase = plot_bot + 350 + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, lfs, cat_bot_h - 350);
        ctx.emit_text(slot_x + sub_sat_u32(slot_w, lw) / 2, lbase, FontId::Sans, lfs, ctx.theme.text, lb);
        i += 1;
    }
    ctx.advance_y(card_h + if deck { 1200 } else { 1000 });
}

pub fn layout_chart(
    ctx: &mut LayoutCtx,
    doc: &Document,
    kind: ChartKind,
    title: TextSlice,
    unit: TextSlice,
    max_val: u32,
    bars_start: u32,
    bars_len: u32,
) {
    let total = doc.chart_bars.len();
    let st = min_usize(bars_start as usize, total);
    let count = min_usize(bars_len as usize, total - st);
    if count == 0 {
        return;
    }
    let eff_max = compute_eff_max(doc, st, count, max_val);
    match kind {
        ChartKind::HBar => layout_hbar_chart(ctx, doc, title, unit, eff_max, st, count),
        ChartKind::Bar => layout_vbar_chart(ctx, doc, title, unit, eff_max, st, count),
    }
}
