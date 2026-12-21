"""RattleDoc Python SDK (v3.0.0) — Zero-dependency client for CLI, persistent MCP worker, and REST API.

Usage:
    from rattledoc import RattleDoc

    rd = RattleDoc()
    pdf = rd.render_markdown("# Spec\\n\\n[TOC]\\n\\n$$E = mc^2$$", toc=True)
    pdf = rd.render_html("<h1>Hello {{name}}</h1>", data={"name": "World"})
    pdf = rd.render_invoice({"invoice_number": "INV-1", "currency": "USD", "tax_pct": 8.5, "items": [...]})

    # Persistent sub-millisecond worker (keeps binary warm over stdio MCP):
    with RattleDoc.worker() as w:
        pdf = w.render_markdown("# Report\\n\\nFast, deterministic PDFs.")
"""

from __future__ import annotations

import base64
import json
import os
import shutil
import subprocess
import tempfile
import urllib.request
from pathlib import Path
from typing import Any, Dict, List, Optional, Union

__version__ = "3.0.0"
__all__ = ["RattleDoc", "RattleDocError", "RattleDocWorker"]


class RattleDocError(RuntimeError):
    """Raised when RattleDoc rendering fails."""


def _find_binary(explicit: Optional[str] = None) -> str:
    if explicit:
        return explicit
    env = os.environ.get("RATTLEDOC_BIN")
    if env and os.path.isfile(env):
        return env
    found = shutil.which("rattledoc")
    if found:
        return found
    # Check common repo-relative release/debug build paths
    here = Path(__file__).resolve()
    for rel in (
        here.parents[3] / "rust-engine" / "target" / "release" / "rattledoc",
        here.parents[3] / "rust-engine" / "target" / "debug" / "rattledoc",
    ):
        if rel.is_file():
            return str(rel)
    raise RattleDocError(
        "rattledoc binary not found on PATH. Set RATTLEDOC_BIN or pass binary='/path/to/rattledoc'."
    )


class RattleDocWorker:
    """Persistent warm stdio worker using RattleDoc's JSON-RPC 2.0 MCP protocol (~0.5–2 ms/PDF)."""

    def __init__(self, binary: Optional[str] = None):
        self.binary = _find_binary(binary)
        self._proc: Optional[subprocess.Popen] = None
        self._req_id = 0

    def __enter__(self) -> "RattleDocWorker":
        self._proc = subprocess.Popen(
            [self.binary, "mcp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        self._rpc("initialize", {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "rattledoc-python", "version": __version__},
        })
        return self

    def __exit__(self, *_exc: Any) -> None:
        self.close()

    def close(self) -> None:
        if self._proc is not None:
            try:
                if self._proc.stdin:
                    self._proc.stdin.close()
                self._proc.terminate()
                self._proc.wait(timeout=3)
            except Exception:
                pass
            self._proc = None

    def _rpc(self, method: str, params: Dict[str, Any]) -> Dict[str, Any]:
        if self._proc is None or self._proc.stdin is None or self._proc.stdout is None:
            raise RattleDocError("Worker not started; use `with RattleDoc.worker() as w:`")
        self._req_id += 1
        payload = json.dumps({"jsonrpc": "2.0", "id": self._req_id, "method": method, "params": params})
        self._proc.stdin.write(payload + "\n")
        self._proc.stdin.flush()
        line = self._proc.stdout.readline()
        if not line:
            err = self._proc.stderr.read() if self._proc.stderr else ""
            raise RattleDocError(f"RattleDoc worker exited unexpectedly: {err.strip()}")
        resp = json.loads(line)
        if "error" in resp:
            raise RattleDocError(str(resp["error"]))
        return resp.get("result", {})

    def _call_pdf_tool(self, tool: str, args: Dict[str, Any], output_path: Optional[Union[str, Path]] = None) -> bytes:
        call_args = dict(args)
        if output_path is not None:
            call_args["output_path"] = str(output_path)
        res = self._rpc("tools/call", {"name": tool, "arguments": call_args})
        if res.get("isError"):
            raise RattleDocError(res.get("content", [{}])[0].get("text", "render failed"))
        meta = json.loads(res["content"][0]["text"])
        if output_path is not None:
            return Path(output_path).read_bytes()
        return base64.b64decode(meta["pdf_base64"])

    def render_pdf(
        self,
        rdoc: str,
        *,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        args: Dict[str, Any] = {"rdoc": rdoc}
        if font:
            args["font"] = font
        if watermark:
            args["watermark"] = watermark
        return self._call_pdf_tool("render_pdf", args, output_path)

    def render_html(
        self,
        html: str,
        *,
        data: Optional[Dict[str, Any]] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        args: Dict[str, Any] = {"html": html}
        if data is not None:
            args["data"] = data
        if font:
            args["font"] = font
        if watermark:
            args["watermark"] = watermark
        return self._call_pdf_tool("render_html", args, output_path)

    def render_markdown(
        self,
        markdown: str,
        *,
        toc: bool = False,
        data: Optional[Dict[str, Any]] = None,
        theme: Optional[str] = None,
        page: Optional[str] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        password: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        args: Dict[str, Any] = {"markdown": markdown, "toc": toc}
        if data is not None:
            args["data"] = data
        if theme:
            args["theme"] = theme
        if page:
            args["page"] = page
        if font:
            args["font"] = font
        if watermark:
            args["watermark"] = watermark
        if password:
            args["password"] = password
        return self._call_pdf_tool("render_markdown", args, output_path)

    def render_invoice(
        self,
        invoice: Dict[str, Any],
        *,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        args = dict(invoice)
        if font:
            args["font"] = font
        if watermark:
            args["watermark"] = watermark
        return self._call_pdf_tool("render_invoice", args, output_path)


class RattleDoc:
    """High-level RattleDoc client supporting local binary execution OR remote `/v1` HTTP REST API."""

    def __init__(
        self,
        binary: Optional[str] = None,
        *,
        base_url: Optional[str] = None,
        api_key: Optional[str] = None,
    ):
        self.base_url = base_url.rstrip("/") if base_url else None
        self.api_key = api_key
        self.binary = None if self.base_url else _find_binary(binary)

    @classmethod
    def worker(cls, binary: Optional[str] = None) -> RattleDocWorker:
        return RattleDocWorker(binary=binary)

    def _http_post(self, path: str, payload: Dict[str, Any]) -> bytes:
        assert self.base_url is not None
        headers = {"Content-Type": "application/json"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"
        req = urllib.request.Request(
            f"{self.base_url}{path}",
            data=json.dumps(payload).encode("utf-8"),
            headers=headers,
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.read()

    def _run_cli(
        self,
        flag: str,
        stdin_text: str,
        *,
        data: Optional[Dict[str, Any]] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        assert self.binary is not None
        out_arg = str(output_path) if output_path is not None else "-"
        cmd = [self.binary, flag, "-", out_arg]
        tmp_data_path: Optional[str] = None
        try:
            if data is not None:
                fd, tmp_data_path = tempfile.mkstemp(prefix="rd_data_", suffix=".json")
                with os.fdopen(fd, "w", encoding="utf-8") as fh:
                    json.dump(data, fh)
                cmd.extend(["--data", tmp_data_path])
            if font:
                cmd.extend(["--font", font])
            if watermark:
                cmd.extend(["--watermark", watermark])
            proc = subprocess.run(
                cmd,
                input=stdin_text.encode("utf-8"),
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
            if proc.returncode != 0:
                raise RattleDocError(proc.stderr.decode("utf-8", errors="replace").strip())
            if output_path is not None:
                return Path(output_path).read_bytes()
            return proc.stdout
        finally:
            if tmp_data_path and os.path.exists(tmp_data_path):
                os.unlink(tmp_data_path)

    def render_pdf(
        self,
        rdoc: str,
        *,
        data: Optional[Dict[str, Any]] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body: Dict[str, Any] = {"rdoc": rdoc}
            if font:
                body["font"] = font
            if watermark:
                body["watermark"] = watermark
            pdf = self._http_post("/v1/render/pdf", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        return self._run_cli("--pdf", rdoc, data=data, font=font, watermark=watermark, output_path=output_path)

    def render_html(
        self,
        html: str,
        *,
        data: Optional[Dict[str, Any]] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body: Dict[str, Any] = {"html": html}
            if data is not None:
                body["data"] = data
            if font:
                body["font"] = font
            if watermark:
                body["watermark"] = watermark
            pdf = self._http_post("/v1/render/html", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        return self._run_cli("--html", html, data=data, font=font, watermark=watermark, output_path=output_path)

    def render_markdown(
        self,
        markdown: str,
        *,
        toc: bool = False,
        data: Optional[Dict[str, Any]] = None,
        theme: Optional[str] = None,
        page: Optional[str] = None,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        password: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body: Dict[str, Any] = {"markdown": markdown, "toc": toc}
            if data is not None:
                body["data"] = data
            if theme:
                body["theme"] = theme
            if page:
                body["page"] = page
            if font:
                body["font"] = font
            if watermark:
                body["watermark"] = watermark
            if password:
                body["password"] = password
            pdf = self._http_post("/v1/render/markdown", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        assert self.binary is not None
        out_arg = str(output_path) if output_path is not None else "-"
        cmd = [self.binary, "--md", "-", out_arg]
        if toc:
            cmd.append("--toc")
        if theme:
            cmd.extend(["--theme", theme])
        if page:
            cmd.extend(["--page", page])
        if font:
            cmd.extend(["--font", font])
        if watermark:
            cmd.extend(["--watermark", watermark])
        if password:
            cmd.extend(["--password", password])
        tmp_data = None
        try:
            if data is not None:
                tf = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8")
                json.dump(data, tf)
                tf.close()
                tmp_data = tf.name
                cmd.extend(["--data", tmp_data])
            proc = subprocess.run(cmd, input=markdown.encode("utf-8"), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            if proc.returncode != 0:
                raise RattleDocError(proc.stderr.decode("utf-8", errors="replace").strip())
            return Path(output_path).read_bytes() if output_path is not None else proc.stdout
        finally:
            if tmp_data and os.path.exists(tmp_data):
                os.unlink(tmp_data)

    def render_invoice(
        self,
        invoice: Dict[str, Any],
        *,
        font: Optional[str] = None,
        watermark: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body = dict(invoice)
            if font:
                body["font"] = font
            if watermark:
                body["watermark"] = watermark
            pdf = self._http_post("/v1/render/invoice", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        return self._run_cli("--invoice-json", json.dumps(invoice), font=font, watermark=watermark, output_path=output_path)

    def render_statement(
        self,
        statement: Dict[str, Any],
        *,
        font: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body = dict(statement)
            if font:
                body["font"] = font
            pdf = self._http_post("/v1/render/statement", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        return self._run_cli("--statement-json", json.dumps(statement), font=font, output_path=output_path)

    def render_report(
        self,
        report: Dict[str, Any],
        *,
        font: Optional[str] = None,
        output_path: Optional[Union[str, Path]] = None,
    ) -> bytes:
        if self.base_url:
            body = dict(report)
            if font:
                body["font"] = font
            pdf = self._http_post("/v1/render/report", body)
            if output_path is not None:
                Path(output_path).write_bytes(pdf)
            return pdf
        return self._run_cli("--report-json", json.dumps(report), font=font, output_path=output_path)

    def merge_pdfs(self, pdf_paths: List[Union[str, Path]], out_path: Union[str, Path]) -> bytes:
        assert self.binary is not None, "merge_pdfs uses the local binary"
        cmd = [self.binary, "--merge", *[str(p) for p in pdf_paths], str(out_path)]
        proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if proc.returncode != 0:
            raise RattleDocError(proc.stderr.decode("utf-8", errors="replace").strip())
        return Path(out_path).read_bytes()

    def batch_invoices(
        self,
        invoices: List[Dict[str, Any]],
        out_dir: Union[str, Path],
        *,
        font: Optional[str] = None,
    ) -> Dict[str, Any]:
        assert self.binary is not None, "batch_invoices(out_dir) uses the local multi-threaded binary"
        ndjson = "\n".join(json.dumps(inv) for inv in invoices) + "\n"
        cmd = [self.binary, "--batch-invoices", "-", str(out_dir)]
        if font:
            cmd.extend(["--font", font])
        proc = subprocess.run(cmd, input=ndjson.encode("utf-8"), stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if proc.returncode != 0:
            raise RattleDocError(proc.stderr.decode("utf-8", errors="replace").strip())
        return json.loads(proc.stdout.decode("utf-8"))
