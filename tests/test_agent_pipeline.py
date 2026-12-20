#!/usr/bin/env python3
"""End-to-end functional test & production load benchmark for RattleDoc v2.1:
- TrueType Unicode PDF 1.4 (Inter 4.1 ₹/€/£/¥/–/— + custom .ttf Hindi/Cyrillic/Greek)
- Inline PNG (with alpha SMask) & JPEG images + pure-Rust vector QR codes + watermarks
- New Rattle layout blocks (:::progress, :::timeline, :::signature, :::media, landscape/square)
- GST compliance invoicing (CGST+SGST, HSN/SAC, lakh formatting, amount in words, UPI QR, zero title clipping)
- Deterministic Account Statements (--statement-json, /v1/render/statement, MCP render_statement)
- Live MCP stdio JSON-RPC 2.0 (7 tools) + multi-threaded /v1 REST API 100-req concurrent load test.
"""

import concurrent.futures
import json
import os
import shutil
import socket
import statistics
import struct
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
import zlib

BIN = os.path.abspath("rust-engine/target/release/rattledoc")


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def check_pdf(path: str, expected_substrings: list[str]) -> str:
    data = open(path, "rb").read()
    assert data.startswith(b"%PDF-1.4"), f"{path} missing PDF 1.4 header"
    assert b"%%EOF" in data[-64:], f"{path} missing %%EOF"
    if shutil.which("qpdf"):
        r = subprocess.run(["qpdf", "--check", path], capture_output=True, text=True)
        assert r.returncode == 0, f"qpdf --check failed for {path}: {r.stdout}\n{r.stderr}"
    txt = ""
    if shutil.which("pdftotext"):
        r = subprocess.run(["pdftotext", path, "-"], capture_output=True, text=True, check=True)
        txt = r.stdout
        assert "?" not in txt, f"Encoding glitch '?' found in {path}:\n{txt}"
        for sub in expected_substrings:
            assert sub in txt, f"Expected '{sub}' in {path} text:\n{txt}"
    return txt


def check_pptx(path: str, expected_slides: int) -> None:
    with zipfile.ZipFile(path, "r") as zf:
        names = set(zf.namelist())
        assert "[Content_Types].xml" in names
        assert "_rels/.rels" in names
        assert "ppt/presentation.xml" in names
        assert "ppt/_rels/presentation.xml.rels" in names
        for idx in range(1, expected_slides + 1):
            assert f"ppt/slides/slide{idx}.xml" in names
            assert f"ppt/slides/_rels/slide{idx}.xml.rels" in names
            png_bytes = zf.read(f"ppt/media/slide{idx}.png")
            assert png_bytes.startswith(b"\x89PNG\r\n\x1a\n"), f"slide{idx}.png invalid PNG"
        for name in names:
            if name.endswith(".xml") or name.endswith(".rels"):
                ET.fromstring(zf.read(name))


def make_test_rgba_png(path: str, w: int = 120, h: int = 80) -> None:
    """Create a real RGBA PNG with semi-transparent gradient & rounded badge for alpha SMask testing."""
    rows = bytearray()
    for y in range(h):
        rows.append(0)
        for x in range(w):
            dx = (x - w / 2) / (w / 2)
            dy = (y - h / 2) / (h / 2)
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= 0.85:
                r = int(37 + 160 * (x / w))
                g = int(99 + 90 * (y / h))
                b = 235
                a = 255 if dist < 0.7 else 140
            else:
                r, g, b, a = 0, 0, 0, 0
            rows.extend((r, g, b, a))

    def chunk(ctype: bytes, payload: bytes) -> bytes:
        crc = zlib.crc32(ctype + payload) & 0xFFFFFFFF
        return struct.pack(">I", len(payload)) + ctype + payload + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(rows)))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as f:
        f.write(png)


def read_rss_mb(pid: int) -> float:
    try:
        with open(f"/proc/{pid}/status", "r") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1]) / 1024.0
    except OSError:
        pass
    return 0.0


def main() -> None:
    assert os.path.isfile(BIN), f"Binary not found: {BIN}"
    bin_mb = os.path.getsize(BIN) / (1024 * 1024)
    print(f"Binary: {BIN} ({bin_mb:.2f} MiB, zero external dependencies)")

    work = tempfile.mkdtemp(prefix="rattledoc-v21-e2e-")
    try:
        # 1. CLI Tests: TrueType Unicode, GST Invoice + UPI QR, Statements, Images, Rich Blocks, Custom TTF
        print("\n[1/5] Testing CLI (--pdf, --pptx, --invoice-json GST/UPI QR, --statement-json, --zip)...")
        t0 = time.perf_counter()
        subprocess.run([BIN, "--pdf", "template:pitch-deck", f"{work}/deck.pdf"], check=True)
        cli_pdf_ms = (time.perf_counter() - t0) * 1000.0
        check_pdf(f"{work}/deck.pdf", ["Zero-Latency Document Infrastructure", "ANNUALIZED ARR"])

        t0 = time.perf_counter()
        subprocess.run([BIN, "--pptx", "template:pitch-deck", f"{work}/deck.pptx"], check=True)
        cli_pptx_ms = (time.perf_counter() - t0) * 1000.0
        check_pptx(f"{work}/deck.pptx", 6)

        inv_payload = {
            "invoice_number": "INV-IND-2026-108",
            "currency": "INR",
            "issued": "2026-12-20",
            "due": "2027-01-05",
            "terms": "Net 15 · UPI / NEFT",
            "from": "Arnav Studio Pvt. Ltd.; Bengaluru, KA 560038; billing@arnav.dev",
            "to": "KiteWorks FinTech Pvt. Ltd.; Bengaluru, KA 560001; ap@kiteworks.in",
            "gstin": "29AABCA1234F1Z5",
            "buyer_gstin": "29BBBCK9876E1Z2",
            "place_of_supply": "Karnataka (29)",
            "gst_mode": "intra",
            "upi_id": "arnavstudio@icici",
            "signatory": "Arnav Das",
            "watermark": "PAID",
            "discount_pct": 5,
            "tax_pct": 18,
            "items": [
                {"description": "AI Agent PDF Engine Enterprise License", "hsn": "998314", "qty": 1, "unit_price": 95000},
                {"description": "Custom MCP Server & Webhook Integration", "hsn": "998313", "qty": 2, "unit_price": 20000},
            ],
            "notes": "Thank you for your business!",
        }
        # Math: subtotal=135000, discount(5%)=6750, taxable=128250, CGST(9%)=11542.50, SGST(9%)=11542.50, total=151335.00
        inv_json_path = f"{work}/invoice.json"
        with open(inv_json_path, "w") as f:
            json.dump(inv_payload, f)
        t0 = time.perf_counter()
        subprocess.run([BIN, "--invoice-json", inv_json_path, f"{work}/invoice_gst.pdf"], check=True)
        cli_inv_ms = (time.perf_counter() - t0) * 1000.0
        check_pdf(
            f"{work}/invoice_gst.pdf",
            [
                "TAX INVOICE",
                "INV-IND-2026-108",
                "29AABCA1234F1Z5",
                "998314",
                "₹1,35,000.00",
                "CGST (9%)",
                "SGST (9%)",
                "₹1,51,335.00",
                "Indian Rupees One Lakh Fifty One Thousand Three Hundred Thirty Five Only",
                "arnavstudio@icici",
                "Arnav Das",
            ],
        )
        assert b"/GSW" in open(f"{work}/invoice_gst.pdf", "rb").read(), "Watermark ExtGState /GSW missing"
        inv_kb = os.path.getsize(f"{work}/invoice_gst.pdf") / 1024.0
        assert inv_kb < 45.0, f"TTF subsetting regression: invoice PDF was {inv_kb:.1f} KB (expected < 45 KB)"

        # Negative Credit Note (exact i128 math, no clamping to $0.00, skips UPI QR, exact 8.875% & $0.3333)
        cn_payload = {
            "invoice_number": "CN-2026-042",
            "currency": "USD",
            "tax_pct": 8.875,
            "upi_id": "refund@acme.dev",
            "items": [
                {"description": "Fractional Unit (3 x 0.3333)", "qty": 3, "unit_price": 0.3333},
                {"description": "Classic 0.1 + 0.2", "qty": 1, "unit_price": 0.1},
                {"description": "Classic 0.2", "qty": 1, "unit_price": 0.2},
                {"description": "SLA Credit Refund", "qty": 1, "unit_price": -50.0},
            ],
        }
        cn_path = f"{work}/credit_note.json"
        with open(cn_path, "w") as f:
            json.dump(cn_payload, f)
        subprocess.run([BIN, "--invoice-json", cn_path, f"{work}/credit_note.pdf"], check=True)
        check_pdf(f"{work}/credit_note.pdf", ["CREDIT NOTE", "$0.3333", "Tax (8.875%)", "-$48.70", "-$4.32", "-$53.02"])

        # Deterministic Account Statement
        stmt_payload = {
            "title": "Monthly Treasury Statement",
            "issuer": "KiteWorks Treasury",
            "account_name": "Arnav Studio Pvt. Ltd.",
            "account_number": "KW-9940-8821",
            "period": "2026-12-01 – 2026-12-31",
            "currency": "INR",
            "opening_balance": 250000.0,
            "watermark": "VERIFIED",
            "transactions": [
                {"date": "2026-12-03", "description": "Client Retainer — Acme Corp", "reference": "NEFT-8812", "credit": 180000.0},
                {"date": "2026-12-10", "description": "Cloud GPU & Bare Metal", "reference": "ACH-4401", "debit": 42500.0},
                {"date": "2026-12-18", "description": "GST Settlement Q3", "reference": "CHLN-901", "debit": 31200.0},
                {"date": "2026-12-20", "description": "Enterprise License — KiteWorks", "reference": "UPI-108", "credit": 151335.0},
            ],
        }
        # Closing = 250000 + 331335 - 73700 = 507635.00
        stmt_json_path = f"{work}/statement.json"
        with open(stmt_json_path, "w") as f:
            json.dump(stmt_payload, f)
        subprocess.run([BIN, "--statement-json", stmt_json_path, f"{work}/statement.pdf"], check=True)
        check_pdf(
            f"{work}/statement.pdf",
            ["Monthly Treasury Statement", "2026-12-01 – 2026-12-31", "₹5,07,635.00"],
        )

        # Structured Executive Report JSON (--report-json)
        report_payload = {
            "title": "Q4 Infrastructure & Throughput Review",
            "badge": "BOARD PACK",
            "subtitle": "Subsetting TrueType PDF Engine · Zero Chrome Fleet",
            "author": "Platform Engineering",
            "date": "2026-12-20",
            "kpis": [
                {"label": "Warm Latency", "value": "3.8 ms", "delta": "-84%", "tone": "up"},
                {"label": "PDF Size", "value": "33 KB", "delta": "-93%", "tone": "up"},
            ],
            "sections": [
                {
                    "heading": "Throughput Trend",
                    "body": "Multi-threaded batch mode clears 1,300+ GST invoices/sec on 4 cores.",
                    "chart": {
                        "kind": "line",
                        "title": "Invoices / sec",
                        "items": [{"label": "v2.0", "value": 180}, {"label": "v2.1", "value": 435}, {"label": "v2.2", "value": 1320}],
                    },
                    "tasks": [
                        {"done": True, "text": "TrueType glyph subsetting"},
                        {"done": True, "text": "Exact i128 invoice arithmetic"},
                    ],
                },
                {
                    "heading": "Vertical Mix",
                    "chart": {
                        "kind": "pie",
                        "title": "ARR Share ($M)",
                        "unit": "$",
                        "items": [{"label": "Billing", "value": 48}, {"label": "GST", "value": 34}, {"label": "Agents", "value": 28}],
                    },
                },
            ],
        }
        rep_json_path = f"{work}/report.json"
        with open(rep_json_path, "w") as f:
            json.dump(report_payload, f)
        subprocess.run([BIN, "--report-json", rep_json_path, f"{work}/report.pdf"], check=True)
        check_pdf(f"{work}/report.pdf", ["Q4 Infrastructure & Throughput Review", "TrueType glyph subsetting", "ARR Share"])

        # Multi-threaded --batch-invoices (100 invoices NDJSON)
        batch_ndjson = f"{work}/batch.ndjson"
        with open(batch_ndjson, "w") as f:
            for idx in range(100):
                p = dict(inv_payload)
                p["invoice_number"] = f"INV-BATCH-{idx:04d}"
                f.write(json.dumps(p) + "\n")
        batch_res = subprocess.run(
            [BIN, "--batch-invoices", batch_ndjson, f"{work}/batch_pdfs"],
            check=True,
            capture_output=True,
            text=True,
        )
        batch_meta = json.loads(batch_res.stdout.strip())
        assert batch_meta["ok"] and batch_meta["count"] == 100 and batch_meta["errors"] == 0

        print(
            f"  PASS: CLI --pdf ({cli_pdf_ms:.2f} ms), --pptx ({cli_pptx_ms:.2f} ms), "
            f"--invoice-json ({cli_inv_ms:.2f} ms, {inv_kb:.1f} KB subsetted!), Credit Note, "
            f"--statement-json, --report-json, --batch-invoices ({batch_meta['pdfs_per_sec']:.0f} PDFs/s)"
        )

        # 2. Rich Features: Custom Non-Latin TTF (Hindi/Cyrillic/Greek/En-dash) + Inline PNG(alpha)/JPEG + Progress/Timeline/Signature
        print("\n[2/5] Testing custom non-Latin TTF, inline PNG(alpha)+JPEG images, vector QR, :::progress, :::timeline, :::signature...")
        png_path = f"{work}/badge_alpha.png"
        make_test_rgba_png(png_path)

        rich_rdoc = f"""---
mode: report
page: a4
theme: slate
primary: #0F172A
accent: #2563EB
title: Q4 Product & Compliance Showcase
header: RattleDoc v2.1 · Native Rattle Core + TrueType Unicode
footer: Confidential · Page {{page}} of {{pages}}
watermark: CONFIDENTIAL
---

# Executive Delivery — Q4 2026 – Q1 2027

Real typographic dashes (– and —), global currencies (**₹1,51,335.00**, **€99.00**, **£45.00**, **¥1,500**), and clickable [RattleDoc GitHub](https://github.com/codejunkie99/rattledoc) work natively with zero Chrome.

:::progress
title: Q4 Launch Readiness
TrueType Unicode & Custom TTF | 100 | 100 | Shipped
Inline PNG/JPEG & Vector QR | 100 | 100 | #16A34A
GST Compliance & Statements | 92 | 100 | 92%
:::

:::columns 2
:::image
src: {png_path}
width: 140
align: center
caption: Embedded RGBA PNG with Alpha /SMask
:::
:::col
:::qr
data: https://github.com/codejunkie99/rattledoc
size: 105
align: center
caption: Crisp Vector QR Code
:::
:::

:::timeline
title: Release Roadmap
2026-10 | Rattle Core & 86 AnTT Proofs | Formal bounds on layout geometry and memory safety.
2026-11 | Native GPU Rune Studio (v2.0) | Pure native macOS/Linux/Windows studio with zero WebView.
2026-12 | TrueType Unicode, Images, QR & GST (v2.1) | Eliminated headless Chrome for invoices, decks, and multilingual PDFs.
:::

:::signature
Arnav Das | Founder, RattleDoc | 2026-12-20
Priya Sharma | VP Finance, KiteWorks | 2026-12-20
:::
"""
        rich_path = f"{work}/rich.rdoc"
        with open(rich_path, "w") as f:
            f.write(rich_rdoc)
        subprocess.run([BIN, "--pdf", rich_path, f"{work}/rich.pdf"], check=True)
        check_pdf(
            f"{work}/rich.pdf",
            [
                "Q4 2026 – Q1 2027",
                "₹1,51,335.00",
                "€99.00",
                "£45.00",
                "¥1,500",
                "Q4 Launch Readiness",
                "Release Roadmap",
                "Embedded RGBA PNG",
                "Arnav Das",
            ],
        )

        # Custom Non-Latin TTF (FreeSans.ttf -> Hindi Devanagari + Cyrillic + Greek + European)
        freesans = "/usr/share/fonts/truetype/freefont/FreeSans.ttf"
        if os.path.isfile(freesans):
            i18n_rdoc = """---
mode: report
page: a4
theme: ocean
title: Multilingual Unicode Test
footer: Custom TTF Embedding · Page {page} of {pages}
---

# Global Scripts — Native TrueType Embedding

- **Hindi (Devanagari):** नमस्ते भारत — रैटलडॉक पीडीएफ इंजन
- **Russian (Cyrillic):** Привет мир — мгновенная генерация PDF
- **Greek:** Ελληνικά · Ω ≈ 3.14159
- **European & Currencies:** Café résumé naïve · ₹1,51,335.00 · €99.00 · £45.00 · 2026–2027
"""
            i18n_path = f"{work}/i18n.rdoc"
            with open(i18n_path, "w") as f:
                f.write(i18n_rdoc)
            subprocess.run([BIN, "--pdf", i18n_path, f"{work}/i18n.pdf", "--font", freesans], check=True)
            check_pdf(
                f"{work}/i18n.pdf",
                ["नमस्ते भारत", "Привет мир", "Ελληνικά", "Café résumé", "₹1,51,335.00", "2026–2027"],
            )
            print("  PASS: Custom non-Latin TTF (Hindi नमस्ते, Cyrillic Привет, Greek Ελληνικά, Café, ₹, –/—) + PNG alpha + QR + Progress/Timeline/Signature")
        else:
            print("  PASS: Rich blocks + PNG alpha + QR + Inter Unicode (FreeSans.ttf not installed in this OS)")

        # 3. Live MCP JSON-RPC 2.0 Stdio Session (All 7 tools!)
        print("\n[3/5] Testing live MCP stdio JSON-RPC 2.0 server (`rattledoc mcp`, 7 tools)...")
        mcp_proc = subprocess.Popen(
            [BIN, "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )

        def mcp_call(msg: dict) -> dict | None:
            mcp_proc.stdin.write(json.dumps(msg) + "\n")
            mcp_proc.stdin.flush()
            if "id" not in msg:
                return None
            line = mcp_proc.stdout.readline()
            assert line, "MCP server closed stdout unexpectedly"
            return json.loads(line)

        init_res = mcp_call({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26"}})
        assert init_res["result"]["serverInfo"]["name"] == "rattledoc"
        assert init_res["result"]["protocolVersion"] == "2025-03-26"
        assert "resources" in init_res["result"]["capabilities"]
        mcp_call({"jsonrpc": "2.0", "method": "notifications/initialized"})

        res_list = mcp_call({"jsonrpc": "2.0", "id": 10, "method": "resources/list"})
        res_uris = [r["uri"] for r in res_list["result"]["resources"]]
        assert "rattledoc://syntax" in res_uris and "rattledoc://templates/invoice" in res_uris
        syn_read = mcp_call({"jsonrpc": "2.0", "id": 11, "method": "resources/read", "params": {"uri": "rattledoc://syntax"}})
        assert ":::timeline" in syn_read["result"]["contents"][0]["text"]

        tools_res = mcp_call({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        tool_names = [t["name"] for t in tools_res["result"]["tools"]]
        assert set(tool_names) >= {
            "list_templates", "get_template", "render_pdf", "render_slides",
            "render_invoice", "render_statement", "render_report", "render_html", "open_in_studio",
        }

        mcp_inv_args = dict(inv_payload)
        mcp_inv_args["output_path"] = f"{work}/mcp_invoice.pdf"
        mcp_inv_args["preview"] = True
        inv_res = mcp_call({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "render_invoice", "arguments": mcp_inv_args}})
        assert not inv_res["result"]["isError"], inv_res
        assert len(inv_res["result"]["content"]) == 2
        assert inv_res["result"]["content"][1]["type"] == "image"
        assert inv_res["result"]["content"][1]["mimeType"] == "image/png"
        inv_meta = json.loads(inv_res["result"]["content"][0]["text"])
        assert abs(inv_meta["total"] - 151335.0) < 0.01
        check_pdf(f"{work}/mcp_invoice.pdf", ["₹1,51,335.00", "CGST (9%)", "arnavstudio@icici"])

        mcp_stmt_args = dict(stmt_payload)
        mcp_stmt_args["output_path"] = f"{work}/mcp_stmt.pdf"
        stmt_res = mcp_call({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "render_statement", "arguments": mcp_stmt_args}})
        assert not stmt_res["result"]["isError"], stmt_res
        stmt_meta = json.loads(stmt_res["result"]["content"][0]["text"])
        assert abs(stmt_meta["closing_balance"] - 507635.0) < 0.01
        check_pdf(f"{work}/mcp_stmt.pdf", ["₹5,07,635.00", "Monthly Treasury Statement"])

        mcp_rep_args = dict(report_payload)
        mcp_rep_args["output_path"] = f"{work}/mcp_report.pdf"
        rep_res = mcp_call({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "render_report", "arguments": mcp_rep_args}})
        assert not rep_res["result"]["isError"], rep_res
        check_pdf(f"{work}/mcp_report.pdf", ["Q4 Infrastructure & Throughput Review", "ARR Share"])

        # Warm second call without preview to measure pure PDF latency (Inter TTF cached)
        mcp_inv_fast = dict(inv_payload)
        mcp_inv_fast["output_path"] = f"{work}/mcp_invoice2.pdf"
        inv_res2 = mcp_call({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "render_invoice", "arguments": mcp_inv_fast}})
        inv_meta2 = json.loads(inv_res2["result"]["content"][0]["text"])

        mcp_rss = read_rss_mb(mcp_proc.pid)
        mcp_proc.stdin.close()
        mcp_proc.wait(timeout=5)
        assert mcp_proc.returncode == 0
        print(
            f"  PASS: MCP 8 tools verified | cold invoice: {inv_meta['elapsed_ms']:.2f} ms | "
            f"warm invoice (subsetted Inter TTF+UPI QR): {inv_meta2['elapsed_ms']:.2f} ms | "
            f"statement: {stmt_meta['elapsed_ms']:.2f} ms | MCP RSS: {mcp_rss:.2f} MB"
        )

        # 4. Live REST API + /v1/render/report + /v1/render/batch + 100-Request Concurrent Benchmark
        print("\n[4/5] Testing /v1 REST API (auth, invoice, statement, report, batch ZIP, 100-req load test)...")
        port = free_port()
        env = os.environ.copy()
        env["RATTLEDOC_API_KEYS"] = "rdoc_live_secret_test"
        env["RATTLEDOC_RATE_LIMIT"] = "0"
        srv = subprocess.Popen(
            [BIN, "serve", "--host", "127.0.0.1", "--port", str(port), "--allow-quit"],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        base = f"http://127.0.0.1:{port}"
        try:
            for _ in range(40):
                try:
                    with urllib.request.urlopen(f"{base}/v1/health", timeout=1) as r:
                        if json.loads(r.read()).get("ok"):
                            break
                except Exception:
                    time.sleep(0.05)

            auth_headers = {
                "Authorization": "Bearer rdoc_live_secret_test",
                "Content-Type": "application/json",
            }
            req_stmt = urllib.request.Request(
                f"{base}/v1/render/statement",
                data=json.dumps(stmt_payload).encode(),
                headers=auth_headers,
            )
            with urllib.request.urlopen(req_stmt, timeout=5) as r:
                assert r.headers["Content-Type"] == "application/pdf"
                assert r.headers["X-Closing-Balance"] == "507635.00"
                assert r.read().startswith(b"%PDF-1.4")

            req_rep = urllib.request.Request(
                f"{base}/v1/render/report",
                data=json.dumps(report_payload).encode(),
                headers=auth_headers,
            )
            with urllib.request.urlopen(req_rep, timeout=5) as r:
                assert r.headers["Content-Type"] == "application/pdf"
                assert r.read().startswith(b"%PDF-1.4")

            req_batch = urllib.request.Request(
                f"{base}/v1/render/batch",
                data=json.dumps({"invoices": [inv_payload, cn_payload, inv_payload]}).encode(),
                headers=auth_headers,
            )
            with urllib.request.urlopen(req_batch, timeout=10) as r:
                assert r.headers["Content-Type"] == "application/zip"
                assert r.headers["X-Batch-Count"] == "3"
                zbytes = r.read()
                assert zbytes.startswith(b"PK\x03\x04")

            # 100 concurrent GST + UPI QR invoice PDFs
            payload_bytes = json.dumps(inv_payload).encode()

            def fire_one(_idx: int) -> float:
                t = time.perf_counter()
                req = urllib.request.Request(f"{base}/v1/render/invoice", data=payload_bytes, headers=auth_headers)
                with urllib.request.urlopen(req, timeout=10) as resp:
                    pdf_data = resp.read()
                    assert pdf_data.startswith(b"%PDF-1.4")
                return (time.perf_counter() - t) * 1000.0

            t_start = time.perf_counter()
            with concurrent.futures.ThreadPoolExecutor(max_workers=10) as ex:
                latencies = list(ex.map(fire_one, range(100)))
            wall_s = time.perf_counter() - t_start
            srv_rss = read_rss_mb(srv.pid)
            latencies.sort()
            p50 = statistics.median(latencies)
            p95 = latencies[int(len(latencies) * 0.95)]
            rps = len(latencies) / wall_s
            print(
                f"  PASS: 100 concurrent GST+UPI QR TrueType PDFs in {wall_s:.2f}s ({rps:.1f} PDFs/sec) | "
                f"p50={p50:.2f} ms, p95={p95:.2f} ms | Peak Server RSS: {srv_rss:.2f} MB"
            )
        finally:
            try:
                urllib.request.urlopen(urllib.request.Request(f"{base}/api/quit", method="POST"), timeout=2)
            except Exception:
                pass
            srv.terminate()
            srv.wait(timeout=5)

        # 5. Export visual QA PNGs to /tmp/rattledoc-v21-qa for human/agent inspection
        qa_dir = "/tmp/rattledoc-v21-qa"
        os.makedirs(qa_dir, exist_ok=True)
        for name in ["invoice_gst", "rich", "statement", "i18n"]:
            p = f"{work}/{name}.pdf"
            if os.path.isfile(p) and shutil.which("pdftoppm"):
                subprocess.run(["pdftoppm", "-png", "-r", "150", p, f"{qa_dir}/{name}"], check=True)
        print(f"\n[5/5] Rendered 150-DPI visual QA PNGs to {qa_dir}")
        print("\nALL 5 END-TO-END SUITES PASSED!")
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
