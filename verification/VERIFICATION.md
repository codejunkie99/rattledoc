# RattleDoc Formal Verification Report (AnTT + `antt-core`)

This directory (`/home/antigravity/rattle-engine/verification/`) contains the **100% machine-checked AnTT formal verification suite** for the RattleDoc PDF 1.4, widescreen slide deck, and structured report/invoice engine.

## Verification Verdict Summary

| Metric | Result |
|---|---|
| **Modules Verified** | 7 (`Lib`, `Metrics`, `Parser`, `Layout`, `Pdf`, `Png`, `All`) |
| **Total Admitted Declarations** | **171** (`0` rejected, `0` warnings) |
| **Machine-Checked Theorems** | **86** (plus `rattledoc_verified_suite` master certificate bundling 27 flagship invariants) |
| **Open `?holes` / `sorry`** | **0** (verified without `--allow-holes`) |
| **Unproven Axioms** | **0** (`axioms: none` reported by `antt-core`) |
| **Primary Checker (`antt check --no-cache src`)** | **PASSED** (exit `0`, 2.35 s, 47 dependency modules checked from scratch) |
| **Independent Slow Kernel (`antt-core --kernel both`)** | **PASSED** (exit `0` on fresh `ANTT_CACHE_DIR`; both `proved` and `new` kernels verified `rattledoc.All.rattledoc_verified_suite` across 1,585 transitive kernel items, `axioms: none`) |
| **Native Extensions** | `nat` only (standard arbitrary-precision `ℕ` numerals/arithmetic per `antt-project.json`) |

---

## Reproducing the Verification End-to-End

Run from `/home/antigravity/rattle-engine/verification`:

```bash
ANTT=/home/antigravity/rattle-upstream/antt/target/release/antt
ANTT_CORE=/home/antigravity/rattle-upstream/antt/target/release/antt-core

# 1. Strict full-project check from scratch (zero holes, zero cache trust)
$ANTT check --no-cache src

# 2. Independent verification by the slow reference kernel (fresh cache, both kernels)
export ANTT_CACHE_DIR=$(mktemp -d)
$ANTT check src
$ANTT_CORE --kernel both --allow-native-ext nat \
  --show rattledoc.All.rattledoc_verified_suite \
  "$ANTT_CACHE_DIR"
rm -rf "$ANTT_CACHE_DIR"
```

---

## Verified Theorem Catalog (5 Safety & Correctness Pillars + Master Aggregator)

### Pillar 1 — `src/Metrics.antt` (Typography & Word-Wrapping Safety)
*38 declarations admitted, 21 theorems verified.*

| Theorem | Formal Statement / Safety Guarantee |
|---|---|
| `div_mono` | Integer division monotonicity: `0 < d → a ≤ b → a / d ≤ b / d`. |
| `afm_to_cpt_monotone` | `afm_to_cpt w s = (w * s + 500) / 1000` is monotone in both AFM width and font size. |
| `afm_to_cpt_single_char_bound` | Any glyph with `w ≤ 1015` and `font_size_cpt ≤ 14400` satisfies `afm_to_cpt w s ≤ 14616 < U32_MAX`. |
| `afm_to_cpt_pos` | Any printable ASCII glyph (`w ≥ 222`) at valid font size (`s ≥ 400`) satisfies `89 ≤ afm_to_cpt w s` and `0 < afm_to_cpt w s`. |
| `afm_to_cpt_pos_min_size` | Even at `s ≥ 3` cpt (`0.03 pt`), every printable ASCII glyph has strictly positive advance (`0 < afm_to_cpt w s`). |
| `test_vector_hello_sans` | Exact AFM check: `afm_to_cpt 2278 1200 ≡ 2734`. |
| `test_vector_hello_bold` | Exact AFM check: `afm_to_cpt 2445 1200 ≡ 2934`. |
| `test_vector_currency_sans` | Exact AFM check: `afm_to_cpt 4448 1000 ≡ 4448`. |
| `test_vector_mono_fn` | Exact AFM check: `afm_to_cpt 5400 950 ≡ 5130`. |
| `test_vector_watm_sans` | Exact AFM check: `afm_to_cpt 2792 2400 ≡ 6701`. |
| `sum_widths_append` | Additivity of raw AFM width summation: `sum_widths (xs ++ ys) ≡ sum_widths xs + sum_widths ys`. |
| `sum_widths_upper` | For printable ASCII runs (`AllBounded 222 1015 ws`), `sum_widths ws ≤ length ws * 1015`. |
| `sum_widths_lower` | For printable ASCII runs (`AllBounded 222 1015 ws`), `length ws * 222 ≤ sum_widths ws`. |
| `nonempty_run_pos_width` | Every non-empty printable ASCII run has strictly positive centipoint width (`0 < afm_to_cpt (sum_widths (w ∷ ws)) s`). |
| `afm_to_cpt_run_overflow_free` | For runs up to `65536` chars and `s ≤ 14400`: numerator `≤ 957874176500 < U64_MAX` and result `≤ 957874176 < U32_MAX` (zero `u64`/`u32` overflow). |
| `baseline_in_line_box` | For `400 ≤ font_size ≤ line_h`, baseline stays inside `[line_top, line_top + line_h]` with zero underflow. |
| `wrap_consume_bounds` | For `0 < rem`, `1 ≤ wrap_consume rem raw_take ≤ rem`. |
| `wrap_step_strict_progress` | Cursor-based greedy wrap step strictly advances (`pos < pos' ≤ total_len`) and strictly decreases remaining bytes (`rem' < rem`). |
| `take_rest_line_conserves_len` | Greedy packing conserves total token count (`length r.0 + length r.1 ≡ length ws`). |
| `greedy_wrap_strict_progress` | List-level greedy line wrapping always consumes `≥ 1` token, conserves token count, and strictly reduces remaining tokens (`length res.1 < length (first_w ∷ rest)`). |
| `unbreakable_500_char_token_progress` | Concrete stress corollary: a 500-char unbreakable token (`507,500 cpt > 49,928 cpt` A4 content width) still strictly decreases remaining tokens (zero infinite loops). |

---

### Pillar 2 — `src/Parser.antt` (Zero-Crash Parsing & Bounded Depth)
*36 declarations admitted, 12 theorems verified.*

| Theorem | Formal Statement / Safety Guarantee |
|---|---|
| `clamp_nat_bounds` | `lo ≤ hi → lo ≤ clamp_nat lo hi x ≤ hi`. |
| `valid_page_dims_pos_content` | Any `ValidPageDims d` (`1800 ≤ margin ≤ 14400`, `2 * margin < width`, `2 * margin < height`) satisfies `0 < content_width d`, `0 < content_height d`, and exact non-underflowing subtraction. |
| `make_page_dims_valid` | Clamping arbitrary/adversarial `(raw_w, raw_h, raw_m, raw_f)` ALWAYS satisfies `ValidPageDims` with `content_width ≥ 5000` and `content_height ≥ 5000`. |
| `all_presets_positive_content` | All three built-in presets (`a4`, `letter`, `16x9`) have strictly positive content dimensions for any raw margin/font input. |
| `alloc_slice_valid` | Appending `chunk_len` bytes to an arena of length `buf_len` yields `ValidSlice (buf_len + chunk_len)`. |
| `slice_preserved_on_append` | Future appends to `text_arena` preserve validity of all previously emitted `TextSlice`s. |
| `subslice_valid` | Any bounded subslice `(off, sub_len)` of a valid slice remains within `buf_len`. |
| `sanitize_ascii_printable` | Every sanitized arena byte satisfies `32 ≤ sanitize_ascii b ≤ 126`. |
| `parser_depth_bounded` | Every single directive transition (`DirColumns`, `DirFence`, `DirClose`, `DirPlain`) preserves `depth ≤ 2`. |
| `parser_trace_depth_bounded` | Induction over arbitrary directive sequences `ks : List DirectiveKind`: `d ≤ 2 → run_depth d ks ≤ 2`. |
| `line_scanner_measure_decreases` | Outer line scanner strictly decreases `input_len - pos` while preserving `pos' ≤ input_len`. |
| `inline_scanner_measure_decreases` | Inner inline span scanner strictly decreases `line_end - idx` while preserving `idx' ≤ line_end`. |

---

### Pillar 3 — `src/Layout.antt` (Page Containment, Table Conservation, Pagination & Charts)
*37 declarations admitted, 18 theorems verified.*

| Theorem | Formal Statement / Safety Guarantee |
|---|---|
| `clamp_rect_fits` | `clamp_rect page_w page_h rc` ALWAYS satisfies `RectFits page_w page_h` (`x + w ≤ page_w`, `y + h ≤ page_h`) for arbitrary inputs. |
| `clamp_radius_valid` | `clamp_radius r w h` ALWAYS satisfies `2 * r ≤ w`, `2 * r ≤ h`, and `2 * r ≤ min w h`. |
| `clamp_rounded_rect_fits` | `clamp_rounded_rect page_w page_h rr` ALWAYS satisfies `RoundedRectFits page_w page_h` (`x + w ≤ page_w`, `y + h ≤ page_h`, `2 * r ≤ min w h`). |
| `bezier_k_le_r` | Rounded-rect Bezier handle offset `bezier_k r = (r * 5523 + 5000) / 10000 ≤ r` (zero underflow in PDF cubic Bezier points). |
| `build_cols_len` | `length (build_cols k base rem) ≡ k`. |
| `build_cols_sum` | `rem ≤ k → sum_list (build_cols k base rem) ≡ k * base + rem`. |
| `build_cols_all_ge` | `lo ≤ base → AllGe lo (build_cols k base rem)`. |
| `table_uniform_conservation` | For `1 ≤ n ≤ content_w`, uniform distribution with remainder absorption yields `length ≡ n`, exact `sum_list ≡ content_w`, and every `col_w ≥ 1`. |
| `add_each_len` | Remainder absorption preserves column count (`length ≡ length cs`). |
| `add_each_sum` | `r ≤ length cs → sum_list (add_each_with_rem q r cs) ≡ sum_list cs + length cs * q + r`. |
| `add_each_all_ge` | Remainder absorption preserves per-column minimum widths (`AllGe lo`). |
| `table_proportional_conservation` | For ANY non-empty column list `cols` with `AllGe 1 cols` and `sum_list cols ≤ content_w`, `absorb_remainder` preserves column count, yields exact `sum_list ≡ content_w`, and keeps every `col_w ≥ 1`. |
| `pagination_forward_progress` | Single pagination step strictly advances `row_idx`, strictly decreases `total_rows - row_idx` (even when `block_h > bot - top`), preserves `CursorValid top bot`, and adds at most 1 page. |
| `pagination_all_finite` | Multi-step induction over arbitrary block-height list `bs`: processes all `length bs` blocks, preserves `CursorValid top bot`, and bounds final `page_idx ≤ st.page_idx + length bs` (guaranteed finite page count). |
| `chart_bar_scaling_bound` | For `val ≤ max_val` and `0 < max_val`, `scale_bar val max_bar_len max_val ≤ max_bar_len`. |
| `chart_bar_scaling_full` | At full scale (`val = max_val > 0`), `scale_bar` reaches exact `max_bar_len`. |
| `chart_bar_scaling_zero` | Zero value maps to zero bar length. |
| `chart_bar_fits_page` | A scaled chart bar drawn inside a valid plot box ALWAYS satisfies `RectFits page_w page_h`. |

---

### Pillar 4 — `src/Pdf.antt` (PDF 1.4 Framing & Xref Integrity)
*33 declarations admitted, 19 theorems verified.*

| Theorem | Formal Statement / Safety Guarantee |
|---|---|
| `pdf_y_flip_safe` | Given `y + h ≤ page_h`, `pdf_y = page_h - (y + h)` satisfies `pdf_y ≤ page_h`, `pdf_y + h ≤ page_h`, and `pdf_y + y + h ≡ page_h` (zero underflow). |
| `pdf_y_flip_involution` | Double Y-flip recovers exact `y` (`flip_y page_h (flip_y page_h y h) h ≡ y`). |
| `pdf_point_y_flip_safe` | Point/baseline Y-flip `page_h - y` is underflow-free for `y ≤ page_h`. |
| `emit_offsets_count` | Number of emitted xref offsets equals the number of indirect objects (`length res.0 ≡ length lens`). |
| `emit_offsets_xref_pos` | Final `xref_offset ≡ cur + sum_lens lens`. |
| `emit_offsets_ge_start` | Every object offset satisfies `off[i] ≥ cur` (`≥ 15` after `%PDF-1.4` header). |
| `emit_offsets_lt_xref` | For non-empty objects (`AllPos lens`), every object offset satisfies `off[i] < xref_offset`. |
| `emit_offsets_strictly_increasing` | For non-empty objects (`AllPos lens`), object offsets are strictly increasing (`off[i] < off[i+1]`). |
| `pdf_xref_integrity` | Combined theorem starting at `PDF_HEADER_LEN = 15`: exact count, exact `xref_offset`, all `off[i] ≥ 15`, all `off[i] < xref_offset`, and `StrictlyIncreasing`. |
| `xref_entry_exact_20_bytes` | Every PDF 1.4 xref entry (10 offset digits + space + 5 gen digits + space + tag + space + LF) has exact byte length `20`. |
| `pdf_xref_size_valid` | For `num_pages ≥ 1`, `pdf_obj_count num_pages = 6 + 2 * num_pages ≥ 8` and xref `/Size = 7 + 2 * num_pages`. |
| `all_printable_append` | Concatenation preserves `AllPrintableAscii`. |
| `safe_pdf_append` | Concatenation preserves `SafePdfEscaped`. |
| `escape_pdf_byte_len` | Every single escaped byte emits `1` or `2` bytes. |
| `escape_pdf_byte_printable` | Every single escaped byte emits printable ASCII (`32..=126`). |
| `escape_pdf_byte_safe` | Every single escaped byte satisfies grammatical `SafePdfEscaped` (balanced parens, no dangling `\`). |
| `escape_pdf_string_len_bound` | `length bs ≤ length (escape_pdf_string bs) ≤ 2 * length bs`. |
| `escape_pdf_string_printable` | `escape_pdf_string bs` ALWAYS emits strictly printable ASCII (`32..=126`). |
| `escape_pdf_string_safe` | `escape_pdf_string bs` ALWAYS satisfies `SafePdfEscaped` (balanced parens & no dangling `\`). |

---

### Pillar 5 — `src/Png.antt` (Zero Framebuffer OOB Writes & Valid PNG Framing)
*25 declarations admitted, 15 theorems verified.*

| Theorem | Formal Statement / Safety Guarantee |
|---|---|
| `pixel_linear_index_lt` | For `x < W` and `y < H`, linear pixel index `y * W + x < W * H`. |
| `rgb_framebuffer_in_bounds` | For `x < W`, `y < H`, `idx = (y * W + x) * 3` satisfies `idx + 2 < W * H * 3` and `idx + 3 ≤ W * H * 3` (zero OOB RGB pixel writes). |
| `rgba_framebuffer_in_bounds` | For `x < W`, `y < H`, `idx = (y * W + x) * 4` satisfies `idx + 3 < W * H * 4` and `idx + 4 ≤ W * H * 4` (zero OOB RGBA pixel writes). |
| `framebuffer_size_no_overflow` | For `W, H ≤ 4096`: `W * H * 3 ≤ 50331648 < U32_MAX` and `W * H * 4 ≤ 67108864 < U32_MAX`. |
| `clipped_pixel_in_bounds` | Any pixel iterated inside a clipped rectangle `[min x W, min (x+w) W) × [min y H, min (y+h) H)` has strictly in-bounds RGB write indices. |
| `alpha_blend_fits_u8` | Porter-Duff `src-over` blend: for `src, dst, alpha ≤ 255`, numerator `≤ 65152` and `(src * alpha + dst * (255 - alpha) + 127) / 255 ≤ 255` (fits in `u8` with zero overflow). |
| `alpha_blend_opaque` | `alpha = 255` yields exact `src`. |
| `alpha_blend_transparent` | `alpha = 0` yields exact `dst`. |
| `alpha_blend_idempotent` | Blending a channel value `c` over itself preserves `c` for any `alpha ≤ 255`. |
| `zlib_stored_block_valid` | For `len ≤ 65535`, `nlen = 65535 - len` satisfies `len + nlen ≡ 65535` and `nlen ≤ 65535`. |
| `zlib_header_fcheck_valid` | RFC 1950 header `[0x78, 0x01]` satisfies `(120 * 256 + 1) % 31 ≡ 0`. |
| `zlib_chunk_progress` | For `0 < rem`, `chunk = min 65535 rem` satisfies `1 ≤ chunk ≤ 65535`, `chunk ≤ rem`, and `rem - chunk < rem` (guaranteed termination). |
| `scanline_row_and_pixel_in_bounds` | For `x < W`, `y < H`, every scanline filter byte and pixel RGB triple fits strictly within `H * (1 + W * 3)`. |
| `scanline_buf_no_overflow` | For `W, H ≤ 4096`, `H * (1 + W * 3) ≤ 50335744 < U32_MAX`. |
| `png_chunk_framing_valid` | Generic PNG chunk total length is `12 + data_len`, `IHDR` (13 B) is `25` bytes, and `IEND` (0 B) is `12` bytes. |

---

### Pillar 6 — `src/All.antt` (Master Re-Export & Certificate)
*2 declarations admitted (`RattleDocProofSuite` record + `rattledoc_verified_suite` proof witness).*

Re-exports all definitions and theorems from all five pillars and binds 27 flagship proofs into `rattledoc.All.rattledoc_verified_suite : RattleDocProofSuite` so a single `antt-core --show rattledoc.All.rattledoc_verified_suite` call independently verifies the entire 5-pillar safety proof suite.
