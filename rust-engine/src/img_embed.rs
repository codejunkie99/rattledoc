//! Pure-Rust zero-dependency inline PNG + JPEG decoder and rich block preprocessor.
//! - Decodes PNG (Gray, RGB, Indexed PLTE + tRNS, GrayAlpha, RGBA) via `deflate::zlib_decompress`
//!   and produces PDF `/FlateDecode` RGB + optional `/SMask` alpha streams AND RGBA pixels for slides.
//! - Parses JPEG SOF0/SOF2 headers for zero-recompression PDF `/DCTDecode`.
//! - Rewrites `:::image`, Markdown `![caption](src)`, and `:::qr` blocks into native Rattle
//!   `:::media` slots so Rattle's layout engine handles pagination, margins, and multi-column flow.

use crate::deflate::{zlib_compress_fast, zlib_decompress};
use crate::media::{base64_decode, parse_jpeg};
use crate::qr::{encode_qr, QrMatrix};
use std::path::Path;
use std::vec::Vec;

#[derive(Clone)]
pub enum DecodedImage {
    Jpeg {
        width: u32,
        height: u32,
        raw_jpeg: Vec<u8>,
    },
    Png {
        width: u32,
        height: u32,
        rgb_zlib: Vec<u8>,
        alpha_zlib: Option<Vec<u8>>,
        rgba_pixels: Vec<u8>,
    },
}

impl DecodedImage {
    pub fn dims(&self) -> (u32, u32) {
        match self {
            DecodedImage::Jpeg { width, height, .. } => (*width, *height),
            DecodedImage::Png { width, height, .. } => (*width, *height),
        }
    }
}

#[derive(Clone)]
pub enum MediaSlotAsset {
    Image(DecodedImage),
    Qr(QrMatrix),
}

#[derive(Default, Clone)]
pub struct RichDocAssets {
    pub slots: Vec<MediaSlotAsset>,
    pub font_path: Option<String>,
    pub watermark: Option<String>,
    pub logo: Option<DecodedImage>,
    pub links: Vec<(String, String)>,
}

fn read_be_u32(b: &[u8], off: usize) -> u32 {
    ((b[off] as u32) << 24)
        | ((b[off + 1] as u32) << 16)
        | ((b[off + 2] as u32) << 8)
        | (b[off + 3] as u32)
}

#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Decodes a standard 8-bit PNG (non-interlaced; color types 0, 2, 3, 4, 6) into PDF-ready streams + RGBA.
pub fn decode_png(data: &[u8]) -> Option<DecodedImage> {
    if data.len() < 33 || &data[0..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat = Vec::new();

    let mut pos = 8usize;
    while pos + 12 <= data.len() {
        let len = read_be_u32(data, pos) as usize;
        let ctype = &data[pos + 4..pos + 8];
        let cstart = pos + 8;
        if cstart + len + 4 > data.len() {
            break;
        }
        let chunk = &data[cstart..cstart + len];
        match ctype {
            b"IHDR" if len >= 13 => {
                width = read_be_u32(chunk, 0);
                height = read_be_u32(chunk, 4);
                bit_depth = chunk[8];
                color_type = chunk[9];
                interlace = chunk[12];
            }
            b"PLTE" => {
                for rgb in chunk.chunks_exact(3) {
                    palette.push([rgb[0], rgb[1], rgb[2]]);
                }
            }
            b"tRNS" => {
                trns.extend_from_slice(chunk);
            }
            b"IDAT" => {
                idat.extend_from_slice(chunk);
            }
            b"IEND" => break,
            _ => {}
        }
        pos = cstart + len + 4;
    }

    if width == 0 || height == 0 || width > 8192 || height > 8192 || bit_depth != 8 || interlace != 0 {
        return None;
    }
    let bpp: usize = match color_type {
        0 => 1, // Gray
        2 => 3, // RGB
        3 => 1, // Indexed
        4 => 2, // GrayAlpha
        6 => 4, // RGBA
        _ => return None,
    };

    let raw = zlib_decompress(&idat)?;
    let stride = (width as usize) * bpp;
    let expected = (height as usize) * (stride + 1);
    if raw.len() < expected {
        return None;
    }

    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let px_count = (width as usize) * (height as usize);
    let mut rgb = Vec::with_capacity(px_count * 3);
    let mut alpha = Vec::with_capacity(px_count);
    let mut rgba = Vec::with_capacity(px_count * 4);
    let mut has_transparency = false;

    for y in 0..(height as usize) {
        let row_off = y * (stride + 1);
        let filter = raw[row_off];
        let src = &raw[row_off + 1..row_off + 1 + stride];
        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let b = prev[i];
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            cur[i] = match filter {
                0 => src[i],
                1 => src[i].wrapping_add(a),
                2 => src[i].wrapping_add(b),
                3 => src[i].wrapping_add((((a as u16) + (b as u16)) / 2) as u8),
                4 => src[i].wrapping_add(paeth(a, b, c)),
                _ => return None,
            };
        }

        match color_type {
            0 => {
                for &g in &cur {
                    rgb.extend_from_slice(&[g, g, g]);
                    alpha.push(255);
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            2 => {
                for px in cur.chunks_exact(3) {
                    rgb.extend_from_slice(px);
                    alpha.push(255);
                    rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
            3 => {
                for &idx in &cur {
                    let c = palette.get(idx as usize).copied().unwrap_or([0, 0, 0]);
                    let a = trns.get(idx as usize).copied().unwrap_or(255);
                    if a < 255 {
                        has_transparency = true;
                    }
                    rgb.extend_from_slice(&c);
                    alpha.push(a);
                    rgba.extend_from_slice(&[c[0], c[1], c[2], a]);
                }
            }
            4 => {
                for px in cur.chunks_exact(2) {
                    let g = px[0];
                    let a = px[1];
                    if a < 255 {
                        has_transparency = true;
                    }
                    rgb.extend_from_slice(&[g, g, g]);
                    alpha.push(a);
                    rgba.extend_from_slice(&[g, g, g, a]);
                }
            }
            6 => {
                for px in cur.chunks_exact(4) {
                    let a = px[3];
                    if a < 255 {
                        has_transparency = true;
                    }
                    rgb.extend_from_slice(&[px[0], px[1], px[2]]);
                    alpha.push(a);
                    rgba.extend_from_slice(px);
                }
            }
            _ => unreachable!(),
        }
        std::mem::swap(&mut prev, &mut cur);
    }

    let rgb_zlib = zlib_compress_fast(&rgb);
    let alpha_zlib = if has_transparency {
        Some(zlib_compress_fast(&alpha))
    } else {
        None
    };

    Some(DecodedImage::Png {
        width,
        height,
        rgb_zlib,
        alpha_zlib,
        rgba_pixels: rgba,
    })
}

/// Decodes raw image bytes (either PNG or JPEG).
pub fn decode_image_bytes(bytes: &[u8]) -> Option<DecodedImage> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return decode_png(bytes);
    }
    if let Some(j) = parse_jpeg(bytes) {
        return Some(DecodedImage::Jpeg {
            width: j.width as u32,
            height: j.height as u32,
            raw_jpeg: j.raw,
        });
    }
    None
}

/// Loads an image from a `data:image/...;base64,...` URI or a local filesystem path.
pub fn load_image_source(src: &str, base_dir: Option<&Path>) -> Option<DecodedImage> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("data:") || trimmed.contains("base64,") {
        let raw = base64_decode(trimmed)?;
        return decode_image_bytes(&raw);
    }
    let path = Path::new(trimmed);
    let bytes = if path.is_absolute() {
        std::fs::read(path).ok()?
    } else if let Some(dir) = base_dir {
        std::fs::read(dir.join(path)).or_else(|_| std::fs::read(path)).ok()?
    } else {
        std::fs::read(path).ok()?
    };
    decode_image_bytes(&bytes)
}

fn parse_markdown_image_line(trimmed: &str) -> Option<(String, String)> {
    if !trimmed.starts_with("![") {
        return None;
    }
    let close_br = trimmed.find("](")?;
    if !trimmed.ends_with(')') {
        return None;
    }
    let alt = trimmed[2..close_br].trim().to_string();
    let src = trimmed[close_br + 2..trimmed.len() - 1].trim().to_string();
    if src.is_empty() {
        return None;
    }
    Some((alt, src))
}

fn emit_media_directive(out: &mut String, id: usize, w_pt: u32, h_pt: u32, align: &str, caption: &str) {
    out.push_str(":::media\n");
    out.push_str(&format!("id: {id}\n"));
    out.push_str(&format!("width: {}\n", w_pt.clamp(24, 1800)));
    out.push_str(&format!("height: {}\n", h_pt.clamp(24, 1800)));
    out.push_str(&format!("align: {align}\n"));
    if !caption.is_empty() {
        out.push_str(&format!("caption: {}\n", caption.replace('\n', " ")));
    }
    out.push_str(":::\n");
}

/// Preprocesses `.rdoc` to extract:
/// - Frontmatter `font: /path/to/Font.ttf` and `watermark: ...`
/// - `:::image` blocks (`src:`, `caption:`, `width:`, `height:`, `align:`)
/// - Markdown `![caption](path_or_data_uri)` lines
/// - `:::qr` blocks (`data:`, `caption:`, `size:`, `align:`)
/// Rewrites every image & QR into a native Rattle `:::media` slot with exact aspect-preserved dimensions.
pub fn extract_rich_content(
    rdoc: &str,
    base_dir: Option<&Path>,
    override_font: Option<&str>,
    override_watermark: Option<&str>,
    logo_base64: Option<&str>,
) -> (String, RichDocAssets) {
    let mut assets = RichDocAssets::default();
    if let Some(f) = override_font.filter(|s| !s.trim().is_empty()) {
        assets.font_path = Some(f.trim().to_string());
    }
    if let Some(w) = override_watermark.filter(|s| !s.trim().is_empty()) {
        assets.watermark = Some(w.trim().to_string());
    }
    if let Some(b64) = logo_base64.filter(|s| !s.trim().is_empty()) {
        if let Some(raw) = base64_decode(b64) {
            assets.logo = decode_image_bytes(&raw);
        }
    }

    let lines: Vec<&str> = rdoc.lines().collect();
    let mut out = String::with_capacity(rdoc.len() + 256);
    let mut i = 0usize;
    let mut in_frontmatter = false;
    let mut seen_frontmatter = false;
    let mut in_code = false;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Frontmatter scanning (capture `font:` and `watermark:`)
        if i == 0 && trimmed == "---" {
            in_frontmatter = true;
            seen_frontmatter = true;
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }
        if in_frontmatter {
            if trimmed == "---" {
                in_frontmatter = false;
            } else if let Some((k, v)) = trimmed.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                let val = v.trim();
                if (kl == "font" || kl == "font_path") && assets.font_path.is_none() && !val.is_empty() {
                    assets.font_path = Some(val.to_string());
                } else if kl == "watermark" && assets.watermark.is_none() && !val.is_empty() {
                    assets.watermark = Some(val.to_string());
                }
            }
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }

        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }
        if in_code {
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }

        // `:::image` fenced block
        if trimmed.eq_ignore_ascii_case(":::image") || trimmed.to_ascii_lowercase().starts_with(":::image ") {
            let mut src = String::new();
            let mut caption = String::new();
            let mut width_opt: Option<u32> = None;
            let mut height_opt: Option<u32> = None;
            let mut align = "center".to_string();
            i += 1;
            while i < lines.len() {
                let lt = lines[i].trim();
                if lt == ":::" {
                    i += 1;
                    break;
                }
                if lt.starts_with(":::") {
                    break;
                }
                if let Some((k, v)) = lt.split_once(':') {
                    let kl = k.trim().to_ascii_lowercase();
                    let val = v.trim();
                    match kl.as_str() {
                        "src" | "path" | "url" => src = val.to_string(),
                        "caption" | "alt" => caption = val.to_string(),
                        "width" => {
                            if let Ok(n) = val.trim_end_matches("pt").trim().parse::<u32>() {
                                width_opt = Some(n);
                            }
                        }
                        "height" => {
                            if let Ok(n) = val.trim_end_matches("pt").trim().parse::<u32>() {
                                height_opt = Some(n);
                            }
                        }
                        "align" => {
                            let al = val.to_ascii_lowercase();
                            if al == "left" || al == "right" || al == "center" {
                                align = al;
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            if let Some(img) = load_image_source(&src, base_dir) {
                let (iw, ih) = img.dims();
                let (w_pt, h_pt) = match (width_opt, height_opt) {
                    (Some(w), Some(h)) => (w, h),
                    (Some(w), None) => (w, ((w as u64 * ih as u64) / iw.max(1) as u64).max(24) as u32),
                    (None, Some(h)) => (((h as u64 * iw as u64) / ih.max(1) as u64).max(24) as u32, h),
                    (None, None) => {
                        let w = iw.min(340).max(80);
                        let h = ((w as u64 * ih as u64) / iw.max(1) as u64).clamp(40, 260) as u32;
                        let w2 = ((h as u64 * iw as u64) / ih.max(1) as u64).clamp(40, 440) as u32;
                        (w2, h)
                    }
                };
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Image(img));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            }
            continue;
        }

        // `:::qr` fenced block
        if trimmed.eq_ignore_ascii_case(":::qr") || trimmed.to_ascii_lowercase().starts_with(":::qr ") {
            let mut data = String::new();
            let mut caption = String::new();
            let mut size_pt: u32 = 96;
            let mut align = "right".to_string();
            i += 1;
            while i < lines.len() {
                let lt = lines[i].trim();
                if lt == ":::" {
                    i += 1;
                    break;
                }
                if lt.starts_with(":::") {
                    break;
                }
                if let Some((k, v)) = lt.split_once(':') {
                    let kl = k.trim().to_ascii_lowercase();
                    let val = v.trim();
                    match kl.as_str() {
                        "data" | "value" | "url" | "upi" => data = val.to_string(),
                        "caption" | "label" => caption = val.to_string(),
                        "size" | "width" => {
                            if let Ok(n) = val.trim_end_matches("pt").trim().parse::<u32>() {
                                size_pt = n.clamp(48, 240);
                            }
                        }
                        "align" => {
                            let al = val.to_ascii_lowercase();
                            if al == "left" || al == "right" || al == "center" {
                                align = al;
                            }
                        }
                        _ => {}
                    }
                } else if !lt.is_empty() && data.is_empty() {
                    data = lt.to_string();
                }
                i += 1;
            }
            if let Some(qr) = encode_qr(&data) {
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Qr(qr));
                emit_media_directive(&mut out, slot_id, size_pt, size_pt, &align, &caption);
            }
            continue;
        }

        // Markdown `![caption](path_or_data_uri)` standalone line
        if let Some((alt, src)) = parse_markdown_image_line(trimmed) {
            if let Some(img) = load_image_source(&src, base_dir) {
                let (iw, ih) = img.dims();
                let w = iw.min(360).max(80);
                let h = ((w as u64 * ih as u64) / iw.max(1) as u64).clamp(40, 260) as u32;
                let w2 = ((h as u64 * iw as u64) / ih.max(1) as u64).clamp(40, 440) as u32;
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Image(img));
                emit_media_directive(&mut out, slot_id, w2, h, "center", &alt);
                i += 1;
                continue;
            }
        }

        out.push_str(line);
        out.push('\n');
        i += 1;
    }

    let _ = seen_frontmatter;
    (out, assets)
}
