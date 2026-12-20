// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::Rgb;

#[derive(Clone, Copy)]
pub struct LineStep {
    pub start: usize,
    pub end: usize,
    pub next: usize,
}

#[derive(Clone, Copy)]
pub struct ByteRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy)]
pub struct KeyVal {
    pub found: bool,
    pub k_start: usize,
    pub k_end: usize,
    pub v_start: usize,
    pub v_end: usize,
}

#[derive(Clone, Copy)]
pub struct ParsedU32 {
    pub valid: bool,
    pub is_neg: bool,
    pub val: u32,
}

#[derive(Clone, Copy)]
pub struct ParsedRgb {
    pub valid: bool,
    pub color: Rgb,
}

#[derive(Clone, Copy)]
pub struct Pipe4 {
    pub count: usize,
    pub parts: [ByteRange; 4],
}

/// Scans one line starting at `pos`, stripping trailing `\r`, and advances strictly.
pub fn next_line(input: &[u8], pos: usize) -> LineStep
{
    let len = input.len();
    let mut i = pos;
    while i < len && input[i] != b'\n' {
        i += 1;
    }
    let mut end = i;
    if end > pos && input[end - 1] == b'\r' {
        end -= 1;
    }
    let next = if i < len { i + 1 } else { len };
    LineStep {
        start: pos,
        end,
        next,
    }
}

pub fn is_ws(b: u8) -> bool {
    b == b' ' || b == b'\t' || b == b'\r'
}

pub fn trim_bounds(bytes: &[u8]) -> ByteRange {
    let mut start: usize = 0;
    let mut end = bytes.len();
    while start < end && is_ws(bytes[start]) {
        start += 1;
    }
    while end > start && is_ws(bytes[end - 1]) {
        end -= 1;
    }
    ByteRange { start, end }
}

pub fn trim_slice(bytes: &[u8]) -> &[u8] {
    let r = trim_bounds(bytes);
    &bytes[r.start..r.end]
}

pub fn to_ascii_lower(b: u8) -> u8 {
    if b >= b'A' && b <= b'Z' {
        b + 32
    } else {
        b
    }
}

pub fn eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < a.len() {
        if to_ascii_lower(a[i]) != to_ascii_lower(b[i]) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn starts_with(haystack: &[u8], prefix: &[u8]) -> bool {
    if haystack.len() < prefix.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < prefix.len() {
        if haystack[i] != prefix[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub fn starts_with_ci(haystack: &[u8], prefix: &[u8]) -> bool {
    if haystack.len() < prefix.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < prefix.len() {
        if to_ascii_lower(haystack[i]) != to_ascii_lower(prefix[i]) {
            return false;
        }
        i += 1;
    }
    true
}

pub fn find_byte_from(bytes: &[u8], from: usize, target: u8) -> usize {
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == target {
            return i;
        }
        i += 1;
    }
    bytes.len()
}

pub fn find_unescaped_byte(bytes: &[u8], from: usize, target: u8) -> usize {
    let len = bytes.len();
    let mut i = from;
    while i < len {
        if bytes[i] == b'\\' && i + 1 < len {
            i += 2;
        } else if bytes[i] == target {
            return i;
        } else {
            i += 1;
        }
    }
    len
}

pub fn find_pipe_outside_code(bytes: &[u8], from: usize) -> usize {
    let len = bytes.len();
    let mut i = from;
    let mut in_code = false;
    while i < len {
        let b = bytes[i];
        if b == b'\\' && !in_code && i + 1 < len {
            i += 2;
        } else if b == b'`' {
            in_code = !in_code;
            i += 1;
        } else if b == b'|' && !in_code {
            return i;
        } else {
            i += 1;
        }
    }
    len
}

pub fn find_double_star(bytes: &[u8], from: usize) -> usize {
    let len = bytes.len();
    let mut i = from;
    while i + 1 < len {
        if bytes[i] == b'\\' && i + 1 < len {
            i += 2;
        } else if bytes[i] == b'*' && bytes[i + 1] == b'*' {
            return i;
        } else {
            i += 1;
        }
    }
    len
}

pub fn find_triple_star(bytes: &[u8], from: usize) -> usize {
    let len = bytes.len();
    let mut i = from;
    while i + 2 < len {
        if bytes[i] == b'\\' && i + 1 < len {
            i += 2;
        } else if bytes[i] == b'*' && bytes[i + 1] == b'*' && bytes[i + 2] == b'*' {
            return i;
        } else {
            i += 1;
        }
    }
    len
}

pub fn split_key_val(line: &[u8]) -> KeyVal {
    let colon = find_byte_from(line, 0, b':');
    if colon >= line.len() {
        return KeyVal {
            found: false,
            k_start: 0,
            k_end: 0,
            v_start: 0,
            v_end: 0,
        };
    }
    let kr = trim_bounds(&line[0..colon]);
    let vr = trim_bounds(&line[colon + 1..line.len()]);
    KeyVal {
        found: kr.end > kr.start,
        k_start: kr.start,
        k_end: kr.end,
        v_start: colon + 1 + vr.start,
        v_end: colon + 1 + vr.end,
    }
}

pub fn is_fence_line(trimmed: &[u8]) -> bool {
    starts_with(trimmed, b":::") || starts_with(trimmed, b"```")
}

pub fn parse_u32_strict(bytes: &[u8], cap: u32) -> ParsedU32 {
    let t = trim_slice(bytes);
    if t.len() == 0 {
        return ParsedU32 {
            valid: false,
            is_neg: false,
            val: 0,
        };
    }
    if t[0] == b'-' {
        let mut has_digit = false;
        let mut j: usize = 1;
        while j < t.len() {
            if t[j] >= b'0' && t[j] <= b'9' {
                has_digit = true;
            } else {
                return ParsedU32 {
                    valid: false,
                    is_neg: false,
                    val: 0,
                };
            }
            j += 1;
        }
        return ParsedU32 {
            valid: has_digit,
            is_neg: has_digit,
            val: 0,
        };
    }
    let cap64 = cap as u64;
    let mut acc: u64 = 0;
    let mut i: usize = 0;
    while i < t.len() {
        let b = t[i];
        if b < b'0' || b > b'9' {
            return ParsedU32 {
                valid: false,
                is_neg: false,
                val: 0,
            };
        }
        acc = acc * 10 + (b - b'0') as u64;
        if acc > cap64 {
            acc = cap64;
        }
        i += 1;
    }
    ParsedU32 {
        valid: true,
        is_neg: false,
        val: acc as u32,
    }
}

pub fn hex_nibble(b: u8) -> u8 {
    if b >= b'0' && b <= b'9' {
        b - b'0'
    } else if b >= b'a' && b <= b'f' {
        10 + (b - b'a')
    } else if b >= b'A' && b <= b'F' {
        10 + (b - b'A')
    } else {
        255
    }
}

pub fn parse_hex_rgb(bytes: &[u8]) -> ParsedRgb {
    let t = trim_slice(bytes);
    if t.len() != 7 || t[0] != b'#' {
        return ParsedRgb {
            valid: false,
            color: Rgb::BLACK,
        };
    }
    let r1 = hex_nibble(t[1]);
    let r2 = hex_nibble(t[2]);
    let g1 = hex_nibble(t[3]);
    let g2 = hex_nibble(t[4]);
    let b1 = hex_nibble(t[5]);
    let b2 = hex_nibble(t[6]);
    if r1 > 15 || r2 > 15 || g1 > 15 || g2 > 15 || b1 > 15 || b2 > 15 {
        return ParsedRgb {
            valid: false,
            color: Rgb::BLACK,
        };
    }
    ParsedRgb {
        valid: true,
        color: Rgb::new(r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2),
    }
}

/// Splits a pipe-delimited line into up to 4 trimmed field ranges.
pub fn split_pipes_4(line: &[u8]) -> Pipe4 {
    let empty = ByteRange { start: 0, end: 0 };
    let mut parts = [empty, empty, empty, empty];
    let mut count: usize = 0;
    let mut cur: usize = 0;
    let len = line.len();
    while count < 4 {
        let pipe = find_byte_from(line, cur, b'|');
        let tr = trim_bounds(&line[cur..pipe]);
        parts[count] = ByteRange {
            start: cur + tr.start,
            end: cur + tr.end,
        };
        count += 1;
        if pipe >= len {
            break;
        }
        cur = pipe + 1;
    }
    Pipe4 { count, parts }
}

/// Returns offset after `<digits>. ` if `t` starts a numbered list item, else 0.
pub fn numbered_item_offset(t: &[u8]) -> usize {
    let len = t.len();
    let mut i: usize = 0;
    while i < len && i < 6 && t[i] >= b'0' && t[i] <= b'9' {
        i += 1;
    }
    if i > 0 && i + 1 < len && t[i] == b'.' && t[i + 1] == b' ' {
        i + 2
    } else {
        0
    }
}

pub fn is_block_start(t: &[u8]) -> bool {
    if t.len() == 0 {
        return true;
    }
    if eq_bytes(t, b"===") || eq_bytes(t, b"---") {
        return true;
    }
    if starts_with(t, b"# ")
        || starts_with(t, b"## ")
        || starts_with(t, b"### ")
        || starts_with(t, b"#### ")
    {
        return true;
    }
    if starts_with(t, b"- ") || starts_with(t, b"* ") || numbered_item_offset(t) > 0 {
        return true;
    }
    if starts_with(t, b"> ") || eq_bytes(t, b">") {
        return true;
    }
    if t.len() >= 3 && t[0] == b'|' && find_byte_from(t, 1, b'|') < t.len() {
        return true;
    }
    if starts_with(t, b"```") || starts_with(t, b":::") {
        return true;
    }
    false
}

pub fn clamp_col_count(raw: u32) -> u32
{
    if raw < 2 {
        2
    } else if raw > 3 {
        3
    } else {
        raw
    }
}

pub fn append_bytes(dst: &mut Vec<u8>, src: &[u8]) {
    let mut i: usize = 0;
    while i < src.len() {
        dst.push(src[i]);
        i += 1;
    }
}
