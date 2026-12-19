#!/usr/bin/env python3
"""
Head-to-Head Benchmark Runner for RattleDoc vs. ReportLab, WeasyPrint,
Headless Chrome, and Playwright Chromium.

Measures per-engine, per-workload (`report`, `deck`, `invoice`, plus `deck-png`):
  - Cold-start wall-clock latency: min, median (p50), p95 (ms)
  - Peak RSS memory (MB) via Linux `os.wait4` (`ru_maxrss / 1024`)
  - Binary / runtime footprint on disk (MB)
  - Output file size (bytes) + structural validity (`qpdf --check` / `pngcheck`)

Writes:
  - `/home/antigravity/rattle-engine/bench/results.json`
  - `/home/antigravity/rattle-engine/bench/RESULTS.md`

Usage:
  python3 bench/run_bench.py --baselines-only --runs 3
  python3 bench/run_bench.py --rattle-bin ./rattle-doc --runs 10
"""

from __future__ import annotations

import argparse
import json
import math
import os
import shlex
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

REPO_ROOT = Path("/home/antigravity/rattle-engine")
EXAMPLES_DIR = REPO_ROOT / "examples"
FIXTURES_DIR = REPO_ROOT / "bench" / "fixtures"
BENCH_DIR = REPO_ROOT / "bench"


def run_measured(cmd: List[str]) -> Tuple[float, float]:
    """
    Execute `cmd` as a fresh child subprocess, returning:
      (wall_ms, peak_rss_mb)
    Uses Linux `os.wait4` to capture exact per-child `ru_maxrss` (KiB -> MB).
    """
    t0 = time.perf_counter_ns()
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    _, status, rusage = os.wait4(proc.pid, 0)
    elapsed_ms = (time.perf_counter_ns() - t0) / 1_000_000.0
    stderr_bytes = proc.stderr.read() if proc.stderr else b""
    if proc.stderr:
        proc.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        code = os.WEXITSTATUS(status) if os.WIFEXITED(status) else -os.WTERMSIG(status)
        raise RuntimeError(f"Command failed (exit {code}): {cmd}\n{stderr_bytes.decode('utf-8', 'replace')}")
    peak_rss_mb = rusage.ru_maxrss / 1024.0
    return elapsed_ms, peak_rss_mb


def percentile(values: List[float], pct: float) -> float:
    s = sorted(values)
    if not s:
        return 0.0
    idx = (len(s) - 1) * pct / 100.0
    lo = math.floor(idx)
    hi = math.ceil(idx)
    if lo == hi:
        return s[lo]
    return s[lo] + (s[hi] - s[lo]) * (idx - lo)


def dir_size_mb(path: Path) -> float:
    if not path.exists():
        return 0.0
    if path.is_file():
        return path.stat().st_size / (1024.0 * 1024.0)
    total = 0
    for root, _, files in os.walk(path):
        for fn in files:
            fp = Path(root) / fn
            try:
                if not fp.is_symlink():
                    total += fp.stat().st_size
            except OSError:
                pass
    return total / (1024.0 * 1024.0)


def measure_footprints(rattle_bin: Optional[Path]) -> Dict[str, Dict[str, Any]]:
    fp: Dict[str, Dict[str, Any]] = {}
    if rattle_bin and rattle_bin.exists():
        b_size = rattle_bin.stat().st_size
        fp["rattle-doc"] = {
            "footprint_mb": round(b_size / (1024.0 * 1024.0), 3),
            "detail": f"Standalone ELF binary ({b_size:,} bytes, 0 runtime deps)",
        }

    # ReportLab: Python interpreter + reportlab package
    import reportlab
    rl_pkg = Path(reportlab.__file__).resolve().parent
    py_bin = Path(sys.executable).resolve()
    py_lib = py_bin.parent.parent / "lib"
    fp["reportlab"] = {
        "footprint_mb": round(dir_size_mb(rl_pkg) + (py_bin.stat().st_size / (1024 * 1024)), 1),
        "detail": f"reportlab pkg ({dir_size_mb(rl_pkg):.1f} MB) + Python 3.12 runtime",
    }

    # WeasyPrint: system packages (weasyprint + pango/cairo/fonttools/etc.)
    wp_bin = shutil.which("weasyprint")
    wp_mb = 0.0
    if wp_bin:
        try:
            out = subprocess.check_output(
                ["dpkg-query", "-W", "-f=${Installed-Size}\n",
                 "weasyprint", "libpango-1.0-0", "libcairo2", "libharfbuzz0b", "python3-fonttools"],
                text=True,
                stderr=subprocess.DEVNULL,
            )
            wp_mb = sum(int(x) for x in out.split() if x.isdigit()) / 1024.0
        except Exception:
            wp_mb = 45.0
    fp["weasyprint"] = {
        "footprint_mb": round(wp_mb, 1),
        "detail": "weasyprint + Pango/Cairo/HarfBuzz/fontTools (+ Python runtime)",
    }

    # Chrome / Playwright
    chrome_dir = Path("/opt/google/chrome")
    chrome_mb = dir_size_mb(chrome_dir) if chrome_dir.exists() else 350.0
    fp["chrome-headless"] = {
        "footprint_mb": round(chrome_mb, 1),
        "detail": f"/opt/google/chrome ({chrome_mb:.1f} MB)",
    }
    fp["playwright-chrome"] = {
        "footprint_mb": round(chrome_mb + 25.0, 1),
        "detail": f"Chrome ({chrome_mb:.1f} MB) + Playwright driver + Python",
    }
    return fp


def check_valid(output: Path, is_png_dir: bool) -> Tuple[bool, int]:
    if is_png_dir:
        pngs = sorted(output.glob("*.png"))
        if not pngs:
            return False, 0
        total_b = sum(p.stat().st_size for p in pngs)
        for p in pngs:
            r = subprocess.run(["pngcheck", str(p)], capture_output=True)
            if r.returncode != 0:
                return False, total_b
        return True, total_b
    if not output.exists():
        return False, 0
    r = subprocess.run(["qpdf", "--check", str(output)], capture_output=True)
    return (r.returncode == 0), output.stat().st_size


def bench_case(
    engine: str,
    workload: str,
    cmd: List[str],
    out_path: Path,
    runs: int,
    warmup: int,
    is_png_dir: bool = False,
) -> Dict[str, Any]:
    for _ in range(warmup):
        if is_png_dir:
            out_path.mkdir(parents=True, exist_ok=True)
        run_measured(cmd)

    times: List[float] = []
    rss_vals: List[float] = []
    for _ in range(runs):
        if is_png_dir and out_path.exists():
            shutil.rmtree(out_path)
            out_path.mkdir(parents=True, exist_ok=True)
        elif not is_png_dir and out_path.exists():
            out_path.unlink()
        ms, rss = run_measured(cmd)
        times.append(ms)
        rss_vals.append(rss)

    valid, out_bytes = check_valid(out_path, is_png_dir)
    res = {
        "engine": engine,
        "workload": workload,
        "runs": runs,
        "min_ms": round(min(times), 2),
        "p50_ms": round(statistics.median(times), 2),
        "p95_ms": round(percentile(times, 95), 2),
        "peak_rss_mb": round(statistics.median(rss_vals), 1),
        "output_bytes": out_bytes,
        "valid": valid,
    }
    print(
        f"  {engine:<18} | {workload:<10} | p50={res['p50_ms']:>7.2f} ms "
        f"(min={res['min_ms']:>6.2f}, p95={res['p95_ms']:>7.2f}) | "
        f"RSS={res['peak_rss_mb']:>5.1f} MB | size={out_bytes:>9,} B | valid={valid}"
    )
    return res


def format_markdown(results: List[Dict[str, Any]], footprints: Dict[str, Dict[str, Any]]) -> str:
    lines = [
        "# RattleDoc Head-to-Head Benchmark Results",
        "",
        "Cold-start subprocess measurements (Linux `os.wait4` peak RSS + monotonic `perf_counter_ns`), "
        "verified with `qpdf --check` (PDF) and `pngcheck` (PNG).",
        "",
        "## Latency, Memory & Output Size",
        "",
        "| Workload | Engine | p50 (ms) | p95 (ms) | Min (ms) | Peak RSS (MB) | Output Size | Valid |",
        "|---|---|---:|---:|---:|---:|---:|:---:|",
    ]
    for r in results:
        kb = f"{r['output_bytes'] / 1024.0:,.1f} KB"
        chk = "PASS" if r["valid"] else "FAIL"
        lines.append(
            f"| `{r['workload']}` | **{r['engine']}** | {r['p50_ms']:.2f} | {r['p95_ms']:.2f} | "
            f"{r['min_ms']:.2f} | {r['peak_rss_mb']:.1f} | {kb} | {chk} |"
        )
    lines.extend([
        "",
        "## Binary / Runtime Footprint on Disk",
        "",
        "| Engine | Footprint (MB) | Notes |",
        "|---|---:|---|",
    ])
    for eng, info in footprints.items():
        lines.append(f"| **{eng}** | {info['footprint_mb']} | {info['detail']} |")
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    ap = argparse.ArgumentParser(description="Run RattleDoc head-to-head PDF/PNG benchmarks")
    ap.add_argument("--rattle-bin", type=Path, default=None, help="Path to compiled rattle-doc binary")
    ap.add_argument("--baselines-only", action="store_true", help="Run baseline engines only (skip rattle-doc)")
    ap.add_argument("--runs", type=int, default=5, help="Measured runs per case for fast engines (default: 5)")
    ap.add_argument("--browser-runs", type=int, default=3, help="Measured runs for Chrome/Playwright (default: 3)")
    ap.add_argument("--warmup", type=int, default=1, help="Warmup runs per case (default: 1)")
    ap.add_argument(
        "--pdf-cmd-template",
        type=str,
        default="{bin} --pdf {in_file} {out_file}",
        help="CLI template for rattle-doc PDF export",
    )
    ap.add_argument(
        "--png-cmd-template",
        type=str,
        default="{bin} --png {in_file} {out_dir}",
        help="CLI template for rattle-doc PNG export",
    )
    args = ap.parse_args()

    if not args.baselines_only and (args.rattle_bin is None or not args.rattle_bin.exists()):
        print("Error: pass --rattle-bin <path> or --baselines-only", file=sys.stderr)
        sys.exit(2)

    footprints = measure_footprints(None if args.baselines_only else args.rattle_bin)
    results: List[Dict[str, Any]] = []

    with tempfile.TemporaryDirectory(prefix="rattledoc_bench_") as td:
        tmp = Path(td)
        for workload in ("report", "deck", "invoice"):
            print(f"\n=== Workload: {workload} (PDF) ===")
            rdoc = EXAMPLES_DIR / f"{workload}.rdoc"
            html = FIXTURES_DIR / f"{workload}.html"

            if not args.baselines_only and args.rattle_bin is not None:
                out_p = tmp / f"rattle_{workload}.pdf"
                cmd_str = args.pdf_cmd_template.format(
                    bin=shlex.quote(str(args.rattle_bin)),
                    in_file=shlex.quote(str(rdoc)),
                    out_file=shlex.quote(str(out_p)),
                )
                results.append(bench_case("rattle-doc", workload, shlex.split(cmd_str), out_p, args.runs, args.warmup))

            # ReportLab
            out_rl = tmp / f"rl_{workload}.pdf"
            results.append(
                bench_case(
                    "reportlab",
                    workload,
                    [sys.executable, str(BENCH_DIR / "reportlab_runner.py"), workload, str(out_rl)],
                    out_rl,
                    args.runs,
                    args.warmup,
                )
            )

            # WeasyPrint
            if shutil.which("weasyprint"):
                out_wp = tmp / f"wp_{workload}.pdf"
                results.append(
                    bench_case(
                        "weasyprint",
                        workload,
                        ["weasyprint", str(html), str(out_wp)],
                        out_wp,
                        min(args.runs, 5),
                        args.warmup,
                    )
                )

            # Headless Chrome (--print-to-pdf)
            chrome_bin = shutil.which("google-chrome")
            if chrome_bin:
                out_ch = tmp / f"chrome_{workload}.pdf"
                results.append(
                    bench_case(
                        "chrome-headless",
                        workload,
                        [
                            chrome_bin,
                            "--headless",
                            "--no-sandbox",
                            "--disable-gpu",
                            "--no-pdf-header-footer",
                            f"--print-to-pdf={out_ch}",
                            html.resolve().as_uri(),
                        ],
                        out_ch,
                        args.browser_runs,
                        args.warmup,
                    )
                )

            # Playwright Chromium (PDF)
            out_pw = tmp / f"pw_{workload}.pdf"
            page_mode = "deck" if workload == "deck" else "a4"
            results.append(
                bench_case(
                    "playwright-chrome",
                    workload,
                    [sys.executable, str(BENCH_DIR / "playwright_runner.py"), "pdf", str(html), str(out_pw), page_mode],
                    out_pw,
                    args.browser_runs,
                    args.warmup,
                )
            )

        # PNG Slide Export Benchmark (5 slides @ 1280x720)
        print("\n=== Workload: deck-png (5 slides @ 1280x720 PNG) ===")
        if not args.baselines_only and args.rattle_bin is not None:
            out_rpng = tmp / "rattle_deck_png"
            cmd_str = args.png_cmd_template.format(
                bin=shlex.quote(str(args.rattle_bin)),
                in_file=shlex.quote(str(EXAMPLES_DIR / "deck.rdoc")),
                out_dir=shlex.quote(str(out_rpng)),
            )
            results.append(
                bench_case("rattle-doc", "deck-png", shlex.split(cmd_str), out_rpng, args.runs, args.warmup, is_png_dir=True)
            )

        out_pw_png = tmp / "pw_deck_png"
        results.append(
            bench_case(
                "playwright-chrome",
                "deck-png",
                [sys.executable, str(BENCH_DIR / "playwright_runner.py"), "png", str(FIXTURES_DIR / "deck.html"), str(out_pw_png)],
                out_pw_png,
                args.browser_runs,
                args.warmup,
                is_png_dir=True,
            )
        )

    payload = {
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "rattle_bin": str(args.rattle_bin) if args.rattle_bin else None,
        "footprints": footprints,
        "results": results,
    }
    res_json = BENCH_DIR / "results.json"
    res_md = BENCH_DIR / "RESULTS.md"
    res_json.write_text(json.dumps(payload, indent=2) + "\n")
    md_text = format_markdown(results, footprints)
    res_md.write_text(md_text)

    print(f"\nWrote {res_json} and {res_md}\n")
    print(md_text)


if __name__ == "__main__":
    main()
