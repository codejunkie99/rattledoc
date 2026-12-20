// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use crate::rt_core::model::{
    A4_HEIGHT_CPT, A4_WIDTH_CPT, DECK_16X9_HEIGHT_CPT, DECK_16X9_WIDTH_CPT, DocMode, Document,
    LETTER_HEIGHT_CPT, LETTER_WIDTH_CPT, Meta, PageDims, Rgb, SQUARE_CPT, Theme,
};
use crate::rt_core::parser::util::{
    eq_bytes, eq_ci, is_fence_line, next_line, parse_hex_rgb, parse_u32_strict, split_key_val,
    starts_with, trim_slice,
};

#[derive(Clone, Copy)]
struct FmState {
    mode: DocMode,
    has_page: bool,
    page_w: u32,
    page_h: u32,
    theme: Theme,
    has_margin: bool,
    raw_margin_cpt: u32,
    has_font: bool,
    raw_font_cpt: u32,
    has_primary: bool,
    primary: Rgb,
    has_accent: bool,
    accent: Rgb,
    has_bg: bool,
    bg: Rgb,
    has_surface: bool,
    surface: Rgb,
    has_text: bool,
    text: Rgb,
    has_muted: bool,
    muted: Rgb,
    has_border: bool,
    border: Rgb,
}

impl FmState {
    fn new() -> FmState {
        FmState {
            mode: DocMode::Report,
            has_page: false,
            page_w: A4_WIDTH_CPT,
            page_h: A4_HEIGHT_CPT,
            theme: Theme::slate(),
            has_margin: false,
            raw_margin_cpt: 4800,
            has_font: false,
            raw_font_cpt: 1000,
            has_primary: false,
            primary: Rgb::BLACK,
            has_accent: false,
            accent: Rgb::BLACK,
            has_bg: false,
            bg: Rgb::WHITE,
            has_surface: false,
            surface: Rgb::WHITE,
            has_text: false,
            text: Rgb::BLACK,
            has_muted: false,
            muted: Rgb::BLACK,
            has_border: false,
            border: Rgb::BLACK,
        }
    }
}

fn has_closing_frontmatter(input: &[u8], start: usize) -> bool {
    let mut cur = start;
    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b"---") {
            return true;
        }
        if is_fence_line(t) || eq_bytes(t, b"===") {
            return false;
        }
        cur = ls.next;
    }
    false
}

fn apply_style_kv(st: &mut FmState, key: &[u8], val: &[u8]) {
    if eq_ci(key, b"mode") {
        if eq_ci(val, b"deck") {
            st.mode = DocMode::Deck;
        } else if eq_ci(val, b"invoice") {
            st.mode = DocMode::Invoice;
        } else if eq_ci(val, b"report") {
            st.mode = DocMode::Report;
        }
    } else if eq_ci(key, b"page") {
        if eq_ci(val, b"a4") {
            st.has_page = true;
            st.page_w = A4_WIDTH_CPT;
            st.page_h = A4_HEIGHT_CPT;
        } else if eq_ci(val, b"a4-landscape") {
            st.has_page = true;
            st.page_w = A4_HEIGHT_CPT;
            st.page_h = A4_WIDTH_CPT;
        } else if eq_ci(val, b"letter") {
            st.has_page = true;
            st.page_w = LETTER_WIDTH_CPT;
            st.page_h = LETTER_HEIGHT_CPT;
        } else if eq_ci(val, b"letter-landscape") {
            st.has_page = true;
            st.page_w = LETTER_HEIGHT_CPT;
            st.page_h = LETTER_WIDTH_CPT;
        } else if eq_ci(val, b"16x9") {
            st.has_page = true;
            st.page_w = DECK_16X9_WIDTH_CPT;
            st.page_h = DECK_16X9_HEIGHT_CPT;
        } else if eq_ci(val, b"square") {
            st.has_page = true;
            st.page_w = SQUARE_CPT;
            st.page_h = SQUARE_CPT;
        }
    } else if eq_ci(key, b"width") {
        let p = parse_u32_strict(val, 2000);
        if p.valid && !p.is_neg && p.val >= 200 {
            st.has_page = true;
            st.page_w = p.val * 100;
        }
    } else if eq_ci(key, b"height") {
        let p = parse_u32_strict(val, 2000);
        if p.valid && !p.is_neg && p.val >= 200 {
            st.has_page = true;
            st.page_h = p.val * 100;
        }
    } else if eq_ci(key, b"theme") {
        if eq_ci(val, b"slate") {
            st.theme = Theme::slate();
        } else if eq_ci(val, b"ocean") {
            st.theme = Theme::ocean();
        } else if eq_ci(val, b"forest") {
            st.theme = Theme::forest();
        } else if eq_ci(val, b"warm") {
            st.theme = Theme::warm();
        } else if eq_ci(val, b"dark") {
            st.theme = Theme::dark();
        }
    } else if eq_ci(key, b"margin") {
        let p = parse_u32_strict(val, 10000);
        if p.valid {
            st.has_margin = true;
            st.raw_margin_cpt = if p.is_neg { 0 } else { p.val * 100 };
        }
    } else if eq_ci(key, b"font_size") {
        let p = parse_u32_strict(val, 10000);
        if p.valid {
            st.has_font = true;
            st.raw_font_cpt = if p.is_neg { 0 } else { p.val * 100 };
        }
    } else if eq_ci(key, b"primary") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_primary = true;
            st.primary = rgb.color;
        }
    } else if eq_ci(key, b"accent") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_accent = true;
            st.accent = rgb.color;
        }
    } else if eq_ci(key, b"bg") || eq_ci(key, b"background") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_bg = true;
            st.bg = rgb.color;
        }
    } else if eq_ci(key, b"surface") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_surface = true;
            st.surface = rgb.color;
        }
    } else if eq_ci(key, b"text") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_text = true;
            st.text = rgb.color;
        }
    } else if eq_ci(key, b"muted") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_muted = true;
            st.muted = rgb.color;
        }
    } else if eq_ci(key, b"border") {
        let rgb = parse_hex_rgb(val);
        if rgb.valid {
            st.has_border = true;
            st.border = rgb.color;
        }
    }
}

fn apply_text_kv(doc: &mut Document, key: &[u8], val: &[u8]) {
    if eq_ci(key, b"title") {
        doc.meta.title = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"subtitle") {
        doc.meta.subtitle = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"author") {
        doc.meta.author = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"date") {
        doc.meta.date = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"header") {
        doc.meta.header = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"footer") {
        doc.meta.footer = doc.text.push_ascii_sanitized(val);
    } else if eq_ci(key, b"watermark") {
        doc.meta.watermark = doc.text.push_ascii_sanitized(val);
    }
}

fn finalize_meta(meta: &mut Meta, st: FmState) {
    meta.mode = st.mode;
    let is_deck = match st.mode {
        DocMode::Deck => true,
        _ => false,
    };
    let w = if st.has_page {
        st.page_w
    } else if is_deck {
        DECK_16X9_WIDTH_CPT
    } else {
        A4_WIDTH_CPT
    };
    let h = if st.has_page {
        st.page_h
    } else if is_deck {
        DECK_16X9_HEIGHT_CPT
    } else {
        A4_HEIGHT_CPT
    };
    let m = if st.has_margin {
        st.raw_margin_cpt
    } else if is_deck {
        4000
    } else {
        4800
    };
    let f = if st.has_font {
        st.raw_font_cpt
    } else if is_deck {
        1400
    } else {
        1000
    };
    meta.dims = PageDims::new(w, h, m, f);
    let mut theme = st.theme;
    if st.has_primary {
        theme.primary = st.primary;
    }
    if st.has_accent {
        theme.accent = st.accent;
    }
    if st.has_bg {
        theme.bg = st.bg;
    }
    if st.has_surface {
        theme.surface = st.surface;
    }
    if st.has_text {
        theme.text = st.text;
    }
    if st.has_muted {
        theme.muted = st.muted;
    }
    if st.has_border {
        theme.border = st.border;
    }
    meta.theme = theme;
}

/// Parses optional `---` ... `---` frontmatter and returns the byte offset where body starts.
pub fn parse_frontmatter(doc: &mut Document, input: &[u8], start_pos: usize) -> usize
{
    if start_pos >= input.len() {
        return start_pos;
    }
    let first = next_line(input, start_pos);
    if !eq_bytes(trim_slice(&input[first.start..first.end]), b"---") {
        return start_pos;
    }
    let has_close = has_closing_frontmatter(input, first.next);
    let mut st = FmState::new();
    let mut cur = first.next;
    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if has_close {
            if eq_bytes(t, b"---") {
                cur = ls.next;
                break;
            }
            if t.len() == 0 || t[0] == b'#' {
                cur = ls.next;
                continue;
            }
            let kv = split_key_val(t);
            if kv.found {
                let k = &t[kv.k_start..kv.k_end];
                let v = &t[kv.v_start..kv.v_end];
                apply_style_kv(&mut st, k, v);
                apply_text_kv(doc, k, v);
            }
            cur = ls.next;
        } else {
            if t.len() == 0 {
                cur = ls.next;
                break;
            }
            if starts_with(t, b"#") || is_fence_line(t) || eq_bytes(t, b"===") {
                break;
            }
            let kv = split_key_val(t);
            if !kv.found {
                break;
            }
            let k = &t[kv.k_start..kv.k_end];
            let v = &t[kv.v_start..kv.v_end];
            apply_style_kv(&mut st, k, v);
            apply_text_kv(doc, k, v);
            cur = ls.next;
        }
    }
    finalize_meta(&mut doc.meta, st);
    cur
}
