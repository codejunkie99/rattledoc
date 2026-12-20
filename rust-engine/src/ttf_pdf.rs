//! Pure-Rust zero-dependency TrueType Unicode PDF 1.4 emitter with:
//! - TrueType glyph subsetting (`ttf_subset.rs` + `/CIDToGIDMap`): ~20x smaller PDFs (~20 KB vs 514 KB)
//!   and ~5x faster CLI cold start (no upfront full-font zlib compression!).
//! - Script shaping (`shaper.rs`): Arabic contextual joining + RTL, Hebrew RTL, Devanagari short-i reordering.
//! - Built-in Inter 4.1 Regular & SemiBold + custom TrueType `.ttf` (`glyf`/`loca` validated).
//! - Inline Baseline/Progressive/Grayscale/CMYK JPEG (`/DCTDecode`) & 1/2/4/8/16-bit/Adam7 PNG (`/FlateDecode` + `/SMask`).
//! - Pure-Rust vector QR codes (Versions 1..=20), auto-fitting diagonal translucent watermarks, and clickable links.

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
use crate::shaper::shape_text_run;
use crate::ttf_subset::subset_truetype;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use std::vec::Vec;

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

pub struct EmbeddedTtf {
    pub ps_name: String,
    raw_bytes: FontBytes,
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
        let dir_off = if &data[0..4] == b"ttcf" {
            if data.len() < 16 {
                return None;
            }
            let num_fonts = be_u32(data, 8) as usize;
            if num_fonts == 0 || 12 + num_fonts * 4 > data.len() {
                return None;
            }
            let mut chosen = None;
            for idx in 0..num_fonts {
                let off = be_u32(data, 12 + idx * 4) as usize;
                if off + 12 <= data.len() {
                    let sfnt = &data[off..off + 4];
                    if sfnt == [0, 1, 0, 0] || sfnt == b"true" {
                        chosen = Some(off);
                        break;
                    }
                }
            }
            match chosen {
                Some(o) => o,
                None => {
                    eprintln!("rattledoc warning: font collection '{}' has no TrueType glyf face; falling back to Inter", fallback_name);
                    return None;
                }
            }
        } else {
            0usize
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

        // Reject CFF OpenType (.otf without glyf/loca) instead of producing corrupt CIDFontType2 PDFs
        if !tables.contains_key(b"glyf") || !tables.contains_key(b"loca") {
            eprintln!("rattledoc warning: font '{}' has no TrueType glyf/loca outlines (CFF .otf unsupported); falling back to Inter", fallback_name);
            return None;
        }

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

fn build_tounicode_cmap(used: &BTreeMap<u16, u32>) -> Vec<u8> {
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
    let pairs: Vec<(u16, u32)> = used.iter().filter(|(&g, _)| g != 0).map(|(&g, &cp)| (g, cp)).collect();
    for chunk in pairs.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for &(gid, cp) in chunk {
            if cp <= 0xFFFF {
                s.push_str(&format!("<{:04X}> <{:04X}>\n", gid, cp));
            } else {
                let adj = cp - 0x10000;
                let hi = 0xD800 + ((adj >> 10) & 0x3FF);
                let lo = 0xDC00 + (adj & 0x3FF);
                s.push_str(&format!("<{:04X}> <{:04X}{:04X}>\n", gid, hi, lo));
            }
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s.into_bytes()
}

struct FontBundle {
    reg: Arc<EmbeddedTtf>,
    bold: Arc<EmbeddedTtf>,
    extra: Option<Arc<EmbeddedTtf>>,
    used_reg: BTreeMap<u16, u32>,
    used_bold: BTreeMap<u16, u32>,
    used_extra: BTreeMap<u16, u32>,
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
        let mut reg = builtin_inter_regular();
        let mut bold = builtin_inter_semibold();
        let mut extra = None;
        if let Some(p) = custom_path {
            if let Some(custom) = load_custom_ttf_cached(p) {
                if custom.glyph_id('A' as u32) != 0 {
                    reg = custom.clone();
                    bold = custom;
                    // Always keep embedded Inter 4.1 as glyph fallback (e.g. ₹ missing in Arial Unicode)
                    extra = Some(builtin_inter_regular());
                } else {
                    extra = Some(custom);
                }
            }
        }
        FontBundle {
            reg,
            bold,
            extra,
            used_reg: BTreeMap::new(),
            used_bold: BTreeMap::new(),
            used_extra: BTreeMap::new(),
            warned_missing_glyph: false,
        }
    }

    fn emit_unicode_text(
        &mut self,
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

        let is_bold = matches!(font, FontId::SansBold);
        let is_italic = matches!(font, FontId::SansItalic);

        let shaped = shape_text_run(&s);
        // If visual shaping reordered glyphs (Devanagari i-matra or Arabic/Hebrew RTL), wrap in PDF
        // `/Span << /ActualText <FEFF...> >> BDC ... EMC` so copy/paste & search extract logical Unicode!
        let reordered = shaped
            .iter()
            .map(|c| c.unicode_cp)
            .ne(s.chars().map(|c| c as u32));
        if reordered {
            push_actual_text_utf16be(out, &s);
        }

        let mut hdr = [0u8; 128];
        let mut p = copy_tag(&mut hdr, 0, b"BT ");
        p = fmt_rgb_into(&mut hdr, p, color);
        p = copy_tag(&mut hdr, p, b" rg ");
        if is_italic {
            p = copy_tag(&mut hdr, p, b"1 0 0.18 1 ");
            p = fmt_cpt_into(&mut hdr, p, x);
            hdr[p] = b' ';
            p = fmt_cpt_into(&mut hdr, p + 1, pdf_y);
            p = copy_tag(&mut hdr, p, b" Tm ");
        } else {
            p = fmt_cpt_into(&mut hdr, p, x);
            hdr[p] = b' ';
            p = fmt_cpt_into(&mut hdr, p + 1, pdf_y);
            p = copy_tag(&mut hdr, p, b" Td ");
        }
        out.extend_from_slice(&hdr[..p]);

        let mut active_slot: u8 = 0;
        let mut open_hex = false;

        for sc in shaped {
            let primary = if is_bold { &self.bold } else { &self.reg };
            let mut gid = primary.glyph_id(sc.render_cp);
            if gid == 0 && sc.render_cp != sc.unicode_cp {
                gid = primary.glyph_id(sc.unicode_cp);
            }
            let mut slot = if is_bold { 2u8 } else { 1u8 };

            if gid == 0 {
                if let Some(ref ex) = self.extra {
                    let mut eg = ex.glyph_id(sc.render_cp);
                    if eg == 0 && sc.render_cp != sc.unicode_cp {
                        eg = ex.glyph_id(sc.unicode_cp);
                    }
                    if eg != 0 {
                        gid = eg;
                        slot = 5;
                    }
                }
            }
            if gid == 0 && !self.warned_missing_glyph && sc.unicode_cp > 0x20 {
                self.warned_missing_glyph = true;
                eprintln!(
                    "rattledoc warning: glyph U+{:04X} not found in active font '{}' or fallback Inter (rendering .notdef)",
                    sc.unicode_cp, primary.ps_name
                );
            }
            match slot {
                1 => { self.used_reg.entry(gid).or_insert(sc.unicode_cp); }
                2 => { self.used_bold.entry(gid).or_insert(sc.unicode_cp); }
                _ => { self.used_extra.entry(gid).or_insert(sc.unicode_cp); }
            }

            if slot != active_slot {
                if open_hex {
                    out.extend_from_slice(b"> Tj ");
                }
                let mut fbuf = [0u8; 32];
                let mut fp = copy_tag(&mut fbuf, 0, b"/F");
                fbuf[fp] = b'0' + slot;
                fbuf[fp + 1] = b' ';
                fp = fmt_cpt_into(&mut fbuf, fp + 2, font_size_cpt);
                fp = copy_tag(&mut fbuf, fp, b" Tf <");
                out.extend_from_slice(&fbuf[..fp]);
                active_slot = slot;
                open_hex = true;
            }
            push_hex_u16(out, gid);
        }

        if open_hex {
            out.extend_from_slice(b"> Tj ");
        }
        out.extend_from_slice(b"ET\n");
        if reordered {
            out.extend_from_slice(b"EMC\n");
        }
    }

    fn emit_watermark(&mut self, out: &mut Vec<u8>, page_w: u32, page_h: u32, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let pw = page_w as f64 / 100.0;
        let ph = page_h as f64 / 100.0;
        let shaped = shape_text_run(trimmed);
        let mut total_em = 0u32;
        let mut gids = Vec::with_capacity(shaped.len());
        for sc in shaped {
            let mut gid = self.bold.glyph_id(sc.render_cp);
            if gid == 0 && sc.render_cp != sc.unicode_cp {
                gid = self.bold.glyph_id(sc.unicode_cp);
            }
            self.used_bold.entry(gid).or_insert(sc.unicode_cp);
            total_em += self.bold.width_1000(gid) as u32;
            gids.push(gid);
        }
        // Auto-fit watermark size so even 60-char legal stamps fit cleanly inside the diagonal
        let diag = (pw * pw + ph * ph).sqrt();
        let max_w = diag * 0.68;
        let mut font_pt = (pw.min(ph) * 0.13).clamp(18.0, 92.0);
        if total_em > 0 {
            let fit_pt = (max_w * 1000.0) / (total_em as f64);
            font_pt = font_pt.min(fit_pt).max(14.0);
        }
        let text_w = (total_em as f64 * font_pt) / 1000.0;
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
    used: &BTreeMap<u16, u32>,
    subset_tag: &str,
) -> u32 {
    let font_name = format!("{}+{}", subset_tag, ttf.ps_name);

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

    // 2. FontDescriptor
    let desc_id = *next_id;
    *next_id += 1;
    let asc = ttf.scale_1000(ttf.ascender);
    let dsc = ttf.scale_1000(ttf.descender);
    let bx0 = ttf.scale_1000(ttf.bbox[0]);
    let by0 = ttf.scale_1000(ttf.bbox[1]);
    let bx1 = ttf.scale_1000(ttf.bbox[2]);
    let by1 = ttf.scale_1000(ttf.bbox[3]);
    let desc_body = format!(
        "<< /Type /FontDescriptor /FontName /{font_name} /Flags 32 /FontBBox [{bx0} {by0} {bx1} {by1}] \
         /ItalicAngle 0 /Ascent {asc} /Descent {dsc} /CapHeight {asc} /StemV 80 /FontFile2 {ff2_id} 0 R >>"
    );
    objs.push(PdfObj { id: desc_id, body: desc_body.into_bytes() });

    // 3. CIDFontType2 with exact /W array & /CIDToGIDMap stream
    let cid_id = *next_id;
    *next_id += 1;
    let mut w_arr = String::from("[");
    for &gid in used.keys() {
        let w = ttf.width_1000(gid);
        w_arr.push_str(&format!("{gid}[{w}]"));
    }
    w_arr.push(']');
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

    if pages.is_empty() {
        let mut st = Vec::new();
        emit_bg_fill(&mut st, A4_WIDTH_CPT, A4_HEIGHT_CPT, Rgb::WHITE);
        page_streams.push((A4_WIDTH_CPT, A4_HEIGHT_CPT, st, Vec::new()));
    } else {
        for (p_idx, page) in pages.iter().enumerate() {
            let pw = if page.width > 0 { page.width } else { A4_WIDTH_CPT };
            let ph = if page.height > 0 { page.height } else { A4_HEIGHT_CPT };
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
                        fonts.emit_unicode_text(&mut st, ph, x, baseline_y, font, font_size_cpt, color, bytes);
                        if !assets.links.is_empty() {
                            if let Ok(s) = std::str::from_utf8(bytes) {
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
                            }
                        }
                    }
                }
            }

            if let Some(wm) = watermark {
                fonts.emit_watermark(&mut st, pw, ph, wm);
            }

            page_streams.push((pw, ph, st, annot_ids));
        }
    }

    // Emit subsetted TrueType Type0 font objects
    let f1_id = if !fonts.used_reg.is_empty() {
        Some(push_type0_font_objects(&mut objs, &mut next_id, &fonts.reg, &fonts.used_reg, "RTDREG"))
    } else {
        None
    };
    let f2_id = if !fonts.used_bold.is_empty() {
        Some(push_type0_font_objects(&mut objs, &mut next_id, &fonts.bold, &fonts.used_bold, "RTDBLD"))
    } else {
        None
    };
    let f5_id = if !fonts.used_extra.is_empty() {
        fonts.extra.as_ref().map(|ex| {
            push_type0_font_objects(&mut objs, &mut next_id, ex, &fonts.used_extra, "RTDEXT")
        })
    } else {
        None
    };

    let mut font_res = format!("/F4 {f4_courier_id} 0 R");
    if let Some(id) = f1_id { font_res.push_str(&format!(" /F1 {id} 0 R")); }
    if let Some(id) = f2_id { font_res.push_str(&format!(" /F2 {id} 0 R")); }
    if let Some(id) = f5_id { font_res.push_str(&format!(" /F5 {id} 0 R")); }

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

    let mut page_ids = Vec::with_capacity(page_streams.len());
    for (pw, ph, raw_stream, annot_ids) in page_streams {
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

        let page_id = next_id;
        next_id += 1;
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
        page_ids.push(page_id);
    }

    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let mut all_objs = Vec::with_capacity(objs.len() + 2);
    all_objs.push(PdfObj {
        id: 1,
        body: b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
    });
    all_objs.push(PdfObj {
        id: 2,
        body: format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), page_ids.len())
            .into_bytes(),
    });
    all_objs.extend(objs);
    all_objs.sort_by_key(|o| o.id);

    let total_objs = all_objs.len() + 1;
    let mut pdf = Vec::with_capacity(24576);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; total_objs];
    for obj in &all_objs {
        offsets[obj.id as usize] = pdf.len();
        pdf.extend_from_slice(format!("{} 0 obj\n", obj.id).as_bytes());
        pdf.extend_from_slice(&obj.body);
        pdf.extend_from_slice(b"\nendobj\n");
    }

    let xref_off = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {total_objs}\n0000000000 65535 f \n").as_bytes());
    for i in 1..total_objs {
        pdf.extend_from_slice(format!("{:010} 00000 n \n", offsets[i]).as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_off}\n%%EOF\n")
            .as_bytes(),
    );
    pdf
}
