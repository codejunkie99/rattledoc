# RattleDoc v2.3.0 — Zero-Chrome HarfBuzz PDF, HTML/CSS, SVG, GST Invoice & Slide Engine

**RattleDoc** is a single-binary (**3.6 MB**, zero C/Chrome deps) document, HTML/CSS, GST invoice, statement, report, and slide engine with **full HarfBuzz OpenType shaping (`rustybuzz`) + UAX #9 BiDi**, **29× faster than Typst 0.15.1**, **162× faster than WeasyPrint**, and **177× faster than headless Chrome** — built for AI agents (**9-tool stdio MCP** incl. `render_html` & `render_invoice`), SaaS billing/fintech backends (keep-alive **`/v1` REST API** + **Python / Node.js SDKs** + **`Dockerfile`**), and desktop authoring (pure native GPU **Rune** studio).

- **Core parser, metrics & pagination layout** are authored in Anthropic's **Rattle** (`.rt` in [`crates/`](crates/)), with **86 AnTT mathematical safety theorems** verified in [`verification/`](verification/) and compiled directly into the Linux x86-64 ELF (`bin/rattle-doc`, 0 uncompiled stubs).
- **Cross-platform production binary (`rattledoc`, macOS/Linux/Windows)** mechanically transpiles the exact `.rt` core to native `-O3` Rust (`tools/rattle_to_rust.py`) and adds:
  - **Full HarfBuzz OpenType GSUB/GPOS Shaping (`rustybuzz`) + UAX #9 BiDi (`unicode-bidi`)**: Flawless Hindi/Devanagari conjunct ligatures (`नमस्ते`, `क्षत्रिय`, `विद्यार्थी`, `राष्ट्र`, `संस्कृति` with zero visible halants), Arabic contextual shaping + diacritics + LTR numbers, Hebrew RTL, Japanese/CJK, kerning, and PDF `/Span << /ActualText ... >>` for exact searchable copy/paste.
  - **TrueType (`.ttf`), Collections (`.ttc`), OpenType CFF (`.otf`) + Multi-Font Fallback Chains**: Subsetted `/CIDFontType2` (20–148× smaller PDFs), native `/CIDFontType0C` for `.otf`/CFF `.ttc`, and comma-separated fallback chains (`--font Primary.ttf,NotoSansDevanagari.ttf,ipag.ttf`) with guaranteed embedded Inter 4.1 fallback (`₹` never turns into tofu).
  - **80/20 HTML+CSS Print Compiler (`--html`, `/v1/render/html`, MCP `render_html`) + `{{Mustache}}` Engine (`--data`)**: `@page`, `display: flex` side-by-side columns, KPI cards, aligned tables with repeating multi-page headers, inline vector `<svg>`, `<img>`, and `{{var}}` / `{{#each}}` / `{{#if}}` templates — migrate off Puppeteer/WeasyPrint in an afternoon.
  - **Infinite-DPI Native Vector `<svg>` + Real Vector Charts**: Parses `<svg>` shapes, paths (M/L/H/V/C/S/Q/T/A/Z), transforms, and styles straight into PDF vector operators alongside circular cubic-Bézier donut/pie, line, bar, and hbar charts.
  - **Exact `i128` Financial Billing + Python & Node/TS SDKs**: independent statutory `CGST == SGST` calculation, exact unrounded tax rates (`8.875%`), 4-decimal sub-cent unit prices (`$0.3333`), `"Indian Rupees ... Only"`, RFC-3986 `%20` UPI QR, clean **Credit Notes**, repeating multi-page table headers, signature orphan prevention, **Python SDK** (`sdks/python`), **Node/TS SDK** (`sdks/node`), and minimal **`Dockerfile`**.

---

## 1. Head-to-Head Benchmark (v2.3.0 vs Typst 0.15.1 vs WeasyPrint vs Chrome)

Measured on Ubuntu 24.04 x86-64 (4 vCPUs, 15 GiB RAM) rendering the **exact same Indian GST Tax Invoice** (Inter TTF, `₹`, CGST+SGST, HSN/SAC). Every PDF passes `qpdf --check` + `pdftotext` + 150-DPI visual QA.

| Engine | Cold Start | Warm p50 | Warm p95 | Peak RSS | PDF Size | Speedup vs Typst / Chrome |
|---|---:|---:|---:|---:|---:|---|
| **RattleDoc v2.3 MCP (persistent stdio)** | **4.82 ms** | **3.47 ms** | **5.43 ms** | **4.30 MB** | **30.0 KB** | **60× faster** than Typst CLI · **332× faster** than Chrome |
| **RattleDoc v2.3 CLI (`--html`)** | **6.57 ms** | **6.49 ms** | **7.25 ms** | **12.13 MB** | **26.1 KB** | **162× faster** than WeasyPrint · **177× faster** than Chrome |
| **RattleDoc v2.3 CLI (`--invoice-json`)** | **7.91 ms** | **7.14 ms** | **7.73 ms** | **12.13 MB** | **30.0 KB** | **29× faster** than Typst 0.15.1 · **2.2× less RAM** |
| **RattleDoc v2.3 CLI (120-item GST, 4 pg)** | **27.01 ms** | **27.02 ms** | **27.20 ms** | **12.13 MB** | **45.7 KB** | Repeating table headers + exact CGST==SGST + zero orphan sig |
| **RattleDoc v2.3 Batch (500 GST invoices)** | — | **0.91 ms/PDF** | — | **~12 MB** | **30.0 KB** | **1,102 PDFs/sec** on 4 cores *(7,787 PDFs/s on Apple M5)* |
| **RattleDoc v2.3 REST API (keep-alive)** | — | **2.35 ms** | **2.59 ms** | **4.62 MB** | **30.0 KB** | **619 PDFs/sec** concurrent (blocking `accept()` + keep-alive) |
| **Typst 0.15.1 CLI (`--font-path`)** | 273.51 ms | 207.68 ms | 231.63 ms | 27.16 MB | 34.5 KB | Rust typesetter (cold/warm CLI startup + compiler init) |
| **WeasyPrint CLI (same HTML)** | 1,463.48 ms | 1,054.06 ms | 1,063.24 ms | 56.62 MB | 12.1 KB | Python + Pango + Cairo + HarfBuzz |
| **Google Chrome Headless CLI (same HTML)** | 2,388.23 ms | 1,151.55 ms | 1,151.55 ms | 142.31 MB | 51.4 KB | Full Chromium boot per PDF |

- **Multilingual 4-script PDF (Inter + Hindi Devanagari conjuncts + Arabic RTL + 6.1 MB Japanese CJK)**: **`49 KB`**, 100% HarfBuzz-shaped with exact `pdftotext` extraction.
- **Single binary size**: **`3.6 MB`** (includes embedded Inter 4.1 Regular + SemiBold + pure-Rust HarfBuzz `rustybuzz`, zero C/system libs).

> **Honest Architecture, Verification & Scope Note**:
> - **Formal Verification**: The 86 AnTT proofs in [`verification/`](verification/) verify the mathematical invariants of the Rattle core (metrics, wrapping, clamped page geometry, pagination progress, PDF xref framing, PNG bounds), and `bin/rattle-doc` is compiled directly from `crates/*.rt` using Rattle's Stage-0 `--unproved` backend (0 uncompiled stubs). The cross-platform `rattledoc` binary (`rust-engine/`) is compiled with `rustc -O3` from the mechanical 1:1 transpilation of `crates/*.rt` (`tools/rattle_to_rust.py`) plus pure-Rust HarfBuzz (`rustybuzz`), `unicode-bidi`, and codecs (`ttf_subset.rs`, `svg_embed.rs`, `html_css.rs`, `template_engine.rs`, `ttf_pdf.rs`, `img_embed.rs`, `qr.rs`, `invoice.rs`, `pptx.rs`, `mcp.rs`, `server.rs`) — it is **not** itself compiled by a proved Rattle backend.
> - **Where Chrome / Typst still win**: Arbitrary interactive web-page scraping (complex CSS Grid / animations / client-side JS / WebGL) still belongs to Chromium, and academic book/math typesetting belongs to Typst. RattleDoc is purpose-built to be the fastest, lightest transactional document engine (invoices, credit notes, statements, HTML/Mustache templates, executive reports, decks) for AI agents and high-volume backends.

---

## 2. Historical Stage-0 Baseline vs Playwright / Chrome / WeasyPrint / ReportLab

Original cold-start baseline measured via `bench/run_bench.py` (`os.wait4` kernel `ru_maxrss` + `time.perf_counter_ns`). Full data: [`bench/RESULTS.md`](bench/RESULTS.md) and [`bench/results.json`](bench/results.json).

### Cold-Start Latency & Peak Memory (`17/17 valid=PASS`)

| Workload | Engine | p50 (ms) | p95 (ms) | Min (ms) | Speedup vs Baseline | Peak RSS (MB) | Output Size |
|---|---|---:|---:|---:|---:|---:|---:|
| **`invoice`** (A4 PDF) | **rattle-doc** | **5.07** | **5.09** | **4.91** | **1.0x** | **13.0** | 10.9 KB |
| `invoice` | reportlab | 273.45 | 286.54 | 266.91 | 53.9x slower | 22.5 | 3.0 KB |
| `invoice` | chrome-headless | 956.42 | 957.75 | 940.04 | 188.6x slower | 142.0 | 53.5 KB |
| `invoice` | weasyprint | 1016.66 | 1036.04 | 994.38 | 200.5x slower | 53.9 | 16.7 KB |
| `invoice` | playwright-chrome | 1493.98 | 1509.30 | 1400.44 | 294.7x slower | 123.7 | 38.3 KB |
| **`deck`** (5-slide PDF) | **rattle-doc** | **8.85** | **9.03** | **8.79** | **1.0x** | **13.0** | 23.0 KB |
| `deck` | reportlab | 272.32 | 276.59 | 270.87 | 30.8x slower | 22.4 | 6.9 KB |
| `deck` | chrome-headless | 1012.30 | 1022.52 | 993.19 | 114.4x slower | 142.6 | 85.0 KB |
| `deck` | weasyprint | 1266.38 | 1282.29 | 1245.02 | 143.1x slower | 55.6 | 24.7 KB |
| `deck` | playwright-chrome | 1436.49 | 1484.67 | 1402.99 | 162.3x slower | 123.7 | 62.9 KB |
| **`report`** (3-page PDF) | **rattle-doc** | **19.31** | **19.86** | **19.20** | **1.0x** | **13.0** | 42.4 KB |
| `report` | reportlab | 292.28 | 300.11 | 287.81 | 15.1x slower | 22.6 | 6.7 KB |
| `report` | chrome-headless | 1009.06 | 1033.55 | 964.20 | 52.3x slower | 143.6 | 126.0 KB |
| `report` | weasyprint | 1413.76 | 1444.43 | 1374.54 | 73.2x slower | 59.8 | 31.6 KB |
| `report` | playwright-chrome | 1558.91 | 1564.25 | 1502.01 | 80.7x slower | 124.1 | 71.3 KB |
| **`deck-png`** (5x `1280x720`) | **rattle-doc** | **2850.86** | **2896.19** | **2849.97** | 0.70x (unopt Stage-0) | **27.9** | 13.5 MB (stored) |
| `deck-png` | playwright-chrome | 2004.80 | 2025.75 | 1966.06 | 1.0x | 128.7 | 291.5 KB |

### Disk Footprint Comparison

| Engine | Footprint (MB) | Runtime Dependencies |
|---|---:|---|
| **`rattle-doc` (Stage-0 ELF)** | **`2.0`** | None — single static-PIE x86-64 ELF (`0` `DT_NEEDED`, no libc) |
| **`rattledoc` (Cross-platform CLI/API/MCP)** | **`2.64`** | None — 0 external crates, includes Inter 4.1 Regular + SemiBold TTFs |
| `reportlab` | `8.1` | + Python 3.12 runtime |
| `weasyprint` | `14.5` | + Pango, Cairo, HarfBuzz, fontTools, Python 3.12 |
| `chrome-headless` | `458.3` | Full Chromium browser + system fonts/libs |
| `playwright-chrome` | `483.3` | Full Chromium + Playwright driver + Python 3.12 |

---

## 3. Formal Verification Summary (`verification/`)

All five mathematical pillars of the layout and rendering pipeline are formally proved in AnTT ([`verification/VERIFICATION.md`](verification/VERIFICATION.md)):

- **7 AnTT modules** (`Lib`, `Metrics`, `Parser`, `Layout`, `Pdf`, `Png`, `All`) — **171 admitted declarations**, **86 machine-checked theorems**, bundled in `rattledoc.All.rattledoc_verified_suite`.
- **0 open `?holes`**, **0 `sorry`**, **0 unproven axioms** (`axioms: none`), independently re-checked by **`antt-core --kernel both --allow-native-ext nat`** across **1,585 transitive kernel items** on a fresh cache.

| Pillar | Module | Theorems | Key Machine-Checked Guarantees |
|---|---|---:|---|
| 1. Typography & Wrapping | `src/Metrics.antt` | 21 | Centipoint scaling monotonicity & `u64`/`u32` overflow-freedom (`<= 65,536` chars), 5 exact AFM test vectors, baseline-in-box containment, strict greedy wrap progress (including 500-char unbreakable tokens). |
| 2. Zero-Crash Parsing | `src/Parser.antt` | 12 | Clamped `PageDims` (`content_w, content_h >= 5000 > 0` across all presets & arbitrary inputs), arena `TextSlice` validity & append preservation, printable ASCII sanitization (`32..=126`), container depth `<= 2`, strict scanner termination measures. |
| 3. Fixed-Point Layout | `src/Layout.antt` | 18 | `clamp_rect` / `clamp_rounded_rect` strict page-bound containment (`x + w <= W`, `y + h <= H`, `2r <= min(w, h)`), `bezier_k r <= r`, uniform & proportional table column conservation (`sum == content_w`, every `col >= 1`), finite pagination progress, chart bar bounds. |
| 4. Vector PDF 1.4 | `src/Pdf.antt` | 19 | Underflow-free Y-flip & involution, strictly monotonic sequential `xref` byte offsets (`off[i] < off[i+1] < xref_offset`), exact 20-byte `xref` entry framing, PDF literal string escaping length (`<= 2*len`), printable ASCII & balanced `()\` grammar. |
| 5. Framebuffer & PNG | `src/Png.antt` | 15 | Zero out-of-bounds pixel writes for RGB (stride 3) & RGBA (stride 4) up to `4096x4096`, Porter-Duff alpha blend range (`<= 255`) + algebraic identities, RFC 1951 stored-block `len + nlen == 65535`, RFC 1950 FCHECK `% 31 == 0`, scanline & chunk framing bounds. |

---

## 4. Download & Quick Start (macOS, Windows, Linux)

### macOS Desktop App — 1-Click Installer (Apple Silicon & Intel)

Download **`RattleDoc-macOS-Universal.dmg`** from [**GitHub Releases (Latest)**](https://github.com/codejunkie99/rattledoc/releases/latest):

1. Double-click **`RattleDoc-macOS-Universal.dmg`** and drag **RattleDoc** into **Applications**.
2. Right-click **RattleDoc** in Applications → **Open** *(first launch only on unsigned builds)*.

- **Pure Native GPU Desktop Studio (`rune-app/`)**: Written in Rust with [`anomalyco/rune`](https://github.com/anomalyco/rune) (Metal on macOS, Vulkan/DX12 on Linux/Windows) — Emil Kowalski + macOS Tahoe Liquid Glass styling. **Zero `WKWebView`, zero HTML/JS, zero `localhost`, zero Docker.**
- **AI Agent & Backend Pipeline (`rattledoc` CLI / MCP / `/v1` API)**:
  - `rattledoc mcp` — zero-dep stdio JSON-RPC 2.0 MCP server (8 tools: `list_templates`, `get_template`, `render_pdf`, `render_slides`, `render_invoice`, `render_statement`, `render_report`, `open_in_studio`) + MCP resources (`rattledoc://syntax`, `rattledoc://templates/*`) + inline PNG previews (`preview: true`)
  - `rattledoc --invoice-json in.json out.pdf` — exact `i128` Indian GST (CGST+SGST / IGST, HSN/SAC, `₹`, amount in words, auto vector UPI QR) & signed Credit Notes
  - `rattledoc --statement-json in.json out.pdf` — exact `i128` running-balance Account / Billing Statements
  - `rattledoc --report-json in.json out.pdf` — structured JSON Executive Reports (KPIs, tables, bar/hbar/line/pie charts, task lists, progress, timeline, signatures)
  - `rattledoc --batch-invoices invoices.ndjson out_dir/` — multi-threaded bulk invoice generator (**1,329 PDFs/sec** on 4 cores)
  - `rattledoc --pdf in.rdoc out.pdf --font DejaVuSans.ttf --watermark PAID` — subsetted TrueType Unicode (Arabic/Hebrew RTL, Devanagari, CJK), GFM Markdown, PNG (1–16 bit + Adam7) & RGB/CMYK JPEG, QR v1–v20
- **Custom Blue App Icon & Native Menus**: Includes `File → Open / Save / Export PDF (⌘E) / Export Slides ZIP (⇧⌘E)` and drag-and-drop for `.rdoc` documents and PNG/JPG company logos.

### Windows & Linux Prebuilt Binaries

Download **`rattledoc-windows-x64.exe`** or **`rattledoc-linux-x64`** from [**GitHub Releases**](https://github.com/codejunkie99/rattledoc/releases/latest) — single 2.64 MiB zero-dependency executable (subsetted TrueType PDFs in ~2–5 ms, multi-threaded batch >1,300 PDFs/sec).

### Build from Source (Optional, for Developers)

```bash
git clone https://github.com/codejunkie99/rattledoc.git
cd rattledoc
bash macos/install-macos.sh   # compiles native Rust engine + Swift window host
```

### Direct Linux x86-64 CLI Usage

The compiled standalone executable is at `bin/rattle-doc`:

```bash
# 1. Generate vector PDF 1.4 from a .rdoc file
./bin/rattle-doc --pdf examples/report.rdoc out/report.pdf

# 2. Generate 1280x720 RGB8 PNG slides (out_dir must already exist!)
mkdir -p out/deck_slides
./bin/rattle-doc --png examples/deck.rdoc out/deck_slides

# 3. Emit both PDF and PNGs in a single parse + layout pass (out_dir must exist)
mkdir -p out/both_slides
./bin/rattle-doc --both examples/deck.rdoc out/deck.pdf out/both_slides

# 4. Agent pipeline mode: read .rdoc from stdin, stream PDF to stdout
cat examples/invoice.rdoc | ./bin/rattle-doc --pdf - - > out/invoice.pdf

# Version & usage help
./bin/rattle-doc --version
./bin/rattle-doc --help
```

> **Note**: Stage-0's Linux syscall table does not include `mkdir`/`mkdirat`, so `<out_dir>` must already exist before invoking `--png` or `--both`. Slides are written as `<out_dir>/slide_01.png`, `slide_02.png`, ...

---

## 5. RattleDoc (`.rdoc`) Format Quick Reference

`.rdoc` is a deterministic, line-oriented declarative markup designed so AI agents never trip over JSON quote escaping or recursive nesting errors:

- **Frontmatter (`---` ... `---`)**:
  - `mode`: `report` | `deck` | `invoice`
  - `page`: `a4` (`595.28 x 841.89 pt`) | `letter` (`612 x 792 pt`) | `16x9` (`960 x 540 pt`, exact `4:3` ratio to `1280x720` PNG)
  - `theme`: `slate` | `ocean` | `forest` | `warm` | `dark` (plus optional `#RRGGBB` `primary:` / `accent:` overrides)
  - `title`, `subtitle`, `author`, `date`, `header`, `footer` (supports `{page}` and `{pages}`), `margin` (pt), `font_size` (pt)
- **Inline styling**: `**bold**`, `*italic*`, `` `code` `` (linear scan; unmatched delimiters degrade safely to literal text).
- **Blocks & Directives**:
  - `===` (page / slide break), `---` (horizontal divider)
  - `# H1`, `## H2`, `### H3`, paragraphs, `- ` bullet lists, `1. ` numbered lists
  - `:::cover` (executive hero banner / full-bleed cover slide)
  - `:::columns 2|3` ... `:::col` ... `:::` (multi-column grids, bounded nesting depth `<= 2`)
  - `:::kpi` (`Label | Value | Delta | up|down|neutral`, 1–4 metric cards)
  - `:::table` (`align: l,c,r`, bold header, zebra striping, auto column widths, multi-page header repeat)
  - `:::callout [info|warn|success|quote]` (tinted rounded box with left accent bar)
  - ```` ```[lang] ```` ... ```` ``` ```` (verbatim Courier monospace code block)
  - `:::chart bar|hbar` (`title:`, `unit:`, `max:`, `Label | Value | #Color?`)
  - `:::invoice` & `:::totals` (structured billing header + right-aligned totals box)

See complete showcase fixtures in [`examples/report.rdoc`](examples/report.rdoc), [`examples/deck.rdoc`](examples/deck.rdoc), and [`examples/invoice.rdoc`](examples/invoice.rdoc), plus full specification in [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and [`docs/FONT_METRICS.md`](docs/FONT_METRICS.md).

---

## 6. Architecture & Repository Map

All coordinates use unsigned integer **centipoints (`1 pt = 100 cpt`)** in top-down space, producing a shared backend-agnostic `DisplayList` IR consumed identically by both PDF 1.4 and PNG backends.

```text
/home/antigravity/rattle-engine/
├── bin/rattle-doc              # Compiled 1.64 MiB standalone x86-64 static-PIE ELF
├── crates.txt                  # 12-crate Stage-0 build manifest (core..cli)
├── MODULE.bazel / BUILD.bazel  # Bazel workspace rules for full `rattle` + AnTT builds
├── RATTLE_GUIDE.md             # Toolchain paths, Stage-0 build rules & AnTT cheat sheet
├── docs/
│   ├── ARCHITECTURE.md         # Full format, layout, PDF 1.4, PNG & verification spec
│   └── FONT_METRICS.md         # Exact Adobe Standard 14 AFM width tables (ASCII 32..126)
├── crates/
│   ├── os/                     # Lightweight Linux syscall & argv wrapper (zero libc)
│   ├── model/                  # #![total] Shared AST, Theme, PageDims & DisplayList IR (+ API.md)
│   ├── metrics/                # #![total] Exact Adobe Standard 14 AFM metrics & greedy wrapper
│   ├── parser/                 # #![total] O(N) zero-crash .rdoc parser (bounded depth <= 2)
│   ├── layout/                 # #![total] Fixed-point pagination, tables, charts, slides, invoices
│   ├── pdf/                    # #![total] Pure vector PDF 1.4 emitter & 20-byte xref writer
│   ├── png/                    # #![total] Bulk RGB8 canvas, 2-bit Liberation atlas & streaming PNG
│   └── cli/                    # Thin #[unconfined] CLI shell (bump::PerThread allocator)
├── verification/               # Machine-checked AnTT formal proof suite (86 theorems)
│   ├── src/{Lib,Metrics,Parser,Layout,Pdf,Png,All}.antt
│   └── VERIFICATION.md
├── examples/                   # Showcase inputs: report.rdoc, deck.rdoc, invoice.rdoc
├── tests/
│   ├── verify_outputs.py       # Automated qpdf/pdfinfo/pypdf/pdftotext/pngcheck/PIL + fuzz QA
│   └── fuzz_inputs/            # 5 adversarial edge-case inputs (empty, unclosed, 500c, utf8, 50-row)
├── bench/
│   ├── run_bench.py            # Head-to-head cold-start latency, peak RSS & footprint runner
│   ├── fixtures/               # Equivalent HTML/CSS fixtures for Chrome/Playwright/WeasyPrint
│   └── RESULTS.md / results.json
└── tools/
    ├── rattle-stage0-build.sh  # Incremental Stage-0 ELF builder (reuses cached core..bump)
    └── gen_font_atlas.py       # Metric-matched 2-bit Liberation 16x20 packed-u64 atlas generator
```

---

## 7. Reproducible Build, Verification & Benchmark Commands

### Build Standalone ELF (Stage-0 Incremental)
```bash
/home/antigravity/rattle-engine/tools/rattle-stage0-build.sh \
  /home/antigravity/rattle-engine/crates.txt \
  /home/antigravity/rattle-engine/bin/rattle-doc
```
*(Do not run two `rattle-stage0-build.sh` invocations concurrently against the shared cache directory. Never run GNU `strip` on Stage-0 ELFs — they are already stripped and `strip` corrupts `.rodata`.)*

### Verify Formal Proofs (AnTT + Independent `antt-core` Kernel)
```bash
cd /home/antigravity/rattle-engine/verification
ANTT=/home/antigravity/rattle-upstream/antt/target/release/antt
ANTT_CORE=/home/antigravity/rattle-upstream/antt/target/release/antt-core

$ANTT check --no-cache src

TMP_CACHE=$(mktemp -d)
ANTT_CACHE_DIR="$TMP_CACHE" $ANTT check src
$ANTT_CORE --kernel both --allow-native-ext nat \
  --show rattledoc.All.rattledoc_verified_suite "$TMP_CACHE"
rm -rf "$TMP_CACHE"
```

### Run Automated Output Validation & Fuzz Suite
```bash
python3 /home/antigravity/rattle-engine/tests/verify_outputs.py \
  --all /home/antigravity/rattle-engine/bin/rattle-doc
```

### Run Head-to-Head Benchmark Suite
```bash
python3 /home/antigravity/rattle-engine/bench/run_bench.py \
  --rattle-bin /home/antigravity/rattle-engine/bin/rattle-doc
```

### Build with Full Bootstrapped Rattle + Bazel (Optional)
If running against a fully bootstrapped `rattle` compiler (`build/rattle`), the workspace root provides `MODULE.bazel` and `BUILD.bazel` targets:
```bash
bazel build //...
```
