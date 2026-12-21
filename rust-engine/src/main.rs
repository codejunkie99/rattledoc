//! RattleDoc — Single-Binary PDF 1.4, Retina PNG, OOXML PPTX, REST API & MCP Engine
//! Core parser & layout authored in Anthropic Rattle (.rt) · Native O3 cross-platform build (zero deps).

use rattledoc::html_css::html_to_rdoc_at_frame;
use rattledoc::invoice::{
    build_invoice_from_json, build_report_from_json, build_statement_from_json,
};
use rattledoc::json::{escape_json, parse_json, JsonValue};
use rattledoc::mcp::{print_mcp_config, run_mcp_stdio};
use rattledoc::media::BrandKit;
use rattledoc::pptx::render_pptx_native;
use rattledoc::server::{self, render_pdf_native, render_pngs_compressed, run_server, ServerConfig};
use rattledoc::template_engine::render_template;
use rattledoc::templates::{find_template, TEMPLATES};
use rattledoc::zip::{build_zip, ZipEntry};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn read_input(path: &str) -> Result<(String, Option<PathBuf>), String> {
    if path == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
        Ok((s, None))
    } else if let Some(tid) = path.strip_prefix("template:") {
        find_template(tid)
            .map(|t| (t.content.to_string(), None))
            .ok_or_else(|| format!("Unknown template '{}'", tid))
    } else {
        let base_dir = Path::new(path).parent().map(|p| p.to_path_buf());
        let content = std::fs::read_to_string(path).map_err(|e| format!("Failed to read '{}': {}", path, e))?;
        Ok((content, base_dir))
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

fn parse_brand_flags(extra: &[String], base_dir: Option<PathBuf>) -> BrandKit {
    let mut kit = BrandKit { base_dir, ..Default::default() };
    let mut user_pw: Option<String> = None;
    let mut owner_pw: Option<String> = None;
    let mut sign_cert: Option<String> = None;
    let mut sign_key: Option<String> = None;
    let mut sign_name = "RattleDoc Digital Signer".to_string();
    let mut sign_reason = "Document Integrity Verified".to_string();
    let mut sign_location = String::new();

    let mut i = 0usize;
    while i < extra.len() {
        match extra[i].as_str() {
            "--font" if i + 1 < extra.len() => { kit.font_path = Some(extra[i + 1].clone()); i += 2; }
            "--watermark" if i + 1 < extra.len() => { kit.watermark = Some(extra[i + 1].clone()); i += 2; }
            "--theme" if i + 1 < extra.len() => { kit.theme = Some(extra[i + 1].clone()); i += 2; }
            "--page" if i + 1 < extra.len() => { kit.page = Some(extra[i + 1].clone()); i += 2; }
            "--accent" if i + 1 < extra.len() => { kit.accent = Some(extra[i + 1].clone()); i += 2; }
            "--primary" if i + 1 < extra.len() => { kit.primary = Some(extra[i + 1].clone()); i += 2; }
            "--bg" if i + 1 < extra.len() => { kit.bg = Some(extra[i + 1].clone()); i += 2; }
            "--footer" if i + 1 < extra.len() => { kit.footer = Some(extra[i + 1].clone()); i += 2; }
            "--frame" | "--frame-ms" if i + 1 < extra.len() => {
                if let Ok(ms) = extra[i + 1].trim_end_matches("ms").trim().parse::<f64>() {
                    kit.frame_ms = ms;
                }
                i += 2;
            }
            "--pdfa3" | "--facturx" | "--zugferd" => { kit.pdfa3 = true; i += 1; }
            "--password" if i + 1 < extra.len() => { user_pw = Some(extra[i + 1].clone()); i += 2; }
            "--owner-password" if i + 1 < extra.len() => { owner_pw = Some(extra[i + 1].clone()); i += 2; }
            "--signer" if i + 1 < extra.len() => { sign_name = extra[i + 1].clone(); i += 2; }
            "--sign-reason" if i + 1 < extra.len() => { sign_reason = extra[i + 1].clone(); i += 2; }
            "--sign-location" if i + 1 < extra.len() => { sign_location = extra[i + 1].clone(); i += 2; }
            "--sign" if i + 2 < extra.len() => {
                if let (Ok(c), Ok(k)) = (
                    std::fs::read_to_string(&extra[i + 1]),
                    std::fs::read_to_string(&extra[i + 2]),
                ) {
                    sign_cert = Some(c);
                    sign_key = Some(k);
                } else {
                    eprintln!("rattledoc warning: failed to read --sign cert/key PEM files");
                }
                i += 3;
            }
            "--attach" if i + 1 < extra.len() => {
                let p = Path::new(&extra[i + 1]);
                if let Ok(bytes) = std::fs::read(p) {
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("attachment.bin").to_string();
                    let mime = if fname.ends_with(".xml") {
                        "text/xml"
                    } else if fname.ends_with(".json") {
                        "application/json"
                    } else if fname.ends_with(".csv") {
                        "text/csv"
                    } else {
                        "application/octet-stream"
                    };
                    kit.pdfa3 = true;
                    kit.attachments.push(rattledoc::pdfa_facturx::PdfAttachment {
                        filename: fname,
                        mime_type: mime.to_string(),
                        description: "Embedded PDF/A-3 attachment".to_string(),
                        relationship: "Data".to_string(),
                        bytes,
                    });
                } else {
                    eprintln!("rattledoc warning: failed to read --attach '{}'", extra[i + 1]);
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    if let Some(pw) = user_pw {
        kit.encrypt = Some(rattledoc::pdf_crypto::PdfEncryptOptions::with_passwords(&pw, owner_pw.as_deref()));
    }
    if let (Some(cert_pem), Some(key_pem)) = (sign_cert, sign_key) {
        kit.sign = Some(rattledoc::pdf_crypto::PdfSignOptions {
            cert_pem,
            key_pem,
            signer_name: sign_name,
            reason: sign_reason,
            location: sign_location,
        });
    }
    kit
}

fn apply_optional_data_flag(source: String, extra: &[String]) -> Result<String, String> {
    let mut i = 0usize;
    while i < extra.len() {
        if extra[i] == "--data" && i + 1 < extra.len() {
            let raw = std::fs::read_to_string(&extra[i + 1])
                .map_err(|e| format!("Failed to read --data '{}': {}", extra[i + 1], e))?;
            let json = parse_json(&raw).map_err(|e| format!("Invalid JSON in --data: {e}"))?;
            return Ok(render_template(&source, &json));
        }
        i += 1;
    }
    Ok(source)
}

fn print_help() {
    println!(
        r#"RattleDoc 3.0.0 — The Universal Zero-Chrome Document & Graphics Engine (Markdown, HTML/CSS, HTML5 <canvas>, Chart.js, 3D WebGL, @keyframes, LaTeX Math, Syntax Code, Bookmarks/TOC, PDF/A-3b, PAdES, AES-128, PPTX & MCP)
Core authored in Anthropic Rattle (.rt) · Pure-Rust HarfBuzz (rustybuzz) + RustCrypto · Zero C/Chrome/V8/TeXLive dependencies

USAGE:
  rattledoc <in.md|in.html|in.rdoc|template:ID> <out.pdf|out.pptx> [--toc] [--frame <ms>] [FLAGS]
      Universal zero-flag compile (auto-detects Markdown, HTML+CSS, or .rdoc input and PDF/PPTX output)

  rattledoc --md <in.md|-> <out.pdf|-> [--toc] [--data data.json] [FLAGS]
      First-class GitHub Flavored Markdown -> PDF (Auto-TOC, PDF /Outlines bookmarks, LaTeX math,
      syntax-highlighted code blocks, GitHub Alerts, footnotes, tables, task lists)

  rattledoc --html <in.html|-> <out.pdf|-> [--frame <ms>] [--data data.json] [FLAGS]
      HTML5+CSS print compiler (@page headers/footers, Flexbox/Grid, <canvas> 2D JS, Chart.js,
      3D WebGL surfaces, CSS @keyframes at --frame <ms>, vector <svg>, {{Mustache}})

  rattledoc --pdf <in.rdoc|in.md|in.html|template:ID|-> <out.pdf|-> [--frame <ms>] [FLAGS]
      Render subsetted OpenType PDF (HarfBuzz global scripts, .ttf/.ttc/.otf, Canvas/Chart.js/3D, SVG, math, code)

  rattledoc --invoice-json <in.json|-> <out.pdf|-> [--facturx] [FLAGS]
  rattledoc --statement-json <in.json|-> <out.pdf|-> [FLAGS]
  rattledoc --report-json <in.json|-> <out.pdf|-> [FLAGS]
  rattledoc --batch-invoices <in.ndjson|in.json|-> <out_dir> [FLAGS]
  rattledoc --merge <in1.pdf> <in2.pdf> [...] <out.pdf>
  rattledoc --pptx / --png / --zip / --both / templates / mcp / mcp-config / serve

FLAGS (work across --md, --html, --pdf, --invoice-json, --statement-json, --report-json):
  --frame MS                Capture HTML5 <canvas>, 3D camera rotation & CSS @keyframes at timestamp (ms)
  --toc                     Auto-generate clickable Table of Contents (2-pass exact page numbers)
  --theme NAME              slate | ocean | forest | warm | dark
  --page PRESET             a4 | a4-landscape | letter | letter-landscape | 16x9 | square
  --font F1.ttf,F2.otf      Custom font or comma-separated fallback chain (.ttf, .ttc, .otf)
  --watermark TEXT          Diagonal translucent watermark
  --pdfa3 | --facturx       Emit PDF/A-3b archival PDF (+ EN 16931 Factur-X XML for invoices)
  --attach FILE             Embed any XML/JSON/CSV file inside PDF/A-3b (/EmbeddedFiles + /AF)
  --password USER_PW        Encrypt PDF with ISO 32000-1 AES-128 (optional --owner-password PW)
  --sign CERT.pem KEY.pem   Sign PDF with PAdES / PKCS#7 RSA-SHA256 detached signature (pdfsig verified)
  --data DATA.json          Interpolate {{Mustache}} variables & loops before rendering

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
        "--help" | "-h" | "help" => print_help(),
        "--version" | "-V" => {
            println!("rattledoc 3.0.0 (Universal Zero-Chrome Doc & Graphics Engine: HTML5 Canvas + Chart.js + 3D WebGL + @keyframes + Markdown + Math + Syntax Code + Bookmarks/TOC + HTML/CSS + HarfBuzz + PDF/A-3b + AES-128 + PAdES + PPTX + MCP)");
        }
        "mcp" => {
            if let Err(e) = run_mcp_stdio() {
                eprintln!("mcp error: {e}");
                std::process::exit(1);
            }
        }
        "mcp-config" => print_mcp_config(),
        "templates" => {
            for t in TEMPLATES {
                println!("{:<18} {:<30} [{}] {}", t.id, t.name, t.category, t.badge);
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
                    "--host" if i + 1 < args.len() => { host = args[i + 1].clone(); i += 2; }
                    "--port" if i + 1 < args.len() => { port = args[i + 1].parse().unwrap_or(port); i += 2; }
                    "--port-file" if i + 1 < args.len() => { port_file = Some(args[i + 1].clone()); i += 2; }
                    "--open" => { open_browser = true; i += 1; }
                    "--allow-quit" => { allow_quit = true; i += 1; }
                    _ => i += 1,
                }
            }
            if let Err(e) = run_server(ServerConfig { host, port, allow_quit, port_file, open_browser }) {
                eprintln!("error: {}", e);
                std::process::exit(1);
            }
        }
        "--pdf" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw_src, base_dir)) => {
                    let interp = match apply_optional_data_flag(raw_src, &args[4..]) {
                        Ok(s) => s,
                        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                    };
                    let force_toc = args[4..].iter().any(|f| f == "--toc");
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let rdoc = if rattledoc::markdown::is_markdown_path(&args[2]) {
                        rattledoc::markdown::markdown_to_rdoc(&interp, force_toc)
                    } else if args[2].to_ascii_lowercase().ends_with(".html")
                        || args[2].to_ascii_lowercase().ends_with(".htm")
                    {
                        html_to_rdoc_at_frame(&interp, kit.frame_ms)
                    } else {
                        interp
                    };
                    let (bytes, _ms) = render_pdf_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--md" | "--markdown" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw_md, base_dir)) => {
                    let md = match apply_optional_data_flag(raw_md, &args[4..]) {
                        Ok(s) => s,
                        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                    };
                    let force_toc = args[4..].iter().any(|f| f == "--toc");
                    let rdoc = rattledoc::markdown::markdown_to_rdoc(&md, force_toc);
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let (bytes, _ms) = render_pdf_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--html" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw_html, base_dir)) => {
                    let html = match apply_optional_data_flag(raw_html, &args[4..]) {
                        Ok(s) => s,
                        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                    };
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let rdoc = html_to_rdoc_at_frame(&html, kit.frame_ms);
                    let (bytes, _ms) = render_pdf_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--merge" if args.len() >= 5 => {
            let out_path = &args[args.len() - 1];
            let mut buffers: Vec<Vec<u8>> = Vec::with_capacity(args.len() - 3);
            for in_path in &args[2..args.len() - 1] {
                match std::fs::read(in_path) {
                    Ok(b) => buffers.push(b),
                    Err(e) => {
                        eprintln!("error: failed to read '{}': {}", in_path, e);
                        std::process::exit(1);
                    }
                }
            }
            let slices: Vec<&[u8]> = buffers.iter().map(|v| v.as_slice()).collect();
            match rattledoc::pdf_merge::merge_pdfs(&slices) {
                Ok(merged) => {
                    if let Err(e) = write_output(out_path, &merged) {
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
            let cli_facturx = args[4..].iter().any(|a| a == "--facturx" || a == "--zugferd");
            match read_input(&args[2]) {
                Ok((raw_json, base_dir)) => match parse_json(&raw_json).and_then(|mut v| {
                    if cli_facturx {
                        if let JsonValue::Object(ref mut map) = v {
                            map.push(("facturx".to_string(), JsonValue::Bool(true)));
                        }
                    }
                    build_invoice_from_json(&v)
                }) {
                    Ok(computed) => {
                        let mut kit = parse_brand_flags(&args[4..], base_dir);
                        if let Some(ref xml) = computed.facturx_xml {
                            kit.pdfa3 = true;
                            kit.attachments.push(rattledoc::pdfa_facturx::PdfAttachment {
                                filename: "factur-x.xml".to_string(),
                                mime_type: "text/xml".to_string(),
                                description: "EN 16931 Factur-X / ZUGFeRD Electronic Invoice XML".to_string(),
                                relationship: "Alternative".to_string(),
                                bytes: xml.as_bytes().to_vec(),
                            });
                        }
                        let (bytes, _ms) = render_pdf_native(&computed.rdoc, &kit);
                        if let Err(e) = write_output(&args[3], &bytes) {
                            eprintln!("error: {}", e);
                            std::process::exit(1);
                        }
                    }
                    Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                },
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--statement-json" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw_json, base_dir)) => match parse_json(&raw_json).and_then(|v| build_statement_from_json(&v)) {
                    Ok(computed) => {
                        let kit = parse_brand_flags(&args[4..], base_dir);
                        let (bytes, _ms) = render_pdf_native(&computed.rdoc, &kit);
                        if let Err(e) = write_output(&args[3], &bytes) {
                            eprintln!("error: {}", e);
                            std::process::exit(1);
                        }
                    }
                    Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                },
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--report-json" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw_json, base_dir)) => match parse_json(&raw_json).and_then(|v| build_report_from_json(&v)) {
                    Ok(computed) => {
                        let kit = parse_brand_flags(&args[4..], base_dir);
                        let (bytes, _ms) = render_pdf_native(&computed.rdoc, &kit);
                        if let Err(e) = write_output(&args[3], &bytes) {
                            eprintln!("error: {}", e);
                            std::process::exit(1);
                        }
                    }
                    Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                },
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--batch-invoices" if args.len() >= 4 => {
            let t0 = Instant::now();
            let (raw_in, base_dir) = match read_input(&args[2]) {
                Ok(v) => v,
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            };
            let kit = parse_brand_flags(&args[4..], base_dir);
            let out_dir = PathBuf::from(&args[3]);
            if let Err(e) = std::fs::create_dir_all(&out_dir) {
                eprintln!("error creating dir '{}': {}", out_dir.display(), e);
                std::process::exit(1);
            }
            // Accept either a JSON array `[...]` or NDJSON (one JSON object per non-empty line)
            let items: Vec<JsonValue> = if raw_in.trim_start().starts_with('[') {
                match parse_json(&raw_in) {
                    Ok(JsonValue::Array(arr)) => arr,
                    Ok(_) => { eprintln!("error: expected JSON array"); std::process::exit(1); }
                    Err(e) => { eprintln!("error parsing JSON array: {}", e); std::process::exit(1); }
                }
            } else {
                let mut v = Vec::new();
                for (ln, line) in raw_in.lines().enumerate() {
                    let t = line.trim();
                    if t.is_empty() { continue; }
                    match parse_json(t) {
                        Ok(obj) => v.push(obj),
                        Err(e) => {
                            eprintln!("error parsing NDJSON line {}: {}", ln + 1, e);
                            std::process::exit(1);
                        }
                    }
                }
                v
            };
            let count = items.len();
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(count.max(1));
            let next_idx = AtomicUsize::new(0);
            let total_bytes = AtomicUsize::new(0);
            let errors = AtomicUsize::new(0);
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= items.len() { break; }
                        let inv_json = &items[idx];
                        match build_invoice_from_json(inv_json) {
                            Ok(computed) => {
                                let (pdf, _) = render_pdf_native(&computed.rdoc, &kit);
                                let raw_num = inv_json
                                    .get("invoice_number")
                                    .or_else(|| inv_json.get("number"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("invoice");
                                let safe: String = raw_num
                                    .chars()
                                    .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                                    .collect();
                                let fname = format!("{safe}_{idx:04}.pdf");
                                total_bytes.fetch_add(pdf.len(), Ordering::Relaxed);
                                if let Err(e) = std::fs::write(out_dir.join(fname), &pdf) {
                                    eprintln!("error writing invoice #{idx}: {e}");
                                    errors.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            Err(e) => {
                                eprintln!("error building invoice #{idx}: {e}");
                                errors.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    });
                }
            });
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let err_cnt = errors.load(Ordering::Relaxed);
            let ok_cnt = count.saturating_sub(err_cnt);
            let rate = if elapsed_ms > 0.0 { (ok_cnt as f64) * 1000.0 / elapsed_ms } else { 0.0 };
            println!(
                r#"{{"ok":{},"count":{},"errors":{},"threads":{},"elapsed_ms":{:.2},"pdfs_per_sec":{:.1},"total_bytes":{},"out_dir":"{}"}}"#,
                err_cnt == 0,
                ok_cnt,
                err_cnt,
                threads,
                elapsed_ms,
                rate,
                total_bytes.load(Ordering::Relaxed),
                escape_json(&args[3])
            );
            if err_cnt > 0 {
                std::process::exit(1);
            }
        }
        "--pptx" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw, base_dir)) => {
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let lower = args[2].to_ascii_lowercase();
                    let rdoc = if lower.ends_with(".html") || lower.ends_with(".htm") {
                        html_to_rdoc_at_frame(&raw, kit.frame_ms)
                    } else {
                        raw
                    };
                    let (bytes, _slides, _ms) = render_pptx_native(&rdoc, &kit);
                    if let Err(e) = write_output(&args[3], &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--png" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw, base_dir)) => {
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let lower = args[2].to_ascii_lowercase();
                    let rdoc = if lower.ends_with(".html") || lower.ends_with(".htm") {
                        html_to_rdoc_at_frame(&raw, kit.frame_ms)
                    } else {
                        raw
                    };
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
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--zip" if args.len() >= 4 => {
            match read_input(&args[2]) {
                Ok((raw, base_dir)) => {
                    let kit = parse_brand_flags(&args[4..], base_dir);
                    let lower = args[2].to_ascii_lowercase();
                    let rdoc = if lower.ends_with(".html") || lower.ends_with(".htm") {
                        html_to_rdoc_at_frame(&raw, kit.frame_ms)
                    } else {
                        raw
                    };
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
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        "--both" if args.len() >= 5 => {
            match read_input(&args[2]) {
                Ok((raw, base_dir)) => {
                    let kit = parse_brand_flags(&args[5..], base_dir);
                    let lower = args[2].to_ascii_lowercase();
                    let rdoc = if lower.ends_with(".html") || lower.ends_with(".htm") {
                        html_to_rdoc_at_frame(&raw, kit.frame_ms)
                    } else {
                        raw
                    };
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
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        in_arg if !in_arg.starts_with('-') && args.len() >= 3 => {
            let out_arg = &args[2];
            let extra = &args[3..];
            match read_input(in_arg) {
                Ok((raw_src, base_dir)) => {
                    let interp = match apply_optional_data_flag(raw_src, extra) {
                        Ok(s) => s,
                        Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
                    };
                    let force_toc = extra.iter().any(|f| f == "--toc");
                    let kit = parse_brand_flags(extra, base_dir);
                    let lower_in = in_arg.to_ascii_lowercase();
                    let rdoc = if rattledoc::markdown::is_markdown_path(in_arg) {
                        rattledoc::markdown::markdown_to_rdoc(&interp, force_toc)
                    } else if lower_in.ends_with(".html") || lower_in.ends_with(".htm") {
                        html_to_rdoc_at_frame(&interp, kit.frame_ms)
                    } else {
                        interp
                    };
                    let bytes = if out_arg.to_ascii_lowercase().ends_with(".pptx") {
                        render_pptx_native(&rdoc, &kit).0
                    } else {
                        render_pdf_native(&rdoc, &kit).0
                    };
                    if let Err(e) = write_output(out_arg, &bytes) {
                        eprintln!("error: {}", e);
                        std::process::exit(1);
                    }
                }
                Err(e) => { eprintln!("error: {}", e); std::process::exit(1); }
            }
        }
        _ => {
            print_help();
            std::process::exit(1);
        }
    }
}
