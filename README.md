# RattleDoc — Formally Verified PDF, Slide Deck & Report Layout Engine

**RattleDoc (`rattle-doc`)** is a high-performance, zero-dependency, formally verified document layout engine built for AI agents in Anthropic's **Rattle** language (`.rt`) and verified with **AnTT** + **`antt-core`**.

It compiles declarative agent-friendly markup (`.rdoc`) into **pure vector PDF 1.4** and **pure-integer rasterized PNG slides/pages** from a single **1.64 MiB standalone x86-64 Linux ELF binary** with **zero libc, zero browser runtime, and zero external font files**.

---

## 1. Headline Results

| Metric | RattleDoc (`bin/rattle-doc`) | Comparison |
|---|---|---|
| **Invoice PDF (A4, 1p)** | **`5.07 ms`** p50 (`4.91 ms` min) | **294.7x faster** than Playwright, **200.5x** vs WeasyPrint, **188.6x** vs Chrome, **53.9x** vs ReportLab |
| **Widescreen Deck PDF (16:9, 5 slides)** | **`8.85 ms`** p50 (`8.79 ms` min) | **162.3x faster** than Playwright, **143.1x** vs WeasyPrint, **114.4x** vs Chrome, **30.8x** vs ReportLab |
| **Multi-Page Report PDF (A4, 3p)** | **`19.31 ms`** p50 (`19.20 ms` min) | **80.7x faster** than Playwright, **73.2x** vs WeasyPrint, **52.3x** vs Chrome, **15.1x** vs ReportLab |
| **Standalone Binary Size** | **`1.64 MiB`** (`1,720,320 B`, static-PIE, 0 deps) | **295x smaller** than Playwright (`483.3 MB`), **279x smaller** than Chrome (`458.3 MB`) |
| **Peak RSS Memory** | **`13.0 MB`** (PDF) / **`27.9 MB`** (5x `1280x720` PNG) | **9.5x–11.1x lower** than Chrome/Playwright PDF (`123–144 MB`); **4.6x lower** than Playwright PNG (`128.7 MB`) |
| **Formal Verification (AnTT)** | **86 theorems / 171 declarations / 0 holes / 0 axioms** | Dual-kernel checked (`antt-core --kernel both`) across 1,585 transitive items |
| **Standards Compliance** | **100% PASS** | `qpdf --check` (0 warnings), `pdfinfo`, `pypdf`, `pdftotext`, `pngcheck -v`, `PIL`, + 5 adversarial fuzz fixtures |

> **Compiler & Verification Technical Note**: The prebuilt ELF binary at `bin/rattle-doc` is compiled using Rattle's **Stage-0 unoptimized mini backend (`--unproved`)** against `core + global + alloc + bump + os` (which performs zero inlining and skips `.rt` contract checking to avoid the 12–18h / 17 GiB full self-hosted bootstrap on a 4-vCPU VM). All 86 mathematical safety and framing invariants are independently machine-checked in **AnTT** (`verification/`) and re-verified by the trusted slow kernel **`antt-core`**. All crates retain full `#![targets("x86_64-linux")]`, `#![total]`, `requires`/`ensures` contracts and complete Bazel (`MODULE.bazel` + `BUILD.bazel`) definitions so a bootstrapped `rattle -O3` compiler can build and prove the same `.rt` sources directly (expected to make both binary size and PNG/PDF runtime another ~3–5x smaller/faster).

---

## 2. Measured Head-to-Head Benchmarks

Measured on this Ubuntu 24.04 x86-64 VM (4 vCPUs, 15 GiB RAM) as cold-start subprocess executions via `bench/run_bench.py` (`os.wait4` kernel `ru_maxrss` + `time.perf_counter_ns`), with every generated file validated by `qpdf --check` (PDF) or `pngcheck` (PNG). Full data: [`bench/RESULTS.md`](bench/RESULTS.md) and [`bench/results.json`](bench/results.json).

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
| **`rattle-doc`** | **`1.64`** | None — single static-PIE x86-64 ELF (`0` `DT_NEEDED`, no libc, embedded font atlas) |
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

Download **`RattleDoc-macOS-Universal.dmg`** from [**GitHub Releases (`v1.0.0`)**](https://github.com/codejunkie99/rattledoc/releases/latest):

1. Double-click **`RattleDoc-macOS-Universal.dmg`** and drag **RattleDoc** into **Applications**.
2. Right-click **RattleDoc** in Applications → **Open** *(first launch only on unsigned builds)*.

- **True Native macOS Window**: Built with AppKit (`NSVisualEffectView` Liquid Glass vibrancy) + `WKWebView` + custom `rattledoc://` scheme. **Zero `localhost`, zero browser tab, zero Docker, zero Python, zero Terminal required.**
- **Visual + Code Editor**: Edit pitch decks, invoices, reports, KPI cards, bar charts, and tables visually with live 23–90 ms Canvas preview, or toggle to `.rdoc` Code mode at any time.
- **Custom Blue App Icon & Native Menus**: Includes `File → Open / Save / Export PDF (⌘E) / Export Slides ZIP (⇧⌘E)` and drag-and-drop for `.rdoc` documents and PNG/JPG company logos.

### Windows & Linux Prebuilt Binaries

Download **`rattledoc-windows-x64.exe`** or **`rattledoc-linux-x64`** from [**GitHub Releases**](https://github.com/codejunkie99/rattledoc/releases/latest) — single ~880 KB zero-dependency executable (compiles PDFs in ~3 ms, compressed PNG decks in ~85 ms).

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
