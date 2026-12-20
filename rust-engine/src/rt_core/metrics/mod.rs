// AUTO-GENERATED from crates/metrics (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


use crate::rt_core::model::FontId;

/// Exact Inter 4.1 Regular glyph widths (1/1000 em), matching embedded PDF Inter-Regular.ttf.
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_WIDTHS: [u16; 95] = [
    281, 288, 466, 633, 642, 982, 644, 300, 365, 365, 501, 662, 288, 460, 288, 360,
    631, 407, 610, 618, 646, 593, 620, 566, 619, 620, 288, 302, 662, 662, 662, 511,
    966, 690, 654, 730, 722, 601, 590, 746, 743, 269, 571, 672, 565, 903, 753, 765,
    639, 765, 644, 642, 646, 744, 690, 985, 682, 679, 629, 365, 360, 365, 471, 456,
    323, 562, 612, 571, 612, 583, 370, 613, 591, 242, 242, 549, 242, 876, 591, 600,
    612, 612, 376, 528, 327, 591, 562, 818, 546, 562, 552, 426, 333, 426, 662,
];

/// Exact Inter 4.1 SemiBold glyph widths (1/1000 em), matching embedded PDF Inter-SemiBold.ttf.
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_BOLD_WIDTHS: [u16; 95] = [
    252, 321, 523, 644, 650, 1004, 663, 326, 373, 373, 540, 673, 319, 465, 319, 379,
    660, 423, 623, 636, 666, 612, 640, 576, 640, 640, 319, 329, 673, 673, 673, 543,
    999, 728, 659, 737, 722, 605, 588, 749, 746, 277, 580, 703, 565, 922, 759, 769,
    645, 773, 652, 650, 660, 736, 728, 1015, 720, 713, 652, 373, 379, 373, 481, 469,
    351, 574, 624, 583, 624, 591, 389, 625, 612, 262, 262, 569, 262, 900, 612, 609,
    624, 624, 397, 549, 353, 612, 587, 839, 569, 588, 566, 455, 359, 455, 673,
];

pub const COURIER_WIDTH: u32 = 600;
pub const MIN_AFM_WIDTH: u32 = 222;
pub const MAX_AFM_WIDTH: u32 = 1015;

/// Ascender in 1/1000 em units (718 Inter/Helvetica, 629 Courier).
pub fn ascender_afm(font: FontId) -> u32 {
    match font {
        FontId::Mono => 629,
        _ => 718,
    }
}

/// Absolute descender in 1/1000 em units (207 Inter/Helvetica, 157 Courier).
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

/// Exact Inter 4.1 width in 1/1000 em units (`0 <= result <= 1015`; UTF-8 continuation bytes = 0).
pub fn afm_width(font: FontId, byte: u8) -> u32
{
    if byte >= 0x80 && byte <= 0xBF {
        return 0;
    }
    match font {
        FontId::Mono => {
            if (byte >= 0xE3 && byte <= 0xE9) || byte == 0xEF {
                1000
            } else {
                COURIER_WIDTH
            }
        }
        FontId::SansBold => {
            if byte >= 32 && byte <= 126 {
                HELVETICA_BOLD_WIDTHS[(byte - 32) as usize] as u32
            } else if (byte >= 0xE3 && byte <= 0xE9) || byte == 0xEF {
                1000
            } else if byte >= 0xE0 {
                740
            } else if byte >= 0xC0 {
                610
            } else {
                278
            }
        }
        _ => {
            if byte >= 32 && byte <= 126 {
                HELVETICA_WIDTHS[(byte - 32) as usize] as u32
            } else if (byte >= 0xE3 && byte <= 0xE9) || byte == 0xEF {
                1000
            } else if byte >= 0xE0 {
                720
            } else if byte >= 0xC0 {
                590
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

/// Sums exact AFM widths across `bytes` (clamped at 65,536 bytes for overflow safety),
/// accounting for Devanagari combining marks/virama (`E0 A4/A5 ...`) so inline Hindi spans align cleanly.
pub fn sum_afm_widths(font: FontId, bytes: &[u8]) -> u64 {
    let limit = if bytes.len() < 65536 { bytes.len() } else { 65536 };
    let mut sum: u64 = 0;
    let mut i: usize = 0;
    while i < limit {
        let b = bytes[i];
        if b == 0xE0 && i + 2 < limit && (bytes[i + 1] == 0xA4 || bytes[i + 1] == 0xA5) {
            let b1 = bytes[i + 1];
            let b2 = bytes[i + 2];
            if (b1 == 0xA5 && b2 >= 0x80 && b2 <= 0x8D) || (b1 == 0xA4 && b2 <= 0x83) {
                // Zero-width marks, vowel signs (u/oo/e/ai/o/au), halant/virama
                if b1 == 0xA5 && (b2 == 0x8B || b2 == 0x8C || b2 == 0x89) {
                    sum += 280;
                } else if b1 == 0xA5 && b2 == 0x8D {
                    // Halant/virama collapses into conjunct
                    sum += 0;
                } else {
                    sum += 70;
                }
            } else if b1 == 0xA4 && (b2 == 0xBE || b2 == 0xBF) || (b1 == 0xA5 && b2 == 0x80) {
                // Spacing aa / i / ii matras
                sum += 300;
            } else {
                // Devanagari consonant / independent vowel
                sum += 650;
            }
            i += 3;
        } else {
            sum += afm_width(font, b) as u64;
            i += 1;
        }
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
/// Guarantees strict progress (`start < result <= bytes.len()`) and never splits mid-UTF-8 sequence.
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
        let is_cont = b >= 0x80 && b <= 0xBF;
        if next_w > max_w_cpt && pos > start && !is_cont {
            if has_space && last_space > start {
                return last_space;
            }
            return pos;
        }
        if b == b' ' {
            last_space = pos;
            has_space = true;
        } else if pos > start && ((b >= 0xE3 && b <= 0xE9) || b == 0xEF) {
            last_space = pos;
            has_space = true;
        }
        afm_sum = next_sum;
        pos += 1;
        if pos - start >= 65535 {
            while pos < len && bytes[pos] >= 0x80 && bytes[pos] <= 0xBF {
                pos += 1;
            }
            return pos;
        }
    }
    len
}
