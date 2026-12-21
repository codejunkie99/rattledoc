//! Pure-Rust zero-dependency inline PNG + JPEG decoder and rich block preprocessor.
//! - Decodes ALL standard PNG bit depths (1, 2, 4, 8, 16-bit), ALL color types (Gray, RGB,
//!   Indexed PLTE + tRNS, GrayAlpha, RGBA), AND both non-interlaced and Adam7 interlaced PNGs!
//! - Parses Baseline/Progressive Grayscale/RGB/CMYK JPEG headers for zero-recompression PDF `/DCTDecode`.
//! - Rewrites `:::image`, Markdown `![caption](src)`, and `:::qr` blocks into native Rattle `:::media` slots.

use crate::deflate::{zlib_compress_fast, zlib_decompress};
use crate::media::{base64_decode, parse_jpeg};
use crate::qr::{encode_qr, QrMatrix};
use crate::svg_embed::{parse_svg, VectorSvg};
use std::path::Path;
use std::vec::Vec;

#[derive(Clone)]
pub enum DecodedImage {
    Jpeg {
        width: u32,
        height: u32,
        components: u8,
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
    Svg(VectorSvg),
    Math(crate::math_render::MathLayout),
}

#[derive(Default, Clone)]
pub struct RichDocAssets {
    pub slots: Vec<MediaSlotAsset>,
    pub font_path: Option<String>,
    pub watermark: Option<String>,
    pub logo: Option<DecodedImage>,
    pub links: Vec<(String, String)>,
    pub doc_title: Option<String>,
    pub pdfa3: bool,
    pub attachments: Vec<crate::pdfa_facturx::PdfAttachment>,
    pub encrypt: Option<crate::pdf_crypto::PdfEncryptOptions>,
    pub sign: Option<crate::pdf_crypto::PdfSignOptions>,
    pub outlines: Vec<crate::doc_features::DocHeading>,
    pub internal_links: Vec<crate::doc_features::InternalLink>,
    pub code_blocks: Vec<(String, Vec<String>)>,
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

fn channels_for_color_type(color_type: u8) -> Option<usize> {
    match color_type {
        0 => Some(1), // Gray
        2 => Some(3), // RGB
        3 => Some(1), // Indexed
        4 => Some(2), // GrayAlpha
        6 => Some(4), // RGBA
        _ => None,
    }
}

fn unfilter_pass(
    raw: &[u8],
    offset: &mut usize,
    pass_w: usize,
    pass_h: usize,
    bit_depth: u8,
    channels: usize,
) -> Option<Vec<u8>> {
    if pass_w == 0 || pass_h == 0 {
        return Some(Vec::new());
    }
    let bits_per_pixel = (bit_depth as usize) * channels;
    let stride = (pass_w * bits_per_pixel + 7) / 8;
    let bpp = (bits_per_pixel + 7) / 8; // filter byte offset (min 1)
    let needed = pass_h * (stride + 1);
    if *offset + needed > raw.len() {
        return None;
    }
    let mut out = vec![0u8; pass_h * stride];
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    for y in 0..pass_h {
        let row_off = *offset + y * (stride + 1);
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
        out[y * stride..(y + 1) * stride].copy_from_slice(&cur);
        std::mem::swap(&mut prev, &mut cur);
    }
    *offset += needed;
    Some(out)
}

fn decode_pixel_from_row(
    row: &[u8],
    x: usize,
    color_type: u8,
    bit_depth: u8,
    palette: &[[u8; 3]],
    trns: &[u8],
) -> [u8; 4] {
    match (color_type, bit_depth) {
        (0, 1 | 2 | 4) => {
            let bd = bit_depth as usize;
            let ppb = 8 / bd;
            let byte = row[x / ppb];
            let shift = 8 - bd - (x % ppb) * bd;
            let mask = (1u8 << bd) - 1;
            let val = (byte >> shift) & mask;
            let g = ((val as u32) * 255 / (mask as u32)) as u8;
            [g, g, g, 255]
        }
        (0, 8) => {
            let g = row[x];
            [g, g, g, 255]
        }
        (0, 16) => {
            let g = row[x * 2];
            [g, g, g, 255]
        }
        (2, 8) => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255],
        (2, 16) => [row[x * 6], row[x * 6 + 2], row[x * 6 + 4], 255],
        (3, 1 | 2 | 4) => {
            let bd = bit_depth as usize;
            let ppb = 8 / bd;
            let byte = row[x / ppb];
            let shift = 8 - bd - (x % ppb) * bd;
            let idx = ((byte >> shift) & ((1u8 << bd) - 1)) as usize;
            let c = palette.get(idx).copied().unwrap_or([0, 0, 0]);
            let a = trns.get(idx).copied().unwrap_or(255);
            [c[0], c[1], c[2], a]
        }
        (3, 8) => {
            let idx = row[x] as usize;
            let c = palette.get(idx).copied().unwrap_or([0, 0, 0]);
            let a = trns.get(idx).copied().unwrap_or(255);
            [c[0], c[1], c[2], a]
        }
        (4, 8) => {
            let g = row[x * 2];
            [g, g, g, row[x * 2 + 1]]
        }
        (4, 16) => {
            let g = row[x * 4];
            [g, g, g, row[x * 4 + 2]]
        }
        (6, 8) => [row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]],
        (6, 16) => [row[x * 8], row[x * 8 + 2], row[x * 8 + 4], row[x * 8 + 6]],
        _ => [0, 0, 0, 255],
    }
}

/// Decodes ANY standard PNG (bit depths 1/2/4/8/16, color types 0/2/3/4/6, non-interlaced or Adam7 interlaced).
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
            b"tRNS" => trns.extend_from_slice(chunk),
            b"IDAT" => idat.extend_from_slice(chunk),
            b"IEND" => break,
            _ => {}
        }
        pos = cstart + len + 4;
    }

    if width == 0 || height == 0 || width > 8192 || height > 8192 || interlace > 1 {
        return None;
    }
    if !matches!(bit_depth, 1 | 2 | 4 | 8 | 16) {
        return None;
    }
    let channels = channels_for_color_type(color_type)?;
    let raw = zlib_decompress(&idat)?;

    let w = width as usize;
    let h = height as usize;
    let px_count = w * h;
    let mut rgba = vec![0u8; px_count * 4];
    let mut off = 0usize;

    if interlace == 0 {
        let rows = unfilter_pass(&raw, &mut off, w, h, bit_depth, channels)?;
        let stride = (w * (bit_depth as usize) * channels + 7) / 8;
        for y in 0..h {
            let row = &rows[y * stride..(y + 1) * stride];
            for x in 0..w {
                let px = decode_pixel_from_row(row, x, color_type, bit_depth, &palette, &trns);
                let di = (y * w + x) * 4;
                rgba[di..di + 4].copy_from_slice(&px);
            }
        }
    } else {
        // Adam7 7-pass interlace decoder
        const X0: [usize; 7] = [0, 4, 0, 2, 0, 1, 0];
        const Y0: [usize; 7] = [0, 0, 4, 0, 2, 0, 1];
        const DX: [usize; 7] = [8, 8, 4, 4, 2, 2, 1];
        const DY: [usize; 7] = [8, 8, 8, 4, 4, 2, 2];
        for pass in 0..7 {
            if w <= X0[pass] || h <= Y0[pass] {
                continue;
            }
            let pw = (w - X0[pass] + DX[pass] - 1) / DX[pass];
            let ph = (h - Y0[pass] + DY[pass] - 1) / DY[pass];
            let rows = unfilter_pass(&raw, &mut off, pw, ph, bit_depth, channels)?;
            let stride = (pw * (bit_depth as usize) * channels + 7) / 8;
            for py in 0..ph {
                let row = &rows[py * stride..(py + 1) * stride];
                let dst_y = Y0[pass] + py * DY[pass];
                for px_i in 0..pw {
                    let dst_x = X0[pass] + px_i * DX[pass];
                    let px = decode_pixel_from_row(row, px_i, color_type, bit_depth, &palette, &trns);
                    let di = (dst_y * w + dst_x) * 4;
                    rgba[di..di + 4].copy_from_slice(&px);
                }
            }
        }
    }

    let mut rgb = Vec::with_capacity(px_count * 3);
    let mut alpha = Vec::with_capacity(px_count);
    let mut has_transparency = false;
    for px in rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3]);
        alpha.push(px[3]);
        if px[3] < 255 {
            has_transparency = true;
        }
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
            width: j.width,
            height: j.height,
            components: j.components,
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

/// Loads a vector SVG from a `.svg` file, `data:image/svg+xml`, or raw `<svg>` markup.
pub fn load_svg_source(src: &str, base_dir: Option<&Path>) -> Option<VectorSvg> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("<svg") {
        return parse_svg(trimmed);
    }
    if trimmed.starts_with("data:image/svg+xml") {
        if trimmed.contains("base64,") {
            let raw = base64_decode(trimmed)?;
            let xml = String::from_utf8(raw).ok()?;
            return parse_svg(&xml);
        } else if let Some((_, payload)) = trimmed.split_once(',') {
            return parse_svg(payload);
        }
    }
    if trimmed.to_ascii_lowercase().ends_with(".svg") {
        let path = Path::new(trimmed);
        let bytes = if path.is_absolute() {
            std::fs::read(path).ok()?
        } else if let Some(dir) = base_dir {
            std::fs::read(dir.join(path)).or_else(|_| std::fs::read(path)).ok()?
        } else {
            std::fs::read(path).ok()?
        };
        let xml = String::from_utf8(bytes).ok()?;
        return parse_svg(&xml);
    }
    None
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

fn fit_vector_dims(w: f64, h: f64) -> (u32, u32) {
    let cw = w.max(16.0);
    let ch = h.max(16.0);
    let w_pt = (cw.round() as u32).clamp(80, 480);
    let h_pt = ((w_pt as f64 * ch / cw).round() as u32).clamp(40, 380);
    (w_pt, h_pt)
}

pub fn extract_rich_content(
    rdoc: &str,
    base_dir: Option<&Path>,
    override_font: Option<&str>,
    override_watermark: Option<&str>,
    logo_base64: Option<&str>,
) -> (String, RichDocAssets) {
    extract_rich_content_at_frame(rdoc, base_dir, override_font, override_watermark, logo_base64, 0.0)
}

pub fn extract_rich_content_at_frame(
    rdoc: &str,
    base_dir: Option<&Path>,
    override_font: Option<&str>,
    override_watermark: Option<&str>,
    logo_base64: Option<&str>,
    frame_ms: f64,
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
    let mut in_code = false;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if i == 0 && trimmed == "---" {
            in_frontmatter = true;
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

        // Inline raw `<svg ...>...</svg>` block directly in .rdoc or compiled from HTML
        if trimmed.starts_with("<svg") {
            let mut svg_buf = String::from(trimmed);
            i += 1;
            while !svg_buf.contains("</svg>") && i < lines.len() {
                svg_buf.push('\n');
                svg_buf.push_str(lines[i]);
                i += 1;
            }
            if let Some(svg) = parse_svg(&svg_buf) {
                let w_pt = (svg.vb_w.round() as u32).clamp(32, 420);
                let h_pt = ((w_pt as f64 * svg.vb_h / svg.vb_w.max(1.0)).round() as u32).clamp(24, 280);
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, "left", "");
            }
            continue;
        }

        if trimmed.eq_ignore_ascii_case(":::svg") || trimmed.to_ascii_lowercase().starts_with(":::svg ") {
            let mut width_opt: Option<u32> = None;
            let mut height_opt: Option<u32> = None;
            let mut align = "center".to_string();
            let mut caption = String::new();
            let mut svg_buf = String::new();
            i += 1;
            while i < lines.len() {
                let lt = lines[i].trim();
                if lt == ":::" {
                    i += 1;
                    break;
                }
                if svg_buf.is_empty() && !lt.starts_with('<') {
                    if let Some((k, v)) = lt.split_once(':') {
                        let kl = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match kl.as_str() {
                            "width" => { width_opt = val.trim_end_matches("pt").trim().parse().ok(); }
                            "height" => { height_opt = val.trim_end_matches("pt").trim().parse().ok(); }
                            "align" => {
                                let al = val.to_ascii_lowercase();
                                if al == "left" || al == "right" || al == "center" { align = al; }
                            }
                            "caption" => caption = val.to_string(),
                            _ => {}
                        }
                        i += 1;
                        continue;
                    }
                }
                svg_buf.push_str(lines[i]);
                svg_buf.push('\n');
                i += 1;
            }
            if let Some(svg) = parse_svg(&svg_buf) {
                let iw = svg.vb_w.max(1.0);
                let ih = svg.vb_h.max(1.0);
                let (w_pt, h_pt) = match (width_opt, height_opt) {
                    (Some(w), Some(h)) => (w, h),
                    (Some(w), None) => (w, ((w as f64 * ih / iw).round() as u32).max(24)),
                    (None, Some(h)) => (((h as f64 * iw / ih).round() as u32).max(24), h),
                    (None, None) => {
                        let w = (iw.round() as u32).clamp(48, 360);
                        let h = ((w as f64 * ih / iw).round() as u32).clamp(24, 260);
                        (w, h)
                    }
                };
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            }
            continue;
        }

        if trimmed.eq_ignore_ascii_case(":::canvas") || trimmed.to_ascii_lowercase().starts_with(":::canvas ") {
            let mut w = 480.0_f64;
            let mut h = 220.0_f64;
            let mut block_frame: Option<f64> = None;
            let mut align = "center".to_string();
            let mut caption = String::new();
            let mut script_buf = String::new();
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
                if script_buf.is_empty() {
                    if lt.is_empty() {
                        i += 1;
                        continue;
                    }
                    if let Some((k, v)) = lt.split_once(':') {
                        let kl = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match kl.as_str() {
                            "width" => {
                                if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                    w = n.clamp(32.0, 2400.0);
                                }
                                i += 1;
                                continue;
                            }
                            "height" => {
                                if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                    h = n.clamp(32.0, 2400.0);
                                }
                                i += 1;
                                continue;
                            }
                            "frame" | "frame_ms" => {
                                if let Ok(ms) = val.trim_end_matches("ms").trim().parse::<f64>() {
                                    block_frame = Some(ms);
                                }
                                i += 1;
                                continue;
                            }
                            "align" => {
                                let al = val.to_ascii_lowercase();
                                if al == "left" || al == "right" || al == "center" {
                                    align = al;
                                }
                                i += 1;
                                continue;
                            }
                            "caption" => {
                                caption = val.to_string();
                                i += 1;
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
                script_buf.push_str(lines[i]);
                script_buf.push('\n');
                i += 1;
            }
            if !script_buf.trim().is_empty() {
                let effective_frame = block_frame.unwrap_or(frame_ms);
                let svg = crate::canvas_2d::eval_canvas_js(w, h, &script_buf, effective_frame);
                let (w_pt, h_pt) = fit_vector_dims(w, h);
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            }
            continue;
        }

        if trimmed.eq_ignore_ascii_case(":::chartjs") || trimmed.to_ascii_lowercase().starts_with(":::chartjs ") {
            let mut w = 480.0_f64;
            let mut h = 220.0_f64;
            let mut align = "center".to_string();
            let mut caption = String::new();
            let mut cfg_buf = String::new();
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
                if cfg_buf.is_empty() && !lt.starts_with('{') {
                    if lt.is_empty() {
                        i += 1;
                        continue;
                    }
                    if let Some((k, v)) = lt.split_once(':') {
                        let kl = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match kl.as_str() {
                            "width" => {
                                if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                    w = n.clamp(32.0, 2400.0);
                                }
                                i += 1;
                                continue;
                            }
                            "height" => {
                                if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                    h = n.clamp(32.0, 2400.0);
                                }
                                i += 1;
                                continue;
                            }
                            "align" => {
                                let al = val.to_ascii_lowercase();
                                if al == "left" || al == "right" || al == "center" {
                                    align = al;
                                }
                                i += 1;
                                continue;
                            }
                            "caption" => {
                                caption = val.to_string();
                                i += 1;
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
                cfg_buf.push_str(lines[i]);
                cfg_buf.push('\n');
                i += 1;
            }
            if let Some(svg) = crate::canvas_2d::compile_chartjs(w, h, &cfg_buf) {
                let (w_pt, h_pt) = fit_vector_dims(w, h);
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            } else {
                eprintln!("rattledoc warning: failed to compile :::chartjs config block");
            }
            continue;
        }

        if trimmed.eq_ignore_ascii_case(":::3d")
            || trimmed.to_ascii_lowercase().starts_with(":::3d ")
            || trimmed.eq_ignore_ascii_case(":::webgl")
            || trimmed.to_ascii_lowercase().starts_with(":::webgl ")
        {
            let mut w = 460.0_f64;
            let mut h = 240.0_f64;
            let mut block_frame: Option<f64> = None;
            let mut align = "center".to_string();
            let mut caption = String::new();
            let mut body_buf = String::new();
            let inline_arg = trimmed
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if !inline_arg.is_empty() {
                body_buf.push_str(&format!("scene: {inline_arg}\n"));
            }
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
                        "width" => {
                            if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                w = n.clamp(32.0, 2400.0);
                            }
                        }
                        "height" => {
                            if let Ok(n) = val.trim_end_matches("px").trim_end_matches("pt").trim().parse::<f64>() {
                                h = n.clamp(32.0, 2400.0);
                            }
                        }
                        "frame" | "frame_ms" => {
                            if let Ok(ms) = val.trim_end_matches("ms").trim().parse::<f64>() {
                                block_frame = Some(ms);
                            }
                        }
                        "align" => {
                            let al = val.to_ascii_lowercase();
                            if al == "left" || al == "right" || al == "center" {
                                align = al;
                            }
                        }
                        "caption" => {
                            caption = val.to_string();
                        }
                        _ => {}
                    }
                }
                body_buf.push_str(lines[i]);
                body_buf.push('\n');
                i += 1;
            }
            let effective_frame = block_frame.unwrap_or(frame_ms);
            let svg = crate::canvas_2d::compile_3d_scene(w, h, &body_buf, effective_frame);
            let (w_pt, h_pt) = fit_vector_dims(w, h);
            let slot_id = assets.slots.len();
            assets.slots.push(MediaSlotAsset::Svg(svg));
            emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            continue;
        }

        if trimmed.eq_ignore_ascii_case(":::math") || trimmed.to_ascii_lowercase().starts_with(":::math ") {
            let mut expr_lines = Vec::new();
            let mut caption = String::new();
            let mut tag_opt: Option<String> = None;
            let mut base_sz = 13.0_f64;
            let inline_tag = trimmed[7..].trim();
            if !inline_tag.is_empty() {
                tag_opt = Some(inline_tag.to_string());
            }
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
                if expr_lines.is_empty() {
                    if let Some((k, v)) = lt.split_once(':') {
                        let kl = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match kl.as_str() {
                            "tag" | "number" | "label" => { tag_opt = Some(val.to_string()); i += 1; continue; }
                            "caption" => { caption = val.to_string(); i += 1; continue; }
                            "size" => { if let Ok(s) = val.trim_end_matches("pt").trim().parse::<f64>() { base_sz = s.clamp(9.0, 24.0); } i += 1; continue; }
                            _ => {}
                        }
                    }
                }
                if !lt.is_empty() {
                    expr_lines.push(lt);
                }
                i += 1;
            }
            let latex = expr_lines.join(" ");
            if !latex.is_empty() {
                let layout = crate::math_render::layout_display_math(&latex, base_sz, tag_opt.as_deref());
                let w_pt = (layout.width_pt.ceil() as u32 + if layout.tag.is_some() { 56 } else { 16 }).clamp(160, 480);
                let h_pt = (layout.height_pt.ceil() as u32 + 12).clamp(32, 240);
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Math(layout));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, "center", &caption);
            }
            continue;
        }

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
            if let Some(svg) = load_svg_source(&src, base_dir) {
                let iw = svg.vb_w.max(1.0);
                let ih = svg.vb_h.max(1.0);
                let (w_pt, h_pt) = match (width_opt, height_opt) {
                    (Some(w), Some(h)) => (w, h),
                    (Some(w), None) => (w, ((w as f64 * ih / iw).round() as u32).max(24)),
                    (None, Some(h)) => (((h as f64 * iw / ih).round() as u32).max(24), h),
                    (None, None) => {
                        let w = (iw.round() as u32).clamp(48, 340);
                        let h = ((w as f64 * ih / iw).round() as u32).clamp(24, 260);
                        (w, h)
                    }
                };
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, &align, &caption);
            } else if let Some(img) = load_image_source(&src, base_dir) {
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
            } else {
                eprintln!("rattledoc warning: failed to load or decode image '{}'", src);
            }
            continue;
        }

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
            } else {
                eprintln!("rattledoc warning: QR payload ({} bytes) exceeded max Version 20 capacity", data.len());
            }
            continue;
        }

        if let Some((alt, src)) = parse_markdown_image_line(trimmed) {
            if let Some(svg) = load_svg_source(&src, base_dir) {
                let w_pt = (svg.vb_w.round() as u32).clamp(48, 360);
                let h_pt = ((w_pt as f64 * svg.vb_h / svg.vb_w.max(1.0)).round() as u32).clamp(24, 260);
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Svg(svg));
                emit_media_directive(&mut out, slot_id, w_pt, h_pt, "center", &alt);
                i += 1;
                continue;
            } else if let Some(img) = load_image_source(&src, base_dir) {
                let (iw, ih) = img.dims();
                let w = iw.min(360).max(80);
                let h = ((w as u64 * ih as u64) / iw.max(1) as u64).clamp(40, 260) as u32;
                let w2 = ((h as u64 * iw as u64) / ih.max(1) as u64).clamp(40, 440) as u32;
                let slot_id = assets.slots.len();
                assets.slots.push(MediaSlotAsset::Image(img));
                emit_media_directive(&mut out, slot_id, w2, h, "center", &alt);
                i += 1;
                continue;
            } else {
                eprintln!("rattledoc warning: failed to load or decode image '{}'", src);
            }
        }

        out.push_str(line);
        out.push('\n');
        i += 1;
    }

    (out, assets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_canvas_chartjs_3d_and_webgl_blocks_at_frame() {
        let rdoc = r#"---
title: Vector Graphics Test
---

:::canvas
width: 640
height: 320
caption: Live Harmonic Wave
ctx.fillStyle = '#0B0E14';
ctx.fillRect(0, 0, width, height);
ctx.fillStyle = '#FFFFFF';
ctx.fillText('t=' + frame, 20, 30);
:::

:::chartjs
width: 500
height: 250
caption: Revenue Mix
{
  type: 'line',
  data: {
    labels: ['Q1', 'Q2', 'Q3', 'Q4'],
    datasets: [{ label: 'ARR', data: [100, 180, 290, 420], borderColor: '#2563EB' }]
  }
}
:::

:::3d
width: 480
height: 240
scene: surface
title: Volatility Surface
caption: Shaded 3D Mesh
:::

:::webgl
width: 400
height: 200
frame: 1200
scene: torus
title: Torus Override
:::
"#;

        let (out_500, assets_500) = extract_rich_content_at_frame(rdoc, None, None, None, None, 500.0);
        assert_eq!(assets_500.slots.len(), 4);

        // Slot 0: :::canvas (640x320 -> 480x240 exact 2:1 aspect ratio, uses frame_ms=500)
        assert!(out_500.contains(":::media\nid: 0\nwidth: 480\nheight: 240\nalign: center\ncaption: Live Harmonic Wave\n:::"));
        match &assets_500.slots[0] {
            MediaSlotAsset::Svg(svg) => {
                assert_eq!(svg.vb_w, 640.0);
                assert_eq!(svg.vb_h, 320.0);
                assert!(svg.labels.iter().any(|l| l.text == "t=500"));
            }
            _ => panic!("expected Svg asset for :::canvas"),
        }

        // Slot 1: :::chartjs
        assert!(out_500.contains(":::media\nid: 1\nwidth: 480\nheight: 240\nalign: center\ncaption: Revenue Mix\n:::"));
        match &assets_500.slots[1] {
            MediaSlotAsset::Svg(svg) => {
                assert!(svg.labels.iter().any(|l| l.text == "Q4"));
                assert!(svg.pdf_ops.contains("S Q\n"));
            }
            _ => panic!("expected Svg asset for :::chartjs"),
        }

        // Slot 2: :::3d uses frame_ms=500
        let yaw_500 = match &assets_500.slots[2] {
            MediaSlotAsset::Svg(svg) => {
                assert!(svg.labels.iter().any(|l| l.text == "Volatility Surface"));
                svg.labels.last().map(|l| l.text.clone()).unwrap_or_default()
            }
            _ => panic!("expected Svg asset for :::3d"),
        };

        // Slot 3: :::webgl overrides frame_ms with block frame: 1200
        let yaw_webgl_override = match &assets_500.slots[3] {
            MediaSlotAsset::Svg(svg) => {
                assert!(svg.labels.iter().any(|l| l.text == "Torus Override"));
                svg.labels.last().map(|l| l.text.clone()).unwrap_or_default()
            }
            _ => panic!("expected Svg asset for :::webgl"),
        };

        // Compare with frame_ms = 0 via extract_rich_content delegation
        let (_, assets_0) = extract_rich_content(rdoc, None, None, None, None);
        assert_eq!(assets_0.slots.len(), 4);
        match &assets_0.slots[0] {
            MediaSlotAsset::Svg(svg) => assert!(svg.labels.iter().any(|l| l.text == "t=0")),
            _ => panic!("expected Svg asset for :::canvas at frame 0"),
        }
        let yaw_0 = match &assets_0.slots[2] {
            MediaSlotAsset::Svg(svg) => svg.labels.last().map(|l| l.text.clone()).unwrap_or_default(),
            _ => panic!("expected Svg asset for :::3d at frame 0"),
        };
        assert_ne!(yaw_0, yaw_500, "3D scene should rotate deterministically with frame_ms");

        let yaw_webgl_at_0 = match &assets_0.slots[3] {
            MediaSlotAsset::Svg(svg) => svg.labels.last().map(|l| l.text.clone()).unwrap_or_default(),
            _ => panic!("expected Svg asset for :::webgl at frame 0"),
        };
        assert_eq!(yaw_webgl_override, yaw_webgl_at_0, "block-level frame: should override global frame_ms");
    }
}
