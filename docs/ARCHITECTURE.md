# RattleDoc Engine — Architecture & Formal Specification

**Target**: A zero-dependency, formally verified PDF 1.4, widescreen slide deck, and structured report/invoice layout engine written in Anthropic's **Rattle** language (`.rt` + AnTT proofs), compiling to a standalone `~1 MB` x86-64 Linux static binary targeting `~3 ms` end-to-end render latency.

**Companion Reference**: [`FONT_METRICS.md`](./FONT_METRICS.md) (exact Adobe Standard 14 AFM width tables and embedded PNG rasterizer glyph atlas).

---

## 0. System Pipeline & Guiding Constraints for Rattle + AnTT

Rattle's proof assistant (**AnTT**) models unsigned integers (`u8`..`u64`, `usize`) as natural numbers `ℕ` and `Vec<T>`/`&[T]` as `List T`, while floating-point (`f64`) maps to opaque `Float` terms that the `auto`/`grind` tactics cannot discharge automatically. Furthermore, `#![targets("x86_64-linux")]` eliminates 32-bit `usize` proof splits, and `#[total]` guarantees both panic-freedom and termination.

Therefore, the entire core engine obeys four strict architectural rules:
1. **Zero floating-point in core crates**: All layout, text measurement, color blending, PDF coordinate emission, Bezier control points, and PNG rasterization use deterministic unsigned integer fixed-point arithmetic (`u32`/`u64`).
2. **Flat arena-indexed IR (no recursive pointer trees)**: Text is stored in a single `Vec<u8>` arena; blocks, spans, and display primitives reference slices via `(start: u32, len: u32)` or flat `Vec` indices. This eliminates recursive-type induction headaches and keeps allocation counts tiny (~5–15 heap allocations per document -> sub-3 ms render times).
3. **Single verified `DisplayList` shared by PDF and PNG**: Both backends render the exact same integer-positioned `PageScene` primitives, guaranteeing visual parity between PDF documents and PNG slide previews.
4. **Strict `#[total]` core / thin `#[unconfined]` CLI shell**: Every library crate (`model`, `metrics`, `parser`, `layout`, `pdf`, `png`) is `#![targets("x86_64-linux")]` and `#[total]` (pure, panic-free, terminating, zero syscalls). Only `crates/cli/src/main.rt` is `#[unconfined]` for file I/O and CLI argument parsing.

```
  Input (.rdoc UTF-8/ASCII bytes)
               │
               ▼
  ┌─────────────────────────┐
  │  crates/parser          │  #[total], O(N) single-pass state machine
  │  parse(&[u8]) -> Doc    │  Zero-crash, bounded depth <= 2
  └────────────┬────────────┘
               │ Document (crates/model)
               ▼
  ┌─────────────────────────┐
  │  crates/layout          │  #[total], fixed-point centipoints (1/100 pt)
  │  + crates/metrics       │  Exact AFM wrapping, pagination, slides, charts
  └────────────┬────────────┘
               │ DisplayList { pages: Vec<PageScene>, text_buf: Vec<u8> }
       ┌───────┴───────┐
       ▼               ▼
┌──────────────┐ ┌──────────────┐
│ crates/pdf   │ │ crates/png   │
│ Vector PDF   │ │ RGBA->RGB FB │
│ 1.4 + xref   │ │ Atlas + PNG  │
└──────┬───────┘ └──────┬───────┘
       ▼                ▼
   output.pdf     slide_01.png ..
```

---

## 1. Input Document Format (`RattleDoc` v1 / `.rdoc`)

### 1.1 Format Evaluation: JSON Subset vs. Line-Oriented Declarative Markup

| Criterion | Clean JSON Subset | Line-Oriented Declarative Markup (`.rdoc`) |
|---|---|---|
| **AI Agent Ergonomics** | Fragile: agents drop trailing commas, mis-escape `\"`/`\n`/`\\` inside prose and code blocks, waste tokens on structural punctuation. | Natural: Markdown-like prose, tables, bullets, and simple `:::block` fences; zero quote escaping inside text or code. |
| **Parser Complexity in Rattle** | Requires recursive descent + explicit fuel/depth parameter to prove termination in AnTT; string unescaping adds subtle corner cases. | Flat line-by-line state machine (`O(N)`, stack depth `<= 2`). Termination proof in AnTT is a 1-line measure `input.len() - pos`. |
| **Error Tolerance (Zero-Crash)** | Single missing `}` or `"` invalidates the entire document. | Total graceful recovery: unknown directives fall back to text, unclosed fences auto-close at EOF, invalid numbers clamp to defaults. |
| **Structured Data (KPIs, Charts, Invoices)** | Native key-value nesting. | Cleanly handled by pipe-delimited rows (`Label \| Value \| Delta`) and `key: value` metadata inside fenced blocks. |

**Recommendation**: Adopt **RattleDoc v1 (`.rdoc`)** — a deterministic, line-oriented declarative markup combining YAML-like `key: value` frontmatter, Markdown inline/block primitives, and non-recursive `:::directive` containers.

### 1.2 Document Modes & Page Presets

Every document begins with an optional `---` ... `---` frontmatter block (all fields optional with sensible defaults):

```yaml
---
mode: report          # report | deck | invoice   (default: report)
page: a4              # a4 | letter | 16x9        (default: a4 for report/invoice, 16x9 for deck)
theme: slate          # slate | ocean | forest | warm | dark  (default: slate)
title: Q4 Performance Review
subtitle: Infrastructure & Reliability Summary
author: Platform Engineering
date: 2026-12-19
header: Q4 Performance Review
footer: Confidential | Page {page} of {pages}
margin: 48            # page margin in pt (clamped 18..=144; default 48 report/invoice, 40 deck)
font_size: 10         # base body font size in pt (clamped 7..=24; default 10 report/invoice, 14 deck)
# Optional custom hex color overrides (#RRGGBB):
primary: #1E3A5F
accent: #2563EB
---
```

**Built-in Theme Palettes** (exact `RGB8` hex values):

| Theme | `bg` (Page) | `surface` (Card/Tint) | `primary` (Headings/Headers) | `accent` (Bars/Highlights) | `text` (Body) | `muted` (Captions) | `border` (Rules) |
|---|---|---|---|---|---|---|---|
| `slate` | `#FFFFFF` | `#F4F6F9` | `#0F172A` | `#2563EB` | `#1E293B` | `#64748B` | `#CBD5E1` |
| `ocean` | `#FFFFFF` | `#F0F9FF` | `#0C4A6E` | `#0284C7` | `#1E293B` | `#64748B` | `#BAE6FD` |
| `forest` | `#FFFFFF` | `#F0FDF4` | `#14532D` | `#16A34A` | `#1F2937` | `#6B7280` | `#BBF7D0` |
| `warm` | `#FFFDF9` | `#FEF3C7` | `#7C2D12` | `#D97706` | `#292524` | `#78716C` | `#FDE68A` |
| `dark` | `#0F172A` | `#1E293B` | `#F8FAFC` | `#38BDF8` | `#E2E8F0` | `#94A3B8` | `#334155` |

Semantic status colors (used in callouts & positive/negative KPI deltas):
- `info`: `#2563EB` (tint `#EFF6FF`)
- `success`: `#16A34A` (tint `#F0FDF4`)
- `warn`: `#D97706` (tint `#FFFBEB`)
- `danger`: `#DC2626` (tint `#FEF2F2`)

### 1.3 Complete Block & Inline Grammar

Every block directive begins at column 0 (after stripping `\r`). Blank lines terminate paragraphs and lists.

| Syntax | Element | Behavior |
|---|---|---|
| `===` | Page / Slide Break | In `deck`: starts a new 16:9 slide. In `report`/`invoice`: forces a hard page break. |
| `---` (in body) | Horizontal Divider | Draws a `1 pt` rule across content width in `theme.border`. |
| `# Title` / `## Title` / `### Title` | Headings H1, H2, H3 | Bold Sans; H1 has optional subtle bottom accent rule; `keep_with_next` enabled in pagination. |
| Plain text lines | Paragraph | Consecutive non-directive lines join with single spaces and support inline styles: `**bold**`, `*italic*`, `` `code` ``. |
| `- item` | Bullet List | Indented with vector circle bullet; wraps continuation lines to text indent; supports inline styling. |
| `1. item` | Numbered List | Auto-numbered `1.`, `2.`, ... (or preserves leading digits); supports inline styling. |
| `:::cover` ... `:::` | Cover / Title Block | Key-value fields: `title:`, `subtitle:`, `meta:`, `badge:`. Renders full-bleed dark/primary cover slide in `deck` or top executive hero banner in `report`. |
| `:::columns N` ... `:::col` ... `:::` | Multi-Column Grid | `N` in `2..=3` (clamped). Equal-width columns separated by `16 pt` gutter. Only leaf blocks allowed inside `:::col` (enforcing bounded depth `<= 2`). |
| `:::kpi` ... `:::` | KPI Metric Card Row | 1 to 4 pipe-separated rows (`Label \| Value \| Delta \| tone?`, where `tone` is `up`/`down`/`neutral`). Laid out horizontally in a single crisp card row with colored top accent strip. |
| `:::table` ... `:::` | Styled Data Table | Optional `align: l,l,r,r` line (`l`/`c`/`r`), followed by pipe rows (`Col1 \| Col2 \| Col3`). First pipe row is styled bold header (`primary` fill, white text); body rows alternate `bg` / `surface` zebra striping; auto-sized proportional columns; splits across pages with repeated header row. |
| `:::callout [kind]` ... `:::` | Callout / Quote Box | `kind`: `info` \| `warn` \| `success` \| `quote` (default `info`). Optional `title:` line. Rounded surface box with `4 pt` left accent bar. |
| ```` ```[lang] ```` ... ```` ``` ```` | Code Block | Preserves whitespace & line breaks verbatim (no inline markdown parsing). Rendered in `Mono` (`/Courier`) inside a rounded tinted frame with thin border. |
| `:::chart bar` or `:::chart hbar` ... `:::` | Vector Bar Chart | Optional `title:`, `unit:` (e.g. `ms`, `$k`, `%`), `max:` lines; followed by pipe rows `Label \| IntegerValue \| #HexColor?`. Renders gridlines, axis ticks, rounded bars, category labels, and exact value labels. |
| `:::invoice` ... `:::` | Invoice Header Metadata | Key-value fields: `number:`, `issued:`, `due:`, `from:` (semicolon-separated address lines), `to:`, `currency:` (default `$`), `tax_pct:` (integer basis points or `%`, e.g., `8.25` -> `825` bp), `terms:`. |
| `:::totals` ... `:::` | Invoice Summary Box | Right-aligned subtotal / tax / discount / grand-total box (`Label \| Amount`, last row highlighted bold with top/bottom primary rule). |

#### Inline Styling Rules (Zero-Crash Linear Scanner)
Inside paragraphs, list items, and callout bodies:
- `**...**` -> `FontId::SansBold`
- `*...*` -> `FontId::SansItalic`
- `` `...` `` -> `FontId::Mono` (with subtle inline pill background in PDF/PNG if desired, or clean monospace color)
- Unmatched delimiters are emitted literally as plain text — never errors, never loops.
- No nested inline formatting (`***` treated deterministically without recursion).

### 1.4 Concrete Golden Examples (All 3 Modes)

#### Mode 1: Multi-Page Report (`report`)
```markdown
---
mode: report
page: a4
theme: slate
title: Q4 Reliability & Latency Report
subtitle: Verified Core Services Benchmark
author: Systems Team
date: 2026-12-19
header: Q4 Reliability Report
footer: Internal Engineering | Page {page} of {pages}
---

:::cover
badge: QUARTERLY REVIEW
title: Q4 Reliability & Latency Report
subtitle: Zero-dependency verified document pipeline performance analysis
meta: Systems Team | December 19, 2026
:::

:::kpi
P50 Render Latency | 2.8 ms | -94% vs Chrome | up
Binary Footprint | 0.94 MB | Static ELF | neutral
Verified Proofs | 100% | Zero axioms | up
Peak RSS Memory | 6.2 MB | -97% vs Headless | up
:::

# Executive Summary

The **RattleDoc** engine compiles declarative agent markup into vector PDF 1.4 and raster PNG slides using *pure integer fixed-point layout*. Every safety and framing invariant is proven in `AnTT`.

:::columns 2
## Key Wins
- Sub-3 ms end-to-end PDF generation
- Deterministic integer layout with zero float drift
- Exact Standard 14 Helvetica and Courier metrics
:::col
## Verification Scope
- Panic-free and terminating total core libraries
- Proven page-bound containment on all primitives
- Proven monotonic PDF xref table byte offsets
:::

:::chart hbar
title: Cold-Start PDF Render Time (Lower is Better)
unit: ms
RattleDoc (Verified) | 3 | #16A34A
ReportLab (Python) | 85 | #2563EB
WeasyPrint | 410 | #D97706
Headless Chrome | 890 | #DC2626
:::

:::table
align: l,r,r,r
Engine | Cold Latency | Binary / Runtime | Verified
RattleDoc | 3 ms | 1 MB | Yes (AnTT)
ReportLab | 85 ms | 45 MB | No
WeasyPrint | 410 ms | 140 MB | No
Headless Chrome | 890 ms | 380 MB | No
:::
```

#### Mode 2: 16:9 Widescreen Deck (`deck`)
```markdown
---
mode: deck
page: 16x9
theme: ocean
title: Agent-Native Document Engine
footer: RattleDoc Architecture | Slide {page} / {pages}
---

:::cover
badge: ARCHITECTURE DECK
title: Formally Verified Document Layout
subtitle: Vector PDF 1.4 & PNG Slide Rendering in 3 Milliseconds
meta: Swarm Architecture Spec | 2026
:::

===

# Performance & Footprint Overview

:::kpi
PDF Render | 2.8 ms | 10-page report | up
Slide PNG | 6.4 ms | 1280x720 RGB | up
Executable | 1.0 MB | Zero deps | neutral
:::

:::callout info
title: Shared Display List
Both PDF 1.4 and PNG backends execute the exact same integer DisplayList IR, guaranteeing layout parity across exports.
:::

===

# Architecture Split

:::columns 2
## Core Pipeline
1. Linear-time `.rdoc` parser
2. Centipoint integer layout engine
3. Shared flat `DisplayList` IR
:::col
```rattle
#[total]
pub fn emit_pdf(scene: &DisplayList) -> Vec<u8>
    ensures { valid_pdf_1_4 result }
```
:::
```

#### Mode 3: Structured Business Invoice (`invoice`)
```markdown
---
mode: invoice
page: a4
theme: slate
title: INVOICE
footer: Thank you for your business | Page {page} of {pages}
---

:::invoice
number: INV-2026-0419
issued: 2026-12-19
due: 2027-01-18
currency: $
from: Acme Verified Systems Inc.; 548 Market St, Suite 400; San Francisco, CA 94104; billing@acme-verified.io
to: Orbital Robotics Corp.; Attn: Accounts Payable; 1200 Innovation Way; Austin, TX 78701
terms: Net 30 via ACH or Wire Transfer
:::

:::table
align: l,r,r,r
Description | Qty | Unit Price | Amount
Formal Verification Audit (Core Engine) | 40 hrs | $250.00 | $10,000.00
RattleDoc Enterprise License (Annual) | 1 | $4,800.00 | $4,800.00
Dedicated Integration Support | 12 hrs | $200.00 | $2,400.00
:::

:::totals
Subtotal | $17,200.00
Tax (8.25%) | $1,419.00
Total Due | $18,619.00
:::

:::callout quote
title: Payment Instructions
Please reference invoice number **INV-2026-0419** on all wire transfers. Routing: `021000021`, Account: `8842-1904-22`.
:::
```

---

## 2. Fixed-Point / Integer Layout Engine

### 2.1 Coordinate System & Canonical Units

- **Canonical unit**: **Centipoint (`cpt`)** = `1/100` of a PostScript/PDF point (`1 pt = 100 cpt`, `1 inch = 7200 cpt`).
- **Storage type**: `u32` (models cleanly as `ℕ` in AnTT, avoiding signed `ℤ` `pos`/`+ℤ`/`<ℤ` boilerplate).
- **Origin & Axis Orientation**:
  - Layout operates in **top-down page coordinates**: `(0, 0)` is top-left, `+x` goes right, `+y` goes down.
  - Every page dimension is bounded in `[20_000, 200_000]` `cpt` (`200 pt` to `2000 pt`).

| Preset | Exact Width (`pt`) | Exact Height (`pt`) | Width (`cpt`) | Height (`cpt`) | PNG Default Resolution | Exact `cpt -> px` Scale |
|---|---:|---:|---:|---:|---|---|
| `a4` | `595.28` | `841.89` | `59528` | `84189` | `1240 x 1754` (150 DPI) | `(v * 150 + 3600) / 7200` |
| `letter` | `612.00` | `792.00` | `61200` | `79200` | `1275 x 1650` (150 DPI) | `(v * 150 + 3600) / 7200` |
| `16x9` | `960.00` | `540.00` | `96000` | `54000` | `1280 x 720` (96 DPI) | `(v * 4 + 150) / 300` (**exact**) |
| `16x9` HiDPI | `960.00` | `540.00` | `96000` | `54000` | `1600 x 900` (120 DPI) | `(v * 5 + 150) / 300` (**exact**) |

> Notice that `960 pt x 540 pt` maps to `1280 x 720` by exact rational `4/3` and to `1600 x 900` by exact rational `5/3`!

### 2.2 Typographic Scale & Spacing Defaults (in `cpt`)

| Role | Report / Invoice (`base = 1000 cpt`) | Deck (`base = 1400 cpt`) | Font | Line Height % | Space Before / After (`cpt`) |
|---|---|---|---|---:|---|
| Cover Title | `2800` (28pt) | `3800` (38pt) | `SansBold` | `115%` | `0 / 1000` |
| Cover Subtitle | `1300` (13pt) | `1800` (18pt) | `Sans` | `130%` | `0 / 1600` |
| H1 | `1800` (18pt) | `2400` (24pt) | `SansBold` | `120%` | `1600 / 800` (`0 / 1200` in deck) |
| H2 | `1350` (13.5pt) | `1800` (18pt) | `SansBold` | `125%` | `1200 / 600` |
| H3 | `1150` (11.5pt) | `1500` (15pt) | `SansBold` | `130%` | `900 / 400` |
| Body / List | `1000` (10pt) | `1400` (14pt) | `Sans` (+ Bold/Italic/Mono) | `145%` | `0 / 700` |
| Code Block | `850` (8.5pt) | `1150` (11.5pt) | `Mono` | `135%` | `600 / 900` |
| Table Cell | `900` (9pt) | `1200` (12pt) | `Sans` / `SansBold` header | `130%` | cell pad `600 x 450` |
| KPI Value | `2000` (20pt) | `2600` (26pt) | `SansBold` | `115%` | card pad `1000` |
| Header / Footer | `800` (8pt) | `1000` (10pt) | `Sans` | `120%` | reserved band `2400` |

### 2.3 Greedy Multi-Span Word Wrapping Algorithm

Input: a sequence of styled `Span`s belonging to one paragraph or cell, plus `max_width_cpt > 0`.
1. Tokenize spans into runs of non-space words and single space separators (each preserving its `FontId`).
2. Maintain `cur_line_runs`, `cur_line_w_cpt = 0`.
3. For each word token of measured width `w_cpt`:
   - Let `space_w = if cur_line_runs.is_empty() { 0 } else { space_width_cpt(word.font, size) }`.
   - If `cur_line_w_cpt + space_w + w_cpt <= max_width_cpt`: append word to current line.
   - Else if `!cur_line_runs.is_empty()`: flush current line and start a new line with this word.
   - If a single unbreakable word exceeds `max_width_cpt` on an empty line: **hard-wrap** by taking the longest non-empty prefix `>= 1` byte whose width `<= max_width_cpt` (always advancing by at least 1 byte -> strict termination!).
4. Every emitted line records its total width `line_w_cpt` so center/right alignment is a single subtraction:
   - `Left`: `x = box_x`
   - `Center`: `x = box_x + (box_w.saturating_sub(line_w_cpt)) / 2`
   - `Right`: `x = box_x + box_w.saturating_sub(line_w_cpt)`

### 2.4 Pagination, Orphan/Widow Control & Table Splitting

Let the page content viewport be:
- `content_x = margin_left`
- `content_w = page_w - margin_left - margin_right`
- `content_top = margin_top + header_band_h` (for `report`/`invoice`; `margin_top` for `deck`)
- `content_bottom = page_h - margin_bottom - footer_band_h`
- `content_h = content_bottom - content_top` (parser guarantees `content_w >= 5000` and `content_h >= 5000`).

**Flow Cursor Invariant**: At all times `content_top <= cursor_y <= content_bottom`. A `break_page()` resets `cursor_y = content_top` and appends a new `PageScene`.

1. **Orphan-Heading Guard (`keep_with_next`)**:
   - Before placing an `H1`/`H2`/`H3` of height `h_head`: check `min_needed = h_head + space_after + 2 * body_line_h`.
   - If `cursor_y > content_top` and `cursor_y + min_needed > content_bottom`: call `break_page()`.
2. **Paragraph Orphan/Widow Guard**:
   - Pre-wrap paragraph into `L` lines of height `line_h`.
   - If `L >= 2`, `cursor_y > content_top`, and fewer than 2 lines fit (`cursor_y + 2 * line_h > content_bottom`): break page before paragraph (no 1-line orphan).
   - If splitting across a page boundary leaves exactly 1 line for the next page (widow) and `fit_count >= 3`: reduce `fit_count` by 1 so the next page receives at least 2 lines!
3. **Unsplittable Atomic Blocks** (`KPI row`, `Chart`, `Callout`, `Columns`, `Totals`, `Cover`):
   - Measure total block height `block_h`. If `cursor_y > content_top` and `cursor_y + block_h > content_bottom`: break page first.
   - If `block_h > content_h` even at `content_top`: clamp drawing primitives to `content_bottom` so page containment is NEVER violated.
4. **Multi-Page Table Layout & Row Splitting**:
   - **Auto column widths** (`k >= 1` columns):
     - For each column `c`, compute `pref_w[c] = clamp(max_row_text_w[c] + 2 * pad_x, min_col_w, content_w)`.
     - Compute `sum_pref = sum(pref_w)` (guaranteed `> 0`).
     - Assign `col_w[c] = (pref_w[c] as u64 * content_w as u64 / sum_pref as u64) as u32`, enforcing a floor `min_col = min(3000, content_w / k)`.
     - Distribute integer rounding remainder `rem = content_w - sum(col_w)` by adding `1 cpt` to the widest/first `rem` columns -> **exact conservation `sum(col_w) == content_w`**!
   - **Row splitting**:
     - Wrap every cell in row `r` to `col_w[c] - 2 * pad_x`; `row_h = max_c(cell_lines * line_h) + 2 * pad_y`.
     - Before placing row `r`: if `cursor_y > content_top` and `cursor_y + row_h > content_bottom`, call `break_page()` and **re-emit the header row (`row 0`)** before placing row `r`.
5. **16:9 Deck Mode (`mode == Deck`)**:
   - Every `===` delimiter starts a fresh `PageScene` (`96000 x 54000 cpt`).
   - Automatic pagination is disabled; any block that would extend past `content_bottom` is clipped against `content_bottom` so slide count strictly equals the authored slide count.
6. **Running Headers & Footers (Two-Pass Finalization)**:
   - After all body pages `1..=N` are laid out, iterate `p in 0..N` and substitute `{page}` -> `p + 1` and `{pages}` -> `N` into header/footer text (skipped on `Cover` pages), emitting the header/footer `TextRun` and thin separator `Line` inside the reserved header/footer bands.

### 2.5 Vector Chart Geometry (`:::chart bar` / `:::chart hbar`)

- **Horizontal Bar Chart (`hbar`)**:
  - Title at top (`SansBold`, 12pt/15pt), left label column (`30%` width, right-aligned), plot area (`58%` width), right value column (`12%` width, bold).
  - Compute `max_val = max(explicit_max, max_i(bar[i].value), 1)`.
  - Draw 4 vertical subtle gridlines (`0%`, `25%`, `50%`, `75%`, `100%`) in `theme.border`.
  - For each bar `i`: `bar_w = (bar[i].value as u64 * plot_w as u64) / max_val as u64`; draw `FillRoundedRect` with radius `300 cpt` (clamped to `min(bar_w/2, bar_h/2)`).
- **Vertical Bar Chart (`bar`)**:
  - Plot height `16000 cpt` (report) / `22000 cpt` (deck); 4 horizontal gridlines + Y-axis labels; evenly spaced vertical bars with top rounded corners, value label above each bar, category label centered below X-axis.

### 2.6 Shared Backend-Agnostic `DisplayList` IR (`crates/model`)

```rattle
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8, // 255 = opaque
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum FontId {
    Sans,       // /F1 Helvetica
    SansBold,   // /F2 Helvetica-Bold
    SansItalic, // /F3 Helvetica-Oblique
    Mono,       // /F4 Courier
}

/// All coordinates are unsigned centipoints (1/100 pt) in top-down page space.
#[derive(Copy, Clone)]
pub enum DisplayOp {
    FillRect {
        x: u32, y: u32, w: u32, h: u32,
        color: Color,
    },
    FillRoundedRect {
        x: u32, y: u32, w: u32, h: u32, radius: u32,
        color: Color,
    },
    StrokeRect {
        x: u32, y: u32, w: u32, h: u32, radius: u32, stroke_w: u32,
        color: Color,
    },
    Line {
        x1: u32, y1: u32, x2: u32, y2: u32, stroke_w: u32,
        color: Color,
    },
    TextRun {
        x: u32, baseline_y: u32,
        font: FontId, font_size_cpt: u32,
        color: Color,
        text_start: u32, text_len: u32,
    },
}

pub struct PageScene {
    pub width_cpt: u32,
    pub height_cpt: u32,
    pub bg_color: Color,
    pub ops: Vec<DisplayOp>,
}

pub struct DisplayList {
    pub pages: Vec<PageScene>,
    pub text_buf: Vec<u8>, // guaranteed ASCII 32..=126 bytes
}
```

---

## 3. Pure Vector PDF 1.4 Emitter (`crates/pdf`)

### 3.1 File Layout & Deterministic Object Graph

Because `DisplayList` already contains all `N = pages.len()` pages (`N >= 1`; empty doc emits 1 blank page), every object number is known in advance — **single-pass sequential emission with zero backpatching**:

| Object ID | Role | Exact PDF Dictionary |
|---:|---|---|
| Header | PDF 1.4 + binary marker | `%PDF-1.4\n%\xE2\xE3\xCF\xD3\n` (15 bytes) |
| `1 0 obj` | Catalog | `<< /Type /Catalog /Pages 2 0 R >>` |
| `2 0 obj` | Pages Tree | `<< /Type /Pages /Kids [ 7 0 R 9 0 R ... ] /Count N >>` |
| `3 0 obj` | Font `/F1` | `<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>` |
| `4 0 obj` | Font `/F2` | `<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>` |
| `5 0 obj` | Font `/F3` | `<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Oblique /Encoding /WinAnsiEncoding >>` |
| `6 0 obj` | Font `/F4` | `<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>` |
| `7 + 2p` | Page `p` (`0..N`) | `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 W H] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> /Contents <8+2p> 0 R >>` |
| `8 + 2p` | Content Stream `p` | `<< /Length L >>\nstream\n<L bytes of PDF operators>\nendstream` |

Total indirect objects: `M = 6 + 2 * N`. Cross-reference table size: `M + 1` (objects `0..=M`).

### 3.2 Exact Integer Formatting & Coordinate Conversion

1. **Centipoint formatting (`fmt_cpt`)**:
   - `whole = v / 100`, `frac = v % 100`.
   - If `frac == 0`: emit ASCII digits of `whole` (e.g., `54000` -> `540`).
   - Else: emit `whole`, `.`, two zero-padded digits of `frac` (e.g., `59528` -> `595.28`, `105` -> `1.05`).
2. **Color formatting (`fmt_u8_unit`)**:
   - Convert channel `c: u8` (`0..=255`) to 3-decimal unit interval `[0.000, 1.000]` via exact integer math: `milli = ((c as u32) * 1000 + 127) / 255`.
   - If `milli == 0` -> `0`; if `milli == 1000` -> `1`; else `0.` + 3 zero-padded digits.
   - Alpha compositing for PDF 1.4 without ExtGState overhead: pre-blend translucent fills (`a < 255`) against `page.bg_color` using `(c * a + bg * (255 - a) + 127) / 255` before emitting `r g b rg`.
3. **Top-Down to PDF Bottom-Up Y-Flip**:
   - Given layout containment `y + h <= page_h`:
     - Rectangle `(x, y, w, h)` -> PDF bottom-left `(x, page_h - y - h)` with `(w, h)`.
     - Line `(x1, y1) -> (x2, y2)` -> PDF `(x1, page_h - y1)` to `(x2, page_h - y2)`.
     - Text baseline `(x, baseline_y)` -> PDF `(x, page_h - baseline_y)`.

### 3.3 Content Stream Operators

- **Page background** (if `bg_color != white`): `r g b rg 0 0 W H re f\n`
- **Filled rectangle**: `<r> <g> <b> rg <x> <pdf_y> <w> <h> re f\n`
- **Stroked rectangle** (`radius == 0`): `<r> <g> <b> RG <sw> w <x> <pdf_y> <w> <h> re S\n`
- **Rounded rectangle** (`radius > 0`, clamped `r = min(radius, min(w / 2, h / 2))`):
  - Exact integer Bezier handle offset: `k = (r * 5523 + 5000) / 10000` (since $\kappa = \frac{4(\sqrt{2}-1)}{3} \approx 0.552285$).
  - Let `x0 = x`, `x1 = x + w`, `y0 = pdf_y`, `y1 = pdf_y + h`:
    ```pdf
    (x0+r) y0 m
    (x1-r) y0 l
    (x1-r+k) y0  x1 (y0+r-k)  x1 (y0+r) c
    x1 (y1-r) l
    x1 (y1-r+k)  (x1-r+k) y1  (x1-r) y1 c
    (x0+r) y1 l
    (x0+r-k) y1  x0 (y1-r+k)  x0 (y1-r) c
    x0 (y0+r) l
    x0 (y0+r-k)  (x0+r-k) y0  (x0+r) y0 c
    h f   % (or S for StrokeRect)
    ```
  - Note: because `r <= min(w/2, h/2)` and `k <= r`, EVERY coordinate expression `(x1 - r)`, `(y0 + r - k)`, etc. is **provably non-negative (`ℕ` underflow-free)**!
- **Line**: `<r> <g> <b> RG <sw> w <x1> <pdf_y1> m <x2> <pdf_y2> l S\n`
- **TextRun**:
  ```pdf
  BT /F<1..4> <font_size> Tf <r> <g> <b> rg <x> <pdf_baseline_y> Td (<escaped_text>) Tj ET
  ```

### 3.4 PDF String Escaping (`escape_pdf_string`)

For each byte `b` in `text_buf[text_start .. text_start + text_len]`:
- `0x5C` (`\`) -> emit `\\`
- `0x28` (`(`) -> emit `\(`
- `0x29` (`)`) -> emit `\)`
- `0x20..=0x7E` (other printable ASCII) -> emit `b` verbatim
- Anything outside `0x20..=0x7E` -> emit `0x20` (space)

This guarantees every emitted PDF literal string `(...)` has balanced parentheses, valid escape sequences, and purely printable ASCII bytes.

### 3.5 Cross-Reference (`xref`) Table & Trailer

Before writing object `i` (`1..=M`), record `offsets.push(out.len())`. After object `M`, record `xref_offset = out.len()`, then emit:

```pdf
xref
0 <M+1>
0000000000 65535 f 
<10-digit-zero-padded offset[1]> 00000 n 
...
<10-digit-zero-padded offset[M]> 00000 n 
trailer
<< /Size <M+1> /Root 1 0 R >>
startxref
<xref_offset>
%%EOF
```

Every `xref` entry is **strictly 20 bytes**: 10 ASCII digits + `0x20` + 5 ASCII digits (`00000` or `65535`) + `0x20` + `'n'`/`'f'` + `0x20` + `0x0A` (per PDF 1.4 §7.5.4).

---

## 4. Pure PNG Slide/Page Rasterizer & Encoder (`crates/png`)

### 4.1 Framebuffer & Exact Integer Scaling

- **Resolution mapping** (from `PageScene` centipoints to integer pixels):
  - Configurable via `RasterConfig { scale_num: u32, scale_den: u32 }` (with `scale_den > 0`):
    - `16:9` Standard (`1280 x 720`): `scale_num = 4, scale_den = 300` (`96000 * 4 / 300 = 1280`, `54000 * 4 / 300 = 720`).
    - `16:9` HiDPI (`1600 x 900`): `scale_num = 5, scale_den = 300` (`1600 x 900`).
    - `A4` / `Letter` at `D` DPI (default `D = 150`, clamped `72..=300`): `scale_num = D, scale_den = 7200` (A4 -> `1240 x 1754`, Letter -> `1275 x 1650`).
  - Coordinate helper: `cpt_to_px(v: u32) -> u32 = ((v as u64 * scale_num as u64 + (scale_den / 2) as u64) / scale_den as u64) as u32`.
- **Framebuffer representation**:
  - `Framebuffer { width: u32, height: u32, pixels: Vec<u8> }` storing tightly packed **RGB8** (`3` bytes/pixel, pre-filled with `page.bg_color`), invariant `pixels.len() == (width as usize) * (height as usize) * 3` and `width <= 4096, height <= 4096` (max 48 MB, zero overflow on `width * height * 3`).
  - Why RGB8 instead of RGBA8 for opaque pages/slides? Cuts memory bandwidth and uncompressed PNG size by **25%** while still supporting full Porter-Duff `src-over` alpha blending on every draw primitive!
- **Bounds-proven pixel write**:
  ```rattle
  #[total]
  pub fn blend_pixel(&mut self, x: u32, y: u32, c: Color)
      requires { x < self.width × y < self.height × length self.pixels ≡ self.width * self.height * 3 }
      ensures  { length self.pixels.new ≡ self.width * self.height * 3 }
  ```
  - Fast path when `c.a == 255`: direct write `[c.r, c.g, c.b]`.
  - Translucent path (`0 < c.a < 255`): integer blend `dst = ((src * a) + (dst * (255 - a)) + 127) / 255` per channel.

### 4.2 Software 2D Primitives (Pure Integer)

1. **`fill_rect(x, y, w, h, color)`**:
   - Clamp `[x0, x1) = [min(x, W), min(x + w, W))`, `[y0, y1) = [min(y, H), min(y + h, H))`. Loop rows/cols with proven `px < W && py < H`.
2. **`fill_rounded_rect(x, y, w, h, r, color)`**:
   - Clamp `r = min(r, min(w / 2, h / 2))`.
   - Center horizontal band (`y + r .. y + h - r`) and center vertical band (`x + r .. x + w - r`) use fast solid `fill_rect`!
   - Four corner `r x r` quadrants use **2x2 integer supersampling** of the exact circle test:
     - For pixel offset `(dx, dy)` from corner center `(cx, cy)` and subpixel offsets `s in {1, 3}` (representing `+0.25, +0.75` in quarter-pixels):
       - `qx = 4 * dx + sx - 2`, `qy = 4 * dy + sy - 2`, inside iff `qx * qx + qy * qy <= (4 * r) * (4 * r)`.
     - Coverage `cov in 0..=4` -> effective alpha `(c.a * cov) / 4`. Gives smooth antialiased rounded corners on cards, callouts, and chart bars with zero floating point!
3. **`stroke_rect(x, y, w, h, r, stroke_w, color)`**:
   - For `r == 0`: 4 non-overlapping edge rectangles (`top`, `bottom`, `left`, `right`).
   - For `r > 0`: straight edge strips + 4 corner quadrant annulus tests (`r_in^2 <= dist^2 <= r_out^2`) with 2x2 integer supersampling.
4. **`draw_line(x1, y1, x2, y2, stroke_w, color)`**:
   - Fast path for horizontal (`y1 == y2`) and vertical (`x1 == x2`) rules/gridlines via `fill_rect` (covers 99% of document lines).
   - General integer Bresenham + thickness stamp for diagonal lines.
5. **`draw_text_run(run, text_buf)`**:
   - Uses the embedded zero-dependency `16 x 24` glyph atlas defined in [`FONT_METRICS.md §4`](./FONT_METRICS.md#4-embedded-zero-dependency-glyph-atlas-for-png-rasterizer-cratespng) with integer `8.8` fixed-point bilinear resampling, italic shear (`tan 12° ≈ 21/100`), and exact AFM horizontal pen advance in centipoints converted to pixels per glyph.

### 4.3 Self-Contained Verified PNG Encoder

Produces 100% RFC 2083 / ISO 15948 compliant 24-bit RGB PNG files (`color_type = 2`, `bit_depth = 8`):

1. **8-byte PNG Signature**: `[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]`.
2. **Generic Chunk Emitter `write_chunk(out, chunk_type: [u8; 4], data: &[u8])`**:
   - Writes `(data.len() as u32).to_be_bytes()`, then `chunk_type`, then `data`, then `crc32(chunk_type ++ data).to_be_bytes()`.
   - IEEE 802.3 CRC-32 (`0xEDB88320` reflected polynomial, precomputed `const CRC32_TABLE: [u32; 256]`).
3. **`IHDR` Chunk (13 bytes)**:
   - `width: u32 BE`, `height: u32 BE`, `bit_depth = 8`, `color_type = 2` (RGB), `compression = 0`, `filter = 0`, `interlace = 0`.
4. **Scanline Assembly**:
   - Allocate `raw` of exact length `height * (1 + width * 3)`.
   - For each row `y in 0..height`: push filter byte `0x00` (`None`), followed by `pixels[y*stride .. (y+1)*stride]`.
5. **`IDAT` Zlib Stream (Two-Phase Verified Architecture)**:
   - **Phase 1 (Default — Verified Stored Blocks, Zero External Dependencies)**:
     - Header: `[0x78, 0x01]` (`CMF=0x78`, `FLG=0x01`, satisfies `(0x78 * 256 + 0x01) % 31 == 0`).
     - Split `raw` into blocks of at most `65_535` bytes:
       - `bfinal`: `0x01` for last block (or empty stream), `0x00` otherwise (`BTYPE = 00`).
       - `len: u16 LE`, `nlen = !len: u16 LE`, then raw bytes.
     - Trailer: 4-byte BE **Adler-32** checksum (`s1 = (s1 + b) % 65521`, `s2 = (s2 + s1) % 65521`, `(s2 << 16) | s1`).
     - Performance: ~0.2 ms for `1280 x 720` (`2.76 MB` output); trivial AnTT correctness proof!
   - **Phase 2 (Optional Drop-In Verified Compression)**:
     - The upstream Rattle repo ships a formally verified RFC 1950/1951 compressor at `@rattle//examples/zlib/zip` (`compress(data, level, out)`). Because `zlib_encode(raw: &[u8]) -> Vec<u8>` sits behind a single function boundary, we can optionally swap in verified DEFLATE compression (either `@rattle//examples/zlib/zip` or a verified RLE/fixed-Huffman encoder) to reduce `1280 x 720` PNG files from `2.76 MB` to `~40–90 KB` without touching the rasterizer or chunk framer!
6. **`IEND` Chunk (0 data bytes)**:
   - Always emits the exact 12 bytes `[0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82]`.

---

## 5. Formal Verification Matrix (Rattle + AnTT)

Every core crate uses `#![targets("x86_64-linux")]`, `#![total]` (or `#[total]` per public function), and keeps its AnTT specifications in `specs/Lib.antt`, loop invariants/measures in `proofs/Invariants.antt`, and goal proofs in `proofs/Lib.antt`.

| Crate | Verified Properties (`requires` / `ensures` / `ghost` invariants) | Termination Measures / Proof Strategy |
|---|---|---|
| **`crates/model`** | `PageDims` ghost invariant: `20000 <= w <= 200000`, `20000 <= h <= 200000`, `ml + mr + 5000 <= w`, `mt + mb + 5000 <= h`. `TextSlice` bounds helper predicate `valid_slice s buf := s.start + s.len <= length buf`. | Pure data & clamped constructors; discharged by `auto` / `grind_qf`. |
| **`crates/metrics`** | (1) `afm_width(font, b)` is `#[total]` for all `b: u8` with `222 <= result <= 1015`. (2) `sum_afm_widths` is `#[total]`, additive (`sum(a ++ b) == sum(a) + sum(b)`), and bounded `<= length text * 1015`. (3) `afm_to_cpt` is overflow-free for `text.len() <= 65536` and `font_size_cpt <= 14400`. (4) `wrap_line_step` strictly advances cursor (`next_pos > pos` whenever `pos < end`). | Loop measure `length text - i`; array indexing `b - 32 < 95` proved by branch facts + `auto`. |
| **`crates/parser`** | (1) `parse(input: &[u8]) -> Document` is `#[total]` (never panics, always terminates on arbitrary/adversarial/binary input). (2) Bounded container nesting (`depth <= 2`). (3) Every `TextSlice` emitted in `Document` satisfies `start + len <= length doc.text_arena`, and every byte in `doc.text_arena` is printable ASCII `32 <= b <= 126`. (4) Parsed `PageConfig` satisfies `PageDims` invariant. | Outer line scanner measure `length input - pos`; inline scanner measure `line_end - idx`; numeric parsers clamp via saturated arithmetic. |
| **`crates/layout`** | (1) `layout(doc: &Document) -> DisplayList` is `#[total]` and emits `1 <= pages.len() <= MAX_PAGES`. (2) **Page-Bound Containment**: for every page `p` and every `op` in `p.ops`: rects satisfy `x + w <= p.width_cpt × y + h <= p.height_cpt`; rounded rects satisfy `2 * radius <= w × 2 * radius <= h`; lines satisfy `x1, x2 <= p.width_cpt × y1, y2 <= p.height_cpt`; text runs satisfy `x <= p.width_cpt × baseline_y <= p.height_cpt × text_start + text_len <= length text_buf`. (3) **Table Column Conservation**: `length col_widths == num_cols`, every `col_w > 0`, and `sum(col_widths) == available_w`. | Word-wrap measure `end - pos`; pagination cannot infinite-loop because `break_page()` is guarded by `cursor_y > content_top` (and explicit `MAX_PAGES` cap). |
| **`crates/pdf`** | (1) `emit_pdf(dl: &DisplayList) -> Vec<u8>` is `#[total]` (requires `valid_display_list dl`). (2) **String Escaping Safety**: `escape_pdf_string` output contains only `0x20..=0x7E` and has balanced unescaped parentheses (`paren_depth == 0`, no dangling `\`). (3) **Coordinate Flip Safety**: `page_h - y - h` never underflows (directly from layout containment). (4) **Xref Table Monotonicity & Framing**: `length offsets == 6 + 2 * length dl.pages`; `0 < offsets[1] < offsets[2] < ... < offsets[M] < xref_offset < length out`; every xref entry is exactly 20 bytes; output begins with `%PDF-1.4\n` and ends with `%%EOF\n`. | Monotonicity follows inductively from each object writing `>= 1` byte (`length out` strictly increases before each `offsets.push`). |
| **`crates/png`** | (1) `rasterize_page(scene, cfg) -> Framebuffer` and `encode_png(&Framebuffer) -> Vec<u8>` are `#[total]`. (2) **Framebuffer Bounds**: `length fb.pixels == fb.width * fb.height * 3`; every pixel write satisfies `x < fb.width × y < fb.height` (zero OOB writes). (3) **Color Blend Range**: channel output `<= 255`. (4) **PNG & Zlib Framing**: output starts with 8-byte PNG signature and ends with 12-byte `IEND`; each chunk has length `12 + data.len()` with matching BE length and `crc32_spec`; stored zlib blocks satisfy `len + nlen == 0xFFFF`, `(cmf * 256 + flg) % 31 == 0`, exact decompressed byte count `height * (1 + 3 * width)`, and `adler32_spec` match. | Scanline loop measure `height - y`; stored-block loop measure `length raw - offset` with block size `min(65535, remaining) >= 1`. |

---

## 6. Module Split for Parallel Swarm Implementation

To enable **5 workers to implement, unit-test, and formally verify in parallel with zero overlapping file edits**, the repository under `/home/antigravity/rattle-engine/` is structured as 6 independent Bazel crates:

```
/home/antigravity/rattle-engine/
├── MODULE.bazel                 # References local @rattle override
├── BUILD.bazel                  # Top-level alias targets (all, test, bench)
├── docs/                        # Owned by spec-architect
│   ├── ARCHITECTURE.md
│   └── FONT_METRICS.md
├── crates/
│   ├── model/                   # Wave 1 (small, frozen first): shared IR & invariants
│   │   ├── BUILD.bazel
│   │   ├── src/lib.rt           # Color, FontId, Theme, Document AST, DisplayList IR
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   ├── metrics/                 # Worker A (can pair with model): AFM widths & wrapper
│   │   ├── BUILD.bazel
│   │   ├── src/lib.rt           # HELVETICA_WIDTHS, HELVETICA_BOLD_WIDTHS, measure, wrap
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   ├── parser/                  # Worker B: RattleDoc .rdoc -> Document
│   │   ├── BUILD.bazel
│   │   ├── src/{lib.rt, frontmatter.rt, inline.rt, blocks.rt}
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   ├── layout/                  # Worker C: Document -> DisplayList
│   │   ├── BUILD.bazel
│   │   ├── src/{lib.rt, flow.rt, table.rt, chart.rt, cards.rt, slide.rt}
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   ├── pdf/                     # Worker D: DisplayList -> PDF 1.4 Vec<u8>
│   │   ├── BUILD.bazel
│   │   ├── src/{lib.rt, fmt.rt, stream.rt, xref.rt}
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   ├── png/                     # Worker E: DisplayList -> Framebuffer -> PNG Vec<u8>
│   │   ├── BUILD.bazel
│   │   ├── src/{lib.rt, fb.rt, draw.rt, glyphs.rt, crc32.rt, adler32.rt, encode.rt}
│   │   ├── specs/Lib.antt
│   │   └── proofs/{Invariants.antt, Lib.antt}
│   └── cli/                     # Integration wave: thin #[unconfined] binary
│       ├── BUILD.bazel          # rattle_binary(name = "rattle-doc", o3 = True)
│       └── src/main.rt
├── examples/                    # Golden fixtures: report.rdoc, deck.rdoc, invoice.rdoc
└── bench/                       # Validation + head-to-head benchmark scripts
```

### Crate Dependency DAG & Wave Schedule

```
Wave 1 (Foundations — ~10 min):
   crates/model  ──►  crates/metrics
        │                   │
Wave 2 (4-Way Full Parallel — zero shared files):
   ┌────┼─────────┬─────────┼──────────┐
   ▼    ▼         ▼         ▼          ▼
parser  layout (depends on model+metrics)  pdf (model)  png (model+metrics)
   │    │                   │          │
Wave 3 (Integration, Validation & Benchmarks):
   └────┴─────────┬─────────┴──────────┘
                  ▼
              crates/cli  ──►  qpdf / pdfinfo / pdftoppm / pngcheck / benchmarks
```

### CLI Interface (`crates/cli/src/main.rt`)

```sh
# Emit vector PDF 1.4
rattle-doc input.rdoc --pdf output.pdf

# Emit PNG slides/pages (slide_01.png, slide_02.png, ...)
rattle-doc input.rdoc --png-dir out_slides/ --resolution 1280x720

# Emit both PDF and PNGs in a single parse+layout pass
rattle-doc input.rdoc --pdf output.pdf --png-dir out_pages/ --dpi 150

# Read from stdin, write PDF to stdout (ideal for AI agent pipes)
cat report.rdoc | rattle-doc --pdf - > report.pdf
```

---

## 7. Benchmarking & Verification Strategy

### 7.1 VM Tool Inventory (Verified on Current Sandbox)

| Category | Tool | Current Status | Notes |
|---|---|---|---|
| **Pre-Installed** | `google-chrome` `158.0.8127.36` | Installed (`/usr/bin/google-chrome`) | Headless Chrome HTML->PDF/PNG competitor baseline |
| **Pre-Installed** | `playwright` `1.65.2` | Installed (`/opt/pyenv/shims/playwright`) | Chromium PDF/PNG automation baseline |
| **Pre-Installed** | `python3` `3.12.16` + `PIL` (Pillow) | Installed | PNG decode/pixel verification, glyph atlas codegen, benchmark driver |
| **Pre-Installed** | `node` `22` | Installed | Optional JS baseline |
| **Installable (`apt`)** | `poppler-utils` `24.02.0` | Candidate ready | Provides `pdfinfo`, `pdftoppm`, `pdftotext` for PDF inspection & visual rendering |
| **Installable (`apt`)** | `qpdf` `11.9.0` | Candidate ready | Provides `qpdf --check` for strict PDF 1.4 syntax & xref verification |
| **Installable (`apt`)** | `pngcheck` `3.0.3` | Candidate ready | Strict PNG chunk, CRC-32, zlib, Adler-32 validator |
| **Installable (`apt`)** | `weasyprint` `61.1` | Candidate ready | Direct HTML/CSS -> PDF competitor benchmark |
| **Installable (`apt`)** | `ghostscript` `10.02.1`, `mupdf-tools` `1.23.10` | Candidate ready | Independent secondary PDF viewers/validators |
| **Installable (`pip`)** | `pypdf`, `reportlab` | `pip 26.3` ready | Python PDF parsing check & ReportLab competitor benchmark |

One-liner to install the validation & benchmark toolset during Wave 3:
```sh
sudo apt-get update && sudo apt-get install -y poppler-utils qpdf pngcheck weasyprint
pip install pypdf reportlab
```

### 7.2 Automated Validation Gates (Must All Pass)

1. **Formal Verification Gate**: `bazel build //...` exits `0` with zero `proved = False`, zero `axioms`, and all unit `#[test]` targets passing.
2. **PDF Structural Compliance Gate**:
   - `qpdf --check <file.pdf>` exits `0` with zero errors/warnings on every golden fixture (`report`, `deck`, `invoice`) and fuzz fixtures (empty input, unclosed blocks, 1000-char unbreakable tokens, special chars `()\` and UTF-8 punctuation).
   - `pdfinfo <file.pdf>` confirms exact page count and MediaBox (`595.28 x 841.89`, `612 x 792`, `960 x 540`).
   - `pdftotext <file.pdf> -` confirms every expected title, KPI value, table cell, and footer page number is present and uncorrupted.
   - `pypdf.PdfReader` opens and extracts text cleanly without warnings.
3. **PNG Structural Compliance Gate**:
   - `pngcheck -v <slide.png>` returns `OK` (valid signature, `IHDR`, zlib headers, `CRC-32`, `Adler-32`, `IEND`).
   - `PIL.Image.open(<slide.png>).verify()` passes and confirms exact pixel dimensions (`1280x720`, `1600x900`, `1240x1754`) and non-blank rendered pixel diversity.
4. **Visual Inspection Gate**:
   - Rasterize generated PDFs via `pdftoppm -png -r 150` AND inspect both PDF-rendered pages and pure-Rattle PNG slides visually to verify margins, typography, alignment, rounded cards, charts, zebra tables, and zero text overlap or clipping.

### 7.3 Honest Head-to-Head Benchmark Protocol

All engines render **visually equivalent content** across 3 workloads:
1. **`report-5p`**: 5-page A4 executive report (cover banner, KPI row, 2-col layout, 25-row multi-page table with repeated header, horizontal bar chart, callout, code block).
2. **`deck-10s`**: 10-slide 16:9 presentation (cover slide, KPI dashboard, comparison columns, vertical + horizontal bar charts, table slide, code slide) — measured for both PDF export and 10x `1280x720` PNG export.
3. **`invoice-1p`**: 1-page structured A4 invoice (metadata block, 15 line items, totals summary, payment callout).

**Measurements** (reported as `median`, `p95`, and `min` across 30 runs after 3 warmup runs, measured with `time.perf_counter_ns()` and `/usr/bin/time -v` for peak RSS):
- **RattleDoc (`rattle-doc`, `o3 = True`)**: standalone binary size (bytes / MB), cold CLI render time (ms), peak RSS (MB).
- **ReportLab (Python)**: runtime + package footprint, cold CLI render time (ms), peak RSS (MB).
- **WeasyPrint**: runtime + dependency footprint, cold CLI render time (ms), peak RSS (MB).
- **Headless Chrome (`google-chrome --headless --print-to-pdf`)**: binary footprint, cold CLI render time (ms), peak RSS (MB).
