#!/usr/bin/env python3
"""
Generate compact embedded glyph atlases for RattleDoc's zero-dependency PNG
rasterizer (`crates/png/src/atlas.rt`).

Uses metric-matched Liberation fonts (LiberationSans-Regular, LiberationSans-Bold,
LiberationMono-Regular), whose character advances match Adobe Standard 14
Helvetica (avg diff 1.5/1000 em), Helvetica-Bold (avg diff 1.0/1000 em), and
Courier (0.0/1000 em exact!) for 1:1 PDF-to-PNG kerning and alignment parity.

Modes:
  1. `--packed-u64-16x20` (RECOMMENDED for Rattle Stage-0):
     Renders ASCII 32..=126 into 16x20 2-bit antialiased coverage bitmaps
     (4 coverage levels: 0, 85, 170, 255) packed into 10 `u64` words per glyph:
       - 950 `u64` literals per font, 2,850 `u64` literals total (22.8 KB)
       - 2 rows of 16x2-bit pixels (32 bits/row) per `u64` word:
           word `w = gy >> 1` (`0..10`) holds rows `2*w` (low 32b) and `2*w+1` (high 32b)
           bit shift = `((gy & 1) << 5) + (gx << 1)`
           2-bit level `0..=3` = `((word >> shift) & 3) as u8`
       - Emits concrete non-generic Rattle functions:
           `glyph_sample(font_id: u8, ch: u8, gx: u32, gy: u32) -> u8` (0..=3)
           `glyph_coverage_8_8(font_id: u8, ch: u8, u88: u32, v88: u32) -> u8` (0..=255)
           `glyph_sharpen(cov: u8, dst_h: u32) -> u8` (smooth crisp edge on large upscaled titles)

Usage:
  python3 tools/gen_font_atlas.py --packed-u64-16x20 \
      --out-rt crates/png/src/atlas.rt --preview /tmp/atlas_u64_2bit_preview.png
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
from typing import Dict, List, Tuple

from PIL import Image, ImageDraw, ImageFont

FONT_PATHS = {
    "SANS": "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "SANS_BOLD": "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "MONO": "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
}

# Exact Adobe Standard 14 AFM widths (ASCII 32..=126) for preview advance alignment
HELVETICA_WIDTHS = [
    278, 278, 355, 556, 556, 889, 667, 222, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    222, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
]

HELVETICA_BOLD_WIDTHS = [
    278, 333, 474, 556, 556, 889, 722, 278, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    278, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
]

FIRST_CHAR = 32
LAST_CHAR = 126
NUM_GLYPHS = LAST_CHAR - FIRST_CHAR + 1  # 95


def rasterize_glyph_gray(
    font_path: str,
    code: int,
    cell_w: int,
    cell_h: int,
    em_px: int,
    baseline_row: int,
) -> Image.Image:
    """
    Render glyph at 4x supersampling preserving true Liberation/Helvetica left
    sidebearing and exact horizontal scale (zero artificial squeeze unless a glyph
    physically overflows cell_w).
    """
    ss = 4
    font = ImageFont.truetype(font_path, size=em_px * ss)
    pad_w = cell_w * ss * 2
    pad_h = cell_h * ss
    base_y = baseline_row * ss

    ch = chr(code)
    canvas = Image.new("L", (pad_w, pad_h), 0)
    draw = ImageDraw.Draw(canvas)
    bbox = draw.textbbox((0, base_y), ch, font=font, anchor="ls")
    # Preserve natural positive left sidebearing; only shift right if negative overhang
    x0 = -bbox[0] if bbox[0] < 0 else 0
    draw.text((x0, base_y), ch, fill=255, font=font, anchor="ls")

    ink_right = bbox[2] + x0
    if ink_right > cell_w * ss:
        crop = canvas.crop((0, 0, ink_right, pad_h))
        fitted = crop.resize((cell_w * ss, pad_h), Image.Resampling.LANCZOS)
    else:
        fitted = canvas.crop((0, 0, cell_w * ss, pad_h))
    return fitted.resize((cell_w, cell_h), Image.Resampling.LANCZOS)


# ============================================================================
# Mode 1: Packed u64 16x20 2-bit antialiased (10 u64s/glyph, 950 u64s/font)
# ============================================================================

def render_packed_u64_16x20_2bit(
    font_path: str,
    em_px: int = 15,
    baseline_row: int = 16,
) -> List[int]:
    """
    Pack each 16x20 2-bit antialiased glyph into 10 `u64` words:
      - Word `w` in 0..10 holds 2 rows: `gy = 2*w` (bits 0..31) and `2*w + 1` (bits 32..63).
      - Within each row, pixel `gx` (`0..16`) occupies 2 bits at `(gx << 1)`.
      - Bit position for `(gx, gy)` is `((gy & 1) << 5) + (gx << 1)`.
      - Quantized 2-bit level `0..=3` represents coverage `0, 85, 170, 255`.
    """
    cell_w, cell_h = 16, 20
    words: List[int] = []
    for code in range(FIRST_CHAR, LAST_CHAR + 1):
        small = rasterize_glyph_gray(font_path, code, cell_w, cell_h, em_px, baseline_row)
        px = small.load()
        for w in range(10):
            word = 0
            for r in range(2):
                gy = w * 2 + r
                row_bits = 0
                for gx in range(cell_w):
                    gray = px[gx, gy]
                    # Round 0..255 -> 0..3 cleanly
                    lvl = (gray * 3 + 127) // 255
                    row_bits |= (lvl & 3) << (gx * 2)
                word |= row_bits << (r * 32)
            words.append(word)
    assert len(words) == NUM_GLYPHS * 10
    return words


def u64_glyph_sample(atlases: Dict[str, List[int]], font_id: int, ch: int, gx: int, gy: int) -> int:
    """Exact mirror of Rattle `glyph_sample(font_id, ch, gx, gy) -> u8` (returns 0..=3)."""
    if ch < 32 or ch > 126 or gx >= 16 or gy >= 20:
        return 0
    glyph_idx = ch - 32
    word_idx = glyph_idx * 10 + (gy >> 1)
    if font_id == 1:
        word = atlases["SANS_BOLD"][word_idx]
    elif font_id == 3:
        word = atlases["MONO"][word_idx]
    else:
        word = atlases["SANS"][word_idx]
    shift = ((gy & 1) << 5) + (gx << 1)
    return (word >> shift) & 3


def u64_glyph_coverage_8_8(atlases: Dict[str, List[int]], font_id: int, ch: int, u88: int, v88: int) -> int:
    """Exact mirror of Rattle `glyph_coverage_8_8(font_id, ch, u88, v88) -> u8` (0..=255)."""
    sx0 = u88 >> 8
    sy0 = v88 >> 8
    if sx0 >= 16 or sy0 >= 20:
        return 0
    fx = u88 & 255
    fy = v88 & 255
    sx1 = sx0 + 1 if sx0 + 1 < 16 else 15
    sy1 = sy0 + 1 if sy0 + 1 < 20 else 19

    c00 = u64_glyph_sample(atlases, font_id, ch, sx0, sy0)
    c10 = u64_glyph_sample(atlases, font_id, ch, sx1, sy0)
    c01 = u64_glyph_sample(atlases, font_id, ch, sx0, sy1)
    c11 = u64_glyph_sample(atlases, font_id, ch, sx1, sy1)

    wx0 = 256 - fx
    wy0 = 256 - fy
    total = c00 * wx0 * wy0 + c10 * fx * wy0 + c01 * wx0 * fy + c11 * fx * fy
    # max(total) = 3 * 65536 = 196608; (196608 * 85) >> 16 == 255 exact!
    return (total * 85) >> 16


def glyph_sharpen(cov: int, dst_h: int) -> int:
    """
    Pure-integer smooth edge contrast boost when upscaling large headings (`dst_h >= 28`),
    turning wide bilinear ramps into crisp 1px antialiased edges while keeping small text raw.
    """
    if dst_h < 28 or cov == 0 or cov == 255:
        return cov
    lo = 56
    hi = 200
    if cov <= lo:
        return 0
    if cov >= hi:
        return 255
    return ((cov - lo) * 255) // (hi - lo)


def draw_text_u64_bilinear(
    img: Image.Image,
    atlases: Dict[str, List[int]],
    font_id: int,
    widths_afm: List[int],
    text: str,
    start_x_px: int,
    baseline_y_px: int,
    size_px: int,
    color: Tuple[int, int, int],
    em_px: int = 15,
    baseline_row: int = 16,
) -> None:
    """Reference Python mirror of pure-integer bilinear blitting over 2-bit packed u64 16x20 atlas."""
    W, H = img.size
    pix = img.load()
    cell_w, cell_h = 16, 20
    italic = font_id == 2
    dst_h = max(6, (size_px * cell_h + em_px // 2) // em_px)
    dst_w = max(4, (dst_h * cell_w + cell_h // 2) // cell_h)
    dst_base = (dst_h * baseline_row + cell_h // 2) // cell_h
    top_y = baseline_y_px - dst_base

    pen_milli_px = start_x_px * 1000
    for ch_s in text:
        code = ord(ch_s)
        if not (FIRST_CHAR <= code <= LAST_CHAR):
            code = 32
        gi = code - FIRST_CHAR
        gx0 = (pen_milli_px + 500) // 1000

        if code != 32:
            for dy in range(dst_h):
                py = top_y + dy
                if py < 0 or py >= H:
                    continue
                v88 = (dy * (cell_h - 1) * 256) // max(1, dst_h - 1)
                shear = ((dst_base - dy) * 21) // 100 if italic else 0
                for dx in range(dst_w):
                    px_x = gx0 + dx + shear
                    if px_x < 0 or px_x >= W:
                        continue
                    u88 = (dx * (cell_w - 1) * 256) // max(1, dst_w - 1)
                    cov = glyph_sharpen(
                        u64_glyph_coverage_8_8(atlases, font_id, code, u88, v88),
                        dst_h,
                    )
                    if cov > 0:
                        dr, dg, db = pix[px_x, py]
                        nr = (color[0] * cov + dr * (255 - cov) + 127) // 255
                        ng = (color[1] * cov + dg * (255 - cov) + 127) // 255
                        nb = (color[2] * cov + db * (255 - cov) + 127) // 255
                        pix[px_x, py] = (nr, ng, nb)

        pen_milli_px += widths_afm[gi] * size_px


def emit_rattle_u64_module(
    atlases: Dict[str, List[int]],
    em_px: int,
    baseline_row: int,
) -> str:
    lines = [
        "// AUTO-GENERATED by tools/gen_font_atlas.py --packed-u64-16x20",
        "// Zero-dependency embedded 16x20 2-bit antialiased glyph atlas for ASCII 32..=126.",
        "// Rendered from metric-matched LiberationSans / LiberationSans-Bold / LiberationMono",
        "// (matching Adobe Standard 14 Helvetica / Helvetica-Bold / Courier AFM widths 1:1).",
        "//",
        "// Packing layout (Stage-0 optimized: 950 u64 words/font, 22.8 KB total):",
        "//   - Each glyph occupies 10 consecutive u64 words (`glyph_idx * 10 + (gy >> 1)`).",
        "//   - Word `w` (0..10) holds 2 rows: `gy = 2*w` (low 32b) and `2*w + 1` (high 32b).",
        "//   - Pixel `(gx, gy)` is a 2-bit coverage level `0..=3` at bit `((gy & 1) << 5) + (gx << 1)`.",
        "//   - `font_id`: 0 = Sans, 1 = SansBold, 2 = SansItalic (Sans + caller shear), 3 = Mono.",
        "",
        "pub const ATLAS_W: u32 = 16;",
        "pub const ATLAS_H: u32 = 20;",
        f"pub const ATLAS_EM_PX: u32 = {em_px};",
        f"pub const ATLAS_BASELINE_ROW: u32 = {baseline_row};",
        "pub const ATLAS_GLYPH_COUNT: usize = 95;",
        "pub const ATLAS_WORDS_PER_GLYPH: usize = 10;",
        "pub const ATLAS_TOTAL_WORDS: usize = 950;",
        "",
    ]

    for name in ("SANS", "SANS_BOLD", "MONO"):
        words = atlases[name]
        assert len(words) == 950
        lines.append(f"const {name}_ATLAS: [u64; 950] = [")
        for i in range(0, len(words), 4):
            chunk = ", ".join(f"0x{w:016X}" for w in words[i : i + 4])
            lines.append(f"    {chunk},")
        lines.append("];")
        lines.append("")

    lines.extend([
        "fn atlas_word(font_id: u8, idx: usize) -> u64 {",
        "    if idx >= 950 {",
        "        return 0;",
        "    }",
        "    if font_id == 1 {",
        "        SANS_BOLD_ATLAS[idx]",
        "    } else if font_id == 3 {",
        "        MONO_ATLAS[idx]",
        "    } else {",
        "        SANS_ATLAS[idx]",
        "    }",
        "}",
        "",
        "/// Fetch all 16 2-bit pixels for row `gy` packed in a single `u32` (2 bits/px).",
        "/// Returns 0 if out of range; lets text blitter hoist atlas lookups per scanline.",
        "pub fn glyph_row_u32(font_id: u8, ch: u8, gy: u32) -> u32 {",
        "    if ch < 32 || ch > 126 || gy >= 20 {",
        "        return 0;",
        "    }",
        "    let glyph_idx: usize = (ch - 32) as usize;",
        "    let word_idx: usize = glyph_idx * 10 + ((gy >> 1) as usize);",
        "    let word: u64 = atlas_word(font_id, word_idx);",
        "    let row_shift: u32 = (gy & 1) << 5;",
        "    ((word >> row_shift) & 0xFFFFFFFF) as u32",
        "}",
        "",
        "/// Sample 2-bit antialiased glyph coverage (`0..=3`) at cell coordinates `(gx, gy)`.",
        "/// Strictly bounds-safe for all inputs.",
        "pub fn glyph_sample(font_id: u8, ch: u8, gx: u32, gy: u32) -> u8",
        "    ensures { result ≤ 3 }",
        "{",
        "    if gx >= 16 {",
        "        return 0;",
        "    }",
        "    let row: u32 = glyph_row_u32(font_id, ch, gy);",
        "    ((row >> (gx << 1)) & 3) as u8",
        "}",
        "",
        "/// Pure-integer 8.8 fixed-point 2x2 bilinear alpha coverage lookup.",
        "/// `u88` is in `0..=(15 << 8)` and `v88` is in `0..=(19 << 8)`.",
        "/// Returns smooth antialiased coverage in `0..=255`.",
        "pub fn glyph_coverage_8_8(font_id: u8, ch: u8, u88: u32, v88: u32) -> u8",
        "    ensures { result ≤ 255 }",
        "{",
        "    let sx0: u32 = u88 >> 8;",
        "    let sy0: u32 = v88 >> 8;",
        "    if sx0 >= 16 || sy0 >= 20 {",
        "        return 0;",
        "    }",
        "    let fx: u32 = u88 & 255;",
        "    let fy: u32 = v88 & 255;",
        "    let sx1: u32 = if sx0 + 1 < 16 { sx0 + 1 } else { 15 };",
        "    let sy1: u32 = if sy0 + 1 < 20 { sy0 + 1 } else { 19 };",
        "",
        "    let c00: u32 = glyph_sample(font_id, ch, sx0, sy0) as u32;",
        "    let c10: u32 = glyph_sample(font_id, ch, sx1, sy0) as u32;",
        "    let c01: u32 = glyph_sample(font_id, ch, sx0, sy1) as u32;",
        "    let c11: u32 = glyph_sample(font_id, ch, sx1, sy1) as u32;",
        "",
        "    let wx0: u32 = 256 - fx;",
        "    let wy0: u32 = 256 - fy;",
        "    let sum: u32 = c00 * wx0 * wy0 + c10 * fx * wy0 + c01 * wx0 * fy + c11 * fx * fy;",
        "    ((sum * 85) >> 16) as u8",
        "}",
        "",
        "/// Smooth edge sharpening for upscaled large headings (`dst_h >= 28`).",
        "pub fn glyph_sharpen(cov: u8, dst_h: u32) -> u8",
        "    ensures { result ≤ 255 }",
        "{",
        "    if dst_h < 28 || cov == 0 || cov == 255 {",
        "        return cov;",
        "    }",
        "    let c: u32 = cov as u32;",
        "    if c <= 56 {",
        "        0",
        "    } else if c >= 200 {",
        "        255",
        "    } else {",
        "        (((c - 56) * 255) / 144) as u8",
        "    }",
        "}",
        "",
    ])
    return "\n".join(lines)


def main() -> None:
    ap = argparse.ArgumentParser(description="Generate compact Rattle embedded font atlas")
    ap.add_argument(
        "--packed-u64-16x20",
        action="store_true",
        default=True,
        help="Emit Stage-0 optimized 16x20 2-bit antialiased atlas packed as 10 u64s/glyph (22.8 KB total)",
    )
    ap.add_argument("--em", type=int, default=15, help="Canonical em size in px (default: 15)")
    ap.add_argument("--baseline", type=int, default=16, help="Baseline row in cell (default: 16)")
    ap.add_argument("--out-rt", type=str, default="", help="Output path for Rattle .rt file")
    ap.add_argument("--preview", type=str, default="", help="Output path for legibility preview PNG")
    args = ap.parse_args()

    for fpath in FONT_PATHS.values():
        if not os.path.exists(fpath):
            raise FileNotFoundError(f"Missing font file: {fpath}")

    atlases: Dict[str, List[int]] = {}
    for name, fpath in FONT_PATHS.items():
        atlases[name] = render_packed_u64_16x20_2bit(fpath, args.em, args.baseline)
    total_words = sum(len(v) for v in atlases.values())
    total_bytes = total_words * 8
    print(
        f"Generated 3 packed-u64 2-bit 16x20 Liberation atlases: 950 u64s/font, "
        f"{total_words:,} u64s total ({total_bytes:,} bytes / {total_bytes / 1024:.1f} KB)"
    )

    if args.out_rt:
        out_path = Path(args.out_rt)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(emit_rattle_u64_module(atlases, args.em, args.baseline))
        print(f"Wrote Rattle atlas module: {out_path}")

    if args.preview:
        img = Image.new("RGB", (1120, 520), (255, 255, 255))
        mono_w = [600] * NUM_GLYPHS
        samples = [
            (1, HELVETICA_BOLD_WIDTHS, 38, (15, 23, 42), "Formally Verified Document Layout", 54),
            (1, HELVETICA_BOLD_WIDTHS, 24, (12, 74, 110), "Slide Export INVOICE TERMS AFM WeasyPrint +AnTT", 102),
            (0, HELVETICA_WIDTHS, 24, (37, 99, 235), "Slide Export INVOICE TERMS AFM WeasyPrint +AnTT", 142),
            (0, HELVETICA_WIDTHS, 16, (30, 41, 59), "16px Sans: Slide Export INVOICE TERMS AFM WeasyPrint +AnTT ($19,230.61)", 186),
            (1, HELVETICA_BOLD_WIDTHS, 16, (15, 23, 42), "16px Bold: KPI Metrics | 2.8 ms | 6.2 ms | 0.96 MB | 100% Verified", 220),
            (2, HELVETICA_WIDTHS, 16, (100, 116, 139), "16px Italic: Zero-dependency vector PDF 1.4 & PNG slide rendering!", 254),
            (3, mono_w, 16, (12, 74, 110), "16px Mono: #[total] fn glyph_coverage_8_8(f: u8, c: u8) -> u8", 292),
            (0, HELVETICA_WIDTHS, 12, (30, 41, 59), "12px Sans: SLIDE PNG EXPORT | BINARY FOOTPRINT | CORE PROOF SCOPE | INV-2026-0419", 332),
            (1, HELVETICA_BOLD_WIDTHS, 12, (15, 23, 42), "12px Bold: Crate | Responsibility | Target LOC | Latency | Primary Formal Invariant", 360),
            (3, mono_w, 12, (12, 74, 110), "12px Mono: let shift: u32 = ((gy & 1) << 5) + (gx << 1); ((word >> shift) & 3) as u8", 388),
            (0, HELVETICA_WIDTHS, 16, (15, 23, 42), "ASCII: !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ", 436),
            (0, HELVETICA_WIDTHS, 16, (15, 23, 42), "       [\\]^_`abcdefghijklmnopqrstuvwxyz{|}~", 470),
        ]
        for fid, widths, sz, col, txt, y in samples:
            draw_text_u64_bilinear(img, atlases, fid, widths, txt, 28, y, sz, col, args.em, args.baseline)
        prev_path = Path(args.preview)
        prev_path.parent.mkdir(parents=True, exist_ok=True)
        img.save(prev_path)
        print(f"Wrote legibility preview: {prev_path}")


if __name__ == "__main__":
    main()
