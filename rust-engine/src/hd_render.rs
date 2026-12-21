//! High-DPI Retina Inter 4.1 scene rasterizer (zero external dependencies).
//! Uses a 64px 4-bit antialiased Inter 4.1 + LiberationMono glyph atlas (`inter_hd_atlas.bin`)
//! with exact area-box downsampling, subpixel horizontal placement, and optical heading tracking.

use crate::rt_core::metrics::afm_width;
use crate::rt_core::model::{clamp_radius, DisplayOp, FontId, PageScene, Rgb, TextArena};
use crate::rt_core::png::canvas::Canvas;
use crate::rt_core::png::draw::Scale;

const ATLAS_BYTES: &[u8] = include_bytes!("../../assets/fonts/inter_hd_atlas.bin");
const HEADER_LEN: usize = 10;
const ENTRY_LEN: usize = 10;
const NUM_FONTS: usize = 4;
const NUM_GLYPHS: usize = 95;
const DIR_LEN: usize = NUM_FONTS * NUM_GLYPHS * ENTRY_LEN;
const BITMAP_BASE: usize = HEADER_LEN + DIR_LEN;
const ATLAS_EM: f32 = 64.0;

#[derive(Clone, Copy)]
struct GlyphMeta {
    off: usize,
    w: usize,
    h: usize,
    x_off: f32,
    y_off: f32,
    adv: f32,
}

#[inline]
fn glyph_meta(font_id: usize, ch: u8) -> GlyphMeta {
    let fi = if font_id < NUM_FONTS { font_id } else { 0 };
    let ci = if (32..=126).contains(&ch) { (ch - 32) as usize } else { 0 };
    let pos = HEADER_LEN + (fi * NUM_GLYPHS + ci) * ENTRY_LEN;
    let off = u32::from_le_bytes([
        ATLAS_BYTES[pos],
        ATLAS_BYTES[pos + 1],
        ATLAS_BYTES[pos + 2],
        ATLAS_BYTES[pos + 3],
    ]) as usize;
    let w = ATLAS_BYTES[pos + 4] as usize;
    let h = ATLAS_BYTES[pos + 5] as usize;
    let x_off = (ATLAS_BYTES[pos + 6] as i8) as f32;
    let y_off = (ATLAS_BYTES[pos + 7] as i8) as f32;
    let adv_x10 = u16::from_le_bytes([ATLAS_BYTES[pos + 8], ATLAS_BYTES[pos + 9]]) as f32;
    GlyphMeta {
        off,
        w,
        h,
        x_off,
        y_off,
        adv: adv_x10 * 0.1,
    }
}

#[inline]
fn sample_nibble(bitmap: &[u8], w: usize, x: usize, y: usize) -> f32 {
    let idx = y * w + x;
    let byte = bitmap[idx >> 1];
    let nib = if (idx & 1) == 0 { byte >> 4 } else { byte & 0x0F };
    (nib as f32) * (1.0 / 15.0)
}

/// Area-box downsampler for crisp Retina antialiasing from 64px Inter glyphs at any target size.
#[allow(clippy::too_many_arguments)]
fn blit_hd_glyph(
    c: &mut Canvas,
    gm: GlyphMeta,
    pen_x: f32,
    base_y: f32,
    scale: f32,
    color: Rgb,
) {
    if gm.w == 0 || gm.h == 0 {
        return;
    }
    let bitmap = &ATLAS_BYTES[BITMAP_BASE + gm.off..];
    let dst_x0_f = pen_x + gm.x_off * scale;
    let dst_y0_f = base_y + gm.y_off * scale;
    let dst_x1_f = dst_x0_f + (gm.w as f32) * scale;
    let dst_y1_f = dst_y0_f + (gm.h as f32) * scale;

    let ix0 = (dst_x0_f.floor() as i32).max(0);
    let iy0 = (dst_y0_f.floor() as i32).max(0);
    let ix1 = (dst_x1_f.ceil() as i32).min(c.w as i32);
    let iy1 = (dst_y1_f.ceil() as i32).min(c.h as i32);
    if ix0 >= ix1 || iy0 >= iy1 {
        return;
    }

    let inv_scale = 1.0 / scale;
    let gw_f = gm.w as f32;
    let gh_f = gm.h as f32;
    let sr = color.r as f32;
    let sg = color.g as f32;
    let sb = color.b as f32;
    let is_dark_ink = (color.r as u32 + color.g as u32 + color.b as u32) < 380;
    let stride = (c.w as usize) * 3;
    let buf = c.pixels.as_mut_slice();

    for py in iy0..iy1 {
        let sy_a = ((py as f32 - dst_y0_f) * inv_scale).clamp(0.0, gh_f);
        let sy_b = (((py + 1) as f32 - dst_y0_f) * inv_scale).clamp(0.0, gh_f);
        if sy_b <= sy_a {
            continue;
        }
        let sy_start = (sy_a.floor() as usize).min(gm.h - 1);
        let sy_end = (sy_b.ceil() as usize).min(gm.h);
        let row_off = (py as usize) * stride;

        for px in ix0..ix1 {
            let sx_a = ((px as f32 - dst_x0_f) * inv_scale).clamp(0.0, gw_f);
            let sx_b = (((px + 1) as f32 - dst_x0_f) * inv_scale).clamp(0.0, gw_f);
            if sx_b <= sx_a {
                continue;
            }
            let sx_start = (sx_a.floor() as usize).min(gm.w - 1);
            let sx_end = (sx_b.ceil() as usize).min(gm.w);

            // Exact weighted area coverage over source pixels in [sx_a, sx_b] x [sy_a, sy_b]
            let mut acc = 0.0f32;
            let mut area = 0.0f32;
            for sy in sy_start..sy_end {
                let wy = ((sy + 1) as f32).min(sy_b) - (sy as f32).max(sy_a);
                if wy <= 0.0 {
                    continue;
                }
                for sx in sx_start..sx_end {
                    let wx = ((sx + 1) as f32).min(sx_b) - (sx as f32).max(sx_a);
                    if wx <= 0.0 {
                        continue;
                    }
                    let w = wx * wy;
                    acc += sample_nibble(bitmap, gm.w, sx, sy) * w;
                    area += w;
                }
            }
            if area <= 0.0 {
                continue;
            }
            let mut cov = (acc / area).clamp(0.0, 1.0);
            if cov <= 0.004 {
                continue;
            }
            // Subtle CoreText-like optical contrast boost for dark ink on light paper
            if is_dark_ink && cov < 0.99 {
                cov = cov.powf(0.86);
            }
            let idx = row_off + (px as usize) * 3;
            if cov >= 0.996 {
                buf[idx] = color.r;
                buf[idx + 1] = color.g;
                buf[idx + 2] = color.b;
            } else {
                let inv = 1.0 - cov;
                buf[idx] = (sr * cov + (buf[idx] as f32) * inv + 0.5) as u8;
                buf[idx + 1] = (sg * cov + (buf[idx + 1] as f32) * inv + 0.5) as u8;
                buf[idx + 2] = (sb * cov + (buf[idx + 2] as f32) * inv + 0.5) as u8;
            }
        }
    }
}

fn utf8_to_atlas_ascii(bytes: &[u8]) -> Vec<u8> {
    if bytes.is_ascii() {
        return bytes.to_vec();
    }
    let s = String::from_utf8_lossy(bytes);
    let mut out = Vec::with_capacity(bytes.len() + 8);
    for ch in s.chars() {
        match ch {
            ' '..='~' => out.push(ch as u8),
            '₹' => out.extend_from_slice(b"Rs."),
            '€' => out.extend_from_slice(b"EUR "),
            '£' => out.extend_from_slice(b"GBP "),
            '¥' => out.extend_from_slice(b"JPY "),
            '—' => out.extend_from_slice(b"--"),
            '–' => out.push(b'-'),
            '•' | '·' => out.push(b'*'),
            '“' | '”' => out.push(b'"'),
            '‘' | '’' => out.push(b'\''),
            '…' => out.extend_from_slice(b"..."),
            '→' => out.extend_from_slice(b"->"),
            '×' => out.push(b'x'),
            '©' => out.extend_from_slice(b"(c)"),
            '®' => out.extend_from_slice(b"(R)"),
            'é' | 'è' | 'ê' | 'ë' => out.push(b'e'),
            'á' | 'à' | 'â' | 'ä' | 'ã' => out.push(b'a'),
            'í' | 'ì' | 'î' | 'ï' => out.push(b'i'),
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => out.push(b'o'),
            'ú' | 'ù' | 'û' | 'ü' => out.push(b'u'),
            'ñ' => out.push(b'n'),
            'ç' => out.push(b'c'),
            'É' => out.push(b'E'),
            'Á' | 'À' => out.push(b'A'),
            'Ö' => out.push(b'O'),
            'Ü' => out.push(b'U'),
            _ => out.push(b' '),
        }
    }
    out
}

fn draw_text_run_hd(
    c: &mut Canvas,
    s: Scale,
    x_cpt: u32,
    baseline_y_cpt: u32,
    font: FontId,
    font_size_cpt: u32,
    color: Rgb,
    bytes: &[u8],
) {
    if bytes.is_empty() || font_size_cpt == 0 {
        return;
    }
    let clean = utf8_to_atlas_ascii(bytes);
    let px_per_cpt = (s.out_w as f32) / (s.page_w as f32);
    let size_px = ((font_size_cpt as f32) * px_per_cpt).clamp(6.0, 220.0);
    let scale = size_px / ATLAS_EM;
    let font_id = font.as_u8() as usize;

    // Apple optical tracking: tighten large headings slightly (-0.018em), keep body neutral
    let track_px = if font_id != 3 && size_px >= 22.0 {
        -0.018 * size_px
    } else if font_id != 3 && size_px <= 11.0 {
        0.012 * size_px
    } else {
        0.0
    };

    // Measure natural Inter width vs AFM layout budget so text NEVER clips out of cells/badges
    let mut inter_w = 0.0f32;
    let mut afm_sum = 0u64;
    for &ch in &clean {
        inter_w += glyph_meta(font_id, ch).adv * scale + track_px;
        afm_sum += afm_width(font, ch) as u64;
    }
    let afm_px = ((afm_sum as f32) * (font_size_cpt as f32) / 1000.0) * px_per_cpt;
    let adv_scale = if inter_w > 1.0 && afm_px > 1.0 && inter_w > afm_px * 1.02 {
        (afm_px / inter_w).max(0.86)
    } else {
        1.0
    };

    let mut pen_x = (x_cpt as f32) * px_per_cpt;
    let base_y = (baseline_y_cpt as f32) * ((s.out_h as f32) / (s.page_h as f32));

    for &ch in &clean {
        let gm = glyph_meta(font_id, ch);
        blit_hd_glyph(c, gm, pen_x, base_y, scale, color);
        pen_x += (gm.adv * scale + track_px) * adv_scale;
    }
}

/* Crisp antialiased shape helpers (matching rt_core::png::draw z-order 1:1) */
fn scale_alpha_cov4(alpha: u8, cov: u32) -> u8 {
    (((alpha as u32) * cov + 2) / 4) as u8
}

fn corner_fill_cov4(dx: u32, dy: u32, r: u32) -> u32 {
    let rq = (r as u64) * 4;
    let r2 = rq * rq;
    let qx0 = rq - (dx as u64) * 4 - 1;
    let qx1 = rq - (dx as u64) * 4 - 3;
    let qy0 = rq - (dy as u64) * 4 - 1;
    let qy1 = rq - (dy as u64) * 4 - 3;
    let mut cov = 0u32;
    if qx0 * qx0 + qy0 * qy0 <= r2 { cov += 1; }
    if qx1 * qx1 + qy0 * qy0 <= r2 { cov += 1; }
    if qx0 * qx0 + qy1 * qy1 <= r2 { cov += 1; }
    if qx1 * qx1 + qy1 * qy1 <= r2 { cov += 1; }
    cov
}

fn corner_stroke_cov4(dx: u32, dy: u32, r: u32, sw: u32) -> u32 {
    let rq = (r as u64) * 4;
    let r_out2 = rq * rq;
    let r_in = if r > sw { ((r - sw) as u64) * 4 } else { 0 };
    let r_in2 = r_in * r_in;
    let qx0 = rq - (dx as u64) * 4 - 1;
    let qx1 = rq - (dx as u64) * 4 - 3;
    let qy0 = rq - (dy as u64) * 4 - 1;
    let qy1 = rq - (dy as u64) * 4 - 3;
    let mut cov = 0u32;
    for (qx, qy) in [(qx0, qy0), (qx1, qy0), (qx0, qy1), (qx1, qy1)] {
        let d = qx * qx + qy * qy;
        if d <= r_out2 && d >= r_in2 { cov += 1; }
    }
    cov
}

fn draw_stroke_rect_px(c: &mut Canvas, x0: u32, y0: u32, w: u32, h: u32, sw: u32, color: Rgb) {
    if sw == 0 || w == 0 || h == 0 { return; }
    if sw * 2 >= w || sw * 2 >= h {
        c.fill_rect_px(x0, y0, w, h, color, 255);
        return;
    }
    c.fill_rect_px(x0, y0, w, sw, color, 255);
    c.fill_rect_px(x0, y0 + h - sw, w, sw, color, 255);
    c.fill_rect_px(x0, y0 + sw, sw, h - 2 * sw, color, 255);
    c.fill_rect_px(x0 + w - sw, y0 + sw, sw, h - 2 * sw, color, 255);
}

fn draw_fill_rounded_rect_px(c: &mut Canvas, x0: u32, y0: u32, w: u32, h: u32, rad: u32, color: Rgb, alpha: u8) {
    if alpha == 0 || w == 0 || h == 0 { return; }
    let r = clamp_radius(rad, w, h);
    if r == 0 { c.fill_rect_px(x0, y0, w, h, color, alpha); return; }
    if h > 2 * r { c.fill_rect_px(x0, y0 + r, w, h - 2 * r, color, alpha); }
    if w > 2 * r {
        c.fill_rect_px(x0 + r, y0, w - 2 * r, r, color, alpha);
        c.fill_rect_px(x0 + r, y0 + h - r, w - 2 * r, r, color, alpha);
    }
    for dy in 0..r {
        for dx in 0..r {
            let cov = corner_fill_cov4(dx, dy, r);
            if cov > 0 {
                let a = scale_alpha_cov4(alpha, cov);
                c.blend_pixel(x0 + dx, y0 + dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + dy, color, a);
                c.blend_pixel(x0 + dx, y0 + h - 1 - dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + h - 1 - dy, color, a);
            }
        }
    }
}

fn draw_stroke_rounded_rect_px(c: &mut Canvas, x0: u32, y0: u32, w: u32, h: u32, rad: u32, sw: u32, color: Rgb) {
    if sw == 0 || w == 0 || h == 0 { return; }
    let r = clamp_radius(rad, w, h);
    if r == 0 { draw_stroke_rect_px(c, x0, y0, w, h, sw, color); return; }
    if w > 2 * r {
        c.fill_rect_px(x0 + r, y0, w - 2 * r, sw, color, 255);
        c.fill_rect_px(x0 + r, y0 + h.saturating_sub(sw), w - 2 * r, sw, color, 255);
    }
    if h > 2 * r {
        c.fill_rect_px(x0, y0 + r, sw, h - 2 * r, color, 255);
        c.fill_rect_px(x0 + w.saturating_sub(sw), y0 + r, sw, h - 2 * r, color, 255);
    }
    for dy in 0..r {
        for dx in 0..r {
            let cov = corner_stroke_cov4(dx, dy, r, sw);
            if cov > 0 {
                let a = scale_alpha_cov4(255, cov);
                c.blend_pixel(x0 + dx, y0 + dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + dy, color, a);
                c.blend_pixel(x0 + dx, y0 + h - 1 - dy, color, a);
                c.blend_pixel(x0 + w - 1 - dx, y0 + h - 1 - dy, color, a);
            }
        }
    }
}

fn draw_line_px(c: &mut Canvas, x1: u32, y1: u32, x2: u32, y2: u32, sw: u32, color: Rgb) {
    if sw == 0 { return; }
    let half = sw / 2;
    if y1 == y2 {
        let (lx, rx) = if x1 < x2 { (x1, x2) } else { (x2, x1) };
        c.fill_rect_px(lx, y1.saturating_sub(half), rx - lx + 1, sw, color, 255);
        return;
    }
    if x1 == x2 {
        let (ty, by) = if y1 < y2 { (y1, y2) } else { (y2, y1) };
        c.fill_rect_px(x1.saturating_sub(half), ty, sw, by - ty + 1, color, 255);
        return;
    }
    let dx = x1.abs_diff(x2);
    let dy = y1.abs_diff(y2);
    let steps = dx.max(dy);
    for i in 0..=steps {
        let px = if x2 >= x1 { x1 + ((dx as u64 * i as u64 + steps as u64 / 2) / steps as u64) as u32 }
                 else { x1 - ((dx as u64 * i as u64 + steps as u64 / 2) / steps as u64) as u32 };
        let py = if y2 >= y1 { y1 + ((dy as u64 * i as u64 + steps as u64 / 2) / steps as u64) as u32 }
                 else { y1 - ((dy as u64 * i as u64 + steps as u64 / 2) / steps as u64) as u32 };
        c.fill_rect_px(px.saturating_sub(half), py.saturating_sub(half), sw, sw, color, 255);
    }
}

fn draw_fill_circle_px(c: &mut Canvas, cx: u32, cy: u32, r: u32, color: Rgb) {
    if r == 0 { c.set_pixel(cx, cy, color); return; }
    let cxq = (cx as u64) * 4 + 2;
    let cyq = (cy as u64) * 4 + 2;
    let r2 = ((r as u64) * 4) * ((r as u64) * 4);
    for py in cy.saturating_sub(r)..=(cy + r) {
        for px in cx.saturating_sub(r)..=(cx + r) {
            let mut cov = 0u32;
            for qy in [(py as u64) * 4 + 1, (py as u64) * 4 + 3] {
                let dy = qy.abs_diff(cyq);
                for qx in [(px as u64) * 4 + 1, (px as u64) * 4 + 3] {
                    let dx = qx.abs_diff(cxq);
                    if dx * dx + dy * dy <= r2 { cov += 1; }
                }
            }
            if cov > 0 { c.blend_pixel(px, py, color, scale_alpha_cov4(255, cov)); }
        }
    }
}

fn blit_rgba_image_px(
    c: &mut Canvas,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    img_w: u32,
    img_h: u32,
    rgba: &[u8],
) {
    if w == 0 || h == 0 || img_w == 0 || img_h == 0 || rgba.len() < (img_w * img_h * 4) as usize {
        return;
    }
    let stride = (c.w as usize) * 3;
    let buf = c.pixels.as_mut_slice();
    for dy in 0..h {
        let py = y0 + dy;
        if py >= c.h { break; }
        let sy = ((dy as u64 * img_h as u64) / h as u64).min((img_h - 1) as u64) as usize;
        let row_off = (py as usize) * stride;
        for dx in 0..w {
            let px = x0 + dx;
            if px >= c.w { break; }
            let sx = ((dx as u64 * img_w as u64) / w as u64).min((img_w - 1) as u64) as usize;
            let si = (sy * img_w as usize + sx) * 4;
            let sr = rgba[si];
            let sg = rgba[si + 1];
            let sb = rgba[si + 2];
            let sa = rgba[si + 3];
            if sa == 0 { continue; }
            let di = row_off + (px as usize) * 3;
            if sa == 255 {
                buf[di] = sr;
                buf[di + 1] = sg;
                buf[di + 2] = sb;
            } else {
                let a = sa as u32;
                let inv = 255 - a;
                buf[di] = ((sr as u32 * a + buf[di] as u32 * inv + 127) / 255) as u8;
                buf[di + 1] = ((sg as u32 * a + buf[di + 1] as u32 * inv + 127) / 255) as u8;
                buf[di + 2] = ((sb as u32 * a + buf[di + 2] as u32 * inv + 127) / 255) as u8;
            }
        }
    }
}

fn draw_qr_px(c: &mut Canvas, x0: u32, y0: u32, w: u32, h: u32, qr: &crate::qr::QrMatrix) {
    let side = w.min(h);
    if side < 16 { return; }
    let ox = x0 + (w - side) / 2;
    let oy = y0 + (h - side) / 2;
    c.fill_rect_px(ox, oy, side, side, Rgb::WHITE, 255);
    draw_stroke_rect_px(c, ox, oy, side, side, 1, Rgb::new(0xCB, 0xD5, 0xE1));
    let quiet = 2usize;
    let total = qr.size + quiet * 2;
    let ink = Rgb::new(0x0F, 0x17, 0x2A);
    for row in 0..qr.size {
        for col in 0..qr.size {
            if qr.get(col, row) {
                let rx0 = ox + (((col + quiet) as u64 * side as u64) / total as u64) as u32;
                let ry0 = oy + (((row + quiet) as u64 * side as u64) / total as u64) as u32;
                let rx1 = ox + (((col + quiet + 1) as u64 * side as u64) / total as u64) as u32;
                let ry1 = oy + (((row + quiet + 1) as u64 * side as u64) / total as u64) as u32;
                c.fill_rect_px(rx0, ry0, rx1.saturating_sub(rx0).max(1), ry1.saturating_sub(ry0).max(1), ink, 255);
            }
        }
    }
}

fn draw_fill_sector_px(
    c: &mut Canvas,
    cx: u32,
    cy: u32,
    r: u32,
    start_mdeg: u32,
    sweep_mdeg: u32,
    color: Rgb,
) {
    if r == 0 || sweep_mdeg == 0 {
        return;
    }
    if sweep_mdeg >= 359_950 {
        draw_fill_circle_px(c, cx, cy, r, color);
        return;
    }
    let rf = r as f64;
    let r2 = rf * rf;
    let start_deg = start_mdeg as f64 / 1000.0;
    let sweep_deg = sweep_mdeg as f64 / 1000.0;
    let x_min = cx.saturating_sub(r);
    let x_max = (cx + r).min(c.w.saturating_sub(1));
    let y_min = cy.saturating_sub(r);
    let y_max = (cy + r).min(c.h.saturating_sub(1));
    for py in y_min..=y_max {
        let dy = (py as f64) - (cy as f64);
        let row_off = (py as usize) * (c.w as usize) * 3;
        for px in x_min..=x_max {
            let dx = (px as f64) - (cx as f64);
            if dx * dx + dy * dy <= r2 {
                // Angle clockwise from 12 o'clock (0..360)
                let mut deg = dx.atan2(-dy).to_degrees();
                if deg < 0.0 {
                    deg += 360.0;
                }
                let mut rel = deg - start_deg;
                if rel < 0.0 {
                    rel += 360.0;
                }
                if rel <= sweep_deg {
                    let idx = row_off + (px as usize) * 3;
                    c.pixels[idx] = color.r;
                    c.pixels[idx + 1] = color.g;
                    c.pixels[idx + 2] = color.b;
                }
            }
        }
    }
}

pub fn render_scene_hd_rich(
    c: &mut Canvas,
    page: &PageScene,
    text: &TextArena,
    assets: &crate::img_embed::RichDocAssets,
) {
    let s = Scale::new(page.width, page.height, c.w, c.h);
    for &op in &page.ops {
        match op {
            DisplayOp::FillRect { x, y, w, h, color, alpha } => {
                let (x0, y0, x1, y1) = (s.x(x), s.y(y), s.x(x + w), s.y(y + h));
                c.fill_rect_px(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0), color, alpha);
            }
            DisplayOp::StrokeRect { x, y, w, h, stroke_w, color } => {
                let (x0, y0, x1, y1) = (s.x(x), s.y(y), s.x(x + w), s.y(y + h));
                draw_stroke_rect_px(c, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0), s.stroke(stroke_w), color);
            }
            DisplayOp::FillRoundedRect { x, y, w, h, radius, color, alpha } => {
                let (x0, y0, x1, y1) = (s.x(x), s.y(y), s.x(x + w), s.y(y + h));
                draw_fill_rounded_rect_px(c, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0), s.len(radius), color, alpha);
            }
            DisplayOp::StrokeRoundedRect { x, y, w, h, radius, stroke_w, color } => {
                let (x0, y0, x1, y1) = (s.x(x), s.y(y), s.x(x + w), s.y(y + h));
                draw_stroke_rounded_rect_px(c, x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0), s.len(radius), s.stroke(stroke_w), color);
            }
            DisplayOp::Line { x1, y1, x2, y2, stroke_w, color } => {
                draw_line_px(c, s.x(x1), s.y(y1), s.x(x2), s.y(y2), s.stroke(stroke_w), color);
            }
            DisplayOp::FillCircle { cx, cy, r, color } => {
                draw_fill_circle_px(c, s.x(cx), s.y(cy), s.len(r), color);
            }
            DisplayOp::FillSector { cx, cy, r, start_mdeg, sweep_mdeg, color } => {
                draw_fill_sector_px(c, s.x(cx), s.y(cy), s.len(r), start_mdeg, sweep_mdeg, color);
            }
            DisplayOp::DrawText { x, baseline_y, font, font_size_cpt, color, text: slice } => {
                let bytes = text.slice(slice);
                if matches!(font, FontId::Mono) && !assets.code_blocks.is_empty() {
                    if let Ok(line_s) = std::str::from_utf8(bytes) {
                        let is_dark = (page.bg.r as u32 + page.bg.g as u32 + page.bg.b as u32) < 300;
                        let lang = assets
                            .code_blocks
                            .iter()
                            .find(|(_, lines)| lines.iter().any(|l| l == line_s || (!line_s.trim().is_empty() && l.contains(line_s.trim()))))
                            .map(|(lg, _)| lg.as_str())
                            .unwrap_or("");
                        if !lang.is_empty() || line_s.contains("fn ") || line_s.contains("def ") || line_s.contains("const ") || line_s.contains("curl ") {
                            let spans = crate::syntax::highlight_line(line_s, lang, is_dark);
                            let char_w_cpt = (font_size_cpt as f64) * 0.60;
                            let mut cur_x = x as f64;
                            for sp in &spans {
                                draw_text_run_hd(c, s, cur_x.round() as u32, baseline_y, font, font_size_cpt, sp.color, sp.text.as_bytes());
                                cur_x += (sp.text.chars().count() as f64) * char_w_cpt;
                            }
                            continue;
                        }
                    }
                }
                draw_text_run_hd(c, s, x, baseline_y, font, font_size_cpt, color, bytes);
            }
            DisplayOp::MediaBox { x, y, w, h, slot_id } => {
                let (x0, y0, x1, y1) = (s.x(x), s.y(y), s.x(x + w), s.y(y + h));
                let pw = x1.saturating_sub(x0);
                let ph = y1.saturating_sub(y0);
                if let Some(asset) = assets.slots.get(slot_id as usize) {
                    match asset {
                        crate::img_embed::MediaSlotAsset::Image(img) => match img {
                            crate::img_embed::DecodedImage::Png { width, height, rgba_pixels, .. } => {
                                blit_rgba_image_px(c, x0, y0, pw, ph, *width, *height, rgba_pixels);
                            }
                            crate::img_embed::DecodedImage::Jpeg { .. } => {
                                c.fill_rect_px(x0, y0, pw, ph, Rgb::new(0xF1, 0xF5, 0xF9), 255);
                                draw_stroke_rect_px(c, x0, y0, pw, ph, 1, Rgb::new(0xCB, 0xD5, 0xE1));
                            }
                        },
                        crate::img_embed::MediaSlotAsset::Qr(qr) => {
                            draw_qr_px(c, x0, y0, pw, ph, qr);
                        }
                        crate::img_embed::MediaSlotAsset::Svg(_) => {
                            c.fill_rect_px(x0, y0, pw, ph, Rgb::new(0xF8, 0xFA, 0xFC), 255);
                            draw_stroke_rect_px(c, x0, y0, pw, ph, 1, Rgb::new(0xCB, 0xD5, 0xE1));
                        }
                        crate::img_embed::MediaSlotAsset::Math(math) => {
                            draw_fill_rounded_rect_px(c, x0, y0, pw, ph, s.len(600), Rgb::new(0xF8, 0xFA, 0xFC), 255);
                            draw_stroke_rounded_rect_px(c, x0, y0, pw, ph, s.len(600), 1, Rgb::new(0xE2, 0xE8, 0xF0));
                            let box_w_pt = w as f64 / 100.0;
                            let box_h_pt = h as f64 / 100.0;
                            let tag_reserve = if math.tag.is_some() { 34.0 } else { 0.0 };
                            let avail_w = (box_w_pt - tag_reserve - 8.0).max(24.0);
                            let scale = (avail_w / math.width_pt.max(1.0))
                                .min((box_h_pt - 4.0) / math.height_pt.max(1.0))
                                .min(1.0);
                            let ox_cpt = x + (((avail_w - math.width_pt * scale).max(0.0) * 50.0 + 400.0) as u32);
                            let oy_cpt = y + (((box_h_pt - math.height_pt * scale).max(0.0) * 50.0) as u32);
                            let ink = Rgb::new(0x0F, 0x17, 0x2A);
                            for ln in &math.lines {
                                let lx1 = ox_cpt + (ln.x1_pt * scale * 100.0).round() as u32;
                                let ly1 = oy_cpt + (ln.y1_pt * scale * 100.0).round() as u32;
                                let lx2 = ox_cpt + (ln.x2_pt * scale * 100.0).round() as u32;
                                let ly2 = oy_cpt + (ln.y2_pt * scale * 100.0).round() as u32;
                                draw_line_px(c, s.x(lx1), s.y(ly1), s.x(lx2), s.y(ly2), s.stroke((ln.stroke_pt * 100.0) as u32).max(1), ink);
                            }
                            for g in &math.glyphs {
                                let gx_cpt = ox_cpt + (g.x_pt * scale * 100.0) as u32;
                                let gy_cpt = oy_cpt + (g.y_pt * scale * 100.0) as u32;
                                let sz = ((g.size_pt * scale * 100.0) as u32).max(650);
                                let fid = if g.bold {
                                    FontId::SansBold
                                } else if g.italic {
                                    FontId::SansItalic
                                } else {
                                    FontId::Sans
                                };
                                draw_text_run_hd(c, s, gx_cpt, gy_cpt, fid, sz, ink, g.text.as_bytes());
                            }
                            if let Some(ref tag) = math.tag {
                                let tag_txt = format!("({tag})");
                                let tx_cpt = (x + w).saturating_sub((tag_txt.len() as u32 * 520) + 1000);
                                let ty_cpt = y + (h / 2) + 320;
                                draw_text_run_hd(c, s, tx_cpt, ty_cpt, FontId::Sans, 950, Rgb::new(0x64, 0x74, 0x8B), tag_txt.as_bytes());
                            }
                        }
                    }
                } else {
                    draw_stroke_rect_px(c, x0, y0, pw, ph, 1, Rgb::new(0xCB, 0xD5, 0xE1));
                }
            }
        }
    }
}

pub fn render_scene_hd(c: &mut Canvas, page: &PageScene, text: &TextArena) {
    render_scene_hd_rich(c, page, text, &crate::img_embed::RichDocAssets::default());
}
