# Rattle & AnTT Developer Reference Guide (VM Setup)

> **Environment**: Ubuntu 24.04 x86-64 (AVX2 + AVX-512), 4 vCPUs, 15 GiB RAM (+ 8 GiB swap), 85 GiB free disk.
> **Upstream checkout**: `/home/antigravity/rattle-upstream` (`anthropics/rattle` @ `main`, shallow clone).
> **Persistent Stage-0 base cache**: `/home/antigravity/rattle-stage0-cache/` (`core`, `global`, `alloc`, `bump` pre-compiled through all 569 MIR batches!).

---

## 1. Upstream Agent Skills (Read Before Writing Code)

Every agent writing Rattle (`.rt`) or AnTT (`.antt`) MUST read the official Agent Skills shipped upstream:

| Skill / Reference | Path |
|---|---|
| **Rattle Skill** (`.rt`, contracts, invariants, proofs) | `/home/antigravity/rattle-upstream/skills/rattle/SKILL.md` |
| **AnTT Skill** (`.antt` syntax, tactics, holes, errors) | `/home/antigravity/rattle-upstream/skills/antt/SKILL.md` |
| Rattle Error & Open-Goal Catalog | `/home/antigravity/rattle-upstream/skills/rattle/references/errors.md` |
| Rattle Large/Fast Program Guide | `/home/antigravity/rattle-upstream/skills/rattle/references/large.md` |
| Rattle Lemma Cheat Sheet | `/home/antigravity/rattle-upstream/skills/rattle/references/lemmas.md` |
| Rattle Language Guide | `/home/antigravity/rattle-upstream/rattle/docs/GUIDE.md` |
| Rattle Threat Model | `/home/antigravity/rattle-upstream/rattle/docs/THREAT_MODEL.md` |

---

## 2. Installed Toolchain & Measured Timings / RAM

### Built & Verified Binaries
- **AnTT proof assistant & evaluator**: `/home/antigravity/rattle-upstream/antt/target/release/antt` (75 MB)
- **AnTT verified slow core kernel**: `/home/antigravity/rattle-upstream/antt/target/release/antt-core` (8.3 MB)
  - Built from `/home/antigravity/rattle-upstream/antt` via `RUSTUP_TOOLCHAIN=stable cargo build --release -p antt -p antt-core --config profile.release.lto=false --config profile.release.codegen-units=16` in **9m 27s**.
- **Incremental Stage-0 Rattle compiler wrapper**: `/home/antigravity/rattle-engine/tools/rattle-stage0-build.sh`
  - Wraps `/home/antigravity/rattle-upstream/rattle/reference/stage0/stage0.sh --unproved` while preserving all pre-cached `core`, `global`, `alloc`, and `bump` stages (item IDs `< 19030`) in `/home/antigravity/rattle-stage0-cache/work`.

### Why Stage-0 No-Std (`core + global + alloc + bump + custom os`) Instead of Full Bootstrap
- `anthropics/rattle` ships **no prebuilt binaries** (0 GitHub releases, tags, or Actions artifacts).
- Full `./bootstrap.sh` takes **4–6 hours on 12 cores + 32 GiB RAM** (~12–18+ hours on our 4-core / 15 GiB RAM VM), and resolving upstream `library/std` alone spikes to **17 GiB RAM**.
- By using `core + global + alloc + bump` + our lightweight ~120-line `os` crate (zero `library/std`), we stay far below 15 GiB RAM and produce real standalone x86-64 Linux ELF binaries!

### Measured Smoke Test Benchmarks (Real Runs on This VM)
| Step | Measured Wall Time | Peak RSS | Result |
|---|---|---|---|
| `antt check` (cold / warm) | **2.44 s** / **0.18 s** | < 300 MB | 5/5 admitted, 0 warnings, 0 holes |
| `antt-core --allow-native-ext nat` | **< 1 s** | < 300 MB | `passed` (5,319 items checked, `axioms: none`) |
| Stage-0 cold base build (`core + global + alloc + bump`) | ~28 min total (already cached!) | **3.61 GiB** (`Imported_core`), 0 swap | Permanently cached in `/home/antigravity/rattle-stage0-cache/work` |
| **Stage-0 incremental rebuild** (user crates after `bump`) | **163.5 s (2m 43s)** | **813.6 MB** | `0 functions aren't compiled`, **212 KB** standalone x86-64 ELF |

---

## 3. Exact CLI Commands

### A. Verifying AnTT Specifications & Proofs
```bash
ANTT=/home/antigravity/rattle-upstream/antt/target/release/antt
ANTT_CORE=/home/antigravity/rattle-upstream/antt/target/release/antt-core

# Fast iterative check allowing ?holes
$ANTT check --allow-holes src/Lib.antt

# Strict whole-project check (exit 0 = verified, no holes/errors)
$ANTT check src

# Inspect hole goal / type / normal form / format
$ANTT info src/Lib.antt:12:7
$ANTT type src/Lib.antt NAME
$ANTT nf src/Lib.antt NAME
$ANTT fmt src/Lib.antt

# Independent recheck with the verified slow kernel (fresh cache)
export ANTT_CACHE_DIR=$(mktemp -d)
$ANTT check --no-cache src
$ANTT_CORE --kernel both --allow-native-ext nat --show LIB.MOD.THEOREM "$ANTT_CACHE_DIR"
```

### B. Compiling Multi-Crate Rattle Programs to Standalone x86-64 Linux ELF (Stage 0)
```bash
/home/antigravity/rattle-engine/tools/rattle-stage0-build.sh \
  /path/to/crates.txt \
  /path/to/output-elf
```
- **IMPORTANT**: Do NOT run two `rattle-stage0-build.sh` invocations concurrently against the same `WORK` directory (they share `WORK` and `ANTT_CACHE_DIR`). If you need a separate scratch build dir, pass `WORK=... ANTT_CACHE_DIR=...` (or wait for the previous build to exit).
- **IMPORTANT (10-minute command timeout)**: Single user-crate incremental builds take ~2.5–4 min. If a very large first build ever hits a 10-min shell timeout, verify `pgrep -x antt` is empty (kill stale `antt` procs if needed) and re-run `stage0.sh` directly against the same `WORK` dir — every completed batch resumes automatically!

### C. Required `crates.txt` Template (Multi-Crate & Multi-Module)
**The first 4 lines MUST remain exactly `core`, `global`, `alloc`, `bump` in this order** so item IDs `0..19029` stay 100% cache-hit!
```text
core /home/antigravity/rattle-upstream/rattle/library/core/src/lib.rt
global /home/antigravity/rattle-upstream/rattle/library/global/src/lib.rt
alloc /home/antigravity/rattle-upstream/rattle/library/alloc/src/lib.rt global
bump /home/antigravity/rattle-upstream/rattle/library/bump/src/lib.rt
os /home/antigravity/rattle-engine/crates/os/src/lib.rt global alloc
model /home/antigravity/rattle-engine/crates/model/src/lib.rt global alloc
metrics /home/antigravity/rattle-engine/crates/metrics/src/lib.rt global alloc model
parser /home/antigravity/rattle-engine/crates/parser/src/lib.rt global alloc model
layout /home/antigravity/rattle-engine/crates/layout/src/lib.rt global alloc model metrics
pdf /home/antigravity/rattle-engine/crates/pdf/src/lib.rt global alloc model metrics
png /home/antigravity/rattle-engine/crates/png/src/lib.rt global alloc model metrics
cli /home/antigravity/rattle-engine/crates/cli/src/main.rt global alloc bump os model metrics parser layout pdf png
```
- Each line is `<crate_name> <path/to/src/lib.rt|main.rt> [earlier_crate_deps...]`.
- `core` is implicitly available to every crate (do not list `core` in deps).
- **Multi-module crates**: Any `.rt` file inside the same `src/` folder as `lib.rt`/`main.rt` is automatically parsed by `stage0.sh`; just declare `mod helper;` (or `pub mod helper;`) in `lib.rt`/`main.rt` and put `src/helper.rt` beside it! (Subfolders work too: `src/foo/bar.rt` -> `mod bar;` inside `src/foo.rt`).
- The last crate must define `fn main() -> u8` (or `fn main()`).

---

## 4. Critical No-Std & Stage-0 Rules (Read Carefully Before Writing `.rt` Code!)

### 1. Rattle Contracts (`requires` / `ensures` / `#![total]`) ARE Accepted by `stage0.sh`!
- Verified in `/home/antigravity/rattle-smoke/rattle-core/geom/src/lib.rt`:
  - `#![targets("x86_64-linux")]`, `#![total]`, `requires { ... }`, `ensures { ... }`, and `ghost { ... };` are **parsed and cleanly ignored under `--unproved`** by `stage0.sh`!
  - Therefore, write the **exact same idiomatic Rattle `.rt` source** with contracts (so it works both with `stage0.sh` right now AND with full `rattle` + `BUILD.bazel` later).
  - Note: Under `stage0.sh --unproved`, Rattle contracts, borrow checking, lifetimes, mutability, and integer overflows are **NOT checked at compile time** — so keep code strictly borrow-safe, overflow-safe, and validated by our AnTT verification suite (`verification/`) + runtime/fuzz tests!

### 2. No `String` in `alloc` — Use `Vec<u8>`, `&[u8]`, and `&str`!
- Without `std`, you have:
  - `core::*` (primitives, slices, `Option`, `Result`, `core::str`, `core::slice`, `core::ptr`, `core::operations`, `core::mem`, `core::cmp`).
  - `alloc::vec::Vec` and `alloc::boxed::Box` (and `alloc::boxed::BoxStr` / `BoxSlice`).
  - `bump::PerThread` (`#[global_allocator] static HEAP: bump::PerThread = bump::PerThread;` in the binary's `main.rt`).
- **`String` is in `std`, NOT `alloc`!** Use `Vec<u8>` for owned byte/ASCII buffers and `&[u8]` / `&str` for borrowed slices.
- There is **NO `println!` / `format!` / `std::io` / `std::fs` / `std::env`** without `std`. Use our lightweight `os` crate below!

### 3. Linux Syscalls & CLI Args Without `std`: The `os` Crate Rule!
- **CRITICAL**: In `rattle/reference/src/Names/Declarations.antt` (lines 222–226), `#[system_call = "..."]` is ONLY permitted inside crates named `"core"`, `"alloc"`, `"os"`, or `"std"`. Putting `#[system_call = "..."]` in any other crate fails with `"an unknown attribute"`.
- **Solution (tested & verified in `/home/antigravity/rattle-smoke/rattle-core/os/src/lib.rt`)**: Name our platform I/O crate **`os`** in `crates.txt`!
- **Exact supported syscalls** in Stage-0 (`rattle/reference/src/Encoding/Lang.antt`, lines 104–106):
  `read`, `write`, `open`, `openat`, `exit_group`, `close`, `fstat`, `newfstatat`, `pwrite64`, `renameat2`, `unlinkat`, `getdents64`, `lseek`, `pread64`, `statx`, `report`.
  - **NOTE**: `mkdir` / `mkdirat` is **NOT** in Stage-0's syscall table! For `--png <in.rdoc> <out_dir>`, assume `<out_dir>` already exists (and emit clear error to stderr if `openat` fails).
- **Exact syscall signatures** (verified against `library/std/src/os/linux.rt` & executed in `smoke-elf`):
  ```rattle
  #[system_call = "read"]
  unsafe fn raw_read(fd: u32, buf: *mut u8, len: usize) -> isize;

  #[system_call = "write"]
  unsafe fn raw_write(fd: u32, buf: *const u8, len: usize) -> isize;

  // NOTE: path MUST be NUL-terminated AND pass path_len (including NUL)!
  #[system_call = "openat"]
  unsafe fn raw_openat(dirfd: u32, path: *const u8, flags: u32, mode: u32, path_len: usize) -> isize;

  #[system_call = "close"]
  unsafe fn raw_close(fd: u32) -> isize;

  #[system_call = "exit_group"]
  unsafe fn raw_exit_group(status: u8) -> isize;
  ```
  Flags (Linux x86-64): `AT_FDCWD = 0xffffff9cu32`, `O_RDONLY = 0`, `O_WRONLY = 1`, `O_CREAT = 64`, `O_TRUNC = 512`, `O_NOCTTY = 256`, mode `0o644`.
- **CLI arguments (`argv`) without `std`**: Read directly from `core::operations::inputs()` (returns `NonNull<[NonNull<u8>; 6]>`: `[0]=ARGUMENTS, [1]=VARIABLES, [2]=PAST_STRINGS, [3]=ARGV, [4]=ENVP, [5]=PAST_POINTERS`). See working, tested `get_args() -> Vec<&'static [u8]>` in `/home/antigravity/rattle-smoke/rattle-core/os/src/lib.rt`!

### 4. Stage-0 Performance & Correctness Gotchas (Avoid Quadratic Slowdowns!)
From `rattle/reference/stage0/README.md` & `rattle/reference/README.md`:
1. **Keep functions short (~30–100 lines max, < 500 locals)!** Stage-0 lowering time & memory grow **quadratically** with function length! Break large functions into small helpers.
2. **NEVER index a large `const` array inside a generic function** — Stage-0 rebuilds constant arrays on every index inside generic functions! Always index AFM tables and the glyph atlas inside concrete, non-generic functions (or pass `&[u8]` slices).
3. **Avoid `include_bytes!`, `concat!`, `debug_assert!`, `vec![...]` with huge lists, `static mut`, `union`, `dyn` coercions, complex iterator chains, and guarded `match` patterns** (some built-in macros and guarded patterns are unsupported or slow in Stage-0). Use explicit `while` / `for` loops, `Vec::new()` + `.push()`, and plain `match` / `if`!
4. **Always derive `Drop` or `Clone, Copy`** on every `struct` and `enum` (Rattle types are linear by default).
5. **Format large `const` arrays across multiple lines** (do not put > 40 KB on a single line; `stage0.sh` splits very long lines only at `; pub const `).
6. **Avoid `Vec::with_capacity` / `reserve` surprises**: `Vec::new()` + `.push()` and `buf.split_at(n)` are verified and fast on `bump::PerThread`.
7. **Always check `0 functions aren't compiled`** in `stage0.sh` output! If any user function is listed in `skipped` or `uncompiled` (`$WORK/stubs`), calling it will trap at runtime — fix the syntax/type issue immediately!

---

## 5. Practical Rattle & AnTT Cheat Sheet

### Rattle Language Essentials
- **Target & Totality**: `#![targets("x86_64-linux")]` fixes `usize` to 64-bit; `#![total]` on pure library crates.
- **Unsigned `u32` fixed-point**: Unsigned integers map to native `ℕ` in AnTT (`omega`/`grind` discharge automatically). Avoid floats in layout geometry!
- **Upstream Verified `zlib` Reference**: `/home/antigravity/rattle-upstream/rattle/examples/zlib/` has a full verified RFC 1950/1951 compressor (`zip/src/lib.rt`: `compress_bound`, `compress`, `decompress`) and Adler-32 (`third_party/adler2/checksum/src/lib.rt`).

### How Rattle Values Map to AnTT Clauses
| Rattle | AnTT Clause / Spec |
|---|---|
| `u8`..`u64`, `usize` | `ℕ` (spaces required around operators: `a + b`, `[ 1, 2 ]`) |
| `bool` | `Bool` (not a prop: write `b ≡ true` or `result ≡ ltb a b`) |
| `Vec<T>`, `[T; N]`, `&[T]` | `List T`; length is `length xs.now`; index `xs[i]` gives `get_elem? xs i ≡ Some v` |
| `&str`, `String` | `List ℕ` (UTF-8 bytes) |
| `x: &T` / `x: &mut T` | `x.now` / `x.old`, `x.new` |
| `enum E`, `const K` | `types.Variant`, `types.K` (NEVER bare `K` in pattern — binds fresh var!) |

### Working Reference Smoke Test Paths
- **AnTT verification smoke project**: `/home/antigravity/rattle-smoke/antt-project.json` + `/home/antigravity/rattle-smoke/src/Lib.antt`
- **Multi-crate no-std Rattle smoke project**:
  - Manifest: `/home/antigravity/rattle-smoke/rattle-core/crates.txt`
  - Library crate with contracts: `/home/antigravity/rattle-smoke/rattle-core/geom/src/lib.rt`
  - Lightweight syscall + argv `os` crate: `/home/antigravity/rattle-smoke/rattle-core/os/src/lib.rt`
  - Multi-module binary crate: `/home/antigravity/rattle-smoke/rattle-core/src/main.rt` + `src/helper.rt`
  - Compiled 212 KB standalone x86-64 ELF binaries: `/home/antigravity/rattle-smoke/rattle-core/smoke-elf` & `smoke-elf-v2`
