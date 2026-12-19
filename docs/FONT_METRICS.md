# Standard 14 PDF Font Metrics & Embedded Raster Glyph Atlas Specification

This document is the authoritative metric reference for the Rattle PDF / Slide / Report Layout Engine (`crates/metrics`, `crates/layout`, `crates/pdf`, and `crates/png`). Every character advance width below is extracted directly from the Adobe Standard 14 AFM (Adobe Font Metrics) files in **1/1000 em** units (`u16`).

Using exact integer AFM tables guarantees:
1. **Zero floating-point nondeterminism** across layout, PDF emission, and PNG rasterization.
2. **Exact agreement** between line wrapping, table column auto-sizing, right/center alignment, and PDF viewers' built-in Standard 14 Type 1 font rendering.
3. **Trivial overflow and bounds proofs in AnTT**, since all widths lie in a small positive natural-number range (`222..=1015`).

---

## 1. Font Identifiers & Vertical Metrics

We expose four Standard 14 Type 1 fonts (all encoded with `/WinAnsiEncoding`):

| `FontId` | Enum Variant | PDF Resource | PDF `/BaseFont` | Width Table | Fixed Pitch |
|---:|---|---|---|---|---|
| `0` | `FontId::Sans` | `/F1` | `/Helvetica` | `HELVETICA_WIDTHS` | No |
| `1` | `FontId::SansBold` | `/F2` | `/Helvetica-Bold` | `HELVETICA_BOLD_WIDTHS` | No |
| `2` | `FontId::SansItalic` | `/F3` | `/Helvetica-Oblique` | `HELVETICA_WIDTHS` (identical to Regular) | No |
| `3` | `FontId::Mono` | `/F4` | `/Courier` | Constant `600` | Yes |

### Vertical Metrics (in 1/1000 em units)

| Metric | Helvetica | Helvetica-Bold | Helvetica-Oblique | Courier |
|---|---:|---:|---:|---:|
| `Ascender` | `718` | `718` | `718` | `629` |
| `Descender` | `-207` | `-207` | `-207` | `-157` |
| `CapHeight` | `718` | `718` | `718` | `562` |
| `XHeight` | `523` | `532` | `523` | `426` |
| `UnderlinePosition` | `-100` | `-100` | `-100` | `-100` |
| `UnderlineThickness` | `50` | `50` | `50` | `50` |
| `ItalicAngle` | `0` | `0` | `-12` | `0` |
| `FontBBox` | `-166 -225 1000 931` | `-170 -228 1003 962` | `-170 -225 1116 931` | `-23 -250 715 805` |

### Baseline Positioning Formula (Top-Down Centipoints)

Let `font_size_cpt` be the font size in centipoints (`1 pt = 100 cpt`, clamped to `[400, 14400]`), and let `line_height_cpt` be the line box height (default `line_height_cpt = (font_size_cpt * leading_pct) / 100`, where `leading_pct = 140` for body prose, `120` for headings, `130` for code/tables).

For a line box whose top edge is `line_top_y`:

```
ascent_cpt   = (ascender_afm * font_size_cpt + 500) / 1000
descent_cpt  = (abs_descender_afm * font_size_cpt + 500) / 1000
glyph_h_cpt  = ascent_cpt + descent_cpt
half_lead    = if line_height_cpt > glyph_h_cpt { (line_height_cpt - glyph_h_cpt) / 2 } else { 0 }
baseline_y   = line_top_y + half_lead + ascent_cpt
```

For `Helvetica` (`ascender = 718`, `abs_descender = 207`), `glyph_h_cpt ≈ 0.925 * font_size_cpt`, guaranteeing:
- `line_top_y <= baseline_y <= line_top_y + line_height_cpt` whenever `line_height_cpt >= font_size_cpt` (pure `ℕ` arithmetic, zero underflow).

---

## 2. Exact Standard 14 AFM Width Tables (ASCII 32..=126)

All 95 printable ASCII code points (`0x20` = 32 through `0x7E` = 126). Any byte outside `32..=126` (control characters or sanitized non-ASCII fallback) maps to the space width (`278` for Helvetica/Bold/Oblique, `600` for Courier) or `0` for `\r`/`\n` (which are stripped before measurement).

### 2.1 Complete Lookup Table (ASCII 32..=126)

| Code | Char | Glyph Name | Helvetica / Oblique | Helvetica-Bold | Courier |
|---:|:---:|---|---:|---:|---:|
| 32 | ` ` | `space` | 278 | 278 | 600 |
| 33 | `!` | `exclam` | 278 | 333 | 600 |
| 34 | `"` | `quotedbl` | 355 | 474 | 600 |
| 35 | `#` | `numbersign` | 556 | 556 | 600 |
| 36 | `$` | `dollar` | 556 | 556 | 600 |
| 37 | `%` | `percent` | 889 | 889 | 600 |
| 38 | `&` | `ampersand` | 667 | 722 | 600 |
| 39 | `'` | `quotesingle` | 222 | 278 | 600 |
| 40 | `(` | `parenleft` | 333 | 333 | 600 |
| 41 | `)` | `parenright` | 333 | 333 | 600 |
| 42 | `*` | `asterisk` | 389 | 389 | 600 |
| 43 | `+` | `plus` | 584 | 584 | 600 |
| 44 | `,` | `comma` | 278 | 278 | 600 |
| 45 | `-` | `hyphen` | 333 | 333 | 600 |
| 46 | `.` | `period` | 278 | 278 | 600 |
| 47 | `/` | `slash` | 278 | 278 | 600 |
| 48 | `0` | `zero` | 556 | 556 | 600 |
| 49 | `1` | `one` | 556 | 556 | 600 |
| 50 | `2` | `two` | 556 | 556 | 600 |
| 51 | `3` | `three` | 556 | 556 | 600 |
| 52 | `4` | `four` | 556 | 556 | 600 |
| 53 | `5` | `five` | 556 | 556 | 600 |
| 54 | `6` | `six` | 556 | 556 | 600 |
| 55 | `7` | `seven` | 556 | 556 | 600 |
| 56 | `8` | `eight` | 556 | 556 | 600 |
| 57 | `9` | `nine` | 556 | 556 | 600 |
| 58 | `:` | `colon` | 278 | 333 | 600 |
| 59 | `;` | `semicolon` | 278 | 333 | 600 |
| 60 | `<` | `less` | 584 | 584 | 600 |
| 61 | `=` | `equal` | 584 | 584 | 600 |
| 62 | `>` | `greater` | 584 | 584 | 600 |
| 63 | `?` | `question` | 556 | 611 | 600 |
| 64 | `@` | `at` | 1015 | 975 | 600 |
| 65 | `A` | `A` | 667 | 722 | 600 |
| 66 | `B` | `B` | 667 | 722 | 600 |
| 67 | `C` | `C` | 722 | 722 | 600 |
| 68 | `D` | `D` | 722 | 722 | 600 |
| 69 | `E` | `E` | 667 | 667 | 600 |
| 70 | `F` | `F` | 611 | 611 | 600 |
| 71 | `G` | `G` | 778 | 778 | 600 |
| 72 | `H` | `H` | 722 | 722 | 600 |
| 73 | `I` | `I` | 278 | 278 | 600 |
| 74 | `J` | `J` | 500 | 556 | 600 |
| 75 | `K` | `K` | 667 | 722 | 600 |
| 76 | `L` | `L` | 556 | 611 | 600 |
| 77 | `M` | `M` | 833 | 833 | 600 |
| 78 | `N` | `N` | 722 | 722 | 600 |
| 79 | `O` | `O` | 778 | 778 | 600 |
| 80 | `P` | `P` | 667 | 667 | 600 |
| 81 | `Q` | `Q` | 778 | 778 | 600 |
| 82 | `R` | `R` | 722 | 722 | 600 |
| 83 | `S` | `S` | 667 | 667 | 600 |
| 84 | `T` | `T` | 611 | 611 | 600 |
| 85 | `U` | `U` | 722 | 722 | 600 |
| 86 | `V` | `V` | 667 | 667 | 600 |
| 87 | `W` | `W` | 944 | 944 | 600 |
| 88 | `X` | `X` | 667 | 667 | 600 |
| 89 | `Y` | `Y` | 667 | 667 | 600 |
| 90 | `Z` | `Z` | 611 | 611 | 600 |
| 91 | `[` | `bracketleft` | 278 | 333 | 600 |
| 92 | `\` | `backslash` | 278 | 278 | 600 |
| 93 | `]` | `bracketright` | 278 | 333 | 600 |
| 94 | `^` | `asciicircum` | 469 | 584 | 600 |
| 95 | `_` | `underscore` | 556 | 556 | 600 |
| 96 | `` ` `` | `grave` | 222 | 278 | 600 |
| 97 | `a` | `a` | 556 | 556 | 600 |
| 98 | `b` | `b` | 556 | 611 | 600 |
| 99 | `c` | `c` | 500 | 556 | 600 |
| 100 | `d` | `d` | 556 | 611 | 600 |
| 101 | `e` | `e` | 556 | 556 | 600 |
| 102 | `f` | `f` | 278 | 333 | 600 |
| 103 | `g` | `g` | 556 | 611 | 600 |
| 104 | `h` | `h` | 556 | 611 | 600 |
| 105 | `i` | `i` | 222 | 278 | 600 |
| 106 | `j` | `j` | 222 | 278 | 600 |
| 107 | `k` | `k` | 500 | 556 | 600 |
| 108 | `l` | `l` | 222 | 278 | 600 |
| 109 | `m` | `m` | 833 | 889 | 600 |
| 110 | `n` | `n` | 556 | 611 | 600 |
| 111 | `o` | `o` | 556 | 611 | 600 |
| 112 | `p` | `p` | 556 | 611 | 600 |
| 113 | `q` | `q` | 556 | 611 | 600 |
| 114 | `r` | `r` | 333 | 389 | 600 |
| 115 | `s` | `s` | 500 | 556 | 600 |
| 116 | `t` | `t` | 278 | 333 | 600 |
| 117 | `u` | `u` | 556 | 611 | 600 |
| 118 | `v` | `v` | 500 | 556 | 600 |
| 119 | `w` | `w` | 722 | 778 | 600 |
| 120 | `x` | `x` | 500 | 556 | 600 |
| 121 | `y` | `y` | 500 | 556 | 600 |
| 122 | `z` | `z` | 500 | 500 | 600 |
| 123 | `{` | `braceleft` | 334 | 389 | 600 |
| 124 | `|` | `bar` | 260 | 280 | 600 |
| 125 | `}` | `braceright` | 334 | 389 | 600 |
| 126 | `~` | `asciitilde` | 584 | 584 | 600 |

### 2.2 Ready-to-Use Rattle Constant Tables

```rattle
/// Exact Adobe Standard 14 Helvetica & Helvetica-Oblique glyph widths (1/1000 em)
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_WIDTHS: [u16; 95] = [
    // 32..=47:  ' '  '!'  '"'  '#'  '$'  '%'  '&'  '\'' '('  ')'  '*'  '+'  ','  '-'  '.'  '/'
    278, 278, 355, 556, 556, 889, 667, 222, 333, 333, 389, 584, 278, 333, 278, 278,
    // 48..=63:  '0'  '1'  '2'  '3'  '4'  '5'  '6'  '7'  '8'  '9'  ':'  ';'  '<'  '='  '>'  '?'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    // 64..=79:  '@'  'A'  'B'  'C'  'D'  'E'  'F'  'G'  'H'  'I'  'J'  'K'  'L'  'M'  'N'  'O'
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    // 80..=95:  'P'  'Q'  'R'  'S'  'T'  'U'  'V'  'W'  'X'  'Y'  'Z'  '['  '\\' ']'  '^'  '_'
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    // 96..=111: '`'  'a'  'b'  'c'  'd'  'e'  'f'  'g'  'h'  'i'  'j'  'k'  'l'  'm'  'n'  'o'
    222, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    // 112..=126:'p'  'q'  'r'  's'  't'  'u'  'v'  'w'  'x'  'y'  'z'  '{'  '|'  '}'  '~'
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Exact Adobe Standard 14 Helvetica-Bold & Helvetica-BoldOblique glyph widths (1/1000 em)
/// Indexed by `(byte - 32) as usize` for ASCII 32..=126.
pub const HELVETICA_BOLD_WIDTHS: [u16; 95] = [
    // 32..=47:  ' '  '!'  '"'  '#'  '$'  '%'  '&'  '\'' '('  ')'  '*'  '+'  ','  '-'  '.'  '/'
    278, 333, 474, 556, 556, 889, 722, 278, 333, 333, 389, 584, 278, 333, 278, 278,
    // 48..=63:  '0'  '1'  '2'  '3'  '4'  '5'  '6'  '7'  '8'  '9'  ':'  ';'  '<'  '='  '>'  '?'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611,
    // 64..=79:  '@'  'A'  'B'  'C'  'D'  'E'  'F'  'G'  'H'  'I'  'J'  'K'  'L'  'M'  'N'  'O'
    975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778,
    // 80..=95:  'P'  'Q'  'R'  'S'  'T'  'U'  'V'  'W'  'X'  'Y'  'Z'  '['  '\\' ']'  '^'  '_'
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556,
    // 96..=111: '`'  'a'  'b'  'c'  'd'  'e'  'f'  'g'  'h'  'i'  'j'  'k'  'l'  'm'  'n'  'o'
    278, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611,
    // 112..=126:'p'  'q'  'r'  's'  't'  'u'  'v'  'w'  'x'  'y'  'z'  '{'  '|'  '}'  '~'
    611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Exact Adobe Standard 14 Courier & Courier-Bold fixed glyph width (1/1000 em).
pub const COURIER_WIDTH: u16 = 600;
```

### 2.3 Common WinAnsi Extended Glyphs (Optional Sanitization Mapping)

Because AI agents frequently emit UTF-8 punctuation (`—`, `–`, `•`, `“`, `”`, `‘`, `’`, `€`, `£`, `¥`, `°`, `±`, `×`, `→`), the parser normalizes common multi-byte UTF-8 sequences during input ingestion before storing into the ASCII/WinAnsi text arena:

| UTF-8 Sequence | Character | Normalized ASCII / WinAnsi | AFM Width (Helvetica / Bold) |
|---|---|---|---|
| `E2 80 94` | `—` em-dash | `--` (two ASCII hyphens) or WinAnsi `0x97` (`1000`) | `666` (for `--`) |
| `E2 80 93` | `–` en-dash | `-` (ASCII hyphen) | `333` |
| `E2 80 A2` | `•` bullet | `*` or WinAnsi `0x95` (`350`) — lists draw vector circle bullets directly! | n/a |
| `E2 80 9C` / `9D` | `“` / `”` | `"` | `355` / `474` |
| `E2 80 98` / `99` | `‘` / `’` | `'` | `222` / `278` |
| `E2 86 92` | `→` | `->` | `917` |
| `C3 97` | `×` | `x` | `500` / `556` |
| Other non-ASCII | any | `?` (or stripped if combining mark) | `556` / `611` |

> **Design Note**: Normalizing everything to printable ASCII `32..=126` in the parser means BOTH the PDF emitter AND the PNG embedded 95-glyph atlas cover 100% of arena bytes identically — zero missing-glyph boxes (`□`) and zero width mismatch between PDF and PNG!

---

## 3. Exact Integer Text Measurement & Overflow Bounds

Let:
- `afm_width(font: FontId, b: u8) -> u16`:
  - If `font == FontId::Mono`: return `600`.
  - Else if `32 <= b && b <= 126`: look up `HELVETICA_WIDTHS[(b - 32) as usize]` (for `Sans` / `SansItalic`) or `HELVETICA_BOLD_WIDTHS[(b - 32) as usize]` (for `SansBold`).
  - Else: return `278` (space width).
- **Bounds invariant**: For every `font` and `b: u8`, `222 <= afm_width(font, b) <= 1015`.

### 3.1 Measuring a Byte Slice in Centipoints (`cpt`)

To prevent cumulative per-character rounding drift, accumulate raw AFM units in `u64` and perform a single rounded division at the end:

```rattle
/// Returns raw sum of AFM glyph widths (in 1/1000 em units).
/// Precondition: text.len() <= MAX_TEXT_RUN_LEN (65_536).
/// Postcondition: result <= text.len() * 1015.
#[total]
pub fn sum_afm_widths(font: FontId, text: &[u8]) -> u64 { ... }

/// Converts a raw AFM width sum to centipoints (1/100 pt) with half-up rounding.
/// Precondition: afm_sum <= 65_536 * 1015 (66_519_040) and font_size_cpt <= 14_400.
/// Overflow safety: afm_sum * font_size_cpt + 500 <= 957_874_176_500 < 2^40 << u64::MAX.
/// Result fits in u32: <= 957_874_176 < u32::MAX (4_294_967_295).
#[total]
pub fn afm_to_cpt(afm_sum: u64, font_size_cpt: u32) -> u32 {
    (((afm_sum * (font_size_cpt as u64)) + 500) / 1000) as u32
}
```

### 3.2 Exact Check Values (Unit Test Vectors)

Workers can use these exact hand-verified test vectors in `crates/metrics`:

| Font | String | Raw AFM Sum | Size (`cpt`) | Exact Width (`cpt`) | Width (`pt`) |
|---|---|---:|---:|---:|---:|
| `Sans` | `"Hello"` | `722+556+222+222+556 = 2278` | `1200` (12pt) | `(2278*1200+500)/1000 = 2734` | `27.34 pt` |
| `SansBold` | `"Hello"` | `722+556+278+278+611 = 2445` | `1200` (12pt) | `(2445*1200+500)/1000 = 2934` | `29.34 pt` |
| `Sans` | `"$1,234.56"` | `556+556+278+556+556+556+278+556+556 = 4448` | `1000` (10pt) | `4448` | `44.48 pt` |
| `Mono` | `"fn main()"` (9 chars) | `9 * 600 = 5400` | `950` (9.5pt) | `5130` | `51.30 pt` |
| `Sans` | `"W@m"` | `944+1015+833 = 2792` | `2400` (24pt) | `(2792*2400+500)/1000 = 6701` | `67.01 pt` |

---

## 4. Embedded Zero-Dependency Glyph Atlas for PNG Rasterizer (`crates/png`)

To render crisp, legible slides and pages directly to PNG with **zero runtime font files and zero external libraries**, `crates/png` embeds a compact pre-baked static glyph atlas for ASCII `32..=126`.

### 4.1 Atlas Geometry & Storage Format

- **Cell size**: `GLYPH_W = 16`, `GLYPH_H = 24` pixels per glyph (rendered at canonical `20 px` cap-height em-box with `baseline_row = 18`, leaving 6 rows below baseline for descenders `g, j, p, q, y`).
- **Two embedded styles** (baked as static `const` arrays in `crates/png/src/glyphs.rt`):
  1. `SANS_ATLAS`: 95 glyphs (`Helvetica`-proportioned clean sans-serif, e.g., pre-baked once from DejaVu Sans during offline codegen and checked into `glyphs.rt`).
  2. `SANS_BOLD_ATLAS`: 95 glyphs (bold weight; alternatively synthesized via 1-pixel horizontal dilation if binary size budget is tight, though baking both takes only ~18 KB!).
  3. `MONO_ATLAS`: 95 glyphs (monospace; or centered `SANS_ATLAS` with fixed `600/1000 em` advance).
  4. `SansItalic` is synthesized cleanly with zero extra storage by applying an exact integer horizontal shear `shear_x = ((baseline_row - row) * 21) / 100` (tan 12° ≈ 0.2125)!
- **Pixel depth per atlas cell**: **4-bit antialiased coverage** (`0..=15`, packed 2 pixels per byte -> `8 bytes/row * 24 rows = 192 bytes/glyph`).
  - Total size for 1 full 95-glyph 4-bit antialiased font: `95 * 192 = 18,240 bytes` (~18 KB).
  - Total size for Sans + SansBold + Mono (3 fonts): `54,720 bytes` (~54 KB — <5.5% of our 1 MB binary budget!).
  - **Compact 1-bit fallback option**: If AnTT proof-checking of large `const` arrays is faster with smaller arrays, a 1-bit `16x24` atlas (`2 bytes/row * 24 rows = 48 bytes/glyph`, `4,560 bytes` total per font) with integer 2x2 bilinear resampling gives clean antialiased edges at 4.5 KB per font. Workers should benchmark compile/proof time with the 4-bit atlas first and keep the 1-bit + bilinear interface identical!

### 4.2 Integer Bilinear Glyph Scaling & Advance Alignment

When rasterizing a `TextRun` at pixel font size `size_px` (`size_px = (font_size_cpt * scale_num + scale_den / 2) / scale_den`):
1. Target glyph box height: `dst_h = (size_px * 24 + 10) / 20` (clamped to `[6, 256]`), width `dst_w = (dst_h * 16 + 12) / 24`.
2. For each destination pixel `(dx, dy)` in `(0..dst_w, 0..dst_h)`:
   - Map back to source atlas coordinates in `8.8` fixed point (`u_fp = (dx * 16 * 256) / dst_w`, `v_fp = (dy * 24 * 256) / dst_h`).
   - Bilinearly sample the 4 neighboring coverage values `c00, c10, c01, c11` (all in `0..=15` or `0..=255`, bounds-proven `sx < 16`, `sy < 24`).
   - Multiply coverage by text alpha (`(cov * text_a + 127) / 255`) and Porter-Duff `src-over` blend into the framebuffer!
3. **Horizontal pen advance**: Advance cursor `pen_x_cpt` using the **exact same AFM width** (`afm_width(font, byte)`) in centipoints and convert `pen_x_cpt -> pixel_x` per glyph!
   - Why? This guarantees every word and line in the PNG ends at the **exact same x-position** as in the PDF, with zero drift across long lines or right-aligned table numbers!
