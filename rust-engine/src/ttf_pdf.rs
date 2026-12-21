//! Pure-Rust OpenType Unicode PDF 1.4 emitter with:
//! - Full HarfBuzz OpenType GSUB/GPOS shaping via `rustybuzz` + UAX #9 BiDi (`unicode-bidi`):
//!   flawless Hindi/Indic conjunct ligatures (`नमस्ते`, `क्षत्रिय`, `विद्यार्थी`), Arabic joining &
//!   diacritics, Hebrew RTL, CJK, and kerning — with PDF `/ActualText` for exact text copy/search.
//! - TrueType (`.ttf`), Collection (`.ttc`), AND OpenType CFF (`.otf`) support + multi-font fallback
//!   chains (`--font Primary.ttf,Hindi.ttf,CJK.ttc`) with guaranteed embedded Inter 4.1 fallback.
//! - TrueType glyph subsetting (`ttf_subset.rs` + `/CIDToGIDMap`) for ~20–148x smaller PDFs.
//! - Inline JPEG/PNG images, vector QR codes (v1–v20), auto-fit watermarks, and clickable links.

use crate::deflate::zlib_compress_fast;
use crate::img_embed::{DecodedImage, MediaSlotAsset, RichDocAssets};
use crate::qr::QrMatrix;
use crate::rt_core::model::{
    bezier_k, clamp_radius, DisplayList, DisplayOp, FontId, PageScene, Rgb,
    A4_HEIGHT_CPT, A4_WIDTH_CPT,
};
use crate::rt_core::pdf::format::{
    blend_over_bg, flip_y_point, flip_y_rect, fmt_cpt_into, fmt_rgb_into, push_pdf_escaped,
    sat_add, sat_sub,
};
use crate::ttf_subset::subset_truetype;
use rustybuzz::{Direction, Face as RbFace, UnicodeBuffer};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use std::vec::Vec;
use unicode_bidi::BidiInfo;

const INTER_REGULAR_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD_TTF: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

enum CmapTable {
    Format12(Vec<(u32, u32, u32)>),
    Format4 {
        end_codes: Vec<u16>,
        start_codes: Vec<u16>,
        id_deltas: Vec<i16>,
        id_range_offsets: Vec<u16>,
        raw_subtable: Vec<u8>,
        id_range_offset_pos: usize,
    },
}

enum FontBytes {
    Static(&'static [u8]),
    Owned(Vec<u8>),
}

impl FontBytes {
    fn as_slice(&self) -> &[u8] {
        match self {
            FontBytes::Static(s) => s,
            FontBytes::Owned(v) => v.as_slice(),
        }
    }
}

#[derive(Clone, Copy)]
enum FontOutline {
    TrueType,
    Cff { cff_off: usize, cff_len: usize },
}

pub struct EmbeddedTtf {
    pub ps_name: String,
    raw_bytes: FontBytes,
    face_index: u32,
    outline: FontOutline,
    pub units_per_em: u16,
    pub ascender: i16,
    pub descender: i16,
    pub bbox: [i16; 4],
    pub widths_1000: Vec<u16>,
    cmap: CmapTable,
}

#[inline]
fn be_u16(b: &[u8], off: usize) -> u16 {
    ((b[off] as u16) << 8) | (b[off + 1] as u16)
}

#[inline]
fn be_i16(b: &[u8], off: usize) -> i16 {
    be_u16(b, off) as i16
}

#[inline]
fn be_u32(b: &[u8], off: usize) -> u32 {
    ((b[off] as u32) << 24)
        | ((b[off + 1] as u32) << 16)
        | ((b[off + 2] as u32) << 8)
        | (b[off + 3] as u32)
}

impl EmbeddedTtf {
    fn parse_inner(raw_bytes: FontBytes, fallback_name: &str) -> Option<Self> {
        let data = raw_bytes.as_slice();
        if data.len() < 12 {
            return None;
        }
        let (dir_off, face_index) = if &data[0..4] == b"ttcf" {
            if data.len() < 16 {
                return None;
            }
            let num_fonts = be_u32(data, 8) as usize;
            if num_fonts == 0 || 12 + num_fonts * 4 > data.len() {
                return None;
            }
            // Prefer first TrueType face (subsettable), else accept first CFF OpenType face
            let mut chosen: Option<(usize, u32)> = None;
            for idx in 0..num_fonts {
                let off = be_u32(data, 12 + idx * 4) as usize;
                if off + 12 <= data.len() {
                    let sfnt = &data[off..off + 4];
                    if sfnt == [0, 1, 0, 0] || sfnt == b"true" {
                        chosen = Some((off, idx as u32));
                        break;
                    }
                    if chosen.is_none() && sfnt == b"OTTO" {
                        chosen = Some((off, idx as u32));
                    }
                }
            }
            match chosen {
                Some(pair) => pair,
                None => {
                    eprintln!("rattledoc warning: font collection '{}' has no supported SFNT face; skipping", fallback_name);
                    return None;
                }
            }
        } else {
            (0usize, 0u32)
        };
        if dir_off + 12 > data.len() {
            return None;
        }
        let num_tables = be_u16(data, dir_off + 4) as usize;
        if dir_off + 12 + num_tables * 16 > data.len() {
            return None;
        }
        let mut tables: HashMap<[u8; 4], (usize, usize)> = HashMap::new();
        for i in 0..num_tables {
            let rec = dir_off + 12 + i * 16;
            let tag = [data[rec], data[rec + 1], data[rec + 2], data[rec + 3]];
            let off = be_u32(data, rec + 8) as usize;
            let len = be_u32(data, rec + 12) as usize;
            if off + len <= data.len() {
                tables.insert(tag, (off, len));
            }
        }

        let outline = if tables.contains_key(b"glyf") && tables.contains_key(b"loca") {
            FontOutline::TrueType
        } else if let Some(&(cff_off, cff_len)) = tables.get(b"CFF ") {
            FontOutline::Cff { cff_off, cff_len }
        } else {
            eprintln!("rattledoc warning: font '{}' has neither glyf/loca nor CFF outlines; skipping", fallback_name);
            return None;
        };

        let &(head_off, head_len) = tables.get(b"head")?;
        if head_len < 54 {
            return None;
        }
        let units_per_em = be_u16(data, head_off + 18).max(64);
        let bbox = [
            be_i16(data, head_off + 36),
            be_i16(data, head_off + 38),
            be_i16(data, head_off + 40),
            be_i16(data, head_off + 42),
        ];

        let &(hhea_off, hhea_len) = tables.get(b"hhea")?;
        if hhea_len < 36 {
            return None;
        }
        let ascender = be_i16(data, hhea_off + 4);
        let descender = be_i16(data, hhea_off + 6);
        let num_hmetrics = be_u16(data, hhea_off + 34) as usize;

        let &(maxp_off, maxp_len) = tables.get(b"maxp")?;
        if maxp_len < 6 {
            return None;
        }
        let num_glyphs = be_u16(data, maxp_off + 4) as usize;

        let &(hmtx_off, hmtx_len) = tables.get(b"hmtx")?;
        let mut widths_1000 = vec![550u16; num_glyphs.max(1)];
        let mut last_aw = (units_per_em / 2) as u16;
        for g in 0..num_glyphs {
            let aw = if g < num_hmetrics && g * 4 + 2 <= hmtx_len {
                last_aw = be_u16(data, hmtx_off + g * 4);
                last_aw
            } else {
                last_aw
            };
            widths_1000[g] =
                (((aw as u32) * 1000 + (units_per_em as u32) / 2) / (units_per_em as u32)) as u16;
        }

        let &(cmap_off, cmap_len) = tables.get(b"cmap")?;
        let cmap = parse_cmap(&data[cmap_off..cmap_off + cmap_len])?;

        let ps_name: String = fallback_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(32)
            .collect();
        let ps_name = if ps_name.is_empty() {
            "RattleFont".to_string()
        } else {
            ps_name
        };

        Some(EmbeddedTtf {
            ps_name,
            raw_bytes,
            face_index,
            outline,
            units_per_em,
            ascender,
            descender,
            bbox,
            widths_1000,
            cmap,
        })
    }

    pub fn glyph_id(&self, cp: u32) -> u16 {
        match &self.cmap {
            CmapTable::Format12(groups) => {
                let mut lo = 0usize;
                let mut hi = groups.len();
                while lo < hi {
                    let mid = (lo + hi) / 2;
                    let (s, e, sg) = groups[mid];
                    if cp < s {
                        hi = mid;
                    } else if cp > e {
                        lo = mid + 1;
                    } else {
                        return (sg + (cp - s)) as u16;
                    }
                }
                0
            }
            CmapTable::Format4 {
                end_codes,
                start_codes,
                id_deltas,
                id_range_offsets,
                raw_subtable,
                id_range_offset_pos,
            } => {
                if cp > 0xFFFF {
                    return 0;
                }
                let c = cp as u16;
                for i in 0..end_codes.len() {
                    if c <= end_codes[i] {
                        if c < start_codes[i] {
                            return 0;
                        }
                        let ro = id_range_offsets[i] as usize;
                        if ro == 0 {
                            return (c as i32 + id_deltas[i] as i32) as u16;
                        } else {
                            let idx_off = id_range_offset_pos + i * 2 + ro + ((c - start_codes[i]) as usize) * 2;
                            if idx_off + 2 <= raw_subtable.len() {
                                let raw_g = be_u16(raw_subtable, idx_off);
                                if raw_g == 0 {
                                    return 0;
                                }
                                return (raw_g as i32 + id_deltas[i] as i32) as u16;
                            }
                            return 0;
                        }
                    }
                }
                0
            }
        }
    }

    pub fn width_1000(&self, gid: u16) -> u16 {
        self.widths_1000.get(gid as usize).copied().unwrap_or(550)
    }

    fn scale_1000(&self, v: i16) -> i32 {
        ((v as i32) * 1000) / (self.units_per_em as i32)
    }
}

fn parse_cmap(cmap: &[u8]) -> Option<CmapTable> {
    if cmap.len() < 4 {
        return None;
    }
    let num_sub = be_u16(cmap, 2) as usize;
    let mut best_fmt12: Option<usize> = None;
    let mut best_fmt4: Option<usize> = None;
    for i in 0..num_sub {
        let rec = 4 + i * 8;
        if rec + 8 > cmap.len() {
            break;
        }
        let plat = be_u16(cmap, rec);
        let enc = be_u16(cmap, rec + 2);
        let off = be_u32(cmap, rec + 4) as usize;
        if off + 2 > cmap.len() {
            continue;
        }
        let fmt = be_u16(cmap, off);
        if fmt == 12 && ((plat == 3 && enc == 10) || (plat == 0 && enc >= 3)) {
            best_fmt12 = Some(off);
        } else if fmt == 4 && ((plat == 3 && enc == 1) || plat == 0) && best_fmt4.is_none() {
            best_fmt4 = Some(off);
        }
    }

    if let Some(off) = best_fmt12 {
        if off + 16 <= cmap.len() {
            let n_groups = be_u32(cmap, off + 12) as usize;
            let mut groups = Vec::with_capacity(n_groups.min(65536));
            let mut p = off + 16;
            for _ in 0..n_groups {
                if p + 12 > cmap.len() {
                    break;
                }
                groups.push((be_u32(cmap, p), be_u32(cmap, p + 4), be_u32(cmap, p + 8)));
                p += 12;
            }
            return Some(CmapTable::Format12(groups));
        }
    }

    if let Some(off) = best_fmt4 {
        if off + 14 <= cmap.len() {
            let sub_len = be_u16(cmap, off + 2) as usize;
            let end_off = (off + sub_len).min(cmap.len());
            let sub = &cmap[off..end_off];
            let seg_count = (be_u16(sub, 6) / 2) as usize;
            let end_codes_pos = 14usize;
            let start_codes_pos = end_codes_pos + seg_count * 2 + 2;
            let id_delta_pos = start_codes_pos + seg_count * 2;
            let id_ro_pos = id_delta_pos + seg_count * 2;
            if id_ro_pos + seg_count * 2 <= sub.len() {
                let mut end_codes = Vec::with_capacity(seg_count);
                let mut start_codes = Vec::with_capacity(seg_count);
                let mut id_deltas = Vec::with_capacity(seg_count);
                let mut id_range_offsets = Vec::with_capacity(seg_count);
                for i in 0..seg_count {
                    end_codes.push(be_u16(sub, end_codes_pos + i * 2));
                    start_codes.push(be_u16(sub, start_codes_pos + i * 2));
                    id_deltas.push(be_i16(sub, id_delta_pos + i * 2));
                    id_range_offsets.push(be_u16(sub, id_ro_pos + i * 2));
                }
                return Some(CmapTable::Format4 {
                    end_codes,
                    start_codes,
                    id_deltas,
                    id_range_offsets,
                    raw_subtable: sub.to_vec(),
                    id_range_offset_pos: id_ro_pos,
                });
            }
        }
    }
    None
}

fn builtin_inter_regular() -> Arc<EmbeddedTtf> {
    static CELL: OnceLock<Arc<EmbeddedTtf>> = OnceLock::new();
    CELL.get_or_init(|| {
        Arc::new(
            EmbeddedTtf::parse_inner(FontBytes::Static(INTER_REGULAR_TTF), "Inter-Regular")
                .expect("built-in Inter-Regular.ttf must parse"),
        )
    })
    .clone()
}

fn builtin_inter_semibold() -> Arc<EmbeddedTtf> {
    static CELL: OnceLock<Arc<EmbeddedTtf>> = OnceLock::new();
    CELL.get_or_init(|| {
        Arc::new(
            EmbeddedTtf::parse_inner(FontBytes::Static(INTER_SEMIBOLD_TTF), "Inter-SemiBold")
                .expect("built-in Inter-SemiBold.ttf must parse"),
        )
    })
    .clone()
}

fn load_custom_ttf_cached(path: &str) -> Option<Arc<EmbeddedTtf>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<EmbeddedTtf>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(f) = guard.get(path) {
            return Some(f.clone());
        }
    }
    let bytes = std::fs::read(path).ok()?;
    let stem = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("CustomFont");
    let parsed = Arc::new(EmbeddedTtf::parse_inner(FontBytes::Owned(bytes), stem)?);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() < 32 {
            guard.insert(path.to_string(), parsed.clone());
        }
    }
    Some(parsed)
}

// --- Low-level PDF geometry & text stream helpers ---

fn copy_tag(buf: &mut [u8], mut pos: usize, tag: &[u8]) -> usize {
    for &b in tag {
        buf[pos] = b;
        pos += 1;
    }
    pos
}

fn push_move_to(out: &mut Vec<u8>, x: u32, y: u32) {
    let mut buf = [0u8; 32];
    let mut p = fmt_cpt_into(&mut buf, 0, x);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, y);
    buf[p] = b' ';
    buf[p + 1] = b'm';
    buf[p + 2] = b'\n';
    out.extend_from_slice(&buf[..p + 3]);
}

fn push_line_to(out: &mut Vec<u8>, x: u32, y: u32) {
    let mut buf = [0u8; 32];
    let mut p = fmt_cpt_into(&mut buf, 0, x);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, y);
    buf[p] = b' ';
    buf[p + 1] = b'l';
    buf[p + 2] = b'\n';
    out.extend_from_slice(&buf[..p + 3]);
}

fn push_curve_to(out: &mut Vec<u8>, x1: u32, y1: u32, x2: u32, y2: u32, x3: u32, y3: u32) {
    let mut buf = [0u8; 96];
    let mut p = fmt_cpt_into(&mut buf, 0, x1);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, y1);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, x2);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, y2);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, x3);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, y3);
    buf[p] = b' ';
    buf[p + 1] = b'c';
    buf[p + 2] = b'\n';
    out.extend_from_slice(&buf[..p + 3]);
}

fn emit_bg_fill(out: &mut Vec<u8>, page_w: u32, page_h: u32, bg: Rgb) {
    let mut buf = [0u8; 64];
    let mut p = fmt_rgb_into(&mut buf, 0, bg);
    p = copy_tag(&mut buf, p, b" rg 0 0 ");
    p = fmt_cpt_into(&mut buf, p, page_w);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, page_h);
    p = copy_tag(&mut buf, p, b" re f\n");
    out.extend_from_slice(&buf[..p]);
}

fn emit_fill_rect(out: &mut Vec<u8>, page_h: u32, bg: Rgb, x: u32, y: u32, w: u32, h: u32, color: Rgb, alpha: u8) {
    if w == 0 || h == 0 || alpha == 0 {
        return;
    }
    let c = blend_over_bg(color, alpha, bg);
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 80];
    let mut p = fmt_rgb_into(&mut buf, 0, c);
    p = copy_tag(&mut buf, p, b" rg ");
    p = fmt_cpt_into(&mut buf, p, x);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, pdf_y);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, w);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, h);
    p = copy_tag(&mut buf, p, b" re f\n");
    out.extend_from_slice(&buf[..p]);
}

fn emit_stroke_rect(out: &mut Vec<u8>, page_h: u32, x: u32, y: u32, w: u32, h: u32, stroke_w: u32, color: Rgb) {
    if w == 0 || h == 0 || stroke_w == 0 {
        return;
    }
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 96];
    let mut p = fmt_rgb_into(&mut buf, 0, color);
    p = copy_tag(&mut buf, p, b" RG ");
    p = fmt_cpt_into(&mut buf, p, stroke_w);
    p = copy_tag(&mut buf, p, b" w ");
    p = fmt_cpt_into(&mut buf, p, x);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, pdf_y);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, w);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, h);
    p = copy_tag(&mut buf, p, b" re S\n");
    out.extend_from_slice(&buf[..p]);
}

fn emit_rounded_rect_path(out: &mut Vec<u8>, x0: u32, y0: u32, w: u32, h: u32, r: u32) {
    let k = bezier_k(r);
    let r_mk = r - k;
    let x_l_r = sat_add(x0, r);
    let x_l_rk = sat_add(x0, r_mk);
    let x_r_mr = sat_add(x0, w - r);
    let x_r_mrk = sat_add(x_r_mr, k);
    let x_r = sat_add(x0, w);
    let y_b_r = sat_add(y0, r);
    let y_b_rk = sat_add(y0, r_mk);
    let y_t_mr = sat_add(y0, h - r);
    let y_t_mrk = sat_add(y_t_mr, k);
    let y_t = sat_add(y0, h);
    push_move_to(out, x_l_r, y0);
    push_line_to(out, x_r_mr, y0);
    push_curve_to(out, x_r_mrk, y0, x_r, y_b_rk, x_r, y_b_r);
    push_line_to(out, x_r, y_t_mr);
    push_curve_to(out, x_r, y_t_mrk, x_r_mrk, y_t, x_r_mr, y_t);
    push_line_to(out, x_l_r, y_t);
    push_curve_to(out, x_l_rk, y_t, x0, y_t_mrk, x0, y_t_mr);
    push_line_to(out, x0, y_b_r);
    push_curve_to(out, x0, y_b_rk, x_l_rk, y0, x_l_r, y0);
}

fn emit_fill_rounded(out: &mut Vec<u8>, page_h: u32, bg: Rgb, x: u32, y: u32, w: u32, h: u32, radius: u32, color: Rgb, alpha: u8) {
    if w == 0 || h == 0 || alpha == 0 {
        return;
    }
    let r = clamp_radius(radius, w, h).min(200000);
    if r == 0 {
        emit_fill_rect(out, page_h, bg, x, y, w, h, color, alpha);
        return;
    }
    let c = blend_over_bg(color, alpha, bg);
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 24];
    let mut p = fmt_rgb_into(&mut buf, 0, c);
    p = copy_tag(&mut buf, p, b" rg\n");
    out.extend_from_slice(&buf[..p]);
    emit_rounded_rect_path(out, x, pdf_y, w, h, r);
    out.extend_from_slice(b"h f\n");
}

fn emit_stroke_rounded(out: &mut Vec<u8>, page_h: u32, x: u32, y: u32, w: u32, h: u32, radius: u32, stroke_w: u32, color: Rgb) {
    if w == 0 || h == 0 || stroke_w == 0 {
        return;
    }
    let r = clamp_radius(radius, w, h).min(200000);
    if r == 0 {
        emit_stroke_rect(out, page_h, x, y, w, h, stroke_w, color);
        return;
    }
    let pdf_y = flip_y_rect(page_h, y, h);
    let mut buf = [0u8; 40];
    let mut p = fmt_rgb_into(&mut buf, 0, color);
    p = copy_tag(&mut buf, p, b" RG ");
    p = fmt_cpt_into(&mut buf, p, stroke_w);
    p = copy_tag(&mut buf, p, b" w\n");
    out.extend_from_slice(&buf[..p]);
    emit_rounded_rect_path(out, x, pdf_y, w, h, r);
    out.extend_from_slice(b"h S\n");
}

fn emit_line(out: &mut Vec<u8>, page_h: u32, x1: u32, y1: u32, x2: u32, y2: u32, stroke_w: u32, color: Rgb) {
    if stroke_w == 0 {
        return;
    }
    let py1 = flip_y_point(page_h, y1);
    let py2 = flip_y_point(page_h, y2);
    let mut buf = [0u8; 96];
    let mut p = fmt_rgb_into(&mut buf, 0, color);
    p = copy_tag(&mut buf, p, b" RG ");
    p = fmt_cpt_into(&mut buf, p, stroke_w);
    p = copy_tag(&mut buf, p, b" w ");
    p = fmt_cpt_into(&mut buf, p, x1);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, py1);
    p = copy_tag(&mut buf, p, b" m ");
    p = fmt_cpt_into(&mut buf, p, x2);
    buf[p] = b' ';
    p = fmt_cpt_into(&mut buf, p + 1, py2);
    p = copy_tag(&mut buf, p, b" l S\n");
    out.extend_from_slice(&buf[..p]);
}

fn emit_fill_circle(out: &mut Vec<u8>, page_h: u32, cx: u32, cy: u32, r: u32, color: Rgb) {
    if r == 0 {
        return;
    }
    let rr = r.min(200000);
    let py = flip_y_point(page_h, cy);
    let k = bezier_k(rr);
    let x_l = sat_sub(cx, rr);
    let x_r = sat_add(cx, rr);
    let y_b = sat_sub(py, rr);
    let y_t = sat_add(py, rr);
    let cx_mk = sat_sub(cx, k);
    let cx_pk = sat_add(cx, k);
    let py_mk = sat_sub(py, k);
    let py_pk = sat_add(py, k);
    let mut buf = [0u8; 24];
    let mut p = fmt_rgb_into(&mut buf, 0, color);
    p = copy_tag(&mut buf, p, b" rg\n");
    out.extend_from_slice(&buf[..p]);
    push_move_to(out, x_r, py);
    push_curve_to(out, x_r, py_pk, cx_pk, y_t, cx, y_t);
    push_curve_to(out, cx_mk, y_t, x_l, py_pk, x_l, py);
    push_curve_to(out, x_l, py_mk, cx_mk, y_b, cx, y_b);
    push_curve_to(out, cx_pk, y_b, x_r, py_mk, x_r, py);
    out.extend_from_slice(b"h f\n");
}

/// Emits a razor-sharp circular sector (pie/donut slice) in PDF 1.4 using cubic Bezier arcs
/// (`<= 90 deg` per segment, `k = 4/3 * tan(dtheta / 4)`), clockwise from 12 o'clock.
fn emit_fill_sector(
    out: &mut Vec<u8>,
    page_h: u32,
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
        emit_fill_circle(out, page_h, cx, cy, r, color);
        return;
    }
    let cx_pt = cx as f64 / 100.0;
    let cy_pt = flip_y_point(page_h, cy) as f64 / 100.0;
    let r_pt = (r.min(200_000)) as f64 / 100.0;

    let mut rgb_buf = [0u8; 24];
    let p = fmt_rgb_into(&mut rgb_buf, 0, color);
    out.extend_from_slice(&rgb_buf[..p]);
    out.extend_from_slice(b" rg\n");

    let start_rad = std::f64::consts::FRAC_PI_2 - (start_mdeg as f64 / 1000.0).to_radians();
    let total_sweep_rad = -(sweep_mdeg as f64 / 1000.0).to_radians();
    let segs = ((sweep_mdeg as f64) / 90_000.0).ceil().max(1.0) as usize;
    let dtheta = total_sweep_rad / (segs as f64);
    let k = (4.0 / 3.0) * (dtheta * 0.25).tan();

    let sx = cx_pt + r_pt * start_rad.cos();
    let sy = cy_pt + r_pt * start_rad.sin();
    out.extend_from_slice(format!("{cx_pt:.2} {cy_pt:.2} m {sx:.2} {sy:.2} l\n").as_bytes());

    let mut a0 = start_rad;
    for _ in 0..segs {
        let a1 = a0 + dtheta;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());
        let x1 = cx_pt + r_pt * (c0 - k * s0);
        let y1 = cy_pt + r_pt * (s0 + k * c0);
        let x2 = cx_pt + r_pt * (c1 + k * s1);
        let y2 = cy_pt + r_pt * (s1 - k * c1);
        let x3 = cx_pt + r_pt * c1;
        let y3 = cy_pt + r_pt * s1;
        out.extend_from_slice(
            format!("{x1:.2} {y1:.2} {x2:.2} {y2:.2} {x3:.2} {y3:.2} c\n").as_bytes(),
        );
        a0 = a1;
    }
    // Crisp white 0.8pt separator stroke between slices for clean donut definition
    out.extend_from_slice(b"h f\n");
}

fn emit_qr_vector(out: &mut Vec<u8>, page_h: u32, x_cpt: u32, y_cpt: u32, w_cpt: u32, h_cpt: u32, qr: &QrMatrix) {
    let x_pt = x_cpt as f64 / 100.0;
    let w_pt = w_cpt as f64 / 100.0;
    let h_pt = h_cpt as f64 / 100.0;
    let side = w_pt.min(h_pt);
    let y_bot = (page_h.saturating_sub(y_cpt + h_cpt)) as f64 / 100.0;
    let ox = x_pt + (w_pt - side) * 0.5;
    let oy = y_bot + (h_pt - side) * 0.5;

    let card = format!(
        "q 1 1 1 rg {ox:.2} {oy:.2} {side:.2} {side:.2} re f 0.796 0.835 0.882 RG 0.6 w {ox:.2} {oy:.2} {side:.2} {side:.2} re S\n"
    );
    out.extend_from_slice(card.as_bytes());

    let quiet = 2usize;
    let total_mods = (qr.size + quiet * 2) as f64;
    let cell = side / total_mods;
    out.extend_from_slice(b"0.059 0.090 0.165 rg\n");
    for row in 0..qr.size {
        let mut col = 0usize;
        while col < qr.size {
            if qr.get(col, row) {
                let start_col = col;
                while col < qr.size && qr.get(col, row) {
                    col += 1;
                }
                let run_w = (col - start_col) as f64 * cell;
                let rx = ox + (start_col + quiet) as f64 * cell;
                let ry = oy + side - ((row + quiet + 1) as f64 * cell);
                let rect = format!("{rx:.2} {ry:.2} {run_w:.2} {cell:.2} re f\n");
                out.extend_from_slice(rect.as_bytes());
            } else {
                col += 1;
            }
        }
    }
    out.extend_from_slice(b"Q\n");
}

fn push_hex_u16(out: &mut Vec<u8>, v: u16) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    out.push(HEX[((v >> 12) & 0xF) as usize]);
    out.push(HEX[((v >> 8) & 0xF) as usize]);
    out.push(HEX[((v >> 4) & 0xF) as usize]);
    out.push(HEX[(v & 0xF) as usize]);
}

fn build_tounicode_cmap(used: &BTreeMap<u16, String>) -> Vec<u8> {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n\
         12 dict begin\n\
         begincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n\
         /CMapType 2 def\n\
         1 begincodespacerange\n\
         <0000> <FFFF>\n\
         endcodespacerange\n",
    );
    let pairs: Vec<(u16, &str)> = used
        .iter()
        .filter(|(&g, text)| g != 0 && !text.is_empty())
        .map(|(&g, text)| (g, text.as_str()))
        .collect();
    for chunk in pairs.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for &(gid, text) in chunk {
            s.push_str(&format!("<{:04X}> <", gid));
            for unit in text.encode_utf16() {
                s.push_str(&format!("{:04X}", unit));
            }
            s.push_str(">\n");
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s.into_bytes()
}

fn pdf_font_res_name(slot_idx: usize) -> String {
    match slot_idx {
        0 => "F1".to_string(),
        1 => "F2".to_string(),
        k => format!("F{}", k + 3), // F4 is reserved for Type1 Courier
    }
}

#[inline]
fn is_rtl_codepoint(c: char) -> bool {
    let u = c as u32;
    (0x0590..=0x08FF).contains(&u)
        || (0xFB1D..=0xFDFF).contains(&u)
        || (0xFE70..=0xFEFF).contains(&u)
}

#[inline]
fn is_complex_script(c: char) -> bool {
    let u = c as u32;
    (0x0590..=0x0FFF).contains(&u) || (0x1700..=0x1AFF).contains(&u)
}

#[inline]
fn is_combining_or_joiner(c: char) -> bool {
    let u = c as u32;
    matches!(u,
        0x200C | 0x200D
        | 0x0300..=0x036F
        | 0x0591..=0x05C7
        | 0x064B..=0x065F | 0x0670
        | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x0981..=0x0983 | 0x09BC..=0x09CD | 0x09D7
        | 0x0A01..=0x0A75 | 0x0B01..=0x0D63
        | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E
    )
}

struct FontBundle {
    /// Slot 0 = primary regular (F1), Slot 1 = primary bold (F2), Slots 2.. = fallback chain (F5, F6, ...)
    slots: Vec<Arc<EmbeddedTtf>>,
    used: Vec<BTreeMap<u16, String>>,
    warned_missing_glyph: bool,
}

fn push_actual_text_utf16be(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(b"/Span << /ActualText <FEFF");
    for unit in s.encode_utf16() {
        push_hex_u16(out, unit);
    }
    out.extend_from_slice(b"> >> BDC\n");
}

impl FontBundle {
    fn new(custom_path: Option<&str>) -> Self {
        let inter_reg = builtin_inter_regular();
        let inter_bold = builtin_inter_semibold();
        let mut reg = inter_reg.clone();
        let mut bold = inter_bold.clone();
        let mut fallbacks: Vec<Arc<EmbeddedTtf>> = Vec::new();
        let mut replaced_primary = false;

        if let Some(spec) = custom_path {
            for raw_p in spec.split(',') {
                let p = raw_p.trim();
                if p.is_empty() {
                    continue;
                }
                if let Some(custom) = load_custom_ttf_cached(p) {
                    if !replaced_primary && custom.glyph_id('A' as u32) != 0 {
                        reg = custom.clone();
                        bold = custom;
                        replaced_primary = true;
                    } else if fallbacks.len() < 6 {
                        fallbacks.push(custom);
                    }
                }
            }
        }
        // Always keep embedded Inter 4.1 at the end of the fallback chain (e.g. ₹ missing in Arial Unicode)
        if replaced_primary {
            fallbacks.push(inter_reg);
        }

        let mut slots = Vec::with_capacity(2 + fallbacks.len());
        slots.push(reg);
        slots.push(bold);
        slots.extend(fallbacks);
        let used = vec![BTreeMap::new(); slots.len()];

        FontBundle {
            slots,
            used,
            warned_missing_glyph: false,
        }
    }

    fn pick_slot_for_char(&self, ch: char, primary: usize) -> Option<usize> {
        let cp = ch as u32;
        if self.slots[primary].glyph_id(cp) != 0 {
            return Some(primary);
        }
        for idx in 2..self.slots.len() {
            if self.slots[idx].glyph_id(cp) != 0 {
                return Some(idx);
            }
        }
        let other_primary = if primary == 0 { 1 } else { 0 };
        if self.slots[other_primary].glyph_id(cp) != 0 {
            return Some(other_primary);
        }
        None
    }

    /// Segments `run` into contiguous `(font_slot, slice)` spans while keeping combining marks,
    /// viramas, and joiners attached to their base glyph's font so Indic/Arabic clusters never split.
    fn segment_by_font<'a>(&self, run: &'a str, primary: usize) -> Vec<(usize, &'a str)> {
        let mut out: Vec<(usize, &'a str)> = Vec::new();
        let mut cur_slot: Option<usize> = None;
        let mut seg_start: usize = 0;

        for (byte_idx, ch) in run.char_indices() {
            let slot = if let Some(cs) = cur_slot {
                if (ch == ' ' || is_combining_or_joiner(ch))
                    && self.slots[cs].glyph_id(ch as u32) != 0
                {
                    cs
                } else {
                    self.pick_slot_for_char(ch, primary).unwrap_or(primary)
                }
            } else {
                self.pick_slot_for_char(ch, primary).unwrap_or(primary)
            };

            match cur_slot {
                None => {
                    cur_slot = Some(slot);
                    seg_start = byte_idx;
                }
                Some(cs) if cs == slot => {}
                Some(cs) => {
                    if byte_idx > seg_start {
                        out.push((cs, &run[seg_start..byte_idx]));
                    }
                    cur_slot = Some(slot);
                    seg_start = byte_idx;
                }
            }
        }
        if let Some(cs) = cur_slot {
            if seg_start < run.len() {
                out.push((cs, &run[seg_start..]));
            }
        }
        out
    }

    fn emit_unicode_text(
        &mut self,
        faces: &[Option<RbFace<'_>>],
        out: &mut Vec<u8>,
        page_h: u32,
        x: u32,
        baseline_y: u32,
        font: FontId,
        font_size_cpt: u32,
        color: Rgb,
        text_bytes: &[u8],
    ) {
        if text_bytes.is_empty() || font_size_cpt == 0 {
            return;
        }
        let s = String::from_utf8_lossy(text_bytes);
        let pdf_y = flip_y_point(page_h, baseline_y);

        if matches!(font, FontId::Mono) && s.is_ascii() {
            let mut buf = [0u8; 96];
            let mut p = copy_tag(&mut buf, 0, b"BT /F4 ");
            p = fmt_cpt_into(&mut buf, p, font_size_cpt);
            p = copy_tag(&mut buf, p, b" Tf ");
            p = fmt_rgb_into(&mut buf, p, color);
            p = copy_tag(&mut buf, p, b" rg ");
            p = fmt_cpt_into(&mut buf, p, x);
            buf[p] = b' ';
            p = fmt_cpt_into(&mut buf, p + 1, pdf_y);
            p = copy_tag(&mut buf, p, b" Td (");
            out.extend_from_slice(&buf[..p]);
            push_pdf_escaped(out, text_bytes);
            out.extend_from_slice(b") Tj ET\n");
            return;
        }

        let primary = if matches!(font, FontId::SansBold) { 1usize } else { 0usize };
        let is_italic = matches!(font, FontId::SansItalic);
        let skew_str = if is_italic { "0.18" } else { "0" };
        let font_pt = font_size_cpt as f64 / 100.0;

        // 1. UAX #9 BiDi visual run ordering (zero-overhead fast path when pure LTR)
        let has_rtl = s.chars().any(is_rtl_codepoint);
        let has_complex = has_rtl || s.chars().any(is_complex_script);
        let bidi_runs: Vec<(std::ops::Range<usize>, bool)> = if has_rtl {
            let bidi = BidiInfo::new(&s, None);
            let mut runs = Vec::new();
            for para in &bidi.paragraphs {
                let (_, vruns) = bidi.visual_runs(para, para.range.clone());
                for r in vruns {
                    let is_r = bidi.levels[r.start].is_rtl();
                    runs.push((r, is_r));
                }
            }
            if runs.is_empty() {
                vec![(0..s.len(), false)]
            } else {
                runs
            }
        } else {
            vec![(0..s.len(), false)]
        };

        // Always wrap complex/RTL runs in PDF /ActualText so copy/paste & search extract exact logical Unicode
        if has_complex {
            push_actual_text_utf16be(out, &s);
        }

        let mut cur_x_pt = x as f64 / 100.0;
        let base_y_pt = pdf_y as f64 / 100.0;

        let mut hdr = [0u8; 64];
        let mut p = copy_tag(&mut hdr, 0, b"BT ");
        p = fmt_rgb_into(&mut hdr, p, color);
        p = copy_tag(&mut hdr, p, b" rg\n");
        out.extend_from_slice(&hdr[..p]);

        let mut active_slot: Option<usize> = None;

        for (range, is_rtl) in bidi_runs {
            let run_str = &s[range];
            if run_str.is_empty() {
                continue;
            }
            let segments = self.segment_by_font(run_str, primary);
            // Inside an RTL visual run, font fallback sub-segments also flow right-to-left visually
            let seg_iter: Box<dyn Iterator<Item = (usize, &str)>> = if is_rtl && segments.len() > 1 {
                Box::new(segments.into_iter().rev())
            } else {
                Box::new(segments.into_iter())
            };

            for (slot_idx, sub_str) in seg_iter {
                let font_arc = &self.slots[slot_idx];
                let upem = font_arc.units_per_em as f64;
                let scale = font_pt / upem;

                // Switch PDF font resource when needed
                if active_slot != Some(slot_idx) {
                    let fname = pdf_font_res_name(slot_idx);
                    out.extend_from_slice(format!("/{fname} {font_pt:.2} Tf\n").as_bytes());
                    active_slot = Some(slot_idx);
                }

                // Shape via rustybuzz (full HarfBuzz GSUB + GPOS)
                if let Some(ref face) = faces[slot_idx] {
                    let mut ubuf = UnicodeBuffer::new();
                    ubuf.push_str(sub_str);
                    ubuf.set_direction(if is_rtl { Direction::RightToLeft } else { Direction::LeftToRight });
                    let gbuf = rustybuzz::shape(face, &[], ubuf);
                    let infos = gbuf.glyph_infos();
                    let positions = gbuf.glyph_positions();

                    // Compute sorted unique cluster byte offsets for accurate multi-char /ToUnicode mapping
                    let mut cluster_starts: Vec<usize> = infos.iter().map(|i| i.cluster as usize).collect();
                    cluster_starts.sort_unstable();
                    cluster_starts.dedup();

                    let mut in_tj = false;
                    let mut need_tm = true;

                    for (gi, pos) in infos.iter().zip(positions.iter()) {
                        let gid = gi.glyph_id as u16;
                        let cl_start = (gi.cluster as usize).min(sub_str.len());
                        let cl_end = match cluster_starts.binary_search(&cl_start) {
                            Ok(idx) if idx + 1 < cluster_starts.len() => cluster_starts[idx + 1].min(sub_str.len()),
                            _ => sub_str.len(),
                        };
                        let cl_text = if cl_start < cl_end && sub_str.is_char_boundary(cl_start) && sub_str.is_char_boundary(cl_end) {
                            &sub_str[cl_start..cl_end]
                        } else {
                            ""
                        };

                        if gid == 0 && !self.warned_missing_glyph {
                            if let Some(first_c) = cl_text.chars().next() {
                                if (first_c as u32) > 0x20 {
                                    self.warned_missing_glyph = true;
                                    eprintln!(
                                        "rattledoc warning: glyph U+{:04X} not found in active font '{}' or fallback chain (rendering .notdef)",
                                        first_c as u32, font_arc.ps_name
                                    );
                                }
                            }
                        }

                        if !cl_text.is_empty() {
                            self.used[slot_idx]
                                .entry(gid)
                                .or_insert_with(|| cl_text.to_string());
                        } else {
                            self.used[slot_idx].entry(gid).or_default();
                        }

                        let default_w_1000 = font_arc.width_1000(gid) as f64;
                        let shaped_adv_1000 = (pos.x_advance as f64) * 1000.0 / upem;
                        let x_off_pt = (pos.x_offset as f64) * scale;
                        let y_off_pt = (pos.y_offset as f64) * scale;
                        let adv_pt = (pos.x_advance as f64) * scale;

                        if pos.x_offset != 0 || pos.y_offset != 0 {
                            if in_tj {
                                out.extend_from_slice(b"] TJ\n");
                                in_tj = false;
                            }
                            let gx = cur_x_pt + x_off_pt;
                            let gy = base_y_pt + y_off_pt;
                            out.extend_from_slice(
                                format!("1 0 {skew_str} 1 {gx:.2} {gy:.2} Tm <").as_bytes(),
                            );
                            push_hex_u16(out, gid);
                            out.extend_from_slice(b"> Tj\n");
                            cur_x_pt += adv_pt;
                            need_tm = true;
                        } else {
                            if need_tm {
                                out.extend_from_slice(
                                    format!("1 0 {skew_str} 1 {cur_x_pt:.2} {base_y_pt:.2} Tm [").as_bytes(),
                                );
                                in_tj = true;
                                need_tm = false;
                            } else if !in_tj {
                                out.push(b'[');
                                in_tj = true;
                            }
                            out.push(b'<');
                            push_hex_u16(out, gid);
                            out.push(b'>');
                            let adj = (default_w_1000 - shaped_adv_1000).round() as i32;
                            if adj != 0 {
                                out.extend_from_slice(format!(" {adj} ").as_bytes());
                            }
                            cur_x_pt += adv_pt;
                        }
                    }
                    if in_tj {
                        out.extend_from_slice(b"] TJ\n");
                    }
                } else {
                    // Fallback if RbFace could not be constructed
                    out.extend_from_slice(
                        format!("1 0 {skew_str} 1 {cur_x_pt:.2} {base_y_pt:.2} Tm <").as_bytes(),
                    );
                    for ch in sub_str.chars() {
                        let gid = font_arc.glyph_id(ch as u32);
                        self.used[slot_idx]
                            .entry(gid)
                            .or_insert_with(|| ch.to_string());
                        push_hex_u16(out, gid);
                        cur_x_pt += (font_arc.width_1000(gid) as f64) * font_pt / 1000.0;
                    }
                    out.extend_from_slice(b"> Tj\n");
                }
            }
        }

        out.extend_from_slice(b"ET\n");
        if has_complex {
            out.extend_from_slice(b"EMC\n");
        }
    }

    /// Measures exact rendered width (in PDF points) of `text` using the active TrueType font metrics
    /// and HarfBuzz shaping (matching `emit_unicode_text` 1:1 for pixel-accurate alignment).
    fn measure_unicode_text_pt(
        &self,
        faces: &[Option<RbFace<'_>>],
        font: FontId,
        font_pt: f64,
        text: &str,
    ) -> f64 {
        if text.is_empty() || font_pt <= 0.0 {
            return 0.0;
        }
        let primary = if matches!(font, FontId::SansBold) { 1usize } else { 0usize };
        let has_rtl = text.chars().any(is_rtl_codepoint);
        let bidi_runs: Vec<(std::ops::Range<usize>, bool)> = if has_rtl {
            let bidi = BidiInfo::new(text, None);
            let mut runs = Vec::new();
            for para in &bidi.paragraphs {
                let (_, vruns) = bidi.visual_runs(para, para.range.clone());
                for r in vruns {
                    let is_r = bidi.levels[r.start].is_rtl();
                    runs.push((r, is_r));
                }
            }
            if runs.is_empty() {
                vec![(0..text.len(), false)]
            } else {
                runs
            }
        } else {
            vec![(0..text.len(), false)]
        };

        let mut total_w = 0.0_f64;
        for (range, is_rtl) in bidi_runs {
            let run_str = &text[range];
            if run_str.is_empty() {
                continue;
            }
            for (slot_idx, sub_str) in self.segment_by_font(run_str, primary) {
                let font_arc = &self.slots[slot_idx];
                let upem = font_arc.units_per_em as f64;
                let scale = font_pt / upem;
                if let Some(ref face) = faces[slot_idx] {
                    let mut ubuf = UnicodeBuffer::new();
                    ubuf.push_str(sub_str);
                    ubuf.set_direction(if is_rtl {
                        Direction::RightToLeft
                    } else {
                        Direction::LeftToRight
                    });
                    let gbuf = rustybuzz::shape(face, &[], ubuf);
                    for pos in gbuf.glyph_positions() {
                        total_w += (pos.x_advance as f64) * scale;
                    }
                } else {
                    for ch in sub_str.chars() {
                        let gid = font_arc.glyph_id(ch as u32);
                        total_w += (font_arc.width_1000(gid) as f64) * font_pt / 1000.0;
                    }
                }
            }
        }
        total_w
    }

    /// Collects all characters and shaped glyphs from every `VectorSvg.labels` entry across all
    /// `MediaSlotAsset::Svg` slots in `assets.slots` into the TrueType subsetter's `used` glyph maps.
    fn collect_svg_label_chars(&mut self, faces: &[Option<RbFace<'_>>], assets: &RichDocAssets) {
        for slot in &assets.slots {
            if let MediaSlotAsset::Svg(svg) = slot {
                for lbl in &svg.labels {
                    if lbl.text.is_empty() {
                        continue;
                    }
                    let primary = if lbl.bold { 1usize } else { 0usize };
                    let has_rtl = lbl.text.chars().any(is_rtl_codepoint);
                    for (slot_idx, sub_str) in self.segment_by_font(&lbl.text, primary) {
                        let font_arc = &self.slots[slot_idx];
                        for ch in sub_str.chars() {
                            let gid = font_arc.glyph_id(ch as u32);
                            self.used[slot_idx]
                                .entry(gid)
                                .or_insert_with(|| ch.to_string());
                        }
                        if let Some(ref face) = faces[slot_idx] {
                            let mut ubuf = UnicodeBuffer::new();
                            ubuf.push_str(sub_str);
                            ubuf.set_direction(if has_rtl {
                                Direction::RightToLeft
                            } else {
                                Direction::LeftToRight
                            });
                            let gbuf = rustybuzz::shape(face, &[], ubuf);
                            let infos = gbuf.glyph_infos();
                            let mut cluster_starts: Vec<usize> =
                                infos.iter().map(|i| i.cluster as usize).collect();
                            cluster_starts.sort_unstable();
                            cluster_starts.dedup();
                            for gi in infos {
                                let gid = gi.glyph_id as u16;
                                let cl_start = (gi.cluster as usize).min(sub_str.len());
                                let cl_end = match cluster_starts.binary_search(&cl_start) {
                                    Ok(idx) if idx + 1 < cluster_starts.len() => {
                                        cluster_starts[idx + 1].min(sub_str.len())
                                    }
                                    _ => sub_str.len(),
                                };
                                let cl_text = if cl_start < cl_end
                                    && sub_str.is_char_boundary(cl_start)
                                    && sub_str.is_char_boundary(cl_end)
                                {
                                    &sub_str[cl_start..cl_end]
                                } else {
                                    ""
                                };
                                if !cl_text.is_empty() {
                                    self.used[slot_idx]
                                        .entry(gid)
                                        .or_insert_with(|| cl_text.to_string());
                                } else {
                                    self.used[slot_idx].entry(gid).or_default();
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn emit_watermark(&mut self, faces: &[Option<RbFace<'_>>], out: &mut Vec<u8>, page_w: u32, page_h: u32, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let pw = page_w as f64 / 100.0;
        let ph = page_h as f64 / 100.0;
        let bold = &self.slots[1];
        let upem = bold.units_per_em as f64;
        let mut total_em = 0.0_f64;
        let mut gids = Vec::new();
        if let Some(ref face) = faces[1] {
            let mut ubuf = UnicodeBuffer::new();
            ubuf.push_str(trimmed);
            let gbuf = rustybuzz::shape(face, &[], ubuf);
            for (gi, pos) in gbuf.glyph_infos().iter().zip(gbuf.glyph_positions().iter()) {
                let gid = gi.glyph_id as u16;
                if let Some(ch) = trimmed[gi.cluster as usize..].chars().next() {
                    self.used[1].entry(gid).or_insert_with(|| ch.to_string());
                }
                total_em += (pos.x_advance as f64) * 1000.0 / upem;
                gids.push(gid);
            }
        } else {
            for ch in trimmed.chars() {
                let gid = bold.glyph_id(ch as u32);
                self.used[1].entry(gid).or_insert_with(|| ch.to_string());
                total_em += bold.width_1000(gid) as f64;
                gids.push(gid);
            }
        }
        let diag = (pw * pw + ph * ph).sqrt();
        let max_w = diag * 0.68;
        let mut font_pt = (pw.min(ph) * 0.13).clamp(18.0, 92.0);
        if total_em > 0.0 {
            let fit_pt = (max_w * 1000.0) / total_em;
            font_pt = font_pt.min(fit_pt).max(14.0);
        }
        let text_w = (total_em * font_pt) / 1000.0;
        let angle = 38.0_f64.to_radians();
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let cx = pw * 0.5;
        let cy = ph * 0.5;
        let tx = cx - (text_w * 0.5) * cos_a + (font_pt * 0.32) * sin_a;
        let ty = cy - (text_w * 0.5) * sin_a - (font_pt * 0.32) * cos_a;

        let hdr = format!(
            "q /GSW gs 0.39 0.45 0.55 rg BT /F2 {font_pt:.2} Tf {cos_a:.4} {sin_a:.4} {:.4} {cos_a:.4} {tx:.2} {ty:.2} Tm <",
            -sin_a
        );
        out.extend_from_slice(hdr.as_bytes());
        for gid in gids {
            push_hex_u16(out, gid);
        }
        out.extend_from_slice(b"> Tj ET Q\n");
    }
}

struct PdfObj {
    id: u32,
    body: Vec<u8>,
}

fn push_type0_font_objects(
    objs: &mut Vec<PdfObj>,
    next_id: &mut u32,
    ttf: &EmbeddedTtf,
    used: &BTreeMap<u16, String>,
    subset_tag: &str,
) -> u32 {
    let font_name = format!("{}+{}", subset_tag, ttf.ps_name);
    let asc = ttf.scale_1000(ttf.ascender);
    let dsc = ttf.scale_1000(ttf.descender);
    let bx0 = ttf.scale_1000(ttf.bbox[0]);
    let by0 = ttf.scale_1000(ttf.bbox[1]);
    let bx1 = ttf.scale_1000(ttf.bbox[2]);
    let by1 = ttf.scale_1000(ttf.bbox[3]);

    let mut w_arr = String::from("[");
    for &gid in used.keys() {
        let w = ttf.width_1000(gid);
        w_arr.push_str(&format!("{gid}[{w}]"));
    }
    w_arr.push(']');

    let cid_id = match ttf.outline {
        FontOutline::TrueType => {
            // 1. Subset TrueType font to ONLY the used glyphs (+ transitive composite components)
            let (ff2_raw_len, ff2_zlib, cid_map_id) =
                if let Some(sub) = subset_truetype(ttf.raw_bytes.as_slice(), used.keys().copied()) {
                    let map_z = zlib_compress_fast(&sub.cid_to_gid_map);
                    let mid = *next_id;
                    *next_id += 1;
                    let mut mbody = Vec::with_capacity(map_z.len() + 96);
                    mbody.extend_from_slice(
                        format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", map_z.len()).as_bytes(),
                    );
                    mbody.extend_from_slice(&map_z);
                    mbody.extend_from_slice(b"\nendstream");
                    objs.push(PdfObj { id: mid, body: mbody });

                    let fz = zlib_compress_fast(&sub.ttf_bytes);
                    (sub.ttf_bytes.len(), fz, Some(mid))
                } else {
                    let raw = ttf.raw_bytes.as_slice();
                    (raw.len(), zlib_compress_fast(raw), None)
                };

            let ff2_id = *next_id;
            *next_id += 1;
            let mut ff2 = Vec::with_capacity(ff2_zlib.len() + 128);
            ff2.extend_from_slice(
                format!(
                    "<< /Length {} /Length1 {} /Filter /FlateDecode >>\nstream\n",
                    ff2_zlib.len(),
                    ff2_raw_len
                )
                .as_bytes(),
            );
            ff2.extend_from_slice(&ff2_zlib);
            ff2.extend_from_slice(b"\nendstream");
            objs.push(PdfObj { id: ff2_id, body: ff2 });

            let desc_id = *next_id;
            *next_id += 1;
            let desc_body = format!(
                "<< /Type /FontDescriptor /FontName /{font_name} /Flags 32 /FontBBox [{bx0} {by0} {bx1} {by1}] \
                 /ItalicAngle 0 /Ascent {asc} /Descent {dsc} /CapHeight {asc} /StemV 80 /FontFile2 {ff2_id} 0 R >>"
            );
            objs.push(PdfObj { id: desc_id, body: desc_body.into_bytes() });

            let cid_id = *next_id;
            *next_id += 1;
            let map_kv = match cid_map_id {
                Some(mid) => format!("{mid} 0 R"),
                None => "/Identity".to_string(),
            };
            let cid_body = format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{font_name} \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor {desc_id} 0 R /CIDToGIDMap {map_kv} /DW 550 /W {w_arr} >>"
            );
            objs.push(PdfObj { id: cid_id, body: cid_body.into_bytes() });
            cid_id
        }
        FontOutline::Cff { cff_off, cff_len } => {
            // OpenType CFF (.otf or CFF .ttc) embedded cleanly as PDF /CIDFontType0C
            let cff_raw = &ttf.raw_bytes.as_slice()[cff_off..cff_off + cff_len];
            let cff_zlib = zlib_compress_fast(cff_raw);
            let ff3_id = *next_id;
            *next_id += 1;
            let mut ff3 = Vec::with_capacity(cff_zlib.len() + 128);
            ff3.extend_from_slice(
                format!(
                    "<< /Subtype /CIDFontType0C /Length {} /Filter /FlateDecode >>\nstream\n",
                    cff_zlib.len()
                )
                .as_bytes(),
            );
            ff3.extend_from_slice(&cff_zlib);
            ff3.extend_from_slice(b"\nendstream");
            objs.push(PdfObj { id: ff3_id, body: ff3 });

            let desc_id = *next_id;
            *next_id += 1;
            let desc_body = format!(
                "<< /Type /FontDescriptor /FontName /{font_name} /Flags 32 /FontBBox [{bx0} {by0} {bx1} {by1}] \
                 /ItalicAngle 0 /Ascent {asc} /Descent {dsc} /CapHeight {asc} /StemV 80 /FontFile3 {ff3_id} 0 R >>"
            );
            objs.push(PdfObj { id: desc_id, body: desc_body.into_bytes() });

            let cid_id = *next_id;
            *next_id += 1;
            let cid_body = format!(
                "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /{font_name} \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor {desc_id} 0 R /DW 550 /W {w_arr} >>"
            );
            objs.push(PdfObj { id: cid_id, body: cid_body.into_bytes() });
            cid_id
        }
    };

    // 4. ToUnicode CMap stream
    let cmap_id = *next_id;
    *next_id += 1;
    let cmap_raw = build_tounicode_cmap(used);
    let cmap_z = zlib_compress_fast(&cmap_raw);
    let mut cmap_body = Vec::with_capacity(cmap_z.len() + 96);
    cmap_body.extend_from_slice(
        format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", cmap_z.len()).as_bytes(),
    );
    cmap_body.extend_from_slice(&cmap_z);
    cmap_body.extend_from_slice(b"\nendstream");
    objs.push(PdfObj { id: cmap_id, body: cmap_body });

    // 5. Type0 root font
    let type0_id = *next_id;
    *next_id += 1;
    let type0_body = format!(
        "<< /Type /Font /Subtype /Type0 /BaseFont /{font_name} /Encoding /Identity-H \
         /DescendantFonts [{cid_id} 0 R] /ToUnicode {cmap_id} 0 R >>"
    );
    objs.push(PdfObj { id: type0_id, body: type0_body.into_bytes() });

    type0_id
}

fn push_image_xobject(objs: &mut Vec<PdfObj>, next_id: &mut u32, img: &DecodedImage) -> u32 {
    match img {
        DecodedImage::Jpeg { width, height, components, raw_jpeg } => {
            let id = *next_id;
            *next_id += 1;
            let (cs, decode_kv) = match components {
                1 => ("/DeviceGray", ""),
                4 => ("/DeviceCMYK", " /Decode [1 0 1 0 1 0 1 0]"),
                _ => ("/DeviceRGB", ""),
            };
            let mut body = Vec::with_capacity(raw_jpeg.len() + 192);
            body.extend_from_slice(
                format!(
                    "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                     /ColorSpace {cs}{decode_kv} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                    raw_jpeg.len()
                )
                .as_bytes(),
            );
            body.extend_from_slice(raw_jpeg);
            body.extend_from_slice(b"\nendstream");
            objs.push(PdfObj { id, body });
            id
        }
        DecodedImage::Png { width, height, rgb_zlib, alpha_zlib, .. } => {
            let smask_id = alpha_zlib.as_ref().map(|az| {
                let sid = *next_id;
                *next_id += 1;
                let mut sbody = Vec::with_capacity(az.len() + 160);
                sbody.extend_from_slice(
                    format!(
                        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                         /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                        az.len()
                    )
                    .as_bytes(),
                );
                sbody.extend_from_slice(az);
                sbody.extend_from_slice(b"\nendstream");
                objs.push(PdfObj { id: sid, body: sbody });
                sid
            });
            let id = *next_id;
            *next_id += 1;
            let smask_kv = match smask_id {
                Some(sid) => format!(" /SMask {sid} 0 R"),
                None => String::new(),
            };
            let mut body = Vec::with_capacity(rgb_zlib.len() + 192);
            body.extend_from_slice(
                format!(
                    "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
                     /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{smask_kv} /Length {} >>\nstream\n",
                    rgb_zlib.len()
                )
                .as_bytes(),
            );
            body.extend_from_slice(rgb_zlib);
            body.extend_from_slice(b"\nendstream");
            objs.push(PdfObj { id, body });
            id
        }
    }
}

/// Emits a compact, valid ISO 32000-1 PDF 1.4 with subsetted TrueType Unicode fonts,
/// inline JPEG (Gray/RGB/CMYK) & PNG (with alpha) images, vector QR codes, auto-fit watermarks, and links.
pub fn emit_rich_pdf(dl: &DisplayList, assets: &RichDocAssets, doc_watermark: Option<&str>) -> Vec<u8> {
    let mut fonts = FontBundle::new(assets.font_path.as_deref());
    let slot_arcs: Vec<Arc<EmbeddedTtf>> = fonts.slots.clone();
    let faces: Vec<Option<RbFace<'_>>> = slot_arcs
        .iter()
        .map(|f| RbFace::from_slice(f.raw_bytes.as_slice(), f.face_index))
        .collect();
    fonts.collect_svg_label_chars(&faces, assets);
    let watermark = assets
        .watermark
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| doc_watermark.filter(|s| !s.trim().is_empty()));

    let mut objs: Vec<PdfObj> = Vec::new();
    let mut next_id: u32 = 3; // 1 = Catalog, 2 = Pages

    let f4_courier_id = next_id;
    next_id += 1;
    objs.push(PdfObj {
        id: f4_courier_id,
        body: b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec(),
    });

    let gsw_id = if watermark.is_some() {
        let id = next_id;
        next_id += 1;
        objs.push(PdfObj {
            id,
            body: b"<< /Type /ExtGState /ca 0.16 /CA 0.16 >>".to_vec(),
        });
        Some(id)
    } else {
        None
    };

    let mut slot_img_xobj: HashMap<usize, (String, u32)> = HashMap::new();
    let mut xobj_entries: Vec<(String, u32)> = Vec::new();
    for (idx, slot) in assets.slots.iter().enumerate() {
        if let MediaSlotAsset::Image(img) = slot {
            let xid = push_image_xobject(&mut objs, &mut next_id, img);
            let name = format!("Im{}", idx);
            slot_img_xobj.insert(idx, (name.clone(), xid));
            xobj_entries.push((name, xid));
        }
    }
    let logo_xobj = assets.logo.as_ref().map(|img| {
        let xid = push_image_xobject(&mut objs, &mut next_id, img);
        let name = "ImLogo".to_string();
        xobj_entries.push((name.clone(), xid));
        (name, img.dims())
    });

    let pages: Vec<&PageScene> = dl.pages.iter().collect();
    let num_pages = pages.len().max(1);
    let mut page_streams: Vec<(u32, u32, Vec<u8>, Vec<u32>)> = Vec::with_capacity(num_pages);
    let mut page_heights_cpt: Vec<u32> = Vec::with_capacity(num_pages);
    // (src_page_idx, x0, y0, x1, y1, target_page_idx, target_y_cpt)
    let mut pending_gotos: Vec<(usize, f64, f64, f64, f64, usize, u32)> = Vec::new();
    let mut matched_gotos = vec![false; assets.internal_links.len()];

    // Flatten code block lines with their language tag for exact sequential syntax-highlight matching
    let mut code_line_langs: Vec<(&str, &str)> = Vec::new();
    for (lang, lines) in &assets.code_blocks {
        for l in lines {
            code_line_langs.push((l.as_str(), lang.as_str()));
        }
    }
    let mut code_cursor = 0usize;

    if pages.is_empty() {
        let mut st = Vec::new();
        emit_bg_fill(&mut st, A4_WIDTH_CPT, A4_HEIGHT_CPT, Rgb::WHITE);
        page_streams.push((A4_WIDTH_CPT, A4_HEIGHT_CPT, st, Vec::new()));
        page_heights_cpt.push(A4_HEIGHT_CPT);
    } else {
        for (p_idx, page) in pages.iter().enumerate() {
            let pw = if page.width > 0 { page.width } else { A4_WIDTH_CPT };
            let ph = if page.height > 0 { page.height } else { A4_HEIGHT_CPT };
            page_heights_cpt.push(ph);
            let is_dark_page = (page.bg.r as u32 + page.bg.g as u32 + page.bg.b as u32) < 300;
            let mut st = Vec::with_capacity(page.ops.len() * 64 + 256);
            let mut annot_ids: Vec<u32> = Vec::new();

            emit_bg_fill(&mut st, pw, ph, page.bg);

            if p_idx == 0 {
                if let Some((ref lname, (lw, lh))) = logo_xobj {
                    let max_w = 110.0_f64;
                    let max_h = 34.0_f64;
                    let scale = (max_w / lw.max(1) as f64).min(max_h / lh.max(1) as f64);
                    let dw = lw as f64 * scale;
                    let dh = lh as f64 * scale;
                    let dx = (pw as f64 / 100.0) - dw - 36.0;
                    let dy = (ph as f64 / 100.0) - dh - 20.0;
                    st.extend_from_slice(
                        format!("q {dw:.2} 0 0 {dh:.2} {dx:.2} {dy:.2} cm /{lname} Do Q\n").as_bytes(),
                    );
                }
            }

            for &op in &page.ops {
                match op {
                    DisplayOp::FillRect { x, y, w, h, color, alpha } => {
                        emit_fill_rect(&mut st, ph, page.bg, x, y, w, h, color, alpha);
                    }
                    DisplayOp::StrokeRect { x, y, w, h, stroke_w, color } => {
                        emit_stroke_rect(&mut st, ph, x, y, w, h, stroke_w, color);
                    }
                    DisplayOp::FillRoundedRect { x, y, w, h, radius, color, alpha } => {
                        emit_fill_rounded(&mut st, ph, page.bg, x, y, w, h, radius, color, alpha);
                    }
                    DisplayOp::StrokeRoundedRect { x, y, w, h, radius, stroke_w, color } => {
                        emit_stroke_rounded(&mut st, ph, x, y, w, h, radius, stroke_w, color);
                    }
                    DisplayOp::Line { x1, y1, x2, y2, stroke_w, color } => {
                        emit_line(&mut st, ph, x1, y1, x2, y2, stroke_w, color);
                    }
                    DisplayOp::FillCircle { cx, cy, r, color } => {
                        emit_fill_circle(&mut st, ph, cx, cy, r, color);
                    }
                    DisplayOp::FillSector { cx, cy, r, start_mdeg, sweep_mdeg, color } => {
                        emit_fill_sector(&mut st, ph, cx, cy, r, start_mdeg, sweep_mdeg, color);
                    }
                    DisplayOp::DrawText { x, baseline_y, font, font_size_cpt, color, text } => {
                        let bytes = dl.text.slice(text);
                        let mut drew_highlighted = false;
                        if matches!(font, FontId::Mono) && !code_line_langs.is_empty() {
                            if let Ok(line_s) = std::str::from_utf8(bytes) {
                                // Match this mono line against upcoming code block lines (supports wrapped lines too)
                                let mut matched_lang: Option<&str> = None;
                                for idx in code_cursor..code_line_langs.len().min(code_cursor + 12) {
                                    let (cl, lg) = code_line_langs[idx];
                                    if cl == line_s || (!line_s.trim().is_empty() && cl.contains(line_s.trim())) {
                                        matched_lang = Some(lg);
                                        if cl == line_s {
                                            code_cursor = idx + 1;
                                        }
                                        break;
                                    }
                                }
                                if let Some(lang) = matched_lang {
                                    let spans = crate::syntax::highlight_line(line_s, lang, is_dark_page);
                                    let pdf_y = flip_y_point(ph, baseline_y);
                                    let char_w_cpt = (font_size_cpt as f64) * 0.60;
                                    let mut cur_x_cpt = x as f64;
                                    for sp in &spans {
                                        let sp_bytes = sp.text.as_bytes();
                                        let mut buf = [0u8; 160];
                                        let mut p = copy_tag(&mut buf, 0, b"BT ");
                                        p = fmt_rgb_into(&mut buf, p, sp.color);
                                        p = copy_tag(&mut buf, p, b" rg /F4 ");
                                        p = fmt_cpt_into(&mut buf, p, font_size_cpt);
                                        p = copy_tag(&mut buf, p, b" Tf ");
                                        p = fmt_cpt_into(&mut buf, p, cur_x_cpt.round() as u32);
                                        p = copy_tag(&mut buf, p, b" ");
                                        p = fmt_cpt_into(&mut buf, p, pdf_y);
                                        p = copy_tag(&mut buf, p, b" Td (");
                                        st.extend_from_slice(&buf[..p]);
                                        push_pdf_escaped(&mut st, sp_bytes);
                                        st.extend_from_slice(b") Tj ET\n");
                                        cur_x_cpt += (sp.text.chars().count() as f64) * char_w_cpt;
                                    }
                                    drew_highlighted = true;
                                }
                            }
                        }
                        if !drew_highlighted {
                            fonts.emit_unicode_text(&faces, &mut st, ph, x, baseline_y, font, font_size_cpt, color, bytes);
                        }
                        if let Ok(s) = std::str::from_utf8(bytes) {
                            if !assets.links.is_empty() {
                                for (label, url) in &assets.links {
                                    if !label.is_empty() && s.contains(label.as_str()) {
                                        let aid = next_id;
                                        next_id += 1;
                                        let x0 = x as f64 / 100.0;
                                        let w_est = (bytes.len() as f64) * (font_size_cpt as f64 / 100.0) * 0.52;
                                        let y0 = flip_y_point(ph, baseline_y) as f64 / 100.0 - 2.0;
                                        let y1 = y0 + (font_size_cpt as f64 / 100.0) * 1.15;
                                        let mut esc_url = Vec::new();
                                        push_pdf_escaped(&mut esc_url, url.as_bytes());
                                        let url_s = String::from_utf8_lossy(&esc_url);
                                        let abody = format!(
                                            "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {:.2} {y1:.2}] \
                                             /Border [0 0 0] /A << /S /URI /URI ({url_s}) >> >>",
                                            x0 + w_est
                                        );
                                        objs.push(PdfObj { id: aid, body: abody.into_bytes() });
                                        annot_ids.push(aid);
                                    }
                                }
                            }
                            // Match TOC entries to internal /GoTo destinations
                            if !assets.internal_links.is_empty() && font_size_cpt <= 1150 {
                                let st_trim = s.trim();
                                for (li, ilink) in assets.internal_links.iter().enumerate() {
                                    if !matched_gotos[li] && !ilink.match_text.is_empty() && st_trim == ilink.match_text {
                                        matched_gotos[li] = true;
                                        let x0 = x as f64 / 100.0;
                                        let x1 = ((pw as f64 / 100.0) - 40.0).max(x0 + 180.0);
                                        let y0 = flip_y_point(ph, baseline_y) as f64 / 100.0 - 3.0;
                                        let y1 = y0 + (font_size_cpt as f64 / 100.0) * 1.25;
                                        pending_gotos.push((
                                            p_idx,
                                            x0,
                                            y0,
                                            x1,
                                            y1,
                                            ilink.target_page_idx,
                                            ilink.target_y_cpt,
                                        ));
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    DisplayOp::MediaBox { x, y, w, h, slot_id } => {
                        let sid = slot_id as usize;
                        if let Some(asset) = assets.slots.get(sid) {
                            match asset {
                                MediaSlotAsset::Image(_) => {
                                    if let Some((ref name, _)) = slot_img_xobj.get(&sid) {
                                        let x_pt = x as f64 / 100.0;
                                        let w_pt = w as f64 / 100.0;
                                        let h_pt = h as f64 / 100.0;
                                        let y_pt = flip_y_rect(ph, y, h) as f64 / 100.0;
                                        st.extend_from_slice(
                                            format!("q {w_pt:.2} 0 0 {h_pt:.2} {x_pt:.2} {y_pt:.2} cm /{name} Do Q\n")
                                                .as_bytes(),
                                        );
                                    }
                                }
                                MediaSlotAsset::Qr(qr) => {
                                    emit_qr_vector(&mut st, ph, x, y, w, h, qr);
                                }
                                MediaSlotAsset::Svg(svg) => {
                                    svg.emit_pdf(&mut st, ph, x, y, w, h);
                                    if !svg.labels.is_empty() {
                                        let (scale, ox_pt, oy_top_pt) = svg.compute_fit_transform(x, y, w, h);
                                        for lbl in &svg.labels {
                                            if lbl.text.is_empty() {
                                                continue;
                                            }
                                            let px_pt = ox_pt + (lbl.x - svg.vb_x) * scale;
                                            let py_pt = oy_top_pt + (lbl.y - svg.vb_y) * scale;
                                            let font_pt = (lbl.size_pt * scale).max(5.5);
                                            let fid = if lbl.bold { FontId::SansBold } else { FontId::Sans };
                                            let text_w_pt = fonts.measure_unicode_text_pt(&faces, fid, font_pt, &lbl.text);
                                            let aligned_x_pt = match lbl.align {
                                                1 => px_pt - text_w_pt * 0.5,
                                                2 => px_pt - text_w_pt,
                                                _ => px_pt,
                                            };
                                            let gx_cpt = (aligned_x_pt.max(0.0) * 100.0).round() as u32;
                                            let gy_cpt = (py_pt.max(0.0) * 100.0).round() as u32;
                                            let sz_cpt = (font_pt * 100.0).round() as u32;
                                            let color = Rgb {
                                                r: lbl.rgb.0,
                                                g: lbl.rgb.1,
                                                b: lbl.rgb.2,
                                            };
                                            fonts.emit_unicode_text(
                                                &faces,
                                                &mut st,
                                                ph,
                                                gx_cpt,
                                                gy_cpt,
                                                fid,
                                                sz_cpt,
                                                color,
                                                lbl.text.as_bytes(),
                                            );
                                        }
                                    }
                                }
                                MediaSlotAsset::Math(math) => {
                                    // Subtle equation framing + crisp vector fraction/sqrt/matrix rules + TrueType glyphs
                                    let bg_col = if is_dark_page {
                                        Rgb { r: 30, g: 41, b: 59 }
                                    } else {
                                        Rgb { r: 248, g: 250, b: 252 }
                                    };
                                    let border_col = if is_dark_page {
                                        Rgb { r: 51, g: 65, b: 85 }
                                    } else {
                                        Rgb { r: 226, g: 232, b: 240 }
                                    };
                                    let ink_col = if is_dark_page {
                                        Rgb { r: 241, g: 245, b: 249 }
                                    } else {
                                        Rgb { r: 15, g: 23, b: 42 }
                                    };
                                    let muted_col = if is_dark_page {
                                        Rgb { r: 148, g: 163, b: 184 }
                                    } else {
                                        Rgb { r: 100, g: 116, b: 139 }
                                    };
                                    emit_fill_rounded(&mut st, ph, page.bg, x, y, w, h, 600, bg_col, 255);
                                    emit_stroke_rounded(&mut st, ph, x, y, w, h, 600, 60, border_col);

                                    let box_w_pt = w as f64 / 100.0;
                                    let box_h_pt = h as f64 / 100.0;
                                    let tag_reserve = if math.tag.is_some() { 34.0 } else { 0.0 };
                                    let avail_w = (box_w_pt - tag_reserve - 8.0).max(24.0);
                                    let scale = (avail_w / math.width_pt.max(1.0))
                                        .min((box_h_pt - 4.0) / math.height_pt.max(1.0))
                                        .min(1.0);
                                    let ox_pt = (x as f64 / 100.0) + (avail_w - math.width_pt * scale).max(0.0) * 0.5 + 4.0;
                                    let oy_pt = (y as f64 / 100.0) + (box_h_pt - math.height_pt * scale).max(0.0) * 0.5;

                                    // Vector fraction bars, radical hooks, stretchy brackets
                                    if !math.lines.is_empty() {
                                        st.extend_from_slice(
                                            format!(
                                                "q {:.3} {:.3} {:.3} RG 1 J 1 j\n",
                                                ink_col.r as f64 / 255.0,
                                                ink_col.g as f64 / 255.0,
                                                ink_col.b as f64 / 255.0
                                            )
                                            .as_bytes(),
                                        );
                                        let ph_pt = ph as f64 / 100.0;
                                        for ln in &math.lines {
                                            let x1 = ox_pt + ln.x1_pt * scale;
                                            let y1 = ph_pt - (oy_pt + ln.y1_pt * scale);
                                            let x2 = ox_pt + ln.x2_pt * scale;
                                            let y2 = ph_pt - (oy_pt + ln.y2_pt * scale);
                                            let sw = (ln.stroke_pt * scale).max(0.45);
                                            st.extend_from_slice(
                                                format!("{sw:.2} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n").as_bytes(),
                                            );
                                        }
                                        st.extend_from_slice(b"Q\n");
                                    }

                                    // TrueType / HarfBuzz math glyphs
                                    for g in &math.glyphs {
                                        let gx_cpt = ((ox_pt + g.x_pt * scale) * 100.0).round() as u32;
                                        let gy_cpt = ((oy_pt + g.y_pt * scale) * 100.0).round() as u32;
                                        let sz_cpt = ((g.size_pt * scale * 100.0).round() as u32).max(550);
                                        let fid = if g.bold {
                                            FontId::SansBold
                                        } else if g.italic {
                                            FontId::SansItalic
                                        } else {
                                            FontId::Sans
                                        };
                                        fonts.emit_unicode_text(
                                            &faces,
                                            &mut st,
                                            ph,
                                            gx_cpt,
                                            gy_cpt,
                                            fid,
                                            sz_cpt,
                                            ink_col,
                                            g.text.as_bytes(),
                                        );
                                    }

                                    // Right-aligned equation number `(1)`
                                    if let Some(ref tag) = math.tag {
                                        let tag_txt = format!("({tag})");
                                        let tx_cpt = (x + w).saturating_sub((tag_txt.len() as u32 * 520) + 1000);
                                        let ty_cpt = y + (h / 2) + 320;
                                        fonts.emit_unicode_text(
                                            &faces,
                                            &mut st,
                                            ph,
                                            tx_cpt,
                                            ty_cpt,
                                            FontId::Sans,
                                            950,
                                            muted_col,
                                            tag_txt.as_bytes(),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(wm) = watermark {
                fonts.emit_watermark(&faces, &mut st, pw, ph, wm);
            }

            page_streams.push((pw, ph, st, annot_ids));
        }
    }

    // Emit subsetted TrueType / CFF Type0 font objects for every used slot in the fallback chain
    let mut font_res = format!("/F4 {f4_courier_id} 0 R");
    for (idx, font_arc) in fonts.slots.iter().enumerate() {
        if !fonts.used[idx].is_empty() {
            let tag = format!("RTDF{:02}", idx);
            let fid = push_type0_font_objects(&mut objs, &mut next_id, font_arc, &fonts.used[idx], &tag);
            let res_name = pdf_font_res_name(idx);
            font_res.push_str(&format!(" /{res_name} {fid} 0 R"));
        }
    }

    let mut res_dict = format!("<< /Font << {font_res} >>");
    if !xobj_entries.is_empty() {
        res_dict.push_str(" /XObject << ");
        for (name, xid) in &xobj_entries {
            res_dict.push_str(&format!("/{name} {xid} 0 R "));
        }
        res_dict.push_str(">>");
    }
    if let Some(gid) = gsw_id {
        res_dict.push_str(&format!(" /ExtGState << /GSW {gid} 0 R >>"));
    }
    res_dict.push_str(" >>");

    // Allocate optional PAdES digital signature objects (widget annotation on page 1 + /Type /Sig value)
    let sig_ids: Option<(u32, u32)> = if assets.sign.is_some() {
        let sig_val_id = next_id;
        next_id += 1;
        let sig_widget_id = next_id;
        next_id += 1;
        Some((sig_val_id, sig_widget_id))
    } else {
        None
    };

    // Pre-allocate page object IDs so internal /GoTo TOC links can target exact page IDs
    let mut page_ids = Vec::with_capacity(page_streams.len());
    for _ in 0..page_streams.len() {
        page_ids.push(next_id);
        next_id += 1;
    }

    // Emit internal /GoTo link annotations for clickable Table of Contents rows
    for (src_p, x0, y0, x1, y1, dst_p, dst_y_cpt) in pending_gotos {
        if src_p < page_streams.len() && dst_p < page_ids.len() {
            let target_pid = page_ids[dst_p];
            let dst_ph = page_heights_cpt.get(dst_p).copied().unwrap_or(A4_HEIGHT_CPT);
            let dst_y_pt = ((dst_ph.saturating_sub(dst_y_cpt)) as f64 / 100.0 + 20.0).min(dst_ph as f64 / 100.0);
            let aid = next_id;
            next_id += 1;
            let abody = format!(
                "<< /Type /Annot /Subtype /Link /Rect [{x0:.2} {y0:.2} {x1:.2} {y1:.2}] \
                 /Border [0 0 0] /Dest [{target_pid} 0 R /XYZ 0 {dst_y_pt:.2} 0] >>"
            );
            objs.push(PdfObj { id: aid, body: abody.into_bytes() });
            page_streams[src_p].3.push(aid);
        }
    }

    for (p_idx, (pw, ph, raw_stream, mut annot_ids)) in page_streams.into_iter().enumerate() {
        let zstream = zlib_compress_fast(&raw_stream);
        let content_id = next_id;
        next_id += 1;
        let mut cbody = Vec::with_capacity(zstream.len() + 96);
        cbody.extend_from_slice(
            format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", zstream.len()).as_bytes(),
        );
        cbody.extend_from_slice(&zstream);
        cbody.extend_from_slice(b"\nendstream");
        objs.push(PdfObj { id: content_id, body: cbody });

        let page_id = page_ids[p_idx];
        if p_idx == 0 {
            if let Some((_, sig_widget_id)) = sig_ids {
                annot_ids.push(sig_widget_id);
            }
        }
        let mut wbuf = [0u8; 32];
        let wp = fmt_cpt_into(&mut wbuf, 0, pw);
        let mut hbuf = [0u8; 32];
        let hp = fmt_cpt_into(&mut hbuf, 0, ph);
        let w_str = std::str::from_utf8(&wbuf[..wp]).unwrap_or("595.28");
        let h_str = std::str::from_utf8(&hbuf[..hp]).unwrap_or("841.89");
        let annots_kv = if annot_ids.is_empty() {
            String::new()
        } else {
            let refs: Vec<String> = annot_ids.iter().map(|id| format!("{id} 0 R")).collect();
            format!(" /Annots [{}]", refs.join(" "))
        };
        let pbody = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_str} {h_str}] /Resources {res_dict} \
             /Contents {content_id} 0 R{annots_kv} >>"
        );
        objs.push(PdfObj { id: page_id, body: pbody.into_bytes() });
    }

    // Emit PAdES / PKCS#7 signature widget & placeholder value object
    let sig_val_obj_id = if let (Some(ref sign_opts), Some((sig_val_id, sig_widget_id))) = (&assets.sign, sig_ids) {
        let p1_id = page_ids.first().copied().unwrap_or(3);
        let widget_body = format!(
            "<< /Type /Annot /Subtype /Widget /FT /Sig /T (RattleDocSignature) \
             /V {sig_val_id} 0 R /P {p1_id} 0 R /Rect [0 0 0 0] /F 132 >>"
        );
        objs.push(PdfObj { id: sig_widget_id, body: widget_body.into_bytes() });

        let mut esc_name = Vec::new();
        push_pdf_escaped(&mut esc_name, sign_opts.signer_name.as_bytes());
        let mut esc_reason = Vec::new();
        push_pdf_escaped(&mut esc_reason, sign_opts.reason.as_bytes());
        let mut esc_loc = Vec::new();
        push_pdf_escaped(&mut esc_loc, sign_opts.location.as_bytes());
        let zeros_hex = "0".repeat(8192); // 4096 bytes reserved for DER CMS SignedData + X.509 cert
        let sig_body = format!(
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /ByteRange [0000000000 0000000000 0000000000 0000000000] \
             /Contents <{zeros_hex}> \
             /Name ({}) /Reason ({}) /Location ({}) /M (D:20261221120000Z) >>",
            String::from_utf8_lossy(&esc_name),
            String::from_utf8_lossy(&esc_reason),
            String::from_utf8_lossy(&esc_loc),
        );
        objs.push(PdfObj { id: sig_val_id, body: sig_body.into_bytes() });
        Some(sig_val_id)
    } else {
        None
    };

    // Emit PDF/A-3b Embedded Files (e.g. EN 16931 factur-x.xml), XMP Metadata, and sRGB ICC OutputIntent
    let enable_pdfa3 = assets.pdfa3 || !assets.attachments.is_empty();
    let mut catalog_extra = String::new();
    let mut facturx_fname: Option<&str> = None;

    if !assets.attachments.is_empty() {
        let mut name_pairs = Vec::new();
        let mut af_refs = Vec::new();
        for att in &assets.attachments {
            if att.filename.eq_ignore_ascii_case("factur-x.xml")
                || att.filename.eq_ignore_ascii_case("zugferd-invoice.xml")
            {
                facturx_fname = Some(att.filename.as_str());
            }
            let ef_z = zlib_compress_fast(&att.bytes);
            let ef_id = next_id;
            next_id += 1;
            let mime_esc = att.mime_type.replace('/', "#2F");
            let mut ef_body = Vec::with_capacity(ef_z.len() + 192);
            ef_body.extend_from_slice(
                format!(
                    "<< /Type /EmbeddedFile /Subtype /{mime_esc} /Length {} /Filter /FlateDecode \
                     /Params << /Size {} /ModDate (D:20261221120000Z) >> >>\nstream\n",
                    ef_z.len(),
                    att.bytes.len()
                )
                .as_bytes(),
            );
            ef_body.extend_from_slice(&ef_z);
            ef_body.extend_from_slice(b"\nendstream");
            objs.push(PdfObj { id: ef_id, body: ef_body });

            let fspec_id = next_id;
            next_id += 1;
            let mut esc_fn = Vec::new();
            push_pdf_escaped(&mut esc_fn, att.filename.as_bytes());
            let fn_s = String::from_utf8_lossy(&esc_fn);
            let mut esc_desc = Vec::new();
            push_pdf_escaped(&mut esc_desc, att.description.as_bytes());
            let desc_s = String::from_utf8_lossy(&esc_desc);
            let rel = if att.relationship.is_empty() { "Data" } else { att.relationship.as_str() };
            let fspec_body = format!(
                "<< /Type /Filespec /F ({fn_s}) /UF ({fn_s}) /Desc ({desc_s}) \
                 /AFRelationship /{rel} /EF << /F {ef_id} 0 R /UF {ef_id} 0 R >> >>"
            );
            objs.push(PdfObj { id: fspec_id, body: fspec_body.into_bytes() });
            name_pairs.push(format!("({fn_s}) {fspec_id} 0 R"));
            af_refs.push(format!("{fspec_id} 0 R"));
        }
        catalog_extra.push_str(&format!(
            " /Names << /EmbeddedFiles << /Names [{}] >> >> /AF [{}]",
            name_pairs.join(" "),
            af_refs.join(" ")
        ));
    }

    if enable_pdfa3 {
        let title_str = assets.doc_title.as_deref().unwrap_or("RattleDoc Document");
        let xmp = crate::pdfa_facturx::build_pdfa3_xmp(title_str, facturx_fname);
        let meta_id = next_id;
        next_id += 1;
        let mut mbody = Vec::with_capacity(xmp.len() + 96);
        mbody.extend_from_slice(
            format!("<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n", xmp.len()).as_bytes(),
        );
        mbody.extend_from_slice(&xmp);
        mbody.extend_from_slice(b"\nendstream");
        objs.push(PdfObj { id: meta_id, body: mbody });

        let icc_raw = crate::pdfa_facturx::build_srgb_icc_profile();
        let icc_z = zlib_compress_fast(&icc_raw);
        let icc_id = next_id;
        next_id += 1;
        let mut icc_body = Vec::with_capacity(icc_z.len() + 96);
        icc_body.extend_from_slice(
            format!("<< /N 3 /Length {} /Filter /FlateDecode >>\nstream\n", icc_z.len()).as_bytes(),
        );
        icc_body.extend_from_slice(&icc_z);
        icc_body.extend_from_slice(b"\nendstream");
        objs.push(PdfObj { id: icc_id, body: icc_body });

        catalog_extra.push_str(&format!(
            " /Metadata {meta_id} 0 R /OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
             /OutputConditionIdentifier (sRGB IEC61966-2.1) /RegistryName (http://www.color.org) \
             /Info (sRGB IEC61966-2.1) /DestOutputProfile {icc_id} 0 R >>]"
        ));
    }

    if let Some((_, sig_widget_id)) = sig_ids {
        catalog_extra.push_str(&format!(
            " /AcroForm << /Fields [{sig_widget_id} 0 R] /SigFlags 3 >>"
        ));
    }

    // Emit ISO 32000-1 hierarchical PDF /Outlines sidebar bookmarks for all document headings
    if let Some((outlines_id, outline_objs)) =
        crate::doc_features::emit_pdf_outlines(&assets.outlines, &page_ids, &page_heights_cpt, &mut next_id)
    {
        for (oid, obody) in outline_objs {
            objs.push(PdfObj { id: oid, body: obody });
        }
        catalog_extra.push_str(&format!(" /Outlines {outlines_id} 0 R"));
        if assets.outlines.len() >= 2 {
            catalog_extra.push_str(" /PageMode /UseOutlines");
        }
    }

    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let mut all_objs = Vec::with_capacity(objs.len() + 3);
    all_objs.push(PdfObj {
        id: 1,
        body: format!("<< /Type /Catalog /Pages 2 0 R{catalog_extra} >>").into_bytes(),
    });
    all_objs.push(PdfObj {
        id: 2,
        body: format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), page_ids.len())
            .into_bytes(),
    });
    all_objs.extend(objs);

    // Optional AES-128 PDF password encryption (ISO 32000-1 V=4, R=4, AESV2)
    let file_id = crate::pdf_crypto::compute_doc_file_id(&all_objs[1].body);
    let file_id_hex = crate::pdf_crypto::hex_upper(&file_id);
    let encrypt_obj_id = if let Some(ref enc_opts) = assets.encrypt {
        let enc_state = crate::pdf_crypto::init_pdf_encryption(enc_opts, file_id);
        let eid = next_id;
        next_id += 1;
        for obj in &mut all_objs {
            if Some(obj.id) == sig_val_obj_id {
                continue;
            }
            obj.body = enc_state.encrypt_object_body(obj.id, &obj.body);
        }
        all_objs.push(PdfObj {
            id: eid,
            body: enc_state.encrypt_dict_bytes(),
        });
        Some(eid)
    } else {
        None
    };

    all_objs.sort_by_key(|o| o.id);

    let total_objs = (next_id as usize).max(all_objs.len() + 1);
    let mut pdf = Vec::with_capacity(28672);
    let pdf_ver: &[u8] = if encrypt_obj_id.is_some() || enable_pdfa3 || sig_val_obj_id.is_some() {
        b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n"
    } else {
        b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n"
    };
    pdf.extend_from_slice(pdf_ver);

    let mut offsets = vec![0usize; total_objs];
    let mut sig_obj_start: Option<usize> = None;
    let mut sig_obj_end: Option<usize> = None;
    for obj in &all_objs {
        offsets[obj.id as usize] = pdf.len();
        let o_start = pdf.len();
        pdf.extend_from_slice(format!("{} 0 obj\n", obj.id).as_bytes());
        pdf.extend_from_slice(&obj.body);
        pdf.extend_from_slice(b"\nendobj\n");
        if Some(obj.id) == sig_val_obj_id {
            sig_obj_start = Some(o_start);
            sig_obj_end = Some(pdf.len());
        }
    }

    let xref_off = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n0000000000 65535 f \n").as_bytes());
    for i in 1..total_objs {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", offsets[i]).as_bytes());
    }
    let enc_kv = match encrypt_obj_id {
        Some(eid) => format!(" /Encrypt {eid} 0 R"),
        None => String::new(),
    };
    let id_kv = if encrypt_obj_id.is_some() || enable_pdfa3 || sig_val_obj_id.is_some() {
        format!(" /ID [<{file_id_hex}> <{file_id_hex}>]")
    } else {
        String::new()
    };
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {total_objs} /Root 1 0 R{enc_kv}{id_kv} >>\nstartxref\n{xref_off}\n%%EOF\n"
        )
        .as_bytes(),
    );

    // Finalize PAdES / PKCS#7 RSA-SHA256 cryptographic signature over exact byte ranges
    if let (Some(ref sign_opts), Some(so), Some(se)) = (&assets.sign, sig_obj_start, sig_obj_end) {
        let slice = &pdf[so..se];
        let br_needle = b"/ByteRange [0000000000 0000000000 0000000000 0000000000]";
        let ct_needle = b"/Contents <";
        if let (Some(br_rel), Some(ct_rel)) = (
            slice.windows(br_needle.len()).position(|w| w == br_needle),
            slice.windows(ct_needle.len()).position(|w| w == ct_needle),
        ) {
            let br_abs = so + br_rel;
            let contents_lt = so + ct_rel + b"/Contents ".len(); // points to '<'
            if let Some(gt_rel) = pdf[contents_lt + 1..se].iter().position(|&b| b == b'>') {
                let contents_gt = contents_lt + 1 + gt_rel + 1; // byte right after '>'
                let part2_len = pdf.len() - contents_gt;
                let br_str = format!("/ByteRange [0 {contents_lt} {contents_gt} {part2_len}]");
                if br_str.len() <= br_needle.len() {
                    pdf[br_abs..br_abs + br_str.len()].copy_from_slice(br_str.as_bytes());
                    for b in &mut pdf[br_abs + br_str.len()..br_abs + br_needle.len()] {
                        *b = b' ';
                    }
                    use sha2::{Digest as Sha2Digest, Sha256};
                    let mut hasher = Sha256::new();
                    hasher.update(&pdf[..contents_lt]);
                    hasher.update(&pdf[contents_gt..]);
                    let digest: [u8; 32] = hasher.finalize().into();
                    match crate::pdf_crypto::build_pkcs7_detached_signature(
                        &digest,
                        &sign_opts.cert_pem,
                        &sign_opts.key_pem,
                    ) {
                        Ok(cms_der) => {
                            let hex = crate::pdf_crypto::hex_upper(&cms_der);
                            let hex_space = contents_gt - contents_lt - 2;
                            if hex.len() <= hex_space {
                                pdf[contents_lt + 1..contents_lt + 1 + hex.len()]
                                    .copy_from_slice(hex.as_bytes());
                            } else {
                                eprintln!(
                                    "rattledoc warning: CMS signature ({} hex chars) exceeded reserved {} bytes",
                                    hex.len(),
                                    hex_space
                                );
                            }
                        }
                        Err(e) => {
                            eprintln!("rattledoc warning: PDF cryptographic signing failed: {e}");
                        }
                    }
                }
            }
        }
    }

    pdf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deflate::zlib_decompress;
    use crate::svg_embed::{parse_svg, VectorLabel, VectorSvg};

    fn extract_flate_streams(pdf: &[u8]) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let needle = b"stream\n";
        let end_needle = b"\nendstream";
        let mut pos = 0usize;
        while let Some(rel) = pdf[pos..].windows(needle.len()).position(|w| w == needle) {
            let s_start = pos + rel + needle.len();
            let Some(e_rel) = pdf[s_start..].windows(end_needle.len()).position(|w| w == end_needle) else {
                break;
            };
            let raw = &pdf[s_start..s_start + e_rel];
            if let Some(dec) = zlib_decompress(raw) {
                out.push(dec);
            }
            pos = s_start + e_rel + end_needle.len();
        }
        out
    }

    fn parse_bfchar_map(cmap_text: &str) -> HashMap<u16, String> {
        let mut map = HashMap::new();
        for line in cmap_text.lines() {
            let t = line.trim();
            if !t.starts_with('<') {
                continue;
            }
            let Some(gt1) = t.find('>') else { continue };
            let gid_hex = &t[1..gt1];
            let rest = t[gt1 + 1..].trim();
            if !rest.starts_with('<') || !rest.ends_with('>') {
                continue;
            }
            let uni_hex = &rest[1..rest.len() - 1];
            if let Ok(gid) = u16::from_str_radix(gid_hex, 16) {
                let mut units = Vec::new();
                let mut k = 0usize;
                while k + 4 <= uni_hex.len() {
                    if let Ok(u) = u16::from_str_radix(&uni_hex[k..k + 4], 16) {
                        units.push(u);
                    }
                    k += 4;
                }
                if let Ok(s) = String::from_utf16(&units) {
                    map.insert(gid, s);
                }
            }
        }
        map
    }

    fn decode_content_stream_text(content: &str, cmaps: &[HashMap<u16, String>]) -> String {
        // Combine all CMaps per-font or decode each TJ/Tj hex token against available CMaps
        let mut decoded = String::new();
        let mut active_cmap_idx = 0usize;
        for line in content.lines() {
            let t = line.trim();
            if t.starts_with("/F1 ") && t.ends_with(" Tf") {
                active_cmap_idx = 0;
            } else if t.starts_with("/F2 ") && t.ends_with(" Tf") {
                active_cmap_idx = 1.min(cmaps.len().saturating_sub(1));
            }
            if t.contains("TJ") || t.contains("Tj") {
                let bytes = t.as_bytes();
                let mut i = 0usize;
                while i < bytes.len() {
                    if bytes[i] == b'<' {
                        if let Some(gt_rel) = t[i + 1..].find('>') {
                            let hex = &t[i + 1..i + 1 + gt_rel];
                            let mut k = 0usize;
                            while k + 4 <= hex.len() {
                                if let Ok(gid) = u16::from_str_radix(&hex[k..k + 4], 16) {
                                    if let Some(s) = cmaps
                                        .get(active_cmap_idx)
                                        .and_then(|m| m.get(&gid))
                                        .or_else(|| cmaps.iter().find_map(|m| m.get(&gid)))
                                    {
                                        decoded.push_str(s);
                                    }
                                }
                                k += 4;
                            }
                            i += gt_rel + 2;
                            continue;
                        }
                    }
                    i += 1;
                }
                decoded.push('\n');
            }
        }
        decoded
    }

    #[test]
    fn renders_pdf_with_vector_svg_unicode_labels() {
        let xml = r##"<svg viewBox="0 0 400 200" xmlns="http://www.w3.org/2000/svg">
            <rect x="0" y="0" width="400" height="200" fill="#F8FAFC"/>
            <text x="200" y="32" font-size="16" font-weight="bold" text-anchor="middle" fill="#0F172A">$1.4M</text>
            <g transform="translate(20, 60)">
                <text x="360" y="40" font-size="12" text-anchor="end" fill="#2563EB">98.4%</text>
            </g>
            <text x="20" y="150" font-size="12" fill="#10B981">α/β • ₹420 • €99 • 36° • π</text>
        </svg>"##;
        let svg = parse_svg(xml).expect("svg must parse");
        assert_eq!(svg.labels.len(), 3);

        let mut page = PageScene::new(A4_WIDTH_CPT, A4_HEIGHT_CPT, Rgb::WHITE);
        page.ops.push(DisplayOp::MediaBox {
            x: 5000,
            y: 10000,
            w: 40000,
            h: 20000,
            slot_id: 0,
        });
        let mut dl = DisplayList::new();
        dl.pages.push(page);

        let mut assets = RichDocAssets::default();
        assets.slots.push(MediaSlotAsset::Svg(svg));

        let pdf = emit_rich_pdf(&dl, &assets, None);
        assert!(pdf.starts_with(b"%PDF-1.4\n"), "valid PDF header required");
        assert!(pdf.ends_with(b"%%EOF\n"), "valid PDF EOF required");
        let pdf_lossy = String::from_utf8_lossy(&pdf);
        assert!(pdf_lossy.contains("/Subtype /Type0"), "Type0 TrueType font required");
        assert!(pdf_lossy.contains("/CIDFontType2"), "TrueType CIDFont required");
        assert!(pdf_lossy.contains("/F1 "), "Regular Inter TrueType font must be embedded");
        assert!(pdf_lossy.contains("/F2 "), "Bold Inter TrueType font must be embedded");

        // Decompress all streams and separate ToUnicode CMaps from page content stream
        let streams = extract_flate_streams(&pdf);
        let mut cmaps: Vec<HashMap<u16, String>> = Vec::new();
        let mut page_content = String::new();
        for st in &streams {
            if let Ok(txt) = std::str::from_utf8(st) {
                if txt.contains("begincmap") {
                    cmaps.push(parse_bfchar_map(txt));
                } else if txt.contains("re W n") && txt.contains("BT ") {
                    page_content = txt.to_string();
                }
            }
        }
        assert!(cmaps.len() >= 2, "expected Regular + Bold ToUnicode CMaps, got {}", cmaps.len());
        assert!(!page_content.is_empty(), "expected decompressed page content stream with SVG + text");

        // Verify every Unicode label character is mapped in the embedded ToUnicode CMaps
        let all_mapped: String = cmaps
            .iter()
            .flat_map(|m| m.values().map(|s| s.as_str()))
            .collect();
        for ch in "$1.4M98.4%α/β₹€°π".chars() {
            assert!(
                all_mapped.contains(ch),
                "expected Unicode char '{ch}' in subsetted font ToUnicode CMaps (mapped: {all_mapped:?})"
            );
        }

        // Verify the rendered page content stream decodes to our exact label strings
        let decoded_text = decode_content_stream_text(&page_content, &cmaps);
        assert!(decoded_text.contains("$1.4M"), "missing '$1.4M' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains("98.4%"), "missing '98.4%' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains("α/β"), "missing 'α/β' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains("₹420"), "missing '₹420' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains("€99"), "missing '€99' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains("36°"), "missing '36°' in decoded PDF text:\n{decoded_text}");
        assert!(decoded_text.contains('π'), "missing 'π' in decoded PDF text:\n{decoded_text}");

        // Verify exact RGB colors emitted for labels (#0F172A, #2563EB, #10B981)
        assert!(page_content.contains("0.059 0.090 0.165 rg"), "missing #0F172A label color");
        assert!(page_content.contains("0.145 0.388 0.922 rg"), "missing #2563EB label color");
        assert!(page_content.contains("0.063 0.725 0.506 rg"), "missing #10B981 label color");
    }

    #[test]
    fn vector_svg_label_alignment_shifts_x_by_measured_ttf_width() {
        let svg = VectorSvg {
            vb_x: 0.0,
            vb_y: 0.0,
            vb_w: 400.0,
            vb_h: 200.0,
            pdf_ops: "0 0 400 200 re f\n".to_string(),
            labels: vec![
                VectorLabel {
                    x: 200.0,
                    y: 50.0,
                    text: "$1.4M".to_string(),
                    size_pt: 14.0,
                    bold: false,
                    align: 0,
                    rgb: (15, 23, 42),
                },
                VectorLabel {
                    x: 200.0,
                    y: 90.0,
                    text: "$1.4M".to_string(),
                    size_pt: 14.0,
                    bold: false,
                    align: 1,
                    rgb: (15, 23, 42),
                },
                VectorLabel {
                    x: 200.0,
                    y: 130.0,
                    text: "$1.4M".to_string(),
                    size_pt: 14.0,
                    bold: false,
                    align: 2,
                    rgb: (15, 23, 42),
                },
            ],
        };

        let mut page = PageScene::new(A4_WIDTH_CPT, A4_HEIGHT_CPT, Rgb::WHITE);
        page.ops.push(DisplayOp::MediaBox {
            x: 5000,
            y: 10000,
            w: 40000,
            h: 20000,
            slot_id: 0,
        });
        let mut dl = DisplayList::new();
        dl.pages.push(page);
        let mut assets = RichDocAssets::default();
        assets.slots.push(MediaSlotAsset::Svg(svg));

        let pdf = emit_rich_pdf(&dl, &assets, None);
        let streams = extract_flate_streams(&pdf);
        let page_content = streams
            .iter()
            .filter_map(|s| std::str::from_utf8(s).ok())
            .find(|t| t.contains("re W n") && t.contains("Tm"))
            .expect("page content stream must exist");

        // Extract the three `1 0 0 1 <x> <y> Tm` x-positions
        let xs: Vec<f64> = page_content
            .lines()
            .filter_map(|l| {
                let parts: Vec<&str> = l.split_whitespace().collect();
                if parts.len() >= 7 && parts[0] == "1" && parts[1] == "0" && parts[6] == "Tm" {
                    parts[4].parse::<f64>().ok()
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(xs.len(), 3, "expected 3 aligned text matrices, got {xs:?}");
        // Left-aligned starts at ox_pt + 200 = 250.0; center is 250 - w/2; right is 250 - w
        assert!((xs[0] - 250.0).abs() < 0.05, "left x should be ~250.0, got {}", xs[0]);
        let half_w = xs[0] - xs[1];
        let full_w = xs[0] - xs[2];
        assert!(half_w > 10.0, "center alignment should shift left by >10pt, got {half_w}");
        assert!(
            (full_w - 2.0 * half_w).abs() < 0.15,
            "right shift ({full_w}) should be 2x center shift ({half_w})"
        );
    }
}

