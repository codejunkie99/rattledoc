//! RattleDoc — Single-Binary Verified PDF 1.4, Retina PNG, OOXML PPTX, REST API & MCP Engine
//! Native O3 cross-platform build (macOS ARM64/Intel, Windows, Linux) mechanically
//! transpiled from our formally verified Anthropic Rattle crates + 86 AnTT theorems.

use rattledoc::invoice::build_invoice_from_json;
use rattledoc::json::parse_json;
use rattledoc::mcp::{print_mcp_config, run_mcp_stdio};
use rattledoc::media::BrandKit;
use rattledoc::pptx::render_pptx_native;
use rattledoc::server::{self, render_pdf_native, render_pngs_compressed, run_server, ServerConfig};
use rattledoc::templates::{find_template, TEMPLATES};
use rattledoc::zip::{build_zip, ZipEntry};
use std::io::{Read, Write};
use std::path::Path;

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        Ok(s)
    } else if let Some(tid) = path.strip_prefix("template:") {
        find_template(tid)
            .map(|t| t.content.to_string())
            .ok_or_else(|| format!("Unknown template '{}'", tid))
    } else {
        std::fs::read_to_string(path).map_err(|e| format!("Failed to read '{}': {}", path, e))
    }
}

fn write_output(path: &str, data: &[u8]) -> Result<(), String> {
    if path == "-" {
        let mut out = std::io::stdout().lock();
        out.write_all(data).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())
    } else {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        std::fs::write(path, data).map_err(|e| format!("Failed to write '{}': {}", path, e))
    }
}

fn print_help() {
    println!(
        r#"RattleDoc 2.0.0 — Formally Verified PDF 1.4, Retina PNG, OOXML PPTX & AI Agent MCP Engine
Core authored in Anthropic Rattle (.rt) · 86 AnTT proofs · Native O3 binary (zero dependencies)

USAGE:
  rattledoc mcp
      Start the stdio JSON-RPC 2.0 MCP server for Claude Code, Claude Desktop, Cursor & Antigravity

  rattledoc mcp-config
      Print copy-pasteable MCP client setup commands & JSON configs

  rattledoc serve [--host 127.0.0.1] [--port 18420] [--open] [--allow-quit]
      Start the multi-threaded commercial REST API (/v1/render/pdf, /v1/render/invoice,
      /v1/render/pptx, /v1/render/png, /v1/render/zip, /v1/openapi.json, /v1/health)

  rattledoc --pdf  <in.rdoc|template:ID|-> <out.pdf|->
      Render print-ready vector PDF 1.4 (~1-3 ms)

  rattledoc --invoice-json <in.json|-> <out.pdf|->
      Deterministically calculate line totals, GST/tax & discounts from JSON and render invoice PDF

  rattledoc --pptx <in.rdoc|template:ID|-> <out.pptx|->
      Render PowerPoint / Google Slides OOXML .pptx deck

  rattledoc --png  <in.rdoc|template:ID|-> <out_dir>
      Render DEFLATE-compressed Retina Inter 4.1 PNG slides into <out_dir>

  rattledoc --zip  <in.rdoc|template:ID|-> <out.zip>
      Render PDF + compressed PNG slides into a single .zip bundle

  rattledoc --both <in.rdoc|template:ID|-> <out.pdf> <out_dir>
      Render both PDF and compressed PNG slides

  rattledoc templates
      List all 8 built-in commercial templates

  rattledoc --version | --help

ENV VARS (for `serve` production API):
  RATTLEDOC_API_KEYS    Comma-separated Bearer tokens to protect /v1/render/*
  RATTLEDOC_RATE_LIMIT  Max render requests per IP per minute (default: 180, 0 = off)"#
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_help();
        return;
    }

    match args[1].as_str() {
        "--help" | "-h" | "help" => {
            print_help();
        }
        "--version" | "-V" => {
            println!("rattledoc 2.0.0 (Anthropic Rattle verified core + native O3 CLI/API/MCP engine)");
        }
        "mcp" => {
            if let Err(e) = run_mcp_stdio() {
                eprintln!("mcp error: {e}");
                std::process::exit(1);
            }
        }
        "mcp-config" => {
            print_mcp_config();
        }
        "templates" => {
            for t in TEMPLATES {
                println!("{:<18} {:<26} [{}] {}", t.id, t.name, t.category, t.badge);
            }
        }
        "--asset" if args.len() >= 3 => {
            let bytes: &[u8] = match args[2].as_str() {
                "index.html" => server::STUDIO_HTML.as_bytes(),
                "icon.png" => server::ICON_256,
                "favicon.png" => server::ICON_64,
                "inter.woff2" => server::INTER_WOFF2,
                _ => {
                    eprintln!("error: unknown asset '{}'", args[2]);
                    std::process::exit(1);
                }
            };
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(bytes);
            let _ = out.flush();
        }
        "--rpc" if args.len() >= 3 => {
            let mut input = Vec::new();
            if args[2].starts_with("/api/render") || args[2].starts_with("/v1/render") {
                let _ = std::io::stdin().read_to_end(&mut input);
            }
            let (_ctype, resp) = server::handle_local_rpc(&args[2], &input);
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(&resp);
            let _ = out.flush();
        }
        "serve" => {
            let mut host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
            let mut port: u16 = std::env::var("PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(18420);
            let mut open_browser = false;
            let mut allow_quit = false;
            let mut port_file = None;

            let mut i = 2usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--host" if i + 1 < args.len() => {
                        host = args[i + 1].clone();
                        i += 2;
                    }
                    "--port" if i + 1 < args.len() => {
                        port = args[i + 1].parse().unwrap_or(port);
                        i += 2;
                    }
                    "--port-file" if i + 1 < args.len() => {
                        port_file = Some(args[i + 1].clone());
                        i += 2;
                    }
                    "--open" => {
                        open_browser = true;
                        i += 1;
                    }
                    "--allow-quit" => {
                        allow_quit = true;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            if let Err(e) = run_server(ServerConfig {
                host,
                port,
                allow_quit,
                port_file,
                open_browser,
            }) {
                eprintln!("error: {}", e);
                std::process::exit(1);
            }
        }
        "--pdf" if args.len() >= 4 => {
            let kit = BrandKit::default();
            match read_input(&args[2]) {
                Ok(rdoc) => {
                    let (bytes, _ms) = render_pdf_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--invoice-json" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok(raw_json) => match parse_json(&raw_json).and_then(|v| build_invoice_from_json(&v)) {
                    Ok(computed) => {
                        let (bytes, _ms) = render_pdf_native(&computed.rdoc, &BrandKit::default());
                        if let Err(e) = write_output(&args[3], &bytes) {
                            eprintln!("error: {}", e);
                            std::process::exit(1);
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                },
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--pptx" if args.len() >= 4 => {
            let kit = BrandKit::default();
            match read_input(&args[2]) {
                Ok(rdoc) => {
                    let (bytes, _slides, _ms) = render_pptx_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--png" if args.len() >= 4 => {
            let kit = BrandKit::default();
            match read_input(&args[2]) {
                Ok(rdoc) => {
                    if let Err(e) = std::fs::create_dir_all(&args[3]) {
                        eprintln!("error creating dir '{}': {}", args[3], e);
                        std::process::exit(1);
                    }
                    let (slides, _ms) = render_pngs_compressed(&rdoc, &kit);
                    for (name, bytes) in slides {
                        let out = Path::new(&args[3]).join(name);
                        if let Err(e) = std::fs::write(&out, &bytes) {
                            eprintln!("error writing '{}': {}", out.display(), e);
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--zip" if args.len() >= 4 => {
            let kit = BrandKit::default();
            match read_input(&args[2]) {
                Ok(rdoc) => {
                    let (pdf_bytes, _) = render_pdf_native(&rdoc, &kit);
                    let (slides, _) = render_pngs_compressed(&rdoc, &kit);
                    let mut entries: Vec<ZipEntry<'_>> = Vec::with_capacity(slides.len() + 1);
                    entries.push(ZipEntry { name: "document.pdf", data: &pdf_bytes });
                    for (n, d) in &slides {
                        entries.push(ZipEntry { name: n.as_str(), data: d.as_slice() });
                    }
                    let z = build_zip(&entries);
                    if let Err(e) = write_output(&args[3], &z) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        "--both" if args.len() >= 5 => {
            let kit = BrandKit::default();
            match read_input(&args[2]) {
                Ok(rdoc) => {
                    let (pdf_bytes, _) = render_pdf_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &pdf_bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                    if let Err(e) = std::fs::create_dir_all(&args[4]) {
                        eprintln!("error creating dir '{}': {}", args[4], e);
                        std::process::exit(1);
                    }
                    let (slides, _) = render_pngs_compressed(&rdoc, &kit);
                    for (name, bytes) in slides {
                        let out = Path::new(&args[4]).join(name);
                        if let Err(e) = std::fs::write(&out, &bytes) {
                            eprintln!("error writing '{}': {}", out.display(), e);
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {}", e);
                    std::process::exit(1);
                }
            }
        }
        _ => {
            print_help();
            std::process::exit(1);
        }
    }
}
