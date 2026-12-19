// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::shims::{copy_run, fill_bytes};
use crate::rt_core::model::{Rgb, clamp_u32};

pub const MAX_DIM: u32 = 2400;

/// Bounds-proven RGB8 framebuffer (`pixels.len() == w * h * 3`).

pub struct Canvas {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

/// Porter-Duff src-over integer channel blend (rounded half-up, matches `Png.antt`).
pub fn blend_chan(src: u8, dst: u8, alpha: u8) -> u8
{
    let s: u32 = src as u32;
    let d: u32 = dst as u32;
    let a: u32 = alpha as u32;
    let inv: u32 = 255 - a;
    ((s * a + d * inv + 127) / 255) as u8
}

/// Saturating `a + b` clamped to `limit`.
pub fn clamp_sum(a: u32, b: u32, limit: u32) -> u32
{
    if a >= limit {
        limit
    } else {
        let rem = limit - a;
        if b < rem { a + b } else { limit }
    }
}

/// Fills `buf[start .. start + byte_len]` with repeating `(r, g, b)` using
/// `fill_bytes` (when grayscale) or exponential `copy_run` doubling (O(log N) intrinsics).
fn fill_rgb_span(buf: &mut [u8], start: usize, byte_len: usize, c: Rgb) {
    if byte_len < 3 {
        return;
    }
    if c.r == c.g && c.g == c.b {
        fill_bytes(&mut buf[start..start + byte_len], c.r);
        return;
    }
    buf[start] = c.r;
    buf[start + 1] = c.g;
    buf[start + 2] = c.b;
    let mut filled: usize = 3;
    while filled < byte_len {
        let rem = byte_len - filled;
        let step = if filled < rem { filled } else { rem };
        copy_run(buf, start, start + filled, step);
        filled += step;
    }
}

impl Canvas {
    /// Allocates and fills `w * h * 3` RGB8 bytes using `Vec::zeroed` + bulk `fill_bytes`
    /// or O(log N) `copy_run` doubling (zero per-byte `Vec::push` calls!).
    pub fn new(raw_w: u32, raw_h: u32, bg: Rgb) -> Canvas {
        let w = clamp_u32(raw_w, 1, MAX_DIM);
        let h = clamp_u32(raw_h, 1, MAX_DIM);
        let total_bytes: usize = (w as usize) * (h as usize) * 3;
        let mut pixels: Vec<u8> = vec![0u8; total_bytes];
        if bg.r != 0 || bg.g != 0 || bg.b != 0 {
            fill_rgb_span(pixels.as_mut_slice(), 0, total_bytes, bg);
        }
        Canvas { w, h, pixels }
    }

    /// Direct opaque pixel write with bounds guard (`idx + 2 < w * h * 3`).
    pub fn set_pixel(&mut self, x: u32, y: u32, c: Rgb) {
        if x >= self.w || y >= self.h {
            return;
        }
        let idx: usize = ((y as usize) * (self.w as usize) + (x as usize)) * 3;
        let buf = self.pixels.as_mut_slice();
        buf[idx] = c.r;
        buf[idx + 1] = c.g;
        buf[idx + 2] = c.b;
    }

    /// Alpha-blended pixel write with bounds guard (`idx + 2 < w * h * 3`).
    pub fn blend_pixel(&mut self, x: u32, y: u32, c: Rgb, alpha: u8) {
        if alpha == 0 || x >= self.w || y >= self.h {
            return;
        }
        let idx: usize = ((y as usize) * (self.w as usize) + (x as usize)) * 3;
        let buf = self.pixels.as_mut_slice();
        if alpha == 255 {
            buf[idx] = c.r;
            buf[idx + 1] = c.g;
            buf[idx + 2] = c.b;
            return;
        }
        let a: u32 = alpha as u32;
        let inv: u32 = 255 - a;
        buf[idx] = (((c.r as u32) * a + (buf[idx] as u32) * inv + 127) / 255) as u8;
        buf[idx + 1] = (((c.g as u32) * a + (buf[idx + 1] as u32) * inv + 127) / 255) as u8;
        buf[idx + 2] = (((c.b as u32) * a + (buf[idx + 2] as u32) * inv + 127) / 255) as u8;
    }

    /// Clipped axis-aligned rectangle fill:
    /// - Opaque (`alpha == 255`): fills row 0 once via `fill_rgb_span`, then bulk-copies
    ///   row 0 to rows `1..h` with `core::slice::copy_run` (H-1 `memcpy` calls total!).
    /// - Translucent: hoists `&mut [u8]` slice and inlines Porter-Duff channel math.
    pub fn fill_rect_px(&mut self, x: u32, y: u32, w: u32, h: u32, c: Rgb, alpha: u8) {
        if alpha == 0 || w == 0 || h == 0 || x >= self.w || y >= self.h {
            return;
        }
        let x1 = clamp_sum(x, w, self.w);
        let y1 = clamp_sum(y, h, self.h);
        if x1 <= x || y1 <= y {
            return;
        }
        let stride: usize = (self.w as usize) * 3;
        let row_bytes: usize = ((x1 - x) as usize) * 3;
        let x_off: usize = (x as usize) * 3;
        let buf = self.pixels.as_mut_slice();

        if alpha == 255 {
            let first_off = (y as usize) * stride + x_off;
            fill_rgb_span(buf, first_off, row_bytes, c);
            let mut py: u32 = y + 1;
            while py < y1 {
                let row_off = (py as usize) * stride + x_off;
                copy_run(buf, first_off, row_off, row_bytes);
                py += 1;
            }
            return;
        }

        let a: u32 = alpha as u32;
        let inv: u32 = 255 - a;
        let sr: u32 = (c.r as u32) * a + 127;
        let sg: u32 = (c.g as u32) * a + 127;
        let sb: u32 = (c.b as u32) * a + 127;
        let mut py: u32 = y;
        while py < y1 {
            let mut idx = (py as usize) * stride + x_off;
            let end = idx + row_bytes;
            while idx < end {
                buf[idx] = ((sr + (buf[idx] as u32) * inv) / 255) as u8;
                buf[idx + 1] = ((sg + (buf[idx + 1] as u32) * inv) / 255) as u8;
                buf[idx + 2] = ((sb + (buf[idx + 2] as u32) * inv) / 255) as u8;
                idx += 3;
            }
            py += 1;
        }
    }
}
