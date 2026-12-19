// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, CalloutKind, Document, FontId, KpiItem, KpiTone, Rgb, TextSlice, clamp_u32};
use crate::rt_core::layout::cursor::{
    LayoutCtx, body_line_h, code_font_size, cover_bg_for, is_deck, max_u32, min_u32, min_usize,
    muted_on_dark, pct_of, sub_sat_u32, subtitle_on_dark,
};
use crate::rt_core::layout::text::{draw_wrapped_text, wrap_code_line, wrap_plain_slice, wrap_spans};

fn to_upper_ascii(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= b'a' && b <= b'z' {
            out.push(b - 32);
        } else {
            out.push(b);
        }
        i += 1;
    }
    out
}

fn fit_font_size(font: FontId, bytes: &[u8], max_w: u32, pref_fs: u32, min_fs: u32) -> u32 {
    if bytes.is_empty() || max_w == 0 {
        return pref_fs;
    }
    let w = crate::rt_core::metrics::measure_text_cpt(font, bytes, pref_fs);
    if w <= max_w || w == 0 {
        return pref_fs;
    }
    let scaled = (((pref_fs as u64) * (max_w as u64)) / (w as u64)) as u32;
    clamp_u32(scaled, min_fs, pref_fs)
}

fn draw_badge_pill(
    ctx: &mut LayoutCtx,
    doc: &Document,
    badge: TextSlice,
    x: u32,
    y: u32,
    max_w: u32,
    bfs: u32,
    pad_x: u32,
    pill_h: u32,
    radius: u32,
) -> u32 {
    if badge.is_empty() {
        return 0;
    }
    let up = to_upper_ascii(doc.text.slice(badge));
    let bw = crate::rt_core::metrics::measure_text_cpt(FontId::SansBold, up.as_slice(), bfs);
    let pill_w = min_u32(bw + 2 * pad_x, max_w);
    ctx.emit_fill_rounded(x, y, pill_w, pill_h, radius, ctx.theme.accent, 255);
    let by = y + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, bfs, pill_h);
    ctx.emit_text(x + pad_x, by, FontId::SansBold, bfs, Rgb::WHITE, up.as_slice());
    pill_h
}

fn layout_deck_cover(
    ctx: &mut LayoutCtx,
    doc: &Document,
    badge: TextSlice,
    title: TextSlice,
    subtitle: TextSlice,
    meta: TextSlice,
) {
    let bg = cover_bg_for(ctx.theme);
    ctx.emit_fill_rect(0, 0, ctx.page_w, ctx.page_h, bg, 255);
    ctx.emit_fill_rect(0, 0, 1400, ctx.page_h, ctx.theme.accent, 255);

    let x = min_u32(7600, ctx.page_w / 6);
    let max_w = sub_sat_u32(ctx.page_w, x + 6400);
    let mut y = min_u32(11500, ctx.page_h / 4);

    let ph = draw_badge_pill(ctx, doc, badge, x, y, max_w, 1050, 800, 2100, 350);
    if ph > 0 {
        y += ph + 2400;
    }

    let eff_title = if title.is_empty() { doc.meta.title } else { title };
    if !eff_title.is_empty() {
        let wt = wrap_plain_slice(doc, eff_title, FontId::SansBold, max_w, 3800);
        y = draw_wrapped_text(ctx, doc, &wt, x, max_w, y, 4400, 3800, Rgb::WHITE, Align::Left) + 1400;
    }
    ctx.emit_fill_rounded(x, y, min_u32(7200, max_w), 350, 175, ctx.theme.accent, 255);
    y += 2000;

    let eff_sub = if subtitle.is_empty() { doc.meta.subtitle } else { subtitle };
    if !eff_sub.is_empty() {
        let wt = wrap_plain_slice(doc, eff_sub, FontId::Sans, max_w, 1750);
        y = draw_wrapped_text(ctx, doc, &wt, x, max_w, y, 2400, 1750, subtitle_on_dark(), Align::Left);
    }
    if !meta.is_empty() {
        let my = max_u32(y + 1800, sub_sat_u32(ctx.page_h, 6800));
        let wt = wrap_plain_slice(doc, meta, FontId::Sans, max_w, 1200);
        draw_wrapped_text(ctx, doc, &wt, x, max_w, my, 1600, 1200, muted_on_dark(), Align::Left);
    }

    let p = ctx.cur_page;
    ctx.flags[p].skip_header = true;
    ctx.flags[p].skip_footer = true;
    ctx.flags[p].is_cover_slide = true;
    ctx.cursor_y = ctx.content_bottom;
}

fn calc_report_banner_h(
    has_badge: bool,
    t_lines: usize,
    tlh: u32,
    s_lines: usize,
    slh: u32,
    m_lines: usize,
    mlh: u32,
    pad_y: u32,
) -> u32 {
    let mut h: u32 = 0;
    if has_badge {
        h += 1550 + 800;
    }
    if t_lines > 0 {
        h += (t_lines as u32) * tlh + 600;
    }
    if s_lines > 0 {
        h += (s_lines as u32) * slh + 700;
    }
    if m_lines > 0 {
        h += 450 + (m_lines as u32) * mlh;
    }
    max_u32(h + 2 * pad_y, 5000)
}

fn layout_report_cover(
    ctx: &mut LayoutCtx,
    doc: &Document,
    badge: TextSlice,
    title: TextSlice,
    subtitle: TextSlice,
    meta: TextSlice,
) {
    let eff_title = if title.is_empty() { doc.meta.title } else { title };
    let eff_sub = if subtitle.is_empty() { doc.meta.subtitle } else { subtitle };
    let pad_left: u32 = 2200;
    let pad_y: u32 = 1600;
    let inner_w = max_u32(sub_sat_u32(ctx.region_w, pad_left + 2000), 1000);

    let tfs = clamp_u32(pct_of(ctx.base_fs, 225), 1600, 3200);
    let tlh = pct_of(tfs, 118);
    let sfs = clamp_u32(pct_of(ctx.base_fs, 110), 900, 1800);
    let slh = pct_of(sfs, 132);
    let mfs = clamp_u32(pct_of(ctx.base_fs, 88), 750, 1400);
    let mlh = pct_of(mfs, 130);

    let wt_title = wrap_plain_slice(doc, eff_title, FontId::SansBold, inner_w, tfs);
    let wt_sub = wrap_plain_slice(doc, eff_sub, FontId::Sans, inner_w, sfs);
    let wt_meta = wrap_plain_slice(doc, meta, FontId::Sans, inner_w, mfs);
    let banner_h = calc_report_banner_h(
        !badge.is_empty(),
        wt_title.line_count(),
        tlh,
        wt_sub.line_count(),
        slh,
        wt_meta.line_count(),
        mlh,
        pad_y,
    );

    let start_y = if ctx.cur_page == 0 && ctx.cursor_y == ctx.content_top && !ctx.in_column {
        ctx.flags[0].skip_header = true;
        ctx.margin
    } else {
        ctx.ensure_space(banner_h);
        ctx.cursor_y
    };

    let bg = cover_bg_for(ctx.theme);
    ctx.emit_fill_rounded(ctx.region_x, start_y, ctx.region_w, banner_h, 600, bg, 255);
    ctx.emit_fill_rounded(ctx.region_x + 700, start_y + 600, 320, max_u32(sub_sat_u32(banner_h, 1200), 400), 160, ctx.theme.accent, 255);

    let tx = ctx.region_x + pad_left;
    let mut y = start_y + pad_y;
    let ph = draw_badge_pill(ctx, doc, badge, tx, y, inner_w, 760, 550, 1550, 280);
    if ph > 0 {
        y += ph + 800;
    }
    if wt_title.line_count() > 0 {
        y = draw_wrapped_text(ctx, doc, &wt_title, tx, inner_w, y, tlh, tfs, Rgb::WHITE, Align::Left) + 600;
    }
    if wt_sub.line_count() > 0 {
        y = draw_wrapped_text(ctx, doc, &wt_sub, tx, inner_w, y, slh, sfs, subtitle_on_dark(), Align::Left) + 700;
    }
    if wt_meta.line_count() > 0 {
        ctx.emit_line(tx, y, tx + min_u32(5000, inner_w), y, 80, ctx.theme.accent);
        draw_wrapped_text(ctx, doc, &wt_meta, tx, inner_w, y + 450, mlh, mfs, muted_on_dark(), Align::Left);
    }
    ctx.cursor_y = min_u32(start_y + banner_h + 1300, ctx.content_bottom);
}

pub fn layout_cover(
    ctx: &mut LayoutCtx,
    doc: &Document,
    badge: TextSlice,
    title: TextSlice,
    subtitle: TextSlice,
    meta: TextSlice,
) {
    if is_deck(ctx.mode) {
        layout_deck_cover(ctx, doc, badge, title, subtitle, meta);
    } else {
        layout_report_cover(ctx, doc, badge, title, subtitle, meta);
    }
}

fn kpi_tone_color(ctx: &LayoutCtx, tone: KpiTone) -> Rgb {
    match tone {
        KpiTone::Up => ctx.theme.success,
        KpiTone::Down => ctx.theme.danger,
        KpiTone::Neutral => ctx.theme.accent,
    }
}

fn kpi_delta_color(ctx: &LayoutCtx, tone: KpiTone) -> Rgb {
    match tone {
        KpiTone::Up => ctx.theme.success,
        KpiTone::Down => ctx.theme.danger,
        KpiTone::Neutral => ctx.theme.muted,
    }
}

fn draw_single_kpi(
    ctx: &mut LayoutCtx,
    doc: &Document,
    item: KpiItem,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    pad_x: u32,
) {
    let strip_color = kpi_tone_color(ctx, item.tone);
    ctx.emit_fill_rounded(x, y, w, h, 450, ctx.theme.surface, 255);
    ctx.emit_fill_rounded(x + 60, y + 60, sub_sat_u32(w, 120), 300, 150, strip_color, 255);
    ctx.emit_stroke_rounded(x, y, w, h, 450, 70, ctx.theme.border);

    let deck = is_deck(ctx.mode);
    let inner_w = max_u32(sub_sat_u32(w, 2 * pad_x), 400);
    let tx = x + pad_x;
    let mut cy = y + 300 + if deck { 850 } else { 650 };

    let up_label = to_upper_ascii(doc.text.slice(item.label));
    let lfs_pref = if deck { 950 } else { 720 };
    let lfs = fit_font_size(FontId::SansBold, up_label.as_slice(), inner_w, lfs_pref, 580);
    let llh = pct_of(lfs_pref, 130);
    let lbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, lfs, llh);
    ctx.emit_text(tx, lbase, FontId::SansBold, lfs, ctx.theme.muted, up_label.as_slice());
    cy += llh + if deck { 550 } else { 400 };

    let val_bytes = doc.text.slice(item.value);
    let vfs_pref = if deck { 2450 } else { 1850 };
    let vfs = fit_font_size(FontId::SansBold, val_bytes, inner_w, vfs_pref, 950);
    let vlh = pct_of(vfs_pref, 118);
    let vbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, vfs, vlh);
    ctx.emit_text(tx, vbase, FontId::SansBold, vfs, ctx.theme.primary, val_bytes);
    cy += vlh + if deck { 500 } else { 350 };

    let delta_bytes = doc.text.slice(item.delta);
    if !delta_bytes.is_empty() {
        let dfs_pref = if deck { 1050 } else { 800 };
        let dfs = fit_font_size(FontId::SansBold, delta_bytes, inner_w, dfs_pref, 600);
        let dlh = pct_of(dfs_pref, 125);
        let dbase = cy + crate::rt_core::metrics::baseline_offset_cpt(FontId::SansBold, dfs, dlh);
        let dcol = kpi_delta_color(ctx, item.tone);
        ctx.emit_text(tx, dbase, FontId::SansBold, dfs, dcol, delta_bytes);
    }
}

pub fn layout_kpi_row(ctx: &mut LayoutCtx, doc: &Document, start: u32, len: u32) {
    let total = doc.kpi_items.len();
    let st = min_usize(start as usize, total);
    let avail_cnt = min_usize(len as usize, total - st);
    let count = min_usize(avail_cnt, 4);
    if count == 0 {
        return;
    }
    let deck = is_deck(ctx.mode);
    let gutter: u32 = if deck { 1300 } else { 900 };
    let pad_x: u32 = if deck { 1100 } else { 750 };
    let card_h: u32 = if deck { 9200 } else { 6600 };

    ctx.ensure_space(card_h);
    let y = ctx.cursor_y;
    let total_gutters = ((count - 1) as u32) * gutter;
    let usable_w = sub_sat_u32(ctx.region_w, total_gutters);
    let base_w = max_u32(usable_w / (count as u32), 1);
    let rem = usable_w - base_w * (count as u32);

    let mut cx = ctx.region_x;
    let mut i: usize = 0;
    while i < count {
        let cw = base_w + if (i as u32) < rem { 1 } else { 0 };
        let item = doc.kpi_items[st + i];
        draw_single_kpi(ctx, doc, item, cx, y, cw, card_h, pad_x);
        cx += cw + gutter;
        i += 1;
    }
    ctx.advance_y(card_h + if deck { 1400 } else { 1100 });
}

fn callout_colors(ctx: &LayoutCtx, kind: CalloutKind) -> (Rgb, Rgb) {
    match kind {
        CalloutKind::Info => (ctx.theme.info_tint, ctx.theme.info),
        CalloutKind::Warn => (ctx.theme.warn_tint, ctx.theme.warn),
        CalloutKind::Success => (ctx.theme.success_tint, ctx.theme.success),
        CalloutKind::Quote => (ctx.theme.surface, ctx.theme.accent),
    }
}

pub fn layout_callout(
    ctx: &mut LayoutCtx,
    doc: &Document,
    kind: CalloutKind,
    title: TextSlice,
    spans_start: u32,
    spans_len: u32,
) {
    let deck = is_deck(ctx.mode);
    let bar_w: u32 = 400;
    let pad_left: u32 = bar_w + if deck { 1000 } else { 850 };
    let pad_right: u32 = if deck { 1100 } else { 900 };
    let pad_y: u32 = if deck { 1000 } else { 800 };
    let inner_w = max_u32(sub_sat_u32(ctx.region_w, pad_left + pad_right), 1000);

    let tfs = pct_of(ctx.base_fs, 102);
    let tlh = pct_of(tfs, 130);
    let bfs = pct_of(ctx.base_fs, 95);
    let blh = body_line_h(bfs);

    let wt_title = wrap_plain_slice(doc, title, FontId::SansBold, inner_w, tfs);
    let wt_body = wrap_spans(doc, spans_start, spans_len, inner_w, bfs, false, FontId::Sans);

    let mut inner_h: u32 = 0;
    if wt_title.line_count() > 0 {
        inner_h += (wt_title.line_count() as u32) * tlh;
        if wt_body.line_count() > 0 {
            inner_h += 300;
        }
    }
    if wt_body.line_count() > 0 {
        inner_h += (wt_body.line_count() as u32) * blh;
    }
    let box_h = max_u32(inner_h + 2 * pad_y, 2400);

    ctx.ensure_space(box_h);
    let y = ctx.cursor_y;
    let (bg, accent) = callout_colors(ctx, kind);

    ctx.emit_fill_rounded(ctx.region_x, y, ctx.region_w, box_h, 400, bg, 255);
    ctx.emit_stroke_rounded(ctx.region_x, y, ctx.region_w, box_h, 400, 60, ctx.theme.border);
    ctx.emit_fill_rounded(ctx.region_x, y, bar_w, box_h, 200, accent, 255);

    let tx = ctx.region_x + pad_left;
    let mut cy = y + pad_y;
    if wt_title.line_count() > 0 {
        cy = draw_wrapped_text(ctx, doc, &wt_title, tx, inner_w, cy, tlh, tfs, accent, Align::Left);
        cy += 300;
    }
    if wt_body.line_count() > 0 {
        draw_wrapped_text(ctx, doc, &wt_body, tx, inner_w, cy, blh, bfs, ctx.theme.text, Align::Left);
    }

    ctx.advance_y(box_h + if deck { 1200 } else { 1000 });
}

fn code_lang_header_h(
    doc: &Document,
    lang: TextSlice,
    first_line: TextSlice,
    inner_w: u32,
    fs: u32,
    lh: u32,
    show_lang: bool,
) -> u32 {
    if !show_lang || lang.is_empty() {
        return 0;
    }
    let lfs = clamp_u32(pct_of(fs, 82), 600, 1100);
    let lw = crate::rt_core::metrics::measure_text_cpt(FontId::Mono, doc.text.slice(lang), lfs);
    let f0w = crate::rt_core::metrics::measure_text_cpt(FontId::Mono, doc.text.slice(first_line), fs);
    if f0w + lw + 800 <= inner_w {
        0
    } else {
        lh + 250
    }
}

fn draw_code_chunk(
    ctx: &mut LayoutCtx,
    doc: &Document,
    lang: TextSlice,
    lines: &[TextSlice],
    start_idx: usize,
    end_idx: usize,
    fs: u32,
    lh: u32,
    pad_x: u32,
    pad_y: u32,
    show_lang: bool,
) {
    let inner_w = max_u32(sub_sat_u32(ctx.region_w, 2 * pad_x), 1000);
    let hdr_h = code_lang_header_h(doc, lang, lines[start_idx], inner_w, fs, lh, show_lang);
    let count = (end_idx - start_idx) as u32;
    let box_h = hdr_h + count * lh + 2 * pad_y;
    let y = ctx.cursor_y;

    ctx.emit_fill_rounded(ctx.region_x, y, ctx.region_w, box_h, 400, ctx.theme.surface, 255);
    ctx.emit_stroke_rounded(ctx.region_x, y, ctx.region_w, box_h, 400, 75, ctx.theme.border);

    if show_lang && !lang.is_empty() {
        let lfs = clamp_u32(pct_of(fs, 82), 600, 1100);
        let lb = doc.text.slice(lang);
        let lw = crate::rt_core::metrics::measure_text_cpt(FontId::Mono, lb, lfs);
        let lx = ctx.region_x + sub_sat_u32(ctx.region_w, lw + pad_x);
        let ly = y + pad_y + crate::rt_core::metrics::baseline_offset_cpt(FontId::Mono, lfs, lh);
        ctx.emit_text(lx, ly, FontId::Mono, lfs, ctx.theme.muted, lb);
        if hdr_h > 0 {
            let rule_y = y + pad_y + lh + 60;
            ctx.emit_line(ctx.region_x + pad_x, rule_y, ctx.region_x + ctx.region_w - pad_x, rule_y, 40, ctx.theme.border);
        }
    }

    let base_off = crate::rt_core::metrics::baseline_offset_cpt(FontId::Mono, fs, lh);
    let mut cy = y + pad_y + hdr_h;
    let mut i = start_idx;
    while i < end_idx {
        let sl = lines[i];
        if !sl.is_empty() {
            ctx.emit_doc_slice(doc, ctx.region_x + pad_x, cy + base_off, FontId::Mono, fs, ctx.theme.text, sl);
        }
        cy += lh;
        i += 1;
    }
    ctx.advance_y(box_h + 900);
}

pub fn layout_code_block(
    ctx: &mut LayoutCtx,
    doc: &Document,
    lang: TextSlice,
    lines_start: u32,
    lines_len: u32,
) {
    let total = doc.code_lines.len();
    let st = min_usize(lines_start as usize, total);
    let en = min_usize(st + lines_len as usize, total);
    if st >= en {
        return;
    }

    let pad_x: u32 = 1000;
    let pad_y: u32 = 800;
    let inner_w = max_u32(sub_sat_u32(ctx.region_w, 2 * pad_x), 1000);
    let fs = code_font_size(ctx.base_fs);
    let lh = pct_of(fs, 138);

    let mut wrapped = Vec::new();
    let mut i = st;
    while i < en {
        let parts = wrap_code_line(doc, doc.code_lines[i], inner_w, fs);
        let mut j: usize = 0;
        while j < parts.len() {
            wrapped.push(parts[j]);
            j += 1;
        }
        i += 1;
    }
    if wrapped.is_empty() {
        return;
    }

    let first_hdr = code_lang_header_h(doc, lang, wrapped[0], inner_w, fs, lh, true);
    let full_h = first_hdr + (wrapped.len() as u32) * lh + 2 * pad_y;
    ctx.ensure_space(full_h);
    if is_deck(ctx.mode) || ctx.in_column || ctx.cursor_y + full_h <= ctx.content_bottom {
        draw_code_chunk(ctx, doc, lang, wrapped.as_slice(), 0, wrapped.len(), fs, lh, pad_x, pad_y, true);
        return;
    }

    let mut pos: usize = 0;
    while pos < wrapped.len() {
        let hdr = if pos == 0 { first_hdr } else { 0 };
        let avail = sub_sat_u32(ctx.remaining_h(), 2 * pad_y + hdr);
        let mut fit = (avail / max_u32(lh, 1)) as usize;
        if fit == 0 {
            if ctx.cursor_y > ctx.content_top {
                ctx.break_page();
                continue;
            }
            fit = 1;
        }
        let end = min_usize(pos + fit, wrapped.len());
        draw_code_chunk(ctx, doc, lang, wrapped.as_slice(), pos, end, fs, lh, pad_x, pad_y, pos == 0);
        pos = end;
        if pos < wrapped.len() {
            ctx.break_page();
        }
    }
}
