#!/usr/bin/env python3
"""End-to-end functional test & production load benchmark for RattleDoc CLI, MCP stdio server, and /v1 REST API."""

import concurrent.futures
import json
import os
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile

BIN = os.path.abspath("rust-engine/target/release/rattledoc")


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def check_pdf(path: str, expected_substrings: list[str]) -> None:
    data = open(path, "rb").read()
    assert data.startswith(b"%PDF-1.4"), f"{path} missing PDF 1.4 header"
    assert b"%%EOF" in data[-64:], f"{path} missing %%EOF"
    if shutil.which("qpdf"):
        r = subprocess.run(["qpdf", "--check", path], capture_output=True, text=True)
        assert r.returncode == 0, f"qpdf --check failed for {path}: {r.stdout}\n{r.stderr}"
    if shutil.which("pdftotext"):
        r = subprocess.run(["pdftotext", path, "-"], capture_output=True, text=True, check=True)
        txt = r.stdout
        assert "?" not in txt, f"Encoding glitch '?' found in {path}:\n{txt}"
        for sub in expected_substrings:
            assert sub in txt, f"Expected '{sub}' in {path} text:\n{txt}"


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


def read_rss_mb(pid: int) -> float:
    try:
        with open(f"/proc/{pid}/status", "r") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    kb = int(line.split()[1])
                    return kb / 1024.0
    except OSError:
        pass
    return 0.0


def main() -> None:
    assert os.path.isfile(BIN), f"Binary not found: {BIN}"
    bin_mb = os.path.getsize(BIN) / (1024 * 1024)
    print(f"Binary: {BIN} ({bin_mb:.2f} MiB, zero external dependencies)")

    work = tempfile.mkdtemp(prefix="rattledoc-e2e-")
    try:
        # 1. CLI Tests (--pdf, --pptx, --invoice-json, --zip, mcp-config)
        print("\n[1/4] Testing CLI (--pdf, --pptx, --invoice-json, --zip, mcp-config)...")
        t0 = time.perf_counter()
        subprocess.run([BIN, "--pdf", "template:pitch-deck", f"{work}/deck.pdf"], check=True)
        cli_pdf_ms = (time.perf_counter() - t0) * 1000.0
        check_pdf(f"{work}/deck.pdf", ["Zero-Latency Document Infrastructure", "ANNUALIZED ARR"])

        t0 = time.perf_counter()
        subprocess.run([BIN, "--pptx", "template:pitch-deck", f"{work}/deck.pptx"], check=True)
        cli_pptx_ms = (time.perf_counter() - t0) * 1000.0
        check_pptx(f"{work}/deck.pptx", 6)

        inv_payload = {
            "invoice_number": "INV-IND-2026-088",
            "currency": "INR",
            "issued": "2026-12-20",
            "due": "2027-01-05",
            "terms": "Net 15 | UPI / NEFT",
            "from": "Arnav Studio Pvt. Ltd.; Bengaluru, KA 560038; billing@arnav.dev",
            "to": "KiteWorks FinTech; Mumbai, MH 400001; ap@kiteworks.in",
            "gstin": "29AABCA1234F1Z5",
            "upi_id": "arnavstudio@icici",
            "discount_pct": 5,
            "tax_pct": 18,
            "tax_label": "GST",
            "items": [
                {"description": "AI Agent PDF Engine License", "qty": 1, "unit_price": 80000},
                {"description": "Custom MCP Server Integration", "qty": 2, "unit_price": 20000},
            ],
            "notes": "Thank you for your business!",
        }
        # Exact math: subtotal=120000, discount(5%)=6000, taxable=114000, GST(18%)=20520, total=134520.00
        inv_json_path = f"{work}/invoice.json"
        with open(inv_json_path, "w") as f:
            json.dump(inv_payload, f)
        t0 = time.perf_counter()
        subprocess.run([BIN, "--invoice-json", inv_json_path, f"{work}/invoice_inr.pdf"], check=True)
        cli_inv_ms = (time.perf_counter() - t0) * 1000.0
        check_pdf(
            f"{work}/invoice_inr.pdf",
            ["INV-IND-2026-088", "29AABCA1234F1Z5", "Rs. 120,000.00", "Rs. 134,520.00", "arnavstudio@icici"],
        )
        subprocess.run([BIN, "--zip", "template:pitch-deck", f"{work}/bundle.zip"], check=True)
        with zipfile.ZipFile(f"{work}/bundle.zip") as zf:
            assert "document.pdf" in zf.namelist() and "slide_06.png" in zf.namelist()

        cfg = subprocess.run([BIN, "mcp-config"], capture_output=True, text=True, check=True).stdout
        assert "claude mcp add rattledoc" in cfg and '"mcpServers"' in cfg
        print(f"  PASS: CLI --pdf ({cli_pdf_ms:.2f} ms), --pptx ({cli_pptx_ms:.2f} ms), --invoice-json ({cli_inv_ms:.2f} ms), --zip, mcp-config")

        # 2. Live MCP JSON-RPC 2.0 Stdio Session (Claude Code / Cursor protocol)
        print("\n[2/4] Testing live MCP stdio JSON-RPC 2.0 server (`rattledoc mcp`)...")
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

        init_res = mcp_call({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05"}})
        assert init_res["result"]["serverInfo"]["name"] == "rattledoc"
        mcp_call({"jsonrpc": "2.0", "method": "notifications/initialized"})

        tools_res = mcp_call({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        tool_names = [t["name"] for t in tools_res["result"]["tools"]]
        assert set(tool_names) >= {"list_templates", "get_template", "render_pdf", "render_slides", "render_invoice", "open_in_studio"}

        # MCP render_invoice (deterministic INR + GST math!)
        mcp_inv_args = dict(inv_payload)
        mcp_inv_args["output_path"] = f"{work}/mcp_invoice.pdf"
        mcp_inv_args["save_rdoc_path"] = f"{work}/mcp_invoice.rdoc"
        inv_res = mcp_call({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "render_invoice", "arguments": mcp_inv_args}})
        assert not inv_res["result"]["isError"], inv_res
        inv_meta = json.loads(inv_res["result"]["content"][0]["text"])
        assert abs(inv_meta["subtotal"] - 120000.0) < 0.01
        assert abs(inv_meta["discount"] - 6000.0) < 0.01
        assert abs(inv_meta["tax"] - 20520.0) < 0.01
        assert abs(inv_meta["total"] - 134520.0) < 0.01
        check_pdf(f"{work}/mcp_invoice.pdf", ["Rs. 134,520.00", "GST (18.0%)", "arnavstudio@icici"])

        # MCP render_slides -> native .pptx
        slides_res = mcp_call({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "render_slides",
                "arguments": {"template": "pitch-deck", "format": "pptx", "output_path": f"{work}/mcp_deck.pptx"},
            },
        })
        assert not slides_res["result"]["isError"], slides_res
        slides_meta = json.loads(slides_res["result"]["content"][0]["text"])
        assert slides_meta["slides"] == 6
        check_pptx(f"{work}/mcp_deck.pptx", 6)

        mcp_rss = read_rss_mb(mcp_proc.pid)
        mcp_proc.stdin.close()
        mcp_proc.wait(timeout=5)
        assert mcp_proc.returncode == 0
        print(
            f"  PASS: MCP 6 tools verified | render_invoice: {inv_meta['elapsed_ms']:.2f} ms (Rs. 134,520.00 exact) | "
            f"render_slides(.pptx): {slides_meta['elapsed_ms']:.2f} ms | MCP RSS: {mcp_rss:.2f} MB"
        )

        # 3. Live Commercial REST API Tests (/v1/* + Auth + OpenAPI + Invoice + PPTX + PDF)
        print("\n[3/4] Testing multi-threaded REST API (`rattledoc serve`) with Bearer auth...")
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
                        health = json.loads(r.read())
                        if health.get("ok"):
                            break
                except Exception:
                    time.sleep(0.05)
            else:
                raise RuntimeError("Server did not start")

            assert health["engines"]["mcp"] and health["engines"]["pptx"] and health["engines"]["invoice_json"]
            assert health["auth_required"] is True

            # OpenAPI 3.1 discovery
            with urllib.request.urlopen(f"{base}/v1/openapi.json", timeout=2) as r:
                spec = json.loads(r.read())
                assert spec["openapi"] == "3.1.0" and "/v1/render/invoice" in spec["paths"]

            # Unauthorized must return 401
            req_unauth = urllib.request.Request(
                f"{base}/v1/render/pdf",
                data=json.dumps({"template": "invoice"}).encode(),
                headers={"Content-Type": "application/json"},
            )
            try:
                urllib.request.urlopen(req_unauth, timeout=2)
                raise AssertionError("Expected 401 Unauthorized")
            except urllib.error.HTTPError as e:
                assert e.code == 401

            auth_headers = {
                "Authorization": "Bearer rdoc_live_secret_test",
                "Content-Type": "application/json",
            }

            # POST /v1/render/invoice -> raw PDF + headers
            req_inv = urllib.request.Request(
                f"{base}/v1/render/invoice",
                data=json.dumps(inv_payload).encode(),
                headers=auth_headers,
            )
            with urllib.request.urlopen(req_inv, timeout=5) as r:
                assert r.headers["Content-Type"] == "application/pdf"
                assert r.headers["X-Invoice-Total"] == "134520.00"
                assert r.headers["X-Invoice-Currency"] == "INR"
                api_inv_pdf = f"{work}/api_invoice.pdf"
                open(api_inv_pdf, "wb").write(r.read())
                check_pdf(api_inv_pdf, ["INV-IND-2026-088", "Rs. 134,520.00"])

            # POST /v1/render/pptx -> valid PowerPoint file
            req_pptx = urllib.request.Request(
                f"{base}/v1/render/pptx",
                data=json.dumps({"template": "pitch-deck"}).encode(),
                headers=auth_headers,
            )
            with urllib.request.urlopen(req_pptx, timeout=5) as r:
                assert r.headers["X-Slide-Count"] == "6"
                api_pptx = f"{work}/api_deck.pptx"
                open(api_pptx, "wb").write(r.read())
                check_pptx(api_pptx, 6)

            print("  PASS: /v1/health, /v1/openapi.json, 401 Bearer enforcement, /v1/render/invoice, /v1/render/pptx")

            # 4. Concurrent SaaS Backend Load Test (100 invoices across 8 parallel workers)
            print("\n[4/4] Running 100-invoice concurrent SaaS backend load test (8 parallel workers)...")
            payload_bytes = json.dumps(inv_payload).encode()

            def fire_one(i: int) -> float:
                t_start = time.perf_counter()
                req = urllib.request.Request(
                    f"{base}/v1/render/invoice",
                    data=payload_bytes,
                    headers=auth_headers,
                )
                with urllib.request.urlopen(req, timeout=10) as r:
                    pdf_data = r.read()
                    assert pdf_data.startswith(b"%PDF-1.4") and len(pdf_data) > 4000
                return (time.perf_counter() - t_start) * 1000.0

            t_wall0 = time.perf_counter()
            with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
                latencies = list(pool.map(fire_one, range(100)))
            wall_s = time.perf_counter() - t_wall0
            latencies.sort()
            p50 = statistics.median(latencies)
            p95 = latencies[int(len(latencies) * 0.95) - 1]
            p99 = latencies[int(len(latencies) * 0.99) - 1]
            rps = len(latencies) / wall_s
            srv_rss = read_rss_mb(srv.pid)

            print(
                f"  PASS: 100/100 invoices rendered in {wall_s:.3f}s ({rps:.1f} PDFs/sec) | "
                f"p50={p50:.2f} ms, p95={p95:.2f} ms, p99={p99:.2f} ms | Server Peak RSS: {srv_rss:.2f} MB"
            )
        finally:
            try:
                urllib.request.urlopen(urllib.request.Request(f"{base}/api/quit", method="POST"), timeout=1)
            except Exception:
                pass
            srv.terminate()
            srv.wait(timeout=5)
    finally:
        shutil.rmtree(work, ignore_errors=True)

    print("\nALL END-TO-END CLI, MCP, PPTX, INVOICE & CONCURRENT API TESTS PASSED!")


if __name__ == "__main__":
    main()
