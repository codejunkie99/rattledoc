#!/usr/bin/env python3
"""
RattleDoc Studio — Zero-dependency local desktop UI server for RattleDoc.
Runs the compiled Anthropic Rattle x86-64 ELF directly on Linux, or transparently
via a 1.7 MB `FROM scratch` Docker container on macOS (Apple Silicon & Intel).
"""

import argparse
import base64
import json
import mimetypes
import os
import platform
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
STUDIO_DIR = os.path.dirname(os.path.abspath(__file__))
BIN_PATH = os.path.join(ROOT_DIR, "bin", "rattle-doc")
EXAMPLES_DIR = os.path.join(ROOT_DIR, "examples")
OUT_DIR = os.path.join(ROOT_DIR, "out")
ICON_DIR = os.path.join(ROOT_DIR, "assets", "icon")
BENCH_RESULTS = os.path.join(ROOT_DIR, "bench", "results.json")
VERIF_DOC = os.path.join(ROOT_DIR, "verification", "VERIFICATION.md")
DOCKER_IMAGE = "rattledoc:latest"


def detect_runtime():
    sys_name = platform.system()
    machine = platform.machine().lower()
    if sys_name == "Linux" and machine in ("x86_64", "amd64") and os.access(BIN_PATH, os.X_OK):
        return {
            "mode": "native",
            "ready": True,
            "label": "Native x86-64 Linux Rattle ELF",
            "detail": BIN_PATH,
        }

    docker = shutil.which("docker")
    if not docker:
        for candidate in ("/usr/local/bin/docker", "/opt/homebrew/bin/docker", os.path.expanduser("~/.orbstack/bin/docker")):
            if os.access(candidate, os.X_OK):
                docker = candidate
                break

    if not docker:
        return {
            "mode": "preview",
            "ready": False,
            "label": "Preview Mode (Docker / OrbStack not installed)",
            "detail": "Install OrbStack or Docker Desktop to run the 1.64 MiB x86-64 Linux Rattle ELF live on macOS.",
        }

    # Check if Docker daemon is reachable
    try:
        info = subprocess.run([docker, "info"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=4)
        if info.returncode != 0:
            return {
                "mode": "preview",
                "ready": False,
                "label": "Preview Mode (Docker daemon stopped)",
                "detail": "Start Docker Desktop or OrbStack, then click Refresh Runtime.",
            }
    except Exception:
        return {
            "mode": "preview",
            "ready": False,
            "label": "Preview Mode (Docker unreachable)",
            "detail": "Start Docker Desktop or OrbStack, then click Refresh Runtime.",
        }

    # Ensure the 1.7 MB FROM scratch image exists
    inspect = subprocess.run([docker, "image", "inspect", DOCKER_IMAGE], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if inspect.returncode != 0:
        build = subprocess.run(
            [docker, "build", "--platform", "linux/amd64", "-t", DOCKER_IMAGE, ROOT_DIR],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=60,
        )
        if build.returncode != 0:
            return {
                "mode": "preview",
                "ready": False,
                "label": "Preview Mode (Docker image build failed)",
                "detail": build.stderr.decode("utf-8", errors="replace")[:300],
            }

    return {
        "mode": "docker",
        "ready": True,
        "docker": docker,
        "label": f"Rattle ELF via Docker ({DOCKER_IMAGE}, 1.7 MB FROM scratch)",
        "detail": f"{docker} --platform linux/amd64",
    }


def render_pdf(rdoc_text: str):
    rt = detect_runtime()
    if not rt["ready"]:
        return None, 0.0, rt["detail"]

    data = rdoc_text.encode("utf-8")
    t0 = time.perf_counter()
    if rt["mode"] == "native":
        proc = subprocess.run([BIN_PATH, "--pdf", "-", "-"], input=data, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=15)
    else:
        proc = subprocess.run(
            [rt["docker"], "run", "--rm", "-i", "--platform", "linux/amd64", DOCKER_IMAGE, "--pdf", "-", "-"],
            input=data,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=30,
        )
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    if proc.returncode != 0:
        return None, elapsed_ms, proc.stderr.decode("utf-8", errors="replace") or "Render failed"
    return proc.stdout, elapsed_ms, None


def render_pngs(rdoc_text: str):
    rt = detect_runtime()
    if not rt["ready"]:
        return None, 0.0, rt["detail"]

    with tempfile.TemporaryDirectory(prefix="rattledoc_png_") as tmpdir:
        in_path = os.path.join(tmpdir, "input.rdoc")
        out_dir = os.path.join(tmpdir, "slides")
        os.makedirs(out_dir, exist_ok=True)
        with open(in_path, "wb") as f:
            f.write(rdoc_text.encode("utf-8"))

        t0 = time.perf_counter()
        if rt["mode"] == "native":
            proc = subprocess.run([BIN_PATH, "--png", in_path, out_dir], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
        else:
            proc = subprocess.run(
                [
                    rt["docker"], "run", "--rm", "--platform", "linux/amd64",
                    "-v", f"{tmpdir}:/work",
                    DOCKER_IMAGE, "--png", "/work/input.rdoc", "/work/slides",
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=90,
            )
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        if proc.returncode != 0:
            return None, elapsed_ms, proc.stderr.decode("utf-8", errors="replace") or "PNG render failed"

        slides = []
        for fname in sorted(os.listdir(out_dir)):
            if fname.endswith(".png"):
                fpath = os.path.join(out_dir, fname)
                with open(fpath, "rb") as f:
                    b64 = base64.b64encode(f.read()).decode("ascii")
                slides.append({"name": fname, "data_url": f"data:image/png;base64,{b64}"})
        return slides, elapsed_ms, None


class StudioHandler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass  # keep desktop launch quiet

    def _send_json(self, obj, status=HTTPStatus.OK):
        raw = json.dumps(obj).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(raw)

    def _send_file(self, path, content_type=None):
        if not os.path.isfile(path):
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        with open(path, "rb") as f:
            raw = f.read()
        ctype = content_type or mimetypes.guess_type(path)[0] or "application/octet-stream"
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path

        if path in ("/", "/index.html"):
            return self._send_file(os.path.join(STUDIO_DIR, "index.html"), "text/html; charset=utf-8")
        if path == "/icon.png":
            return self._send_file(os.path.join(ICON_DIR, "RattleDoc-256.png"), "image/png")
        if path == "/favicon.png":
            return self._send_file(os.path.join(ICON_DIR, "RattleDoc-64.png"), "image/png")
        if path == "/api/health":
            return self._send_json({"ok": True})
        if path == "/api/status":
            rt = detect_runtime()
            rt.pop("docker", None)
            examples = []
            if os.path.isdir(EXAMPLES_DIR):
                for fn in sorted(os.listdir(EXAMPLES_DIR)):
                    if fn.endswith(".rdoc"):
                        examples.append(fn[:-5])
            return self._send_json({
                "runtime": rt,
                "examples": examples,
                "binary_bytes": os.path.getsize(BIN_PATH) if os.path.isfile(BIN_PATH) else 0,
            })
        if path.startswith("/api/example/"):
            name = os.path.basename(path[len("/api/example/"):])
            fpath = os.path.join(EXAMPLES_DIR, f"{name}.rdoc")
            if not os.path.isfile(fpath):
                return self._send_json({"error": "Example not found"}, HTTPStatus.NOT_FOUND)
            with open(fpath, "r", encoding="utf-8") as f:
                content = f.read()
            return self._send_json({"name": name, "content": content})
        if path.startswith("/api/prerendered/pdf/"):
            name = os.path.basename(path[len("/api/prerendered/pdf/"):])
            return self._send_file(os.path.join(OUT_DIR, f"{name}.pdf"), "application/pdf")
        if path == "/api/prerendered/slides":
            slides_dir = os.path.join(OUT_DIR, "deck_slides")
            slides = []
            if os.path.isdir(slides_dir):
                for fn in sorted(os.listdir(slides_dir)):
                    if fn.endswith(".png"):
                        slides.append({"name": fn, "url": f"/api/prerendered/slide/{fn}"})
            return self._send_json({"slides": slides})
        if path.startswith("/api/prerendered/slide/"):
            name = os.path.basename(path[len("/api/prerendered/slide/"):])
            return self._send_file(os.path.join(OUT_DIR, "deck_slides", name), "image/png")
        if path == "/api/benchmarks":
            if os.path.isfile(BENCH_RESULTS):
                with open(BENCH_RESULTS, "r", encoding="utf-8") as f:
                    return self._send_json(json.load(f))
            return self._send_json({"results": []})
        if path == "/api/verification":
            text = ""
            if os.path.isfile(VERIF_DOC):
                with open(VERIF_DOC, "r", encoding="utf-8") as f:
                    text = f.read()
            return self._send_json({"markdown": text})

        self.send_error(HTTPStatus.NOT_FOUND)

    def do_POST(self):
        parsed = urllib.parse.urlparse(self.path)
        length = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(length) if length > 0 else b"{}"

        if parsed.path == "/api/quit":
            self._send_json({"ok": True})
            threading.Thread(target=self.server.shutdown, daemon=True).start()
            return

        try:
            payload = json.loads(body.decode("utf-8"))
        except Exception:
            return self._send_json({"error": "Invalid JSON"}, HTTPStatus.BAD_REQUEST)

        rdoc = payload.get("rdoc", "")

        if parsed.path == "/api/render/pdf":
            pdf_bytes, ms, err = render_pdf(rdoc)
            if err:
                return self._send_json({"error": err, "elapsed_ms": round(ms, 2)}, HTTPStatus.BAD_GATEWAY)
            return self._send_json({
                "elapsed_ms": round(ms, 2),
                "size_bytes": len(pdf_bytes),
                "pdf_base64": base64.b64encode(pdf_bytes).decode("ascii"),
            })

        if parsed.path == "/api/render/png":
            slides, ms, err = render_pngs(rdoc)
            if err:
                return self._send_json({"error": err, "elapsed_ms": round(ms, 2)}, HTTPStatus.BAD_GATEWAY)
            return self._send_json({
                "elapsed_ms": round(ms, 2),
                "slides": slides,
            })

        self.send_error(HTTPStatus.NOT_FOUND)


def find_free_port(preferred=18420):
    for port in (preferred, 0):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            try:
                s.bind(("127.0.0.1", port))
                return s.getsockname()[1]
            except OSError:
                continue
    return 18420


def main():
    parser = argparse.ArgumentParser(description="RattleDoc Studio local desktop server")
    parser.add_argument("--port", type=int, default=0, help="Port to listen on (0 = auto)")
    parser.add_argument("--port-file", type=str, default="", help="Write chosen port to file once ready")
    args = parser.parse_args()

    port = args.port if args.port > 0 else find_free_port(18420)
    server = ThreadingHTTPServer(("127.0.0.1", port), StudioHandler)

    if args.port_file:
        with open(args.port_file, "w", encoding="utf-8") as f:
            f.write(str(port))

    print(f"RattleDoc Studio listening on http://127.0.0.1:{port}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
