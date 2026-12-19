// AUTO-GENERATED from crates/metrics (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


use crate::rt_core::model::FontId;

/// Exact Adobe Standard 14 Helvetica & Helvetica-Oblique glyph widths (1/1000 em)
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 222, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    222, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Exact Adobe Standard 14 Helvetica-Bold glyph widths (1/1000 em)
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_BOLD_WIDTHS: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 278, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    278, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

pub const COURIER_WIDTH: u32 = 600;
pub const MIN_AFM_WIDTH: u32 = 222;
pub const MAX_AFM_WIDTH: u32 = 1015;

/// Ascender in 1/1000 em units (718 Helvetica, 629 Courier).
pub fn ascender_afm(font: FontId) -> u32 {
    match font {
        FontId::Mono => 629,
        _ => 718,
    }
}

/// Absolute descender in 1/1000 em units (207 Helvetica, 157 Courier).
pub fn descender_afm(font: FontId) -> u32 {
    match font {
        FontId::Mono => 157,
        _ => 207,
    }
}

/// Top-down baseline offset inside a line box of height `line_h_cpt` (matches FONT_METRICS.md §1).
pub fn baseline_offset_cpt(font: FontId, font_size_cpt: u32, line_h_cpt: u32) -> u32
{
    let asc = afm_to_cpt(ascender_afm(font), font_size_cpt);
    let desc = afm_to_cpt(descender_afm(font), font_size_cpt);
    let glyph_h = asc + desc;
    let half_lead = if line_h_cpt > glyph_h {
        (line_h_cpt - glyph_h) / 2
    } else {
        0
    };
    let off = half_lead + asc;
    if off < line_h_cpt { off } else { line_h_cpt }
}

/// Exact AFM width in 1/1000 em units (`222 <= result <= 1015`).
pub fn afm_width(font: FontId, byte: u8) -> u32
{
    match font {
        FontId::Mono => COURIER_WIDTH,
        FontId::SansBold => {
            if byte >= 32 && byte <= 126 {
                HELVETICA_BOLD_WIDTHS[(byte - 32) as usize] as u32
            } else {
                278
            }
        }
        _ => {
            if byte >= 32 && byte <= 126 {
                HELVETICA_WIDTHS[(byte - 32) as usize] as u32
            } else {
                278
            }
        }
    }
}

/// Converts a single AFM width (or sum fitting in `u32`) to centipoints with half-up rounding.
pub fn afm_to_cpt(afm: u32, font_size_cpt: u32) -> u32
{
    (((afm as u64) * (font_size_cpt as u64) + 500) / 1000) as u32
}

/// Converts a `u64` AFM sum to centipoints with half-up rounding.
pub fn afm_sum_to_cpt(afm_sum: u64, font_size_cpt: u32) -> u32
{
    ((afm_sum * (font_size_cpt as u64) + 500) / 1000) as u32
}

/// Measures a single glyph advance in centipoints.
pub fn char_width_cpt(font: FontId, byte: u8, font_size_cpt: u32) -> u32
{
    afm_to_cpt(afm_width(font, byte), font_size_cpt)
}

/// Sums exact AFM widths across `bytes` (clamped at 65,536 bytes for overflow safety).
pub fn sum_afm_widths(font: FontId, bytes: &[u8]) -> u64 {
    let limit = if bytes.len() < 65536 { bytes.len() } else { 65536 };
    let mut sum: u64 = 0;
    let mut i: usize = 0;
    while i < limit {
        sum += afm_width(font, bytes[i]) as u64;
        i += 1;
    }
    sum
}

/// Measures a text slice in centipoints without cumulative per-char rounding drift.
pub fn measure_text_cpt(font: FontId, bytes: &[u8], font_size_cpt: u32) -> u32
{
    let sum = sum_afm_widths(font, bytes);
    afm_sum_to_cpt(sum, font_size_cpt)
}

/// Greedy single-line wrap cursor: returns exclusive end index `end` for line starting at `start`.
/// Guarantees strict progress (`start < result <= bytes.len()`) whenever `start < bytes.len()`,
/// breaking at the last space that fits or hard-wrapping unbreakable tokens by >= 1 byte.
pub fn next_wrap_end(
    font: FontId,
    bytes: &[u8],
    start: usize,
    max_w_cpt: u32,
    font_size_cpt: u32,
) -> usize
{
    let len = bytes.len();
    let mut pos = start;
    let mut afm_sum: u64 = 0;
    let mut last_space: usize = 0;
    let mut has_space = false;

    while pos < len {
        let b = bytes[pos];
        let next_sum = afm_sum + afm_width(font, b) as u64;
        let next_w = afm_sum_to_cpt(next_sum, font_size_cpt);
        if next_w > max_w_cpt && pos > start {
            if has_space && last_space > start {
                return last_space;
            }
            return pos;
        }
        if b == b' ' {
            last_space = pos;
            has_space = true;
        }
        afm_sum = next_sum;
        pos += 1;
        if pos - start >= 65535 {
            return pos;
        }
    }
    len
}
