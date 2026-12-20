// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use crate::rt_core::model::{DisplayOp, FontId, PageScene, Rgb, TextArena, clamp_radius};
use crate::rt_core::metrics::afm_width;
use crate::rt_core::png::atlas::{ATLAS_BASELINE_ROW, ATLAS_EM_PX, ATLAS_H, ATLAS_W, glyph_row_u32};
use crate::rt_core::png::canvas::Canvas;

#[derive(Clone, Copy)]
pub struct Scale {
    pub page_w: u32,
    pub page_h: u32,
    pub out_w: u32,
    pub out_h: u32,
}

impl Scale {
    pub fn new(page_w: u32, page_h: u32, out_w: u32, out_h: u32) -> Scale {
        let pw = if page_w > 0 { page_w } else { 1 };
        let ph = if page_h > 0 { page_h } else { 1 };
        Scale { page_w: pw, page_h: ph, out_w, out_h }
    }

    pub fn x(self, cpt: u32) -> u32 {
        (((cpt as u64) * (self.out_w as u64) + ((self.page_w / 2) as u64)) / (self.page_w as u64)) as u32
    }

    pub fn y(self, cpt: u32) -> u32 {
        (((cpt as u64) * (self.out_h as u64) + ((self.page_h / 2) as u64)) / (self.page_h as u64)) as u32
    }

    pub fn len(self, cpt: u32) -> u32 {
        self.x(cpt)
    }

    pub fn stroke(self, sw_cpt: u32) -> u32 {
        if sw_cpt == 0 {
            return 0;
        }
        let px = self.len(sw_cpt);
        if px == 0 { 1 } else { px }
    }
}

fn abs_diff_u32(a: u32, b: u32) -> u32 {
    if a >= b { a - b } else { b - a }
}

fn scale_alpha_cov4(alpha: u8, cov: u32) -> u8 {
    (((alpha as u32) * cov + 2) / 4) as u8
}

/// 2x2 integer supersampled coverage (`0..=4`) for a pixel at unsigned offset `(dx, dy)`
/// inside an `r x r` corner quadrant (`0 <= dx < r`, `0 <= dy < r`).
fn corner_fill_cov4(dx: u32, dy: u32, r: u32) -> u32 {
    let rq: u64 = (r as u64) * 4;
    let r2: u64 = rq * rq;
    let qx0: u64 = rq - (dx as u64) * 4 - 1;
    let qx1: u64 = rq - (dx as u64) * 4 - 3;
    let qy0: u64 = rq - (dy as u64) * 4 - 1;
    let qy1: u64 = rq - (dy as u64) * 4 - 3;

    let mut cov: u32 = 0;
    if qx0 * qx0 + qy0 * qy0 <= r2 { cov += 1; }
    if qx1 * qx1 + qy0 * qy0 <= r2 { cov += 1; }
    if qx0 * qx0 + qy1 * qy1 <= r2 { cov += 1; }
    if qx1 * qx1 + qy1 * qy1 <= r2 { cov += 1; }
    cov
}

/// 2x2 integer supersampled annulus coverage (`0..=4`) for stroked rounded corners.
fn corner_stroke_cov4(dx: u32, dy: u32, r: u32, sw: u32) -> u32 {
    let rq: u64 = (r as u64) * 4;
    let r_out2: u64 = rq * rq;
    let r_in: u64 = if r > sw { ((r - sw) as u64) * 4 } else { 0 };
    let r_in2: u64 = r_in * r_in;

    let qx0: u64 = rq - (dx as u64) * 4 - 1;
    let qx1: u64 = rq - (dx as u64) * 4 - 3;
    let qy0: u64 = rq - (dy as u64) * 4 - 1;
    let qy1: u64 = rq - (dy as u64) * 4 - 3;

    let mut cov: u32 = 0;
    let d00 = qx0 * qx0 + qy0 * qy0;
    let d10 = qx1 * qx1 + qy0 * qy0;
    let d01 = qx0 * qx0 + qy1 * qy1;
    let d11 = qx1 * qx1 + qy1 * qy1;
    if d00 <= r_out2 && d00 >= r_in2 { cov += 1; }
    if d10 <= r_out2 && d10 >= r_in2 { cov += 1; }
    if d01 <= r_out2 && d01 >= r_in2 { cov += 1; }
    if d11 <= r_out2 && d11 >= r_in2 { cov += 1; }
    cov
}

fn draw_stroke_rect_px(c: &mut Canvas, x0: u32, y0: u32, w: u32, h: u32, sw: u32, color: Rgb) {
    if sw == 0 || w == 0 || h == 0 {
        return;
    }
    if sw * 2 >= w || sw * 2 >= h {
        c.fill_rect_px(x0, y0, w, h, color, 255);
        return;
    }
    let t = sw;
    c.fill_rect_px(x0, y0, w, t, color, 255);
    c.fill_rect_px(x0, y0 + h - t, w, t, color, 255);
    c.fill_rect_px(x0, y0 + t, t, h - 2 * t, color, 255);
    c.fill_rect_px(x0 + w - t, y0 + t, t, h - 2 * t, color, 255);
}

fn draw_fill_rounded_rect_px(
    c: &mut Canvas,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    rad: u32,
    color: Rgb,
    alpha: u8,
) {
    if alpha == 0 || w == 0 || h == 0 {
        return;
    }
    let r = clamp_radius(rad, w, h);
    if r == 0 {
        c.fill_rect_px(x0, y0, w, h, color, alpha);
        return;
    }
    if h > 2 * r {
        c.fill_rect_px(x0, y0 + r, w, h - 2 * r, color, alpha);
    }
    if w > 2 * r {
        c.fill_rect_px(x0 + r, y0, w - 2 * r, r, color, alpha);
        c.fill_rect_px(x0 + r, y0 + h - r, w - 2 * r, r, color, alpha);
    }
    let mut dy: u32 = 0;
    while dy < r {
        let mut dx: u32 = 0;
        while dx < r {
            let cov = corner_fill_cov4(dx, dy, r);
            if cov > 0 {
                let a = scale_alpha_cov4(alpha, cov);
                c.blend_pixel(x0 + dx, y0 + dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + dy, color, a);
                c.blend_pixel(x0 + dx, y0 + h - 1 - dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + h - 1 - dy, color, a);
            }
            dx += 1;
        }
        dy += 1;
    }
}

fn draw_stroke_rounded_rect_px(
    c: &mut Canvas,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    rad: u32,
    sw: u32,
    color: Rgb,
) {
    if sw == 0 || w == 0 || h == 0 {
        return;
    }
    let r = clamp_radius(rad, w, h);
    if r == 0 {
        draw_stroke_rect_px(c, x0, y0, w, h, sw, color);
        return;
    }
    if w > 2 * r {
        c.fill_rect_px(x0 + r, y0, w - 2 * r, sw, color, 255);
        let by = if h > sw { y0 + h - sw } else { y0 };
        c.fill_rect_px(x0 + r, by, w - 2 * r, sw, color, 255);
    }
    if h > 2 * r {
        c.fill_rect_px(x0, y0 + r, sw, h - 2 * r, color, 255);
        let rx = if w > sw { x0 + w - sw } else { x0 };
        c.fill_rect_px(rx, y0 + r, sw, h - 2 * r, color, 255);
    }
    let mut dy: u32 = 0;
    while dy < r {
        let mut dx: u32 = 0;
        while dx < r {
            let cov = corner_stroke_cov4(dx, dy, r, sw);
            if cov > 0 {
                let a = scale_alpha_cov4(255, cov);
                c.blend_pixel(x0 + dx, y0 + dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + dy, color, a);
                c.blend_pixel(x0 + dx, y0 + h - 1 - dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + h - 1 - dy, color, a);
            }
            dx += 1;
        }
        dy += 1;
    }
}

fn draw_line_px(c: &mut Canvas, x1: u32, y1: u32, x2: u32, y2: u32, sw: u32, color: Rgb) {
    if sw == 0 {
        return;
    }
    let half = sw / 2;
    if y1 == y2 {
        let lx = if x1 < x2 { x1 } else { x2 };
        let rx = if x1 < x2 { x2 } else { x1 };
        let ty = if y1 >= half { y1 - half } else { 0 };
        c.fill_rect_px(lx, ty, rx - lx + 1, sw, color, 255);
        return;
    }
    if x1 == x2 {
        let ty = if y1 < y2 { y1 } else { y2 };
        let by = if y1 < y2 { y2 } else { y1 };
        let lx = if x1 >= half { x1 - half } else { 0 };
        c.fill_rect_px(lx, ty, sw, by - ty + 1, color, 255);
        return;
    }
    let dx = abs_diff_u32(x2, x1);
    let dy = abs_diff_u32(y2, y1);
    let steps = if dx > dy { dx } else { dy };
    let mut i: u32 = 0;
    while i <= steps {
        let px = if x2 >= x1 {
            x1 + (((dx as u64) * (i as u64) + (steps as u64) / 2) / (steps as u64)) as u32
        } else {
            x1 - (((dx as u64) * (i as u64) + (steps as u64) / 2) / (steps as u64)) as u32
        };
        let py = if y2 >= y1 {
            y1 + (((dy as u64) * (i as u64) + (steps as u64) / 2) / (steps as u64)) as u32
        } else {
            y1 - (((dy as u64) * (i as u64) + (steps as u64) / 2) / (steps as u64)) as u32
        };
        let lx = if px >= half { px - half } else { 0 };
        let ty = if py >= half { py - half } else { 0 };
        c.fill_rect_px(lx, ty, sw, sw, color, 255);
        i += 1;
    }
}

fn draw_fill_circle_px(c: &mut Canvas, cx: u32, cy: u32, r: u32, color: Rgb) {
    if r == 0 {
        c.set_pixel(cx, cy, color);
        return;
    }
    let min_x = if cx >= r { cx - r } else { 0 };
    let min_y = if cy >= r { cy - r } else { 0 };
    let max_x = cx + r;
    let max_y = cy + r;
    let cxq: u64 = (cx as u64) * 4 + 2;
    let cyq: u64 = (cy as u64) * 4 + 2;
    let r2: u64 = ((r as u64) * 4) * ((r as u64) * 4);

    let mut py: u32 = min_y;
    while py <= max_y {
        let mut px: u32 = min_x;
        while px <= max_x {
            let mut cov: u32 = 0;
            let qx0: u64 = (px as u64) * 4 + 1;
            let qx1: u64 = (px as u64) * 4 + 3;
            let qy0: u64 = (py as u64) * 4 + 1;
            let qy1: u64 = (py as u64) * 4 + 3;
            let dx0 = if qx0 >= cxq { qx0 - cxq } else { cxq - qx0 };
            let dx1 = if qx1 >= cxq { qx1 - cxq } else { cxq - qx1 };
            let dy0 = if qy0 >= cyq { qy0 - cyq } else { cyq - qy0 };
            let dy1 = if qy1 >= cyq { qy1 - cyq } else { cyq - qy1 };
            if dx0 * dx0 + dy0 * dy0 <= r2 { cov += 1; }
            if dx1 * dx1 + dy0 * dy0 <= r2 { cov += 1; }
            if dx0 * dx0 + dy1 * dy1 <= r2 { cov += 1; }
            if dx1 * dx1 + dy1 * dy1 <= r2 { cov += 1; }
            if cov > 0 {
                c.blend_pixel(px, py, color, scale_alpha_cov4(255, cov));
            }
            px += 1;
        }
        py += 1;
    }
}

/// Blits one 2-bit antialiased glyph row directly into hoisted framebuffer slice `buf`
/// with ZERO per-pixel function calls (bilinear 8.8 sampling + upscaling edge sharpen + blend).
fn blit_glyph_row(
    buf: &mut [u8],
    cw: u32,
    row_off: usize,
    row0: u32,
    row1: u32,
    fy: u32,
    gx0: u32,
    dst_w: u32,
    den_w: u32,
    sharpen: bool,
    italic_add: u32,
    italic_sub: u32,
    color: Rgb,
) {
    let wy0: u32 = 256 - fy;
    let sr: u32 = color.r as u32;
    let sg: u32 = color.g as u32;
    let sb: u32 = color.b as u32;
    let mut dx: u32 = 0;
    while dx < dst_w {
        let base_px = gx0 + dx + italic_add;
        if base_px >= italic_sub {
            let px = base_px - italic_sub;
            if px < cw {
                let u88: u32 = (dx * (ATLAS_W - 1) * 256) / den_w;
                let sx0: u32 = u88 >> 8;
                let fx: u32 = u88 & 255;
                let sx1: u32 = if sx0 + 1 < 16 { sx0 + 1 } else { 15 };
                let c00: u32 = (row0 >> (sx0 << 1)) & 3;
                let c10: u32 = (row0 >> (sx1 << 1)) & 3;
                let c01: u32 = (row1 >> (sx0 << 1)) & 3;
                let c11: u32 = (row1 >> (sx1 << 1)) & 3;
                let wx0: u32 = 256 - fx;
                let sum: u32 = c00 * wx0 * wy0 + c10 * fx * wy0 + c01 * wx0 * fy + c11 * fx * fy;
                let mut cov: u32 = (sum * 85) >> 16;
                if sharpen && cov > 0 && cov < 255 {
                    cov = if cov <= 56 {
                        0
                    } else if cov >= 200 {
                        255
                    } else {
                        ((cov - 56) * 255) / 144
                    };
                }
                if cov > 0 {
                    let idx = row_off + (px as usize) * 3;
                    if cov >= 255 {
                        buf[idx] = color.r;
                        buf[idx + 1] = color.g;
                        buf[idx + 2] = color.b;
                    } else {
                        let inv = 255 - cov;
                        buf[idx] = ((sr * cov + (buf[idx] as u32) * inv + 127) / 255) as u8;
                        buf[idx + 1] = ((sg * cov + (buf[idx + 1] as u32) * inv + 127) / 255) as u8;
                        buf[idx + 2] = ((sb * cov + (buf[idx + 2] as u32) * inv + 127) / 255) as u8;
                    }
                }
            }
        }
        dx += 1;
    }
}

fn blit_glyph(
    buf: &mut [u8],
    cw: u32,
    ch_h: u32,
    font_id: u8,
    ch: u8,
    gx0: u32,
    base_y: u32,
    dst_w: u32,
    dst_h: u32,
    dst_base: u32,
    color: Rgb,
    italic: bool,
) {
    if ch <= 32 || ch > 126 {
        return;
    }
    let den_h: u32 = if dst_h > 1 { dst_h - 1 } else { 1 };
    let den_w: u32 = if dst_w > 1 { dst_w - 1 } else { 1 };
    let stride: usize = (cw as usize) * 3;
    let sharpen = dst_h >= 28;
    let mut dy: u32 = 0;
    while dy < dst_h {
        if base_y + dy >= dst_base {
            let py = base_y + dy - dst_base;
            if py < ch_h {
                let v88: u32 = (dy * (ATLAS_H - 1) * 256) / den_h;
                let sy0: u32 = v88 >> 8;
                let sy1: u32 = if sy0 + 1 < 20 { sy0 + 1 } else { 19 };
                let row0 = glyph_row_u32(font_id, ch, sy0);
                let row1 = glyph_row_u32(font_id, ch, sy1);
                if row0 != 0 || row1 != 0 {
                    let mut it_add: u32 = 0;
                    let mut it_sub: u32 = 0;
                    if italic {
                        if dst_base >= dy {
                            it_add = ((dst_base - dy) * 21) / 100;
                        } else {
                            it_sub = ((dy - dst_base) * 21) / 100;
                        }
                    }
                    blit_glyph_row(
                        buf,
                        cw,
                        (py as usize) * stride,
                        row0,
                        row1,
                        v88 & 255,
                        gx0,
                        dst_w,
                        den_w,
                        sharpen,
                        it_add,
                        it_sub,
                        color,
                    );
                }
            }
        }
        dy += 1;
    }
}

fn draw_text_run(
    c: &mut Canvas,
    s: Scale,
    x_cpt: u32,
    baseline_y_cpt: u32,
    font: FontId,
    font_size_cpt: u32,
    color: Rgb,
    bytes: &[u8],
) {
    if bytes.len() == 0 || font_size_cpt == 0 {
        return;
    }
    let raw_sz = s.len(font_size_cpt);
    let size_px = if raw_sz < 6 { 6 } else if raw_sz > 200 { 200 } else { raw_sz };
    let dst_h_raw = (size_px * ATLAS_H + ATLAS_EM_PX / 2) / ATLAS_EM_PX;
    let dst_h = if dst_h_raw < 6 { 6 } else { dst_h_raw };
    let dst_w_raw = (dst_h * ATLAS_W + ATLAS_H / 2) / ATLAS_H;
    let dst_w = if dst_w_raw < 4 { 4 } else { dst_w_raw };
    let dst_base = (dst_h * ATLAS_BASELINE_ROW + ATLAS_H / 2) / ATLAS_H;
    let base_y_px = s.y(baseline_y_cpt);

    let cw = c.w;
    let ch_h = c.h;
    let buf = c.pixels.as_mut_slice();
    let font_id = font.as_u8();
    let italic = font_id == 2;
    let mut afm_accum: u64 = 0;
    let mut i: usize = 0;
    while i < bytes.len() {
        let ch = bytes[i];
        let dx_cpt: u64 = (afm_accum * (font_size_cpt as u64) + 500) / 1000;
        let pen_cpt: u32 = ((x_cpt as u64) + dx_cpt) as u32;
        let gx0 = s.x(pen_cpt);
        blit_glyph(buf, cw, ch_h, font_id, ch, gx0, base_y_px, dst_w, dst_h, dst_base, color, italic);
        afm_accum += afm_width(font, ch) as u64;
        i += 1;
    }
}

fn draw_op(c: &mut Canvas, s: Scale, op: DisplayOp, text: &TextArena) {
    match op {
        DisplayOp::FillRect { x, y, w, h, color, alpha } => {
            let x0 = s.x(x);
            let y0 = s.y(y);
            let x1 = s.x(x + w);
            let y1 = s.y(y + h);
            c.fill_rect_px(x0, y0, x1 - x0, y1 - y0, color, alpha);
        }
        DisplayOp::StrokeRect { x, y, w, h, stroke_w, color } => {
            let x0 = s.x(x);
            let y0 = s.y(y);
            let x1 = s.x(x + w);
            let y1 = s.y(y + h);
            draw_stroke_rect_px(c, x0, y0, x1 - x0, y1 - y0, s.stroke(stroke_w), color);
        }
        DisplayOp::FillRoundedRect { x, y, w, h, radius, color, alpha } => {
            let x0 = s.x(x);
            let y0 = s.y(y);
            let x1 = s.x(x + w);
            let y1 = s.y(y + h);
            draw_fill_rounded_rect_px(c, x0, y0, x1 - x0, y1 - y0, s.len(radius), color, alpha);
        }
        DisplayOp::StrokeRoundedRect { x, y, w, h, radius, stroke_w, color } => {
            let x0 = s.x(x);
            let y0 = s.y(y);
            let x1 = s.x(x + w);
            let y1 = s.y(y + h);
            draw_stroke_rounded_rect_px(
                c,
                x0,
                y0,
                x1 - x0,
                y1 - y0,
                s.len(radius),
                s.stroke(stroke_w),
                color,
            );
        }
        DisplayOp::Line { x1, y1, x2, y2, stroke_w, color } => {
            draw_line_px(c, s.x(x1), s.y(y1), s.x(x2), s.y(y2), s.stroke(stroke_w), color);
        }
        DisplayOp::FillCircle { cx, cy, r, color } => {
            draw_fill_circle_px(c, s.x(cx), s.y(cy), s.len(r), color);
        }
        DisplayOp::FillSector { cx, cy, r, start_mdeg: _, sweep_mdeg: _, color } => {
            draw_fill_circle_px(c, s.x(cx), s.y(cy), s.len(r), color);
        }
        DisplayOp::DrawText { x, baseline_y, font, font_size_cpt, color, text: slice } => {
            let bytes = text.slice(slice);
            draw_text_run(c, s, x, baseline_y, font, font_size_cpt, color, bytes);
        }
        DisplayOp::MediaBox { x, y, w, h, slot_id: _ } => {
            let x0 = s.x(x);
            let y0 = s.y(y);
            let x1 = s.x(x + w);
            let y1 = s.y(y + h);
            draw_stroke_rect_px(c, x0, y0, x1 - x0, y1 - y0, 1, Rgb::new(0xCB, 0xD5, 0xE1));
        }
    }
}

pub fn render_scene(c: &mut Canvas, page: &PageScene, text: &TextArena) {
    let s = Scale::new(page.width, page.height, c.w, c.h);
    let mut i: usize = 0;
    while i < page.ops.len() {
        draw_op(c, s, page.ops[i], text);
        i += 1;
    }
}
