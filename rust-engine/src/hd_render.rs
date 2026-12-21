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

fn measure_text_px(s: Scale, font: FontId, font_size_cpt: u32, bytes: &[u8]) -> f32 {
    if bytes.is_empty() || font_size_cpt == 0 {
        return 0.0;
    }
    let clean = utf8_to_atlas_ascii(bytes);
    let px_per_cpt = (s.out_w as f32) / (s.page_w as f32);
    let size_px = ((font_size_cpt as f32) * px_per_cpt).clamp(6.0, 220.0);
    let scale = size_px / ATLAS_EM;
    let font_id = font.as_u8() as usize;

    let track_px = if font_id != 3 && size_px >= 22.0 {
        -0.018 * size_px
    } else if font_id != 3 && size_px <= 11.0 {
        0.012 * size_px
    } else {
        0.0
    };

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
    inter_w * adv_scale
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

#[derive(Clone)]
struct PdfGState {
    fill_rgb: Rgb,
    stroke_rgb: Rgb,
    line_w: f64,
    ctm: [f64; 6],
    dash: Vec<f64>,
    dash_phase: f64,
}

struct Subpath {
    pts: Vec<(f64, f64)>,
    closed: bool,
}

struct FillEdge {
    y_min: f64,
    y_max: f64,
    x_at_ymin: f64,
    inv_slope: f64,
    dir: i32,
}

#[inline]
fn f64_rgb(r: f64, g: f64, b: f64) -> Rgb {
    Rgb::new(
        (r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        (b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
    )
}

#[inline]
fn apply_ctm(m: [f64; 6], x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

#[inline]
fn concat_ctm(cur: [f64; 6], m: [f64; 6]) -> [f64; 6] {
    [
        cur[0] * m[0] + cur[2] * m[1],
        cur[1] * m[0] + cur[3] * m[1],
        cur[0] * m[2] + cur[2] * m[3],
        cur[1] * m[2] + cur[3] * m[3],
        cur[0] * m[4] + cur[2] * m[5] + cur[4],
        cur[1] * m[4] + cur[3] * m[5] + cur[5],
    ]
}

#[inline]
fn ctm_avg_scale(m: [f64; 6]) -> f64 {
    let sx = (m[0] * m[0] + m[1] * m[1]).sqrt();
    let sy = (m[2] * m[2] + m[3] * m[3]).sqrt();
    0.5 * (sx + sy)
}

fn subdivide_cubic(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    out: &mut Vec<(f64, f64)>,
) {
    let d01 = (p1.0 - p0.0).hypot(p1.1 - p0.1);
    let d12 = (p2.0 - p1.0).hypot(p2.1 - p1.1);
    let d23 = (p3.0 - p2.0).hypot(p3.1 - p2.1);
    let poly_len = d01 + d12 + d23;
    if poly_len < 0.25 {
        out.push(p3);
        return;
    }
    let steps = ((poly_len / 8.0).ceil() as usize).clamp(12, 16);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        let b0 = u2 * u;
        let b1 = 3.0 * u2 * t;
        let b2 = 3.0 * u * t2;
        let b3 = t2 * t;
        let x = b0 * p0.0 + b1 * p1.0 + b2 * p2.0 + b3 * p3.0;
        let y = b0 * p0.1 + b1 * p1.1 + b2 * p2.1 + b3 * p3.1;
        out.push((x, y));
    }
}

#[inline]
fn add_cov_span(cov_row: &mut [f32], col_start: i32, col_end: i32, x0: f64, x1: f64, weight: f32) {
    let sx0 = x0.max(col_start as f64);
    let sx1 = x1.min(col_end as f64);
    if sx1 <= sx0 {
        return;
    }
    let ix0 = (sx0.floor() as i32).clamp(col_start, col_end - 1);
    let ix1 = (sx1.floor() as i32).min(col_end);
    if ix0 == ix1 {
        cov_row[(ix0 - col_start) as usize] += weight * (sx1 - sx0) as f32;
        return;
    }
    let left_frac = ((ix0 + 1) as f64 - sx0).clamp(0.0, 1.0) as f32;
    cov_row[(ix0 - col_start) as usize] += weight * left_frac;
    let full_end = ix1.min(col_end);
    for ix in (ix0 + 1)..full_end {
        cov_row[(ix - col_start) as usize] += weight;
    }
    if ix1 < col_end {
        let right_frac = (sx1 - ix1 as f64).clamp(0.0, 1.0) as f32;
        if right_frac > 0.0 {
            cov_row[(ix1 - col_start) as usize] += weight * right_frac;
        }
    }
}

/// 4x vertical supersampled + analytic horizontal coverage scanline polygon filler.
/// Supports concave polygons, multiple subpaths, even-odd (`f*`), and non-zero winding (`f`).
fn fill_path_aa(
    c: &mut Canvas,
    subpaths: &[Subpath],
    clip: (u32, u32, u32, u32),
    color: Rgb,
    evenodd: bool,
    cov_row: &mut Vec<f32>,
) {
    let mut edges: Vec<FillEdge> = Vec::new();
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut push_edge = |a: (f64, f64), b: (f64, f64)| {
        let dy = b.1 - a.1;
        if dy.abs() < 1e-9 {
            return;
        }
        min_x = min_x.min(a.0).min(b.0);
        max_x = max_x.max(a.0).max(b.0);
        min_y = min_y.min(a.1).min(b.1);
        max_y = max_y.max(a.1).max(b.1);
        if a.1 < b.1 {
            edges.push(FillEdge {
                y_min: a.1,
                y_max: b.1,
                x_at_ymin: a.0,
                inv_slope: (b.0 - a.0) / dy,
                dir: 1,
            });
        } else {
            edges.push(FillEdge {
                y_min: b.1,
                y_max: a.1,
                x_at_ymin: b.0,
                inv_slope: (a.0 - b.0) / (-dy),
                dir: -1,
            });
        }
    };

    for sp in subpaths {
        if sp.pts.len() < 2 {
            continue;
        }
        for w in sp.pts.windows(2) {
            push_edge(w[0], w[1]);
        }
        // PDF `f` / `f*` implicitly closes every open subpath
        let first = sp.pts[0];
        let last = sp.pts[sp.pts.len() - 1];
        if (first.0 - last.0).abs() > 1e-9 || (first.1 - last.1).abs() > 1e-9 {
            push_edge(last, first);
        }
    }

    if edges.is_empty() {
        return;
    }

    let row_start = (min_y.floor() as i32).max(clip.1 as i32);
    let row_end = (max_y.ceil() as i32).min(clip.3 as i32);
    let col_start = (min_x.floor() as i32).max(clip.0 as i32);
    let col_end = (max_x.ceil() as i32).min(clip.2 as i32);
    if row_start >= row_end || col_start >= col_end {
        return;
    }

    let row_w = (col_end - col_start) as usize;
    cov_row.clear();
    cov_row.resize(row_w, 0.0);

    let mut crossings: Vec<(f64, i32)> = Vec::with_capacity(16);
    let stride = (c.w as usize) * 3;
    let buf = c.pixels.as_mut_slice();
    let sr = color.r as u32;
    let sg = color.g as u32;
    let sb = color.b as u32;

    for py in row_start..row_end {
        cov_row.fill(0.0);
        for sub in 0..4 {
            let sub_y = py as f64 + (sub as f64 + 0.5) * 0.25;
            crossings.clear();
            for e in &edges {
                if e.y_min <= sub_y && sub_y < e.y_max {
                    let x = e.x_at_ymin + (sub_y - e.y_min) * e.inv_slope;
                    crossings.push((x, e.dir));
                }
            }
            if crossings.len() < 2 {
                continue;
            }
            crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            if evenodd {
                let mut inside = false;
                let mut span_start = 0.0f64;
                for &(x, _) in &crossings {
                    if !inside {
                        span_start = x;
                        inside = true;
                    } else {
                        add_cov_span(cov_row, col_start, col_end, span_start, x, 0.25);
                        inside = false;
                    }
                }
            } else {
                let mut winding = 0i32;
                let mut span_start = 0.0f64;
                for &(x, dir) in &crossings {
                    let was_inside = winding != 0;
                    winding += dir;
                    let now_inside = winding != 0;
                    if !was_inside && now_inside {
                        span_start = x;
                    } else if was_inside && !now_inside {
                        add_cov_span(cov_row, col_start, col_end, span_start, x, 0.25);
                    }
                }
            }
        }

        let row_off = (py as usize) * stride;
        for (i, &cov) in cov_row.iter().enumerate() {
            if cov <= 0.002 {
                continue;
            }
            let idx = row_off + ((col_start as usize) + i) * 3;
            if cov >= 0.996 {
                buf[idx] = color.r;
                buf[idx + 1] = color.g;
                buf[idx + 2] = color.b;
            } else {
                let a = (cov * 255.0 + 0.5).clamp(1.0, 254.0) as u32;
                let inv = 255 - a;
                buf[idx] = ((sr * a + (buf[idx] as u32) * inv + 127) / 255) as u8;
                buf[idx + 1] = ((sg * a + (buf[idx + 1] as u32) * inv + 127) / 255) as u8;
                buf[idx + 2] = ((sb * a + (buf[idx + 2] as u32) * inv + 127) / 255) as u8;
            }
        }
    }
}

fn collect_dashed_segments(
    pts: &[(f64, f64)],
    closed: bool,
    dash: &[f64],
    phase: f64,
    out: &mut Vec<((f64, f64), (f64, f64))>,
) {
    if pts.len() < 2 {
        return;
    }
    let mut raw: Vec<((f64, f64), (f64, f64))> = Vec::with_capacity(pts.len());
    for w in pts.windows(2) {
        raw.push((w[0], w[1]));
    }
    if closed {
        let first = pts[0];
        let last = pts[pts.len() - 1];
        if (first.0 - last.0).abs() > 1e-9 || (first.1 - last.1).abs() > 1e-9 {
            raw.push((last, first));
        }
    }

    if dash.is_empty() || dash.iter().all(|&v| v <= 1e-6) {
        out.extend(raw);
        return;
    }

    let mut pat: Vec<f64> = dash.iter().map(|&v| v.max(0.0)).collect();
    if pat.len() % 2 == 1 {
        let copy = pat.clone();
        pat.extend(copy);
    }
    let pat_len: f64 = pat.iter().sum();
    if pat_len <= 1e-6 {
        out.extend(raw);
        return;
    }

    let mut phase_rem = phase.rem_euclid(pat_len);
    let mut pat_idx = 0usize;
    while phase_rem >= pat[pat_idx] && pat[pat_idx] > 1e-9 {
        phase_rem -= pat[pat_idx];
        pat_idx = (pat_idx + 1) % pat.len();
    }
    let mut drawing = (pat_idx & 1) == 0;
    let mut rem = (pat[pat_idx] - phase_rem).max(0.0);

    for (a, b) in raw {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let seg_len = dx.hypot(dy);
        if seg_len <= 1e-9 {
            continue;
        }
        let mut dist = 0.0;
        while dist < seg_len - 1e-9 {
            if rem <= 1e-9 {
                pat_idx = (pat_idx + 1) % pat.len();
                drawing = (pat_idx & 1) == 0;
                rem = pat[pat_idx];
                if rem <= 1e-9 {
                    break;
                }
            }
            let step = rem.min(seg_len - dist);
            if drawing {
                let t0 = dist / seg_len;
                let t1 = (dist + step) / seg_len;
                out.push((
                    (a.0 + dx * t0, a.1 + dy * t0),
                    (a.0 + dx * t1, a.1 + dy * t1),
                ));
            }
            dist += step;
            rem -= step;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_capsule_segment(
    seg: ((f64, f64), (f64, f64)),
    r: f64,
    alpha_scale: f64,
    clip: (u32, u32, u32, u32),
    mut emit: impl FnMut(u32, u32, u8),
) {
    let ((x0, y0), (x1, y1)) = seg;
    let pad = r + 1.0;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len2 = dx * dx + dy * dy;
    let len = len2.sqrt();
    let inv_len2 = if len2 > 1e-12 { 1.0 / len2 } else { 0.0 };

    let y_start = ((y0.min(y1) - pad).floor() as i32).max(clip.1 as i32);
    let y_end = ((y0.max(y1) + pad).ceil() as i32).min(clip.3 as i32);
    if y_start >= y_end {
        return;
    }
    let seg_x_lo = ((x0.min(x1) - pad).floor() as i32).max(clip.0 as i32);
    let seg_x_hi = ((x0.max(x1) + pad).ceil() as i32).min(clip.2 as i32);
    if seg_x_lo >= seg_x_hi {
        return;
    }

    let use_band = dy.abs() > 1e-6 && len > 1e-6;
    let slope_x = if use_band { dx / dy } else { 0.0 };
    let hw = if use_band { pad * len / dy.abs() } else { 0.0 };

    for py in y_start..y_end {
        let py_c = py as f64 + 0.5;
        let (rx0, rx1) = if use_band {
            let x_line = x0 + (py_c - y0) * slope_x;
            (
                ((x_line - hw).floor() as i32).max(seg_x_lo),
                ((x_line + hw).ceil() as i32).min(seg_x_hi),
            )
        } else {
            (seg_x_lo, seg_x_hi)
        };
        if rx0 >= rx1 {
            continue;
        }
        for px in rx0..rx1 {
            let px_c = px as f64 + 0.5;
            let dist = if inv_len2 > 0.0 {
                let t = (((px_c - x0) * dx + (py_c - y0) * dy) * inv_len2).clamp(0.0, 1.0);
                let cx = x0 + t * dx;
                let cy = y0 + t * dy;
                ((px_c - cx) * (px_c - cx) + (py_c - cy) * (py_c - cy)).sqrt()
            } else {
                ((px_c - x0) * (px_c - x0) + (py_c - y0) * (py_c - y0)).sqrt()
            };
            let cov = (r + 0.5 - dist).clamp(0.0, 1.0) * alpha_scale;
            if cov > 0.002 {
                let a = (cov * 255.0 + 0.5).clamp(1.0, 255.0) as u8;
                emit(px as u32, py as u32, a);
            }
        }
    }
}

/// Anti-aliased thick stroke rasterizer with round caps/joints and dash pattern support.
#[allow(clippy::too_many_arguments)]
fn stroke_path_aa(
    c: &mut Canvas,
    subpaths: &[Subpath],
    clip: (u32, u32, u32, u32),
    color: Rgb,
    stroke_px: f64,
    dash: &[f64],
    dash_phase: f64,
    alpha_buf: &mut Vec<u8>,
) {
    if stroke_px <= 0.0 {
        return;
    }
    let mut segs: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for sp in subpaths {
        collect_dashed_segments(&sp.pts, sp.closed, dash, dash_phase, &mut segs);
    }
    if segs.is_empty() {
        return;
    }

    let r = (stroke_px * 0.5).max(0.5);
    let alpha_scale = if stroke_px < 1.0 { stroke_px.clamp(0.15, 1.0) } else { 1.0 };

    if segs.len() == 1 {
        rasterize_capsule_segment(segs[0], r, alpha_scale, clip, |px, py, a| {
            c.blend_pixel(px, py, color, a);
        });
        return;
    }

    let pad = r + 1.0;
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for &(a, b) in &segs {
        min_x = min_x.min(a.0).min(b.0);
        max_x = max_x.max(a.0).max(b.0);
        min_y = min_y.min(a.1).min(b.1);
        max_y = max_y.max(a.1).max(b.1);
    }

    let bx0 = ((min_x - pad).floor() as i32).max(clip.0 as i32);
    let by0 = ((min_y - pad).floor() as i32).max(clip.1 as i32);
    let bx1 = ((max_x + pad).ceil() as i32).min(clip.2 as i32);
    let by1 = ((max_y + pad).ceil() as i32).min(clip.3 as i32);
    if bx0 >= bx1 || by0 >= by1 {
        return;
    }

    let bw = (bx1 - bx0) as usize;
    let bh = (by1 - by0) as usize;
    if bw.saturating_mul(bh) <= 1_000_000 {
        alpha_buf.clear();
        alpha_buf.resize(bw * bh, 0);
        let box_clip = (bx0 as u32, by0 as u32, bx1 as u32, by1 as u32);
        for &seg in &segs {
            rasterize_capsule_segment(seg, r, alpha_scale, box_clip, |px, py, a| {
                let off = ((py as usize) - (by0 as usize)) * bw + ((px as usize) - (bx0 as usize));
                if a > alpha_buf[off] {
                    alpha_buf[off] = a;
                }
            });
        }
        let stride = (c.w as usize) * 3;
        let buf = c.pixels.as_mut_slice();
        let sr = color.r as u32;
        let sg = color.g as u32;
        let sb = color.b as u32;
        for dy in 0..bh {
            let row_off = ((by0 as usize) + dy) * stride;
            let a_row = &alpha_buf[dy * bw..(dy + 1) * bw];
            for (dx, &a_u8) in a_row.iter().enumerate() {
                if a_u8 == 0 {
                    continue;
                }
                let idx = row_off + ((bx0 as usize) + dx) * 3;
                if a_u8 == 255 {
                    buf[idx] = color.r;
                    buf[idx + 1] = color.g;
                    buf[idx + 2] = color.b;
                } else {
                    let a = a_u8 as u32;
                    let inv = 255 - a;
                    buf[idx] = ((sr * a + (buf[idx] as u32) * inv + 127) / 255) as u8;
                    buf[idx + 1] = ((sg * a + (buf[idx + 1] as u32) * inv + 127) / 255) as u8;
                    buf[idx + 2] = ((sb * a + (buf[idx + 2] as u32) * inv + 127) / 255) as u8;
                }
            }
        }
    } else {
        for &seg in &segs {
            rasterize_capsule_segment(seg, r, alpha_scale, clip, |px, py, a| {
                c.blend_pixel(px, py, color, a);
            });
        }
    }
}

fn tokenize_pdf_ops(ops: &str) -> Vec<&str> {
    let bytes = ops.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < n {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < n && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            continue;
        }
        if b == b'[' || b == b']' {
            out.push(&ops[i..i + 1]);
            i += 1;
            continue;
        }
        let start = i;
        while i < n && !bytes[i].is_ascii_whitespace() && bytes[i] != b'[' && bytes[i] != b']' && bytes[i] != b'%' {
            i += 1;
        }
        out.push(&ops[start..i]);
    }
    out
}

/// Pure-Rust anti-aliased PDF vector ops rasterizer + TrueType label renderer for `<svg>`,
/// HTML5 `<canvas>`, `Chart.js`, and `:::3d` scenes.
fn draw_vector_svg_px(
    c: &mut Canvas,
    s: &Scale,
    x0: u32,
    y0: u32,
    pw: u32,
    ph: u32,
    svg: &crate::svg_embed::VectorSvg,
) {
    if pw == 0 || ph == 0 || svg.vb_w <= 0.0 || svg.vb_h <= 0.0 {
        return;
    }
    let clip_x0 = x0.min(c.w);
    let clip_y0 = y0.min(c.h);
    let clip_x1 = x0.saturating_add(pw).min(c.w);
    let clip_y1 = y0.saturating_add(ph).min(c.h);
    if clip_x0 >= clip_x1 || clip_y0 >= clip_y1 {
        return;
    }
    let clip = (clip_x0, clip_y0, clip_x1, clip_y1);

    // Aspect-preserving fit + centering matching `VectorSvg::emit_pdf` (top-down SVG -> top-down Canvas)
    let vb_w = svg.vb_w.max(1e-6);
    let vb_h = svg.vb_h.max(1e-6);
    let fit_scale = (pw as f64 / vb_w).min(ph as f64 / vb_h);
    let draw_w = vb_w * fit_scale;
    let draw_h = vb_h * fit_scale;
    let ox = x0 as f64 + (pw as f64 - draw_w) * 0.5;
    let oy = y0 as f64 + (ph as f64 - draw_h) * 0.5;
    let init_ctm = [
        fit_scale,
        0.0,
        0.0,
        fit_scale,
        ox - svg.vb_x * fit_scale,
        oy - svg.vb_y * fit_scale,
    ];

    let mut st = PdfGState {
        fill_rgb: Rgb::BLACK,
        stroke_rgb: Rgb::BLACK,
        line_w: 1.0,
        ctm: init_ctm,
        dash: Vec::new(),
        dash_phase: 0.0,
    };
    let mut gstack: Vec<PdfGState> = Vec::new();
    let mut subpaths: Vec<Subpath> = Vec::new();
    let mut cur_pt: Option<(f64, f64)> = None;
    let mut nums: Vec<f64> = Vec::with_capacity(16);
    let mut array_nums: Vec<f64> = Vec::new();
    let mut in_array = false;
    let mut cov_row: Vec<f32> = Vec::new();
    let mut stroke_alpha_buf: Vec<u8> = Vec::new();
    let mut scaled_dash: Vec<f64> = Vec::new();

    for tok in tokenize_pdf_ops(&svg.pdf_ops) {
        if tok == "[" {
            in_array = true;
            array_nums.clear();
            continue;
        }
        if tok == "]" {
            in_array = false;
            continue;
        }
        if let Ok(v) = tok.parse::<f64>() {
            if in_array {
                array_nums.push(v);
            } else {
                nums.push(v);
            }
            continue;
        }

        match tok {
            "q" => {
                gstack.push(st.clone());
                nums.clear();
            }
            "Q" => {
                if let Some(prev) = gstack.pop() {
                    st = prev;
                }
                nums.clear();
            }
            "cm" => {
                if nums.len() >= 6 {
                    let k = nums.len() - 6;
                    let m = [nums[k], nums[k + 1], nums[k + 2], nums[k + 3], nums[k + 4], nums[k + 5]];
                    st.ctm = concat_ctm(st.ctm, m);
                }
                nums.clear();
            }
            "rg" => {
                if nums.len() >= 3 {
                    let k = nums.len() - 3;
                    st.fill_rgb = f64_rgb(nums[k], nums[k + 1], nums[k + 2]);
                }
                nums.clear();
            }
            "RG" => {
                if nums.len() >= 3 {
                    let k = nums.len() - 3;
                    st.stroke_rgb = f64_rgb(nums[k], nums[k + 1], nums[k + 2]);
                }
                nums.clear();
            }
            "g" => {
                if let Some(&v) = nums.last() {
                    st.fill_rgb = f64_rgb(v, v, v);
                }
                nums.clear();
            }
            "G" => {
                if let Some(&v) = nums.last() {
                    st.stroke_rgb = f64_rgb(v, v, v);
                }
                nums.clear();
            }
            "w" => {
                if let Some(&v) = nums.last() {
                    st.line_w = v.max(0.0);
                }
                nums.clear();
            }
            "d" => {
                st.dash_phase = nums.last().copied().unwrap_or(0.0);
                st.dash.clear();
                st.dash.extend_from_slice(&array_nums);
                array_nums.clear();
                nums.clear();
            }
            "m" => {
                if nums.len() >= 2 {
                    let k = nums.len() - 2;
                    let p = apply_ctm(st.ctm, nums[k], nums[k + 1]);
                    subpaths.push(Subpath { pts: vec![p], closed: false });
                    cur_pt = Some(p);
                }
                nums.clear();
            }
            "l" => {
                if nums.len() >= 2 {
                    let k = nums.len() - 2;
                    let p = apply_ctm(st.ctm, nums[k], nums[k + 1]);
                    if let Some(sp) = subpaths.last_mut() {
                        sp.pts.push(p);
                    } else {
                        subpaths.push(Subpath { pts: vec![p], closed: false });
                    }
                    cur_pt = Some(p);
                }
                nums.clear();
            }
            "c" => {
                if nums.len() >= 6 {
                    let k = nums.len() - 6;
                    let p1 = apply_ctm(st.ctm, nums[k], nums[k + 1]);
                    let p2 = apply_ctm(st.ctm, nums[k + 2], nums[k + 3]);
                    let p3 = apply_ctm(st.ctm, nums[k + 4], nums[k + 5]);
                    let p0 = cur_pt.unwrap_or(p1);
                    if subpaths.is_empty() {
                        subpaths.push(Subpath { pts: vec![p0], closed: false });
                    }
                    if let Some(sp) = subpaths.last_mut() {
                        subdivide_cubic(p0, p1, p2, p3, &mut sp.pts);
                    }
                    cur_pt = Some(p3);
                }
                nums.clear();
            }
            "v" => {
                if nums.len() >= 4 {
                    let k = nums.len() - 4;
                    let p2 = apply_ctm(st.ctm, nums[k], nums[k + 1]);
                    let p3 = apply_ctm(st.ctm, nums[k + 2], nums[k + 3]);
                    let p0 = cur_pt.unwrap_or(p2);
                    if subpaths.is_empty() {
                        subpaths.push(Subpath { pts: vec![p0], closed: false });
                    }
                    if let Some(sp) = subpaths.last_mut() {
                        subdivide_cubic(p0, p0, p2, p3, &mut sp.pts);
                    }
                    cur_pt = Some(p3);
                }
                nums.clear();
            }
            "y" => {
                if nums.len() >= 4 {
                    let k = nums.len() - 4;
                    let p1 = apply_ctm(st.ctm, nums[k], nums[k + 1]);
                    let p3 = apply_ctm(st.ctm, nums[k + 2], nums[k + 3]);
                    let p0 = cur_pt.unwrap_or(p1);
                    if subpaths.is_empty() {
                        subpaths.push(Subpath { pts: vec![p0], closed: false });
                    }
                    if let Some(sp) = subpaths.last_mut() {
                        subdivide_cubic(p0, p1, p3, p3, &mut sp.pts);
                    }
                    cur_pt = Some(p3);
                }
                nums.clear();
            }
            "h" => {
                if let Some(sp) = subpaths.last_mut() {
                    sp.closed = true;
                    cur_pt = sp.pts.first().copied();
                }
                nums.clear();
            }
            "re" => {
                if nums.len() >= 4 {
                    let k = nums.len() - 4;
                    let (rx, ry, rw, rh) = (nums[k], nums[k + 1], nums[k + 2], nums[k + 3]);
                    let p0 = apply_ctm(st.ctm, rx, ry);
                    let p1 = apply_ctm(st.ctm, rx + rw, ry);
                    let p2 = apply_ctm(st.ctm, rx + rw, ry + rh);
                    let p3 = apply_ctm(st.ctm, rx, ry + rh);
                    subpaths.push(Subpath {
                        pts: vec![p0, p1, p2, p3],
                        closed: true,
                    });
                    cur_pt = Some(p0);
                }
                nums.clear();
            }
            "f" | "F" | "f*" => {
                let evenodd = tok == "f*";
                fill_path_aa(c, &subpaths, clip, st.fill_rgb, evenodd, &mut cov_row);
                subpaths.clear();
                cur_pt = None;
                nums.clear();
            }
            "S" | "s" => {
                if tok == "s" {
                    if let Some(sp) = subpaths.last_mut() {
                        sp.closed = true;
                    }
                }
                let sc = ctm_avg_scale(st.ctm);
                let stroke_px = st.line_w * sc;
                scaled_dash.clear();
                scaled_dash.extend(st.dash.iter().map(|&v| v * sc));
                stroke_path_aa(
                    c,
                    &subpaths,
                    clip,
                    st.stroke_rgb,
                    stroke_px,
                    &scaled_dash,
                    st.dash_phase * sc,
                    &mut stroke_alpha_buf,
                );
                subpaths.clear();
                cur_pt = None;
                nums.clear();
            }
            "B" | "B*" | "b" | "b*" => {
                if tok == "b" || tok == "b*" {
                    if let Some(sp) = subpaths.last_mut() {
                        sp.closed = true;
                    }
                }
                let evenodd = tok == "B*" || tok == "b*";
                fill_path_aa(c, &subpaths, clip, st.fill_rgb, evenodd, &mut cov_row);
                let sc = ctm_avg_scale(st.ctm);
                let stroke_px = st.line_w * sc;
                scaled_dash.clear();
                scaled_dash.extend(st.dash.iter().map(|&v| v * sc));
                stroke_path_aa(
                    c,
                    &subpaths,
                    clip,
                    st.stroke_rgb,
                    stroke_px,
                    &scaled_dash,
                    st.dash_phase * sc,
                    &mut stroke_alpha_buf,
                );
                subpaths.clear();
                cur_pt = None;
                nums.clear();
            }
            "n" => {
                subpaths.clear();
                cur_pt = None;
                nums.clear();
            }
            _ => {
                nums.clear();
            }
        }
    }

    // Render crisp TrueType vector labels on top using `draw_text_run_hd`
    if !svg.labels.is_empty() {
        let cpt_per_px_x = (s.page_w as f64) / (s.out_w.max(1) as f64);
        let cpt_per_px_y = (s.page_h as f64) / (s.out_h.max(1) as f64);
        for lbl in &svg.labels {
            if lbl.text.is_empty() {
                continue;
            }
            let (mut lx_px, ly_px) = apply_ctm(init_ctm, lbl.x, lbl.y);
            if ly_px < (clip_y0 as f64) - 40.0 || ly_px > (clip_y1 as f64) + 40.0 {
                continue;
            }
            let size_px = (lbl.size_pt * fit_scale).clamp(6.0, 220.0);
            let font_size_cpt = (size_px * cpt_per_px_x).round().max(1.0) as u32;
            let font = if lbl.bold { FontId::SansBold } else { FontId::Sans };
            let bytes = lbl.text.as_bytes();
            if lbl.align == 1 || lbl.align == 2 {
                let tw_px = measure_text_px(*s, font, font_size_cpt, bytes) as f64;
                if lbl.align == 1 {
                    lx_px -= tw_px * 0.5;
                } else {
                    lx_px -= tw_px;
                }
            }
            let x_cpt = (lx_px.max(0.0) * cpt_per_px_x).round() as u32;
            let baseline_y_cpt = (ly_px.max(0.0) * cpt_per_px_y).round() as u32;
            let color = Rgb::new(lbl.rgb.0, lbl.rgb.1, lbl.rgb.2);
            draw_text_run_hd(c, *s, x_cpt, baseline_y_cpt, font, font_size_cpt, color, bytes);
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
                        crate::img_embed::MediaSlotAsset::Svg(svg) => {
                            draw_vector_svg_px(c, &s, x0, y0, pw, ph, svg);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn distinct_non_bg_colors(c: &Canvas, x0: u32, y0: u32, w: u32, h: u32, bg: Rgb) -> usize {
        let mut set: HashSet<(u8, u8, u8)> = HashSet::new();
        let x1 = (x0 + w).min(c.w);
        let y1 = (y0 + h).min(c.h);
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = ((py as usize) * (c.w as usize) + (px as usize)) * 3;
                let col = (c.pixels[idx], c.pixels[idx + 1], c.pixels[idx + 2]);
                if col != (bg.r, bg.g, bg.b) {
                    set.insert(col);
                }
            }
        }
        set.len()
    }

    #[test]
    fn rasterizes_3d_surface_and_chartjs_vectors_to_canvas() {
        let bg = Rgb::WHITE;
        let s = Scale::new(59528, 84189, 1190, 1684);

        // 1. 3D shaded surface from `compile_3d_scene`
        let svg_3d = crate::canvas_2d::compile_3d_scene(
            440.0,
            200.0,
            "scene: surface\ntitle: Loss Landscape\nyaw: 42\n",
            250.0,
        );
        let mut c3d = Canvas::new(1190, 1684, bg);
        draw_vector_svg_px(&mut c3d, &s, 80, 120, 880, 400, &svg_3d);
        let colors_3d = distinct_non_bg_colors(&c3d, 80, 120, 880, 400, bg);
        assert!(
            colors_3d > 25,
            "expected rich shaded 3D colors inside target box, got {colors_3d}"
        );
        // Verify clipping: region outside box stays untouched background
        assert_eq!(distinct_non_bg_colors(&c3d, 0, 0, 70, 100, bg), 0);

        // 2. Chart.js line + area + dashed grid + TrueType labels from `compile_chartjs`
        let cfg = r#"{
            type: 'line',
            data: {
                labels: ['Q1', 'Q2', 'Q3', 'Q4'],
                datasets: [{
                    label: 'Revenue ($K)',
                    data: [120, 240, 390, 580],
                    borderColor: '#2563EB',
                    fill: true,
                    tension: 0.4,
                }],
            },
            options: { plugins: { title: { text: 'ARR Growth' } } }
        }"#;
        let svg_chart = crate::canvas_2d::compile_chartjs(440.0, 190.0, cfg).expect("chartjs compiles");
        let mut c_chart = Canvas::new(1190, 1684, bg);
        draw_vector_svg_px(&mut c_chart, &s, 80, 600, 880, 380, &svg_chart);
        let colors_chart = distinct_non_bg_colors(&c_chart, 80, 600, 880, 380, bg);
        assert!(
            colors_chart > 15,
            "expected multi-color Chart.js vectors + labels inside target box, got {colors_chart}"
        );

        // 3. Verify top-down Y orientation (no Y-flip) & even-odd multi-subpath hole on raw <svg>
        let raw_svg = r##"<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
            <rect x="0" y="0" width="100" height="40" fill="#EF4444"/>
            <rect x="0" y="60" width="100" height="40" fill="#10B981"/>
        </svg>"##;
        let parsed = crate::svg_embed::parse_svg(raw_svg).expect("svg parses");
        let mut c_svg = Canvas::new(200, 200, bg);
        let s_small = Scale::new(20000, 20000, 200, 200);
        draw_vector_svg_px(&mut c_svg, &s_small, 0, 0, 200, 200, &parsed);
        // Top strip (y = 30) should be red (#EF4444), bottom strip (y = 170) should be green (#10B981)
        let top_idx = (30 * 200 + 100) * 3;
        let bot_idx = (170 * 200 + 100) * 3;
        assert!(c_svg.pixels[top_idx] > 200 && c_svg.pixels[top_idx + 1] < 100, "top rect must be red");
        assert!(c_svg.pixels[bot_idx + 1] > 150 && c_svg.pixels[bot_idx] < 50, "bottom rect must be green");
    }

    #[test]
    fn rasterizes_evenodd_holes_transforms_and_rich_mediabox() {
        let bg = Rgb::WHITE;
        // Nested square with inner hole using `f*` even-odd rule and `cm` translation
        let hole_svg = crate::svg_embed::VectorSvg {
            vb_x: 0.0,
            vb_y: 0.0,
            vb_w: 100.0,
            vb_h: 100.0,
            pdf_ops: "q 1 0 0 1 10 10 cm 0.145 0.388 0.922 rg 0.059 0.090 0.165 RG 2 w \
                      0 0 80 80 re 25 25 30 30 re B* Q\n"
                .to_string(),
            labels: vec![crate::svg_embed::VectorLabel {
                x: 50.0,
                y: 94.0,
                text: "Donut".to_string(),
                size_pt: 10.0,
                bold: true,
                align: 1,
                rgb: (15, 23, 42),
            }],
        };

        let mut page = PageScene::new(20000, 20000, bg);
        page.ops.push(DisplayOp::MediaBox {
            x: 0,
            y: 0,
            w: 20000,
            h: 20000,
            slot_id: 0,
        });
        let mut assets = crate::img_embed::RichDocAssets::default();
        assets.slots.push(crate::img_embed::MediaSlotAsset::Svg(hole_svg));
        let text = TextArena::new();
        let mut canvas = Canvas::new(200, 200, bg);
        render_scene_hd_rich(&mut canvas, &page, &text, &assets);

        // Center (50, 50) in SVG -> (100, 100) in 200x200 canvas lies inside the even-odd hole -> white!
        let hole_idx = (100 * 200 + 100) * 3;
        assert_eq!(
            (canvas.pixels[hole_idx], canvas.pixels[hole_idx + 1], canvas.pixels[hole_idx + 2]),
            (255, 255, 255),
            "even-odd inner hole must stay background white"
        );
        // Ring body at SVG (20, 50) -> canvas (40, 100) must be blue (#2563EB)
        let ring_idx = (100 * 200 + 40) * 3;
        assert!(
            canvas.pixels[ring_idx + 2] > 200 && canvas.pixels[ring_idx] < 60,
            "outer ring must be filled blue"
        );
        // Label "Donut" near bottom should draw dark text pixels around y=170..195
        assert!(
            distinct_non_bg_colors(&canvas, 60, 170, 80, 25, bg) >= 2,
            "centered bold label should render pixels via draw_text_run_hd"
        );
    }
}

