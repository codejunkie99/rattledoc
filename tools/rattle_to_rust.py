#!/usr/bin/env python3
"""
Mechanical Rattle (.rt) -> Native Rust (.rs) transpiler for RattleDoc.
Generates 1:1 native Rust modules directly from our formally verified Rattle crates
(crates/{model,metrics,parser,layout,pdf,png}) so the core layout/PDF/PNG engine
has a SINGLE source of truth in Rattle while compiling natively with `rustc -O3`
for macOS (Apple Silicon & Intel), Windows, and Linux with zero Docker required.
"""

import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
CRATES_IN = os.path.join(ROOT, "crates")
OUT_BASE = os.path.join(ROOT, "rust-engine", "src", "rt_core")

CRATES = ["model", "metrics", "parser", "layout", "pdf", "png"]


def strip_braced_clause(src: str, keyword: str) -> str:
    """Strip Rattle `requires { ... }` / `ensures { ... }` / `ghost { ... };` blocks."""
    out = []
    i = 0
    n = len(src)
    pat = re.compile(r'(?m)^[ \t]*' + keyword + r'[ \t]*\{')
    while i < n:
        m = pat.search(src, i)
        if not m:
            out.append(src[i:])
            break
        out.append(src[i:m.start()])
        # Find matching closing brace
        j = m.end()
        depth = 1
        while j < n and depth > 0:
            ch = src[j]
            if ch == '{':
                depth += 1
            elif ch == '}':
                depth -= 1
            j += 1
        # Consume optional trailing semicolon and newline
        while j < n and src[j] in ' \t;':
            j += 1
        if j < n and src[j] == '\n':
            j += 1
        i = j
    return "".join(out)


def transpile_rt(code: str, crate_name: str, is_root: bool) -> str:
    # 1. Remove crate-level Rattle pragmas
    code = re.sub(r'(?m)^[ \t]*#!\[(targets\([^)]*\)|total|never_panics)\][ \t]*\n?', '', code)
    # 2. Remove function-level Rattle contracts
    for kw in ("requires", "ensures", "ghost"):
        code = strip_braced_clause(code, kw)
    # 3. Remove #[derive(Drop)] or Drop inside derive lists
    code = re.sub(r'#\[derive\(\s*Drop\s*\)\]', '', code)
    code = re.sub(r'#\[derive\(([^)]*)\bDrop\s*,\s*([^)]*)\)\]', r'#[derive(\1\2)]', code)
    code = re.sub(r'#\[derive\(([^)]*),\s*\bDrop\s*\)\]', r'#[derive(\1)]', code)
    # 4. Rewrite cross-crate imports into `crate::rt_core::<crate>`
    for dep in CRATES:
        code = re.sub(rf'\buse\s+{dep}::', f'use crate::rt_core::{dep}::', code)
        code = re.sub(rf'(?<![:\w]){dep}::', f'crate::rt_core::{dep}::', code)
    # 5. Rewrite `crate::` inside each sub-crate to `crate::rt_core::<crate_name>::`
    code = re.sub(r'\bcrate::(?!rt_core::)', f'crate::rt_core::{crate_name}::', code)
    # 6. Rewrite `use alloc::vec::Vec;` -> `use std::vec::Vec;`
    code = re.sub(r'\buse\s+alloc::vec::Vec;', 'use std::vec::Vec;', code)
    code = re.sub(r'\balloc::vec::Vec\b', 'std::vec::Vec', code)
    # 7. Map Rattle-specific alloc/slice shims to Rust std
    code = code.replace(".extend_from_bytes(", ".extend_from_slice(")
    code = re.sub(r'\bVec::zeroed\(([^)]+)\)', r'vec![0u8; \1]', code)
    code = code.replace("use core::slice::{copy_run, fill_bytes};", "use crate::rt_core::shims::{copy_run, fill_bytes};")
    code = code.replace("core::slice::fill_bytes(", "crate::rt_core::shims::fill_bytes(")
    code = code.replace("core::slice::copy_run(", "crate::rt_core::shims::copy_run(")
    code = code.replace("core::cmp::", "std::cmp::")
    code = code.replace("use core::", "use std::")
    if crate_name == "png" and is_root:
        code = re.sub(r'(?m)^mod canvas;', 'pub mod canvas;', code)
        code = re.sub(r'(?m)^mod draw;', 'pub mod draw;', code)
    if crate_name == "pdf" and is_root:
        code = re.sub(r'(?m)^mod format;', 'pub mod format;', code)
        code = re.sub(r'(?m)^mod ops;', 'pub mod ops;', code)
        code = re.sub(r'(?m)^mod writer;', 'pub mod writer;', code)
    # 8. Add header banner
    header = (
        f"// AUTO-GENERATED from crates/{crate_name} (.rt) by tools/rattle_to_rust.py\n"
        f"#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]\n\n"
    ) if is_root else "// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py\n\n"
    return header + code


def main():
    os.makedirs(OUT_BASE, exist_ok=True)
    for crate_name in CRATES:
        src_dir = os.path.join(CRATES_IN, crate_name, "src")
        dst_dir = os.path.join(OUT_BASE, crate_name)
        os.makedirs(dst_dir, exist_ok=True)
        for fname in sorted(os.listdir(src_dir)):
            if not fname.endswith(".rt"):
                continue
            in_path = os.path.join(src_dir, fname)
            out_name = "mod.rs" if fname == "lib.rt" else fname[:-3] + ".rs"
            out_path = os.path.join(dst_dir, out_name)
            with open(in_path, "r", encoding="utf-8") as f:
                raw = f.read()
            rs = transpile_rt(raw, crate_name, is_root=(fname == "lib.rt"))
            with open(out_path, "w", encoding="utf-8") as f:
                f.write(rs)
            print(f"  {crate_name}/{fname} -> rt_core/{crate_name}/{out_name}")

    # Write rt_core/mod.rs with tiny Rattle shim helpers
    mod_rs = """//! 1:1 Native Rust twin mechanically transpiled from our verified Anthropic Rattle crates.
#![allow(dead_code, unused_imports, unused_variables, unused_mut)]

pub mod shims {
    #[inline]
    pub fn fill_bytes(dst: &mut [u8], val: u8) {
        dst.fill(val);
    }

    #[inline]
    pub fn copy_run(buf: &mut [u8], src_start: usize, dst_start: usize, len: usize) {
        if len == 0 {
            return;
        }
        buf.copy_within(src_start..src_start + len, dst_start);
    }
}

pub mod model;
pub mod metrics;
pub mod parser;
pub mod layout;
pub mod pdf;
pub mod png;
"""
    with open(os.path.join(OUT_BASE, "mod.rs"), "w", encoding="utf-8") as f:
        f.write(mod_rs)
    print("Generated rust-engine/src/rt_core/ successfully.")


if __name__ == "__main__":
    main()
