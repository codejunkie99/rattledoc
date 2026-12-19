#!/usr/bin/env python3
"""
Validation & Fuzz Test Harness for RattleDoc (`rattle-doc`).

Validates:
  1. Vector PDF 1.4 outputs:
     - `qpdf --check` (strict syntax, stream lengths, xref table integrity)
     - `pdfinfo` (page count, MediaBox dimensions)
     - `pypdf.PdfReader` (independent Python PDF parser + text extraction)
     - `pdftotext` (expected content assertions for report/deck/invoice)
     - `pdftoppm -png -r 150` -> `tests/rendered_previews/` for visual inspection
  2. Pure-Rattle PNG outputs:
     - `pngcheck -v` (signature, IHDR, zlib, CRC-32, Adler-32, IEND)
     - `PIL.Image.open().verify()` + exact dimensions check
     - Non-blank pixel variance / unique-color check
  3. Zero-crash fuzz harness (`--fuzz <bin>`):
     - Runs `<bin>` against every fixture in `tests/fuzz_inputs/`
     - Asserts exit code 0, zero signals/crashes, valid PDF (`qpdf --check`)

Examples:
  python3 tests/verify_outputs.py --pdf out/report.pdf --kind report
  python3 tests/verify_outputs.py --png out/slides/ --expect-size 1280x720
  python3 tests/verify_outputs.py --fuzz ./rattle-doc
  python3 tests/verify_outputs.py --all ./rattle-doc
"""

from __future__ import annotations

import argparse
import os
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import pypdf
from PIL import Image, ImageStat

REPO_ROOT = Path("/home/antigravity/rattle-engine")
EXAMPLES_DIR = REPO_ROOT / "examples"
FUZZ_DIR = REPO_ROOT / "tests" / "fuzz_inputs"
PREVIEWS_DIR = REPO_ROOT / "tests" / "rendered_previews"

EXPECTED_SPECS: Dict[str, Dict[str, object]] = {
    "report": {
        "min_pages": 2,
        "page_size_approx": (595.28, 841.89),
        "must_contain": [
            "Q4 Systems Performance",
            "Executive Summary",
            "RattleDoc",
            "Head-to-Head Latency Comparison",
            "crates/model",
            "png/encode",
            "Page 1 of",
        ],
    },
    "deck": {
        "min_pages": 5,
        "max_pages": 5,
        "page_size_approx": (960.0, 540.0),
        "must_contain": [
            "Formally Verified Document Layout",
            "Key Performance",
            "Modular Architecture",
            "Cold-Start Latency Benchmark",
            "Verification & Export Matrix",
            "Slide 2 / 5",
        ],
    },
    "invoice": {
        "min_pages": 1,
        "max_pages": 2,
        "page_size_approx": (595.28, 841.89),
        "must_contain": [
            "INV-2026-0419",
            "Acme Verified Systems Inc.",
            "Orbital Robotics Corporation",
            "$10,000.00",
            "$19,230.61",
            "021000021",
        ],
    },
}


def run_cmd(cmd: List[str], timeout: int = 30) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)


def parse_pdfinfo(stdout: str) -> Dict[str, str]:
    meta: Dict[str, str] = {}
    for line in stdout.splitlines():
        if ":" in line:
            k, v = line.split(":", 1)
            meta[k.strip()] = v.strip()
    return meta


def verify_pdf(
    pdf_path: Path,
    kind: Optional[str] = None,
    preview_dir: Optional[Path] = PREVIEWS_DIR,
    render_previews: bool = True,
) -> Tuple[bool, List[str]]:
    errors: List[str] = []
    if not pdf_path.exists():
        return False, [f"PDF does not exist: {pdf_path}"]
    size = pdf_path.stat().st_size
    if size < 100:
        return False, [f"PDF too small ({size} bytes): {pdf_path}"]

    # 1. qpdf --check
    q = run_cmd(["qpdf", "--check", str(pdf_path)])
    if q.returncode != 0:
        errors.append(f"qpdf --check failed (rc={q.returncode}): {(q.stdout + q.stderr).strip()}")

    # 2. pdfinfo
    pi = run_cmd(["pdfinfo", str(pdf_path)])
    if pi.returncode != 0:
        errors.append(f"pdfinfo failed: {pi.stderr.strip()}")
        meta = {}
    else:
        meta = parse_pdfinfo(pi.stdout)

    pages = int(meta.get("Pages", "0") or 0)
    if pages < 1:
        errors.append(f"pdfinfo reported invalid page count: {meta.get('Pages')}")

    # 3. pypdf independent parser
    try:
        reader = pypdf.PdfReader(str(pdf_path))
        if len(reader.pages) != pages and pages > 0:
            errors.append(f"pypdf page count ({len(reader.pages)}) != pdfinfo ({pages})")
    except Exception as exc:
        errors.append(f"pypdf failed to parse {pdf_path}: {exc}")

    # 4. pdftotext
    pt = run_cmd(["pdftotext", str(pdf_path), "-"])
    if pt.returncode != 0:
        errors.append(f"pdftotext failed: {pt.stderr.strip()}")
    extracted = pt.stdout

    # 5. Kind-specific assertions
    if kind and kind in EXPECTED_SPECS:
        spec = EXPECTED_SPECS[kind]
        min_p = spec.get("min_pages", 1)
        max_p = spec.get("max_pages")
        if pages < int(min_p):
            errors.append(f"{kind}: expected >= {min_p} pages, got {pages}")
        if max_p is not None and pages > int(max_p):
            errors.append(f"{kind}: expected <= {max_p} pages, got {pages}")

        page_size_str = meta.get("Page size", "")
        m = re.search(r"([0-9.]+)\s*x\s*([0-9.]+)\s*pts", page_size_str)
        if m and "page_size_approx" in spec:
            w, h = float(m.group(1)), float(m.group(2))
            ew, eh = spec["page_size_approx"]  # type: ignore[misc]
            if abs(w - ew) > 2.0 or abs(h - eh) > 2.0:
                errors.append(f"{kind}: Page size {w:.2f}x{h:.2f} pts != expected {ew:.2f}x{eh:.2f} pts")

        norm_text = re.sub(r"\s+", " ", extracted)
        for needle in spec.get("must_contain", []):  # type: ignore[attr-defined]
            if needle not in norm_text:
                errors.append(f"{kind}: missing expected text {needle!r} in pdftotext output")

    # 6. Render visual previews via pdftoppm
    rendered: List[Path] = []
    if render_previews and preview_dir is not None and pages > 0:
        out_subdir = preview_dir / pdf_path.stem
        out_subdir.mkdir(parents=True, exist_ok=True)
        for old in out_subdir.glob("page-*.png"):
            old.unlink()
        ppm = run_cmd(["pdftoppm", "-png", "-r", "150", str(pdf_path), str(out_subdir / "page")])
        if ppm.returncode != 0:
            errors.append(f"pdftoppm failed: {ppm.stderr.strip()}")
        else:
            rendered = sorted(out_subdir.glob("page-*.png"))
            if len(rendered) != pages:
                errors.append(f"pdftoppm produced {len(rendered)} PNGs for {pages} pages")

    status = "PASS" if not errors else "FAIL"
    print(
        f"[{status}] PDF {pdf_path.name}: {size:,} B, {pages} page(s), "
        f"size={meta.get('Page size', '?')}, previews={len(rendered)}"
    )
    for err in errors:
        print(f"   ERROR: {err}")
    return (len(errors) == 0), errors


def verify_png(
    png_path: Path,
    expect_size: Optional[Tuple[int, int]] = None,
) -> Tuple[bool, List[str]]:
    errors: List[str] = []
    if not png_path.exists():
        return False, [f"PNG does not exist: {png_path}"]
    size_bytes = png_path.stat().st_size

    # 1. pngcheck -v
    pc = run_cmd(["pngcheck", "-v", str(png_path)])
    if pc.returncode != 0 or ("No errors detected" not in pc.stdout and "OK:" not in pc.stdout):
        errors.append(f"pngcheck failed (rc={pc.returncode}): {(pc.stdout + pc.stderr).strip()}")

    # 2. PIL verify + dimensions + pixel variance
    dims = (0, 0)
    stddev_max = 0.0
    unique_colors = 0
    try:
        with Image.open(png_path) as im:
            im.verify()
        with Image.open(png_path) as im:
            dims = im.size
            if expect_size and dims != expect_size:
                errors.append(f"PNG dimensions {dims[0]}x{dims[1]} != expected {expect_size[0]}x{expect_size[1]}")
            rgb = im.convert("RGB")
            stat = ImageStat.Stat(rgb)
            stddev_max = max(stat.stddev)
            if stddev_max < 1.0:
                errors.append(f"PNG appears blank/flat (max channel stddev={stddev_max:.3f})")
            colors = rgb.getcolors(maxcolors=4096)
            unique_colors = len(colors) if colors is not None else 4096
            if unique_colors < 3:
                errors.append(f"PNG has too few distinct colors ({unique_colors})")
    except Exception as exc:
        errors.append(f"PIL failed to read {png_path}: {exc}")

    status = "PASS" if not errors else "FAIL"
    print(
        f"[{status}] PNG {png_path.name}: {size_bytes:,} B, {dims[0]}x{dims[1]}, "
        f"stddev={stddev_max:.1f}, colors>={unique_colors}"
    )
    for err in errors:
        print(f"   ERROR: {err}")
    return (len(errors) == 0), errors


def run_binary(template: str, bin_path: str, in_file: Path, out_target: Path) -> subprocess.CompletedProcess:
    cmd_str = template.format(
        bin=shlex.quote(bin_path),
        in_file=shlex.quote(str(in_file)),
        out_file=shlex.quote(str(out_target)),
        out_dir=shlex.quote(str(out_target)),
    )
    return subprocess.run(shlex.split(cmd_str), capture_output=True, text=True, timeout=30)


def run_fuzz_suite(bin_path: str, pdf_template: str) -> bool:
    fixtures = sorted(FUZZ_DIR.glob("*.rdoc"))
    if not fixtures:
        print(f"[FAIL] No fuzz fixtures found in {FUZZ_DIR}")
        return False

    ok_all = True
    with tempfile.TemporaryDirectory(prefix="rattledoc_fuzz_") as td:
        tmp = Path(td)
        for fx in fixtures:
            out_pdf = tmp / f"{fx.stem}.pdf"
            proc = run_binary(pdf_template, bin_path, fx, out_pdf)
            if proc.returncode != 0:
                print(
                    f"[FAIL] FUZZ {fx.name}: non-zero exit {proc.returncode}\n"
                    f"   stderr: {proc.stderr.strip()}"
                )
                ok_all = False
                continue
            ok, _ = verify_pdf(out_pdf, kind=None, preview_dir=None, render_previews=False)
            if not ok:
                ok_all = False
    return ok_all


def run_full_suite(bin_path: str, pdf_template: str, png_template: str) -> bool:
    ok_all = True
    with tempfile.TemporaryDirectory(prefix="rattledoc_verify_") as td:
        tmp = Path(td)
        for kind in ("report", "deck", "invoice"):
            src = EXAMPLES_DIR / f"{kind}.rdoc"
            out_pdf = tmp / f"{kind}.pdf"
            proc = run_binary(pdf_template, bin_path, src, out_pdf)
            if proc.returncode != 0:
                print(f"[FAIL] {kind} PDF generation failed (rc={proc.returncode}): {proc.stderr.strip()}")
                ok_all = False
            else:
                ok, _ = verify_pdf(out_pdf, kind=kind, preview_dir=PREVIEWS_DIR, render_previews=True)
                ok_all = ok_all and ok

        # Validate PNG slides for deck.rdoc
        png_dir = tmp / "deck_png"
        png_dir.mkdir(parents=True, exist_ok=True)
        proc = run_binary(png_template, bin_path, EXAMPLES_DIR / "deck.rdoc", png_dir)
        if proc.returncode != 0:
            print(f"[FAIL] deck PNG generation failed (rc={proc.returncode}): {proc.stderr.strip()}")
            ok_all = False
        else:
            pngs = sorted(png_dir.glob("*.png"))
            if len(pngs) != 5:
                print(f"[FAIL] expected 5 slide PNGs for deck.rdoc, found {len(pngs)}")
                ok_all = False
            for png_file in pngs:
                ok, _ = verify_png(png_file, expect_size=(1280, 720))
                ok_all = ok_all and ok

    print("\n--- Fuzz Suite ---")
    ok_all = run_fuzz_suite(bin_path, pdf_template) and ok_all
    return ok_all


def parse_size(s: Optional[str]) -> Optional[Tuple[int, int]]:
    if not s:
        return None
    w, h = s.lower().split("x", 1)
    return int(w), int(h)


def main() -> None:
    ap = argparse.ArgumentParser(description="Validate RattleDoc PDF/PNG outputs and run fuzz tests")
    ap.add_argument("--pdf", type=Path, help="Validate a single PDF file")
    ap.add_argument("--kind", choices=["report", "deck", "invoice"], help="Expected fixture assertions for --pdf")
    ap.add_argument("--preview-dir", type=Path, default=PREVIEWS_DIR, help="Directory for pdftoppm PNG previews")
    ap.add_argument("--no-previews", action="store_true", help="Skip pdftoppm preview rendering")
    ap.add_argument("--png", type=Path, help="Validate a single PNG file or directory of PNGs")
    ap.add_argument("--expect-size", type=str, help="Expected WxH dimensions for --png (e.g. 1280x720)")
    ap.add_argument("--fuzz", type=str, metavar="BIN", help="Run fuzz suite against binary")
    ap.add_argument("--all", type=str, metavar="BIN", help="Run golden PDF + PNG + fuzz suite against binary")
    ap.add_argument(
        "--pdf-cmd-template",
        type=str,
        default="{bin} --pdf {in_file} {out_file}",
        help="CLI template for PDF export (default: '{bin} --pdf {in_file} {out_file}')",
    )
    ap.add_argument(
        "--png-cmd-template",
        type=str,
        default="{bin} --png {in_file} {out_dir}",
        help="CLI template for PNG export (default: '{bin} --png {in_file} {out_dir}')",
    )
    args = ap.parse_args()

    ok = True
    ran_any = False

    if args.pdf:
        ran_any = True
        passed, _ = verify_pdf(
            args.pdf,
            kind=args.kind,
            preview_dir=args.preview_dir,
            render_previews=not args.no_previews,
        )
        ok = ok and passed

    if args.png:
        ran_any = True
        exp = parse_size(args.expect_size)
        targets = sorted(args.png.glob("*.png")) if args.png.is_dir() else [args.png]
        if not targets:
            print(f"[FAIL] No PNG files found at {args.png}")
            ok = False
        for t in targets:
            passed, _ = verify_png(t, expect_size=exp)
            ok = ok and passed

    if args.fuzz:
        ran_any = True
        ok = ok and run_fuzz_suite(args.fuzz, args.pdf_cmd_template)

    if args.all:
        ran_any = True
        ok = ok and run_full_suite(args.all, args.pdf_cmd_template, args.png_cmd_template)

    if not ran_any:
        ap.print_help()
        sys.exit(2)

    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
