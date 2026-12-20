// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{
    A4_HEIGHT_CPT, A4_WIDTH_CPT, DisplayOp, FontId, PageScene, Rgb, TextArena, TextSlice,
    bezier_k, clamp_radius,
};

use crate::rt_core::pdf::format::{
    blend_over_bg, flip_y_point, flip_y_rect, fmt_cpt_into, fmt_rgb_into, push_pdf_escaped,
    sat_add, sat_sub,
};

fn copy_tag(buf: &mut [u8], mut pos: usize, tag: &[u8]) -> usize {
    let mut i: usize = 0;
    while i < tag.len() {
        buf[pos] = tag[i];
        pos += 1;
        i += 1;
    }
    pos
}

fn push_move_to(out: &mut Vec<u8>, x: u32, y: u32) {
    let mut buf = [0u8; 32];
    let mut p = fmt_cpt_into(buf.as_mut_slice(), 0, x);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, y);
    buf[p] = b' ';
    buf[p + 1] = b'm';
    buf[p + 2] = b'\n';
    out.extend_from_slice(buf.as_slice().split_at(p + 3).0);
}

fn push_line_to(out: &mut Vec<u8>, x: u32, y: u32) {
    let mut buf = [0u8; 32];
    let mut p = fmt_cpt_into(buf.as_mut_slice(), 0, x);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, y);
    buf[p] = b' ';
    buf[p + 1] = b'l';
    buf[p + 2] = b'\n';
    out.extend_from_slice(buf.as_slice().split_at(p + 3).0);
}

fn push_curve_to(
    out: &mut Vec<u8>,
    x1: u32,
    y1: u32,
    x2: u32,
    y2: u32,
    x3: u32,
    y3: u32,
) {
    let mut buf = [0u8; 96];
    let mut p = fmt_cpt_into(buf.as_mut_slice(), 0, x1);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, y1);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, x2);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, y2);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, x3);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, y3);
    buf[p] = b' ';
    buf[p + 1] = b'c';
    buf[p + 2] = b'\n';
    out.extend_from_slice(buf.as_slice().split_at(p + 3).0);
}

fn emit_bg_fill(out: &mut Vec<u8>, page_w: u32, page_h: u32, bg: Rgb) {
    let mut buf = [0u8; 64];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, bg);
    p = copy_tag(buf.as_mut_slice(), p, b" rg 0 0 ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, page_w);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, page_h);
    p = copy_tag(buf.as_mut_slice(), p, b" re f\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
}

fn emit_fill_rect(
    out: &mut Vec<u8>,
    page_h: u32,
    bg: Rgb,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    color: Rgb,
    alpha: u8,
) {
    if w == 0 || h == 0 || alpha == 0 {
        return;
    }
    let c = blend_over_bg(color, alpha, bg);
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 80];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, c);
    p = copy_tag(buf.as_mut_slice(), p, b" rg ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, x);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, pdf_y);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, w);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, h);
    p = copy_tag(buf.as_mut_slice(), p, b" re f\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
}

fn emit_stroke_rect(
    out: &mut Vec<u8>,
    page_h: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    stroke_w: u32,
    color: Rgb,
) {
    if w == 0 || h == 0 || stroke_w == 0 {
        return;
    }
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 96];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, color);
    p = copy_tag(buf.as_mut_slice(), p, b" RG ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, stroke_w);
    p = copy_tag(buf.as_mut_slice(), p, b" w ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, x);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, pdf_y);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, w);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, h);
    p = copy_tag(buf.as_mut_slice(), p, b" re S\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
}

fn emit_rounded_rect_path(out: &mut Vec<u8>, x0: u32, y0: u32, w: u32, h: u32, r: u32)
{
    let k = bezier_k(r);
    let r_mk = r - k;

    let x_l_r = sat_add(x0, r);
    let x_l_rk = sat_add(x0, r_mk);
    let x_r_mr = sat_add(x0, w - r);
    let x_r_mrk = sat_add(x_r_mr, k);
    let x_r = sat_add(x0, w);

    let y_b_r = sat_add(y0, r);
    let y_b_rk = sat_add(y0, r_mk);
    let y_t_mr = sat_add(y0, h - r);
    let y_t_mrk = sat_add(y_t_mr, k);
    let y_t = sat_add(y0, h);

    push_move_to(out, x_l_r, y0);
    push_line_to(out, x_r_mr, y0);
    push_curve_to(out, x_r_mrk, y0, x_r, y_b_rk, x_r, y_b_r);
    push_line_to(out, x_r, y_t_mr);
    push_curve_to(out, x_r, y_t_mrk, x_r_mrk, y_t, x_r_mr, y_t);
    push_line_to(out, x_l_r, y_t);
    push_curve_to(out, x_l_rk, y_t, x0, y_t_mrk, x0, y_t_mr);
    push_line_to(out, x0, y_b_r);
    push_curve_to(out, x0, y_b_rk, x_l_rk, y0, x_l_r, y0);
}

fn emit_fill_rounded_rect(
    out: &mut Vec<u8>,
    page_h: u32,
    bg: Rgb,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    radius: u32,
    color: Rgb,
    alpha: u8,
) {
    if w == 0 || h == 0 || alpha == 0 {
        return;
    }
    let r_raw = clamp_radius(radius, w, h);
    let r = if r_raw <= 200000 { r_raw } else { 200000 };
    if r == 0 {
        emit_fill_rect(out, page_h, bg, x, y, w, h, color, alpha);
        return;
    }
    let c = blend_over_bg(color, alpha, bg);
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 24];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, c);
    p = copy_tag(buf.as_mut_slice(), p, b" rg\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
    emit_rounded_rect_path(out, x, pdf_y, w, h, r);
    out.extend_from_slice(b"h f\n");
}

fn emit_stroke_rounded_rect(
    out: &mut Vec<u8>,
    page_h: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    radius: u32,
    stroke_w: u32,
    color: Rgb,
) {
    if w == 0 || h == 0 || stroke_w == 0 {
        return;
    }
    let r_raw = clamp_radius(radius, w, h);
    let r = if r_raw <= 200000 { r_raw } else { 200000 };
    if r == 0 {
        emit_stroke_rect(out, page_h, x, y, w, h, stroke_w, color);
        return;
    }
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 40];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, color);
    p = copy_tag(buf.as_mut_slice(), p, b" RG ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, stroke_w);
    p = copy_tag(buf.as_mut_slice(), p, b" w\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
    emit_rounded_rect_path(out, x, pdf_y, w, h, r);
    out.extend_from_slice(b"h S\n");
}

fn emit_line(
    out: &mut Vec<u8>,
    page_h: u32,
    x1: u32,
    y1: u32,
    x2: u32,
    y2: u32,
    stroke_w: u32,
    color: Rgb,
) {
    if stroke_w == 0 {
        return;
    }
    let py1 = flip_y_point(page_h, y1);
    let py2 = flip_y_point(page_h, y2);
    let mut buf = [0u8; 96];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, color);
    p = copy_tag(buf.as_mut_slice(), p, b" RG ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, stroke_w);
    p = copy_tag(buf.as_mut_slice(), p, b" w ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, x1);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, py1);
    p = copy_tag(buf.as_mut_slice(), p, b" m ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, x2);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, py2);
    p = copy_tag(buf.as_mut_slice(), p, b" l S\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
}

fn emit_fill_circle(out: &mut Vec<u8>, page_h: u32, cx: u32, cy: u32, r: u32, color: Rgb) {
    if r == 0 {
        return;
    }
    let r_safe = if r <= 200000 { r } else { 200000 };
    let k = bezier_k(r_safe);
    let py = flip_y_point(page_h, cy);

    let x_l = sat_sub(cx, r_safe);
    let x_r = sat_add(cx, r_safe);
    let y_b = sat_sub(py, r_safe);
    let y_t = sat_add(py, r_safe);
    let cx_mk = sat_sub(cx, k);
    let cx_pk = sat_add(cx, k);
    let py_mk = sat_sub(py, k);
    let py_pk = sat_add(py, k);

    let mut buf = [0u8; 24];
    let mut p = fmt_rgb_into(buf.as_mut_slice(), 0, color);
    p = copy_tag(buf.as_mut_slice(), p, b" rg\n");
    out.extend_from_slice(buf.as_slice().split_at(p).0);

    push_move_to(out, x_r, py);
    push_curve_to(out, x_r, py_pk, cx_pk, y_t, cx, y_t);
    push_curve_to(out, cx_mk, y_t, x_l, py_pk, x_l, py);
    push_curve_to(out, x_l, py_mk, cx_mk, y_b, cx, y_b);
    push_curve_to(out, cx_pk, y_b, x_r, py_mk, x_r, py);
    out.extend_from_slice(b"h f\n");
}

fn font_digit(font: FontId) -> u8 {
    match font {
        FontId::Sans => b'1',
        FontId::SansBold => b'2',
        FontId::SansItalic => b'3',
        FontId::Mono => b'4',
    }
}

fn emit_draw_text(
    out: &mut Vec<u8>,
    page_h: u32,
    arena: &TextArena,
    x: u32,
    baseline_y: u32,
    font: FontId,
    font_size_cpt: u32,
    color: Rgb,
    text: TextSlice,
) {
    let slice = arena.slice(text);
    if slice.len() == 0 || font_size_cpt == 0 {
        return;
    }
    let pdf_y = flip_y_point(page_h, baseline_y);
    let mut buf = [0u8; 96];
    let mut p = copy_tag(buf.as_mut_slice(), 0, b"BT /F");
    buf[p] = font_digit(font);
    buf[p + 1] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 2, font_size_cpt);
    p = copy_tag(buf.as_mut_slice(), p, b" Tf ");
    p = fmt_rgb_into(buf.as_mut_slice(), p, color);
    p = copy_tag(buf.as_mut_slice(), p, b" rg ");
    p = fmt_cpt_into(buf.as_mut_slice(), p, x);
    buf[p] = b' ';
    p = fmt_cpt_into(buf.as_mut_slice(), p + 1, pdf_y);
    p = copy_tag(buf.as_mut_slice(), p, b" Td (");
    out.extend_from_slice(buf.as_slice().split_at(p).0);
    push_pdf_escaped(out, slice);
    out.extend_from_slice(b") Tj ET\n");
}

fn emit_op(out: &mut Vec<u8>, page_h: u32, bg: Rgb, arena: &TextArena, op: DisplayOp) {
    match op {
        DisplayOp::FillRect { x, y, w, h, color, alpha } => {
            emit_fill_rect(out, page_h, bg, x, y, w, h, color, alpha);
        }
        DisplayOp::StrokeRect { x, y, w, h, stroke_w, color } => {
            emit_stroke_rect(out, page_h, x, y, w, h, stroke_w, color);
        }
        DisplayOp::FillRoundedRect { x, y, w, h, radius, color, alpha } => {
            emit_fill_rounded_rect(out, page_h, bg, x, y, w, h, radius, color, alpha);
        }
        DisplayOp::StrokeRoundedRect { x, y, w, h, radius, stroke_w, color } => {
            emit_stroke_rounded_rect(out, page_h, x, y, w, h, radius, stroke_w, color);
        }
        DisplayOp::Line { x1, y1, x2, y2, stroke_w, color } => {
            emit_line(out, page_h, x1, y1, x2, y2, stroke_w, color);
        }
        DisplayOp::FillCircle { cx, cy, r, color } => {
            emit_fill_circle(out, page_h, cx, cy, r, color);
        }
        DisplayOp::FillSector { cx, cy, r, start_mdeg: _, sweep_mdeg: _, color } => {
            emit_fill_circle(out, page_h, cx, cy, r, color);
        }
        DisplayOp::DrawText { x, baseline_y, font, font_size_cpt, color, text } => {
            emit_draw_text(out, page_h, arena, x, baseline_y, font, font_size_cpt, color, text);
        }
        DisplayOp::MediaBox { x, y, w, h, slot_id: _ } => {
            emit_stroke_rect(out, page_h, x, y, w, h, 75, Rgb::new(0xCB, 0xD5, 0xE1));
        }
    }
}

/// Builds the PDF 1.4 content stream bytes for a single `PageScene`.
pub fn build_page_stream(page: &PageScene, arena: &TextArena) -> Vec<u8> {
    let page_w = if page.width > 0 { page.width } else { A4_WIDTH_CPT };
    let page_h = if page.height > 0 { page.height } else { A4_HEIGHT_CPT };
    let ops_capped = if page.ops.len() < 1000000 { page.ops.len() } else { 1000000 };
    let mut out = Vec::with_capacity(ops_capped * 64 + 128);
    emit_bg_fill(&mut out, page_w, page_h, page.bg);
    let mut i: usize = 0;
    while i < page.ops.len() {
        emit_op(&mut out, page_h, page.bg, arena, page.ops[i]);
        i += 1;
    }
    out
}

/// Builds a clean fallback content stream for an empty default A4 page.
pub fn build_blank_page_stream(page_w: u32, page_h: u32, bg: Rgb) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    emit_bg_fill(&mut out, page_w, page_h, bg);
    out
}
