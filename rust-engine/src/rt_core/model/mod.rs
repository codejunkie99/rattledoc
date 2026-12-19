// AUTO-GENERATED from crates/model (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


pub mod display;
pub mod doc;
pub mod theme;

use std::vec::Vec;

pub use display::{
    DisplayList, DisplayOp, PageScene, Rect, bezier_k, clamp_radius, clamp_rect, clamp_u32,
};
pub use doc::{
    Block, ChartBar, ColSpec, Document, InlineSpan, KpiItem, Meta, SpanRange, TotalRow,
};
pub use theme::{Rgb, Theme};

#[derive(Clone, Copy)]
pub enum DocMode {
    Report,
    Deck,
    Invoice,
}

#[derive(Clone, Copy)]
pub enum FontId {
    Sans,
    SansBold,
    SansItalic,
    Mono,
}

impl FontId {
    pub fn as_u8(self) -> u8 {
        match self {
            FontId::Sans => 0,
            FontId::SansBold => 1,
            FontId::SansItalic => 2,
            FontId::Mono => 3,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum CalloutKind {
    Info,
    Warn,
    Success,
    Quote,
}

#[derive(Clone, Copy)]
pub enum ChartKind {
    Bar,
    HBar,
}

#[derive(Clone, Copy)]
pub enum KpiTone {
    Neutral,
    Up,
    Down,
}

#[derive(Clone, Copy)]
pub struct TextSlice {
    pub start: u32,
    pub len: u32,
}

impl TextSlice {
    pub const EMPTY: TextSlice = TextSlice { start: 0, len: 0 };

    pub fn new(start: u32, len: u32) -> TextSlice {
        TextSlice { start, len }
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }
}


pub struct TextArena {
    pub bytes: Vec<u8>,
}

impl TextArena {
    pub fn new() -> TextArena {
        TextArena { bytes: Vec::new() }
    }

    pub fn push_bytes(&mut self, data: &[u8]) -> TextSlice {
        let start = self.bytes.len() as u32;
        let mut i: usize = 0;
        while i < data.len() {
            self.bytes.push(data[i]);
            i += 1;
        }
        TextSlice {
            start,
            len: data.len() as u32,
        }
    }

    /// Normalizes common UTF-8 punctuation, currencies, and Latin-1 characters while ensuring
    /// every stored byte is strictly printable ASCII `32..=126` (preserving Parser.antt invariant).
    pub fn push_ascii_sanitized(&mut self, data: &[u8]) -> TextSlice {
        let start = self.bytes.len() as u32;
        let mut i: usize = 0;
        while i < data.len() {
            let b = data[i];
            if b >= 32 && b <= 126 {
                self.bytes.push(b);
                i += 1;
            } else if b == b'\t' || b == b'\n' || b == b'\r' {
                self.bytes.push(b' ');
                i += 1;
            } else if b == 0xC2 && i + 1 < data.len() {
                push_utf8_c2(&mut self.bytes, data[i + 1]);
                i += 2;
            } else if b == 0xC3 && i + 1 < data.len() {
                push_utf8_c3(&mut self.bytes, data[i + 1]);
                i += 2;
            } else if b == 0xE2 && i + 2 < data.len() {
                push_utf8_e2(&mut self.bytes, data[i + 1], data[i + 2]);
                i += 3;
            } else if b >= 0xC0 {
                let step = utf8_seq_len(b);
                self.bytes.push(b' ');
                i += step;
            } else {
                self.bytes.push(b' ');
                i += 1;
            }
        }
        let end = self.bytes.len() as u32;
        TextSlice {
            start,
            len: end - start,
        }
    }

    pub fn slice(&self, s: TextSlice) -> &[u8] {
        let total = self.bytes.len();
        let st = s.start as usize;
        if st >= total {
            return &[];
        }
        let rem = total - st;
        let ln = if (s.len as usize) < rem { s.len as usize } else { rem };
        &self.bytes[st..st + ln]
    }
}

fn utf8_seq_len(lead: u8) -> usize {
    if lead >= 0xF0 {
        4
    } else if lead >= 0xE0 {
        3
    } else if lead >= 0xC0 {
        2
    } else {
        1
    }
}

fn push_utf8_c2(out: &mut Vec<u8>, b1: u8) {
    if b1 == 0xA0 {
        out.push(b' ');
    } else if b1 == 0xA3 {
        out.push(b'G'); out.push(b'B'); out.push(b'P'); out.push(b' ');
    } else if b1 == 0xA5 {
        out.push(b'J'); out.push(b'P'); out.push(b'Y'); out.push(b' ');
    } else if b1 == 0xA9 {
        out.push(b'('); out.push(b'c'); out.push(b')');
    } else if b1 == 0xAE {
        out.push(b'('); out.push(b'R'); out.push(b')');
    } else if b1 == 0xB1 {
        out.push(b'+'); out.push(b'/'); out.push(b'-');
    } else if b1 == 0xB7 {
        out.push(b'|');
    } else {
        out.push(b' ');
    }
}

fn push_utf8_c3(out: &mut Vec<u8>, b1: u8) {
    if b1 == 0x97 {
        out.push(b'x');
    } else if b1 >= 0x80 && b1 <= 0x85 {
        out.push(b'A');
    } else if b1 == 0x87 {
        out.push(b'C');
    } else if b1 >= 0x88 && b1 <= 0x8B {
        out.push(b'E');
    } else if b1 >= 0x8C && b1 <= 0x8F {
        out.push(b'I');
    } else if b1 == 0x91 {
        out.push(b'N');
    } else if b1 >= 0x92 && b1 <= 0x96 {
        out.push(b'O');
    } else if b1 >= 0x99 && b1 <= 0x9C {
        out.push(b'U');
    } else if b1 >= 0xA0 && b1 <= 0xA5 {
        out.push(b'a');
    } else if b1 == 0xA7 {
        out.push(b'c');
    } else if b1 >= 0xA8 && b1 <= 0xAB {
        out.push(b'e');
    } else if b1 >= 0xAC && b1 <= 0xAF {
        out.push(b'i');
    } else if b1 == 0xB1 {
        out.push(b'n');
    } else if b1 >= 0xB2 && b1 <= 0xB6 {
        out.push(b'o');
    } else if b1 >= 0xB9 && b1 <= 0xBC {
        out.push(b'u');
    } else {
        out.push(b' ');
    }
}

fn push_utf8_e2(out: &mut Vec<u8>, b1: u8, b2: u8) {
    if b1 == 0x80 && b2 == 0x94 {
        out.push(b'-'); out.push(b'-');
    } else if b1 == 0x80 && b2 == 0x93 {
        out.push(b'-');
    } else if b1 == 0x80 && (b2 == 0x9C || b2 == 0x9D) {
        out.push(b'"');
    } else if b1 == 0x80 && (b2 == 0x98 || b2 == 0x99) {
        out.push(b'\'');
    } else if b1 == 0x80 && b2 == 0xA2 {
        out.push(b'*');
    } else if b1 == 0x80 && b2 == 0xA6 {
        out.push(b'.'); out.push(b'.'); out.push(b'.');
    } else if b1 == 0x82 && b2 == 0xAC {
        out.push(b'E'); out.push(b'U'); out.push(b'R'); out.push(b' ');
    } else if b1 == 0x82 && b2 == 0xB9 {
        out.push(b'R'); out.push(b's'); out.push(b'.'); out.push(b' ');
    } else if b1 == 0x84 && b2 == 0xA2 {
        out.push(b'('); out.push(b'T'); out.push(b'M'); out.push(b')');
    } else if b1 == 0x86 && b2 == 0x92 {
        out.push(b'-'); out.push(b'>');
    } else if b1 == 0x89 && b2 == 0xA4 {
        out.push(b'<'); out.push(b'=');
    } else if b1 == 0x89 && b2 == 0xA5 {
        out.push(b'>'); out.push(b'=');
    } else if b1 == 0x89 && b2 == 0xA0 {
        out.push(b'!'); out.push(b'=');
    } else {
        out.push(b' ');
    }
}

pub const A4_WIDTH_CPT: u32 = 59528;
pub const A4_HEIGHT_CPT: u32 = 84189;
pub const LETTER_WIDTH_CPT: u32 = 61200;
pub const LETTER_HEIGHT_CPT: u32 = 79200;
pub const DECK_16X9_WIDTH_CPT: u32 = 96000;
pub const DECK_16X9_HEIGHT_CPT: u32 = 54000;

pub const MIN_PAGE_CPT: u32 = 20000;
pub const MAX_PAGE_CPT: u32 = 200000;
pub const MIN_MARGIN_CPT: u32 = 1800;
pub const MAX_MARGIN_CPT: u32 = 14400;
pub const MIN_FONT_SIZE_CPT: u32 = 700;
pub const MAX_FONT_SIZE_CPT: u32 = 2400;

#[derive(Clone, Copy)]
pub struct PageDims {
    pub width: u32,
    pub height: u32,
    pub margin: u32,
    pub font_size: u32,
}

impl PageDims {
    pub fn new(raw_w: u32, raw_h: u32, raw_margin: u32, raw_font_size: u32) -> PageDims
    {
        let width = clamp_u32(raw_w, MIN_PAGE_CPT, MAX_PAGE_CPT);
        let height = clamp_u32(raw_h, MIN_PAGE_CPT, MAX_PAGE_CPT);
        let min_dim = if width < height { width } else { height };
        let max_safe_margin = (min_dim - 5000) / 2;
        let margin_hi = if MAX_MARGIN_CPT < max_safe_margin {
            MAX_MARGIN_CPT
        } else {
            max_safe_margin
        };
        let margin = clamp_u32(raw_margin, MIN_MARGIN_CPT, margin_hi);
        let font_size = clamp_u32(raw_font_size, MIN_FONT_SIZE_CPT, MAX_FONT_SIZE_CPT);
        PageDims {
            width,
            height,
            margin,
            font_size,
        }
    }

    pub fn a4() -> PageDims {
        PageDims::new(A4_WIDTH_CPT, A4_HEIGHT_CPT, 4800, 1000)
    }

    pub fn letter() -> PageDims {
        PageDims::new(LETTER_WIDTH_CPT, LETTER_HEIGHT_CPT, 4800, 1000)
    }

    pub fn deck_16x9() -> PageDims {
        PageDims::new(DECK_16X9_WIDTH_CPT, DECK_16X9_HEIGHT_CPT, 4000, 1400)
    }

    pub fn content_width(self) -> u32
    {
        self.width - 2 * self.margin
    }

    pub fn content_height(self) -> u32
    {
        self.height - 2 * self.margin
    }
}
