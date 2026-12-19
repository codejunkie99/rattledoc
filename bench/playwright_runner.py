#!/usr/bin/env python3
"""
Standalone Playwright+Chrome runner for honest cold-start PDF and 1280x720 PNG
slide export benchmarking.

Usage:
  python3 bench/playwright_runner.py pdf <input.html> <output.pdf> [deck|a4]
  python3 bench/playwright_runner.py png <deck.html> <output_dir>
"""

from __future__ import annotations

import pathlib
import sys
from playwright.sync_api import sync_playwright


def main() -> None:
    if len(sys.argv) < 4:
        print("Usage: playwright_runner.py <pdf|png> <in.html> <out> [deck|a4]", file=sys.stderr)
        sys.exit(2)
    mode = sys.argv[1]
    html_path = pathlib.Path(sys.argv[2]).resolve()
    out_target = pathlib.Path(sys.argv[3]).resolve()
    page_mode = sys.argv[4] if len(sys.argv) > 4 else "a4"

    with sync_playwright() as p:
        browser = p.chromium.launch(
            executable_path="/usr/bin/google-chrome",
            args=["--no-sandbox", "--disable-gpu"],
        )
        if mode == "pdf":
            page = browser.new_page()
            page.goto(html_path.as_uri(), wait_until="load")
            if page_mode == "deck":
                page.pdf(path=str(out_target), width="1280px", height="720px", print_background=True, prefer_css_page_size=True)
            else:
                page.pdf(path=str(out_target), format="A4", print_background=True, prefer_css_page_size=True)
        elif mode == "png":
            out_target.mkdir(parents=True, exist_ok=True)
            page = browser.new_page(viewport={"width": 1280, "height": 720})
            page.goto(html_path.as_uri(), wait_until="load")
            slides = page.locator("section.slide")
            count = slides.count()
            for i in range(count):
                slides.nth(i).screenshot(path=str(out_target / f"slide_{i+1:02d}.png"))
        else:
            browser.close()
            sys.exit(2)
        browser.close()


if __name__ == "__main__":
    main()
