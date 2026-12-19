// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Document, FontId};
use crate::rt_core::layout::cursor::{LayoutCtx, is_deck, push_u32_ascii, sub_sat_u32};

fn matches_at(data: &[u8], pos: usize, pat: &[u8]) -> bool {
    if pos + pat.len() > data.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < pat.len() {
        if data[pos + i] != pat[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn expand_template(raw: &[u8], page_num: u32, total_pages: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < raw.len() {
        if matches_at(raw, i, b"{page}") {
            push_u32_ascii(&mut out, page_num);
            i += 6;
        } else if matches_at(raw, i, b"{pages}") {
            push_u32_ascii(&mut out, total_pages);
            i += 7;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    out
}

fn trim_bounds(data: &[u8], mut st: usize, mut en: usize) -> (usize, usize) {
    while st < en && data[st] == b' ' {
        st += 1;
    }
    while en > st && data[en - 1] == b' ' {
        en -= 1;
    }
    (st, en)
}

fn find_last_pipe(data: &[u8]) -> (bool, usize) {
    let mut found = false;
    let mut idx: usize = 0;
    let mut i: usize = 0;
    while i < data.len() {
        if data[i] == b'|' {
            found = true;
            idx = i;
        }
        i += 1;
    }
    (found, idx)
}

fn emit_chrome_bar_text(
    ctx: &mut LayoutCtx,
    page_idx: usize,
    text: &[u8],
    fallback_right: &[u8],
    baseline_y: u32,
    font_size: u32,
) {
    let (has_pipe, pipe_idx) = find_last_pipe(text);
    if has_pipe {
        let (ls, le) = trim_bounds(text, 0, pipe_idx);
        let (rs, re) = trim_bounds(text, pipe_idx + 1, text.len());
        if le > ls {
            ctx.emit_text_on(
                page_idx,
                ctx.content_x,
                baseline_y,
                FontId::Sans,
                font_size,
                ctx.theme.muted,
                &text[ls..le],
            );
        }
        if re > rs {
            let right_bytes = &text[rs..re];
            let rw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, right_bytes, font_size);
            let rx = ctx.content_x + sub_sat_u32(ctx.content_w, rw);
            ctx.emit_text_on(
                page_idx,
                rx,
                baseline_y,
                FontId::Sans,
                font_size,
                ctx.theme.muted,
                right_bytes,
            );
        }
        return;
    }

    let (ts, te) = trim_bounds(text, 0, text.len());
    if te > ts {
        ctx.emit_text_on(
            page_idx,
            ctx.content_x,
            baseline_y,
            FontId::Sans,
            font_size,
            ctx.theme.muted,
            &text[ts..te],
        );
    }
    if !fallback_right.is_empty() {
        let rw = crate::rt_core::metrics::measure_text_cpt(FontId::Sans, fallback_right, font_size);
        let rx = ctx.content_x + sub_sat_u32(ctx.content_w, rw);
        ctx.emit_text_on(
            page_idx,
            rx,
            baseline_y,
            FontId::Sans,
            font_size,
            ctx.theme.muted,
            fallback_right,
        );
    }
}

fn apply_page_header(
    ctx: &mut LayoutCtx,
    doc: &Document,
    page_idx: usize,
    page_num: u32,
    total_pages: u32,
) {
    if !ctx.has_header || ctx.flags[page_idx].skip_header {
        return;
    }
    let fs: u32 = 800;
    let lh: u32 = 1100;
    let base_y = ctx.margin + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, fs, lh);
    let expanded = expand_template(doc.text.slice(doc.meta.header), page_num, total_pages);
    let date_bytes = doc.text.slice(doc.meta.date);
    emit_chrome_bar_text(ctx, page_idx, expanded.as_slice(), date_bytes, base_y, fs);
    let rule_y = ctx.margin + 1450;
    ctx.emit_line_on(
        page_idx,
        ctx.content_x,
        rule_y,
        ctx.content_x + ctx.content_w,
        rule_y,
        50,
        ctx.theme.border,
    );
}

fn apply_page_footer(
    ctx: &mut LayoutCtx,
    doc: &Document,
    page_idx: usize,
    page_num: u32,
    total_pages: u32,
) {
    if !ctx.has_footer || ctx.flags[page_idx].skip_footer {
        return;
    }
    let deck = is_deck(ctx.mode);
    let fs: u32 = if deck { 950 } else { 800 };
    let lh: u32 = if deck { 1250 } else { 1100 };
    let rule_y = ctx.content_bottom + if deck { 350 } else { 450 };
    ctx.emit_line_on(
        page_idx,
        ctx.content_x,
        rule_y,
        ctx.content_x + ctx.content_w,
        rule_y,
        50,
        ctx.theme.border,
    );
    let text_top = rule_y + 300;
    let base_y = text_top + crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, fs, lh);
    let expanded = expand_template(doc.text.slice(doc.meta.footer), page_num, total_pages);
    emit_chrome_bar_text(ctx, page_idx, expanded.as_slice(), &[], base_y, fs);
}

pub fn apply_chrome(ctx: &mut LayoutCtx, doc: &Document) {
    let total_pages = ctx.dl.pages.len() as u32;
    let deck = is_deck(ctx.mode);
    let mut p: usize = 0;
    while p < ctx.dl.pages.len() {
        let page_num = (p as u32) + 1;
        if deck {
            if !ctx.flags[p].is_cover_slide {
                ctx.emit_fill_rect_on(p, 0, 0, ctx.page_w, 420, ctx.theme.accent, 255);
                apply_page_footer(ctx, doc, p, page_num, total_pages);
            }
        } else {
            apply_page_header(ctx, doc, p, page_num, total_pages);
            apply_page_footer(ctx, doc, p, page_num, total_pages);
        }
        p += 1;
    }
}
