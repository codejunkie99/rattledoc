// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::Rgb;

/// Appends raw bytes to an output buffer using a single bulk copy (`extend_from_bytes`).
pub fn push_bytes(out: &mut Vec<u8>, s: &[u8])
{
    out.extend_from_slice(s);
}

/// Formats an unsigned 32-bit integer as ASCII decimal digits via a single bulk copy.
pub fn push_u32(out: &mut Vec<u8>, mut val: u32)
{
    if val == 0 {
        out.push(b'0');
        return;
    }
    let mut buf = [0u8; 10];
    let mut pos: usize = 10;
    while val > 0 {
        pos -= 1;
        buf[pos] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    out.extend_from_slice(buf.as_slice().split_at(pos).1);
}

/// Formats a `usize` integer as ASCII decimal digits via a single bulk copy.
pub fn push_usize(out: &mut Vec<u8>, mut val: usize)
{
    if val == 0 {
        out.push(b'0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut pos: usize = 20;
    while val > 0 {
        pos -= 1;
        buf[pos] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    out.extend_from_slice(buf.as_slice().split_at(pos).1);
}

/// Formats a byte offset as exactly 10 zero-padded ASCII decimal digits for PDF 1.4 xref entries.
pub fn push_u64_10digits(out: &mut Vec<u8>, val: u64)
{
    let mut n = if val <= 9999999999u64 { val } else { 9999999999u64 };
    let mut buf = [b'0'; 10];
    let mut i: usize = 10;
    while i > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    out.extend_from_slice(buf.as_slice());
}

/// Formats centipoints (`1 pt = 100 cpt`) directly into `buf[pos..]` (writes 1..=11 bytes).
/// `500 -> "5"`, `50 -> "0.5"`, `1234 -> "12.34"`, `105 -> "1.05"`.
pub fn fmt_cpt_into(buf: &mut [u8], mut pos: usize, cpt: u32) -> usize
{
    let mut whole = cpt / 100;
    let frac = cpt % 100;
    if whole == 0 {
        buf[pos] = b'0';
        pos += 1;
    } else {
        let mut tmp = [0u8; 10];
        let mut n: usize = 0;
        while whole > 0 {
            tmp[n] = b'0' + (whole % 10) as u8;
            whole /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            buf[pos] = tmp[n];
            pos += 1;
        }
    }
    if frac != 0 {
        buf[pos] = b'.';
        pos += 1;
        buf[pos] = b'0' + (frac / 10) as u8;
        pos += 1;
        let d2 = (frac % 10) as u8;
        if d2 != 0 {
            buf[pos] = b'0' + d2;
            pos += 1;
        }
    }
    pos
}

/// Formats centipoints (`1 pt = 100 cpt`) as exact PDF decimal points via a single bulk copy.
pub fn push_cpt(out: &mut Vec<u8>, cpt: u32)
{
    let mut buf = [0u8; 16];
    let len = fmt_cpt_into(buf.as_mut_slice(), 0, cpt);
    out.extend_from_slice(buf.as_slice().split_at(len).0);
}

/// Formats an 8-bit color component (`0..=255`) into `buf[pos..]` (writes 1..=5 bytes).
pub fn fmt_rgb_comp_into(buf: &mut [u8], pos: usize, c: u8) -> usize
{
    let milli = ((c as u32) * 1000 + 127) / 255;
    if milli == 0 {
        buf[pos] = b'0';
        pos + 1
    } else if milli >= 1000 {
        buf[pos] = b'1';
        pos + 1
    } else {
        buf[pos] = b'0';
        buf[pos + 1] = b'.';
        buf[pos + 2] = b'0' + (milli / 100) as u8;
        buf[pos + 3] = b'0' + ((milli / 10) % 10) as u8;
        buf[pos + 4] = b'0' + (milli % 10) as u8;
        pos + 5
    }
}

/// Formats an 8-bit color component (`0..=255`) into `[0, 1]` via a single bulk copy.
pub fn push_rgb_comp(out: &mut Vec<u8>, c: u8)
{
    let mut buf = [0u8; 8];
    let len = fmt_rgb_comp_into(buf.as_mut_slice(), 0, c);
    out.extend_from_slice(buf.as_slice().split_at(len).0);
}

/// Formats three space-separated PDF RGB components `"r g b"` into `buf[pos..]` (writes 5..=17 bytes).
pub fn fmt_rgb_into(buf: &mut [u8], pos: usize, c: Rgb) -> usize
{
    let p1 = fmt_rgb_comp_into(buf, pos, c.r);
    buf[p1] = b' ';
    let p2 = fmt_rgb_comp_into(buf, p1 + 1, c.g);
    buf[p2] = b' ';
    fmt_rgb_comp_into(buf, p2 + 1, c.b)
}

/// Appends three space-separated PDF RGB components `"r g b"` via a single bulk copy.
pub fn push_rgb(out: &mut Vec<u8>, c: Rgb) {
    let mut buf = [0u8; 20];
    let len = fmt_rgb_into(buf.as_mut_slice(), 0, c);
    out.extend_from_slice(buf.as_slice().split_at(len).0);
}

/// Porter-Duff src-over integer channel blend against an opaque background.
pub fn blend_channel(fg: u8, bg: u8, alpha: u8) -> u8 {
    let a = alpha as u32;
    let inv = 255u32 - a;
    (((fg as u32) * a + (bg as u32) * inv + 127) / 255) as u8
}

/// Pre-blends a translucent RGB fill against the opaque page background for PDF 1.4.
pub fn blend_over_bg(fg: Rgb, alpha: u8, bg: Rgb) -> Rgb {
    if alpha == 255 {
        return fg;
    }
    Rgb {
        r: blend_channel(fg.r, bg.r, alpha),
        g: blend_channel(fg.g, bg.g, alpha),
        b: blend_channel(fg.b, bg.b, alpha),
    }
}

/// Escapes bytes for a PDF 1.4 literal string `(...)`, matching `Pdf.antt`:
/// bulk-copies maximal safe printable-ASCII runs, escapes `\`, `(`, `)`, maps other bytes to `' '`.
pub fn push_pdf_escaped(out: &mut Vec<u8>, bytes: &[u8])
{
    let len = bytes.len();
    let mut run_start: usize = 0;
    let mut i: usize = 0;
    while i < len {
        let b = bytes[i];
        if b >= 32 && b <= 126 && b != b'\\' && b != b'(' && b != b')' {
            i += 1;
        } else {
            if i > run_start {
                out.extend_from_slice(&bytes[run_start..i]);
            }
            if b == b'\\' {
                out.extend_from_slice(b"\\\\");
            } else if b == b'(' {
                out.extend_from_slice(b"\\(");
            } else if b == b')' {
                out.extend_from_slice(b"\\)");
            } else {
                out.push(b' ');
            }
            i += 1;
            run_start = i;
        }
    }
    if run_start < len {
        out.extend_from_slice(&bytes[run_start..len]);
    }
}

/// Underflow-free saturating subtraction on `u32`.
pub fn sat_sub(a: u32, b: u32) -> u32
{
    if a > b { a - b } else { 0 }
}

/// Overflow-free saturating addition on `u32`.
pub fn sat_add(a: u32, b: u32) -> u32 {
    let sum = (a as u64) + (b as u64);
    if sum <= 4294967295u64 {
        sum as u32
    } else {
        4294967295u32
    }
}

/// Underflow-free top-down to PDF bottom-up Y-flip for rectangles (`page_h - (y + h)`).
pub fn flip_y_rect(page_h: u32, y: u32, h: u32) -> u32
{
    let bottom = (y as u64) + (h as u64);
    let ph = page_h as u64;
    if bottom < ph {
        (ph - bottom) as u32
    } else {
        0
    }
}

/// Underflow-free top-down to PDF bottom-up Y-flip for points and text baselines (`page_h - y`).
pub fn flip_y_point(page_h: u32, y: u32) -> u32
{
    if y < page_h { page_h - y } else { 0 }
}
