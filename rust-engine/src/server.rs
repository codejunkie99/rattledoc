//! Production multi-threaded HTTP/1.1 server hosting:
//! - Commercial REST API (`/v1/render/pdf`, `/v1/render/png`, `/v1/render/zip`, `/v1/templates`, `/v1/health`)
//! - Optional Bearer API key auth (`RATTLEDOC_API_KEYS`) & sliding-window per-IP rate limiting
//! - Full embedded Emil Kowalski Liquid Glass Studio UI + Blue App Icon (zero external files needed)

use crate::deflate::encode_png_compressed;
use crate::hd_render::render_scene_hd_rich;
use crate::img_embed::extract_rich_content_at_frame;
use crate::invoice::{build_invoice_from_json, build_report_from_json, build_statement_from_json};
use crate::json::{escape_json, parse_flat_object, parse_json, JsonValue};
use crate::media::{apply_brand_kit, base64_encode, preprocess_markdown_links, BrandKit};
use crate::pptx::render_pptx_native;
use crate::rt_core::{layout, model::Rgb, parser, png};
use crate::templates::{find_template, TEMPLATES};
use crate::ttf_pdf::emit_rich_pdf;
use crate::zip::{build_zip, ZipEntry};

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const STUDIO_HTML: &str = include_str!("../../studio/index.html");
pub const ICON_256: &[u8] = include_bytes!("../../assets/icon/RattleDoc-256.png");
pub const ICON_64: &[u8] = include_bytes!("../../assets/icon/RattleDoc-64.png");
pub const INTER_WOFF2: &[u8] = include_bytes!("../../assets/fonts/InterVariable.woff2");
pub const BENCH_JSON: &str = include_str!("../../bench/results.json");
pub const VERIF_MD: &str = include_str!("../../verification/VERIFICATION.md");

const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

/// Zero-socket local RPC entrypoint used by the native macOS WKWebView desktop app
/// (no localhost HTTP server, no TCP port). Reads JSON request body from `body` and
/// returns `(content_type, response_bytes)`.
pub fn handle_local_rpc(path: &str, body: &[u8]) -> (&'static str, Vec<u8>) {
    match path {
        "/api/status" => {
            let elf_avail = find_rattle_elf().is_some();
            let j = format!(
                r#"{{"runtime":{{"mode":"native-app","ready":true,"rattle_elf":{},"label":"Native macOS Engine (No Localhost)","detail":"Zero localhost · Zero Docker · Native O3 binary"}},"allow_quit":true}}"#,
                elf_avail
            );
            ("application/json", j.into_bytes())
        }
        "/api/templates" | "/v1/templates" => {
            let mut items = Vec::new();
            for t in TEMPLATES {
                items.push(format!(
                    r#"{{"id":"{}","name":"{}","category":"{}","badge":"{}"}}"#,
                    t.id,
                    escape_json(t.name),
                    escape_json(t.category),
                    escape_json(t.badge)
                ));
            }
            ("application/json", format!(r#"{{"templates":[{}]}}"#, items.join(",")).into_bytes())
        }
        "/api/benchmarks" => ("application/json", BENCH_JSON.as_bytes().to_vec()),
        "/api/verification" => (
            "application/json",
            format!(r#"{{"markdown":"{}"}}"#, escape_json(VERIF_MD)).into_bytes(),
        ),
        _ if path.starts_with("/api/templates/") || path.starts_with("/api/example/") => {
            let id = path.rsplit('/').next().unwrap_or("");
            let mapped = match id {
                "report" => "board-report",
                "deck" => "pitch-deck",
                other => other,
            };
            if let Some(t) = find_template(mapped) {
                let j = format!(
                    r#"{{"id":"{}","name":"{}","category":"{}","badge":"{}","content":"{}"}}"#,
                    t.id,
                    escape_json(t.name),
                    escape_json(t.category),
                    escape_json(t.badge),
                    escape_json(t.content)
                );
                ("application/json", j.into_bytes())
            } else {
                ("application/json", br#"{"error":"Template not found"}"#.to_vec())
            }
        }
        "/api/render/pdf" | "/api/render/png" | "/api/render/zip" | "/api/render/png?format=zip" => {
            let body_str = String::from_utf8_lossy(body);
            let (rdoc, kit, engine_pref) = match parse_flat_object(&body_str) {
                Ok(map) => {
                    let rdoc = if let Some(r) = map.get("rdoc").filter(|s| !s.is_empty()) {
                        r.clone()
                    } else if let Some(tid) = map.get("template") {
                        find_template(tid).map(|t| t.content.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    let kit = brand_kit_from_map(&map);
                    let eng = map.get("engine").cloned().unwrap_or_else(|| "native".to_string());
                    (rdoc, kit, eng)
                }
                Err(e) => {
                    return ("application/json", format!(r#"{{"error":"Invalid JSON: {}"}}"#, e).into_bytes());
                }
            };

            if path == "/api/render/pdf" {
                let (pdf_bytes, ms, eng_used) = if engine_pref == "rattle-elf" {
                    if let Some(elf) = find_rattle_elf() {
                        match render_pdf_via_rattle_elf(&elf, &rdoc, &kit) {
                            Ok((b, t)) => (b, t, "rattle-elf"),
                            Err(e) => return ("application/json", format!(r#"{{"error":"{}"}}"#, escape_json(&e)).into_bytes()),
                        }
                    } else {
                        let (b, t) = render_pdf_native(&rdoc, &kit);
                        (b, t, "native-o3")
                    }
                } else {
                    let (b, t) = render_pdf_native(&rdoc, &kit);
                    (b, t, "native-o3")
                };
                let j = format!(
                    r#"{{"engine":"{}","elapsed_ms":{:.2},"size_bytes":{},"pdf_base64":"{}"}}"#,
                    eng_used, ms, pdf_bytes.len(), base64_encode(&pdf_bytes)
                );
                ("application/json", j.into_bytes())
            } else if path == "/api/render/png" {
                let (slides, ms) = render_pngs_compressed(&rdoc, &kit);
                let mut total_bytes = 0usize;
                let mut items = Vec::with_capacity(slides.len());
                for (name, bytes) in &slides {
                    total_bytes += bytes.len();
                    items.push(format!(
                        r#"{{"name":"{}","size_bytes":{},"data_url":"data:image/png;base64,{}"}}"#,
                        escape_json(name),
                        bytes.len(),
                        base64_encode(bytes)
                    ));
                }
                let j = format!(
                    r#"{{"engine":"native-o3-deflate","elapsed_ms":{:.2},"total_bytes":{},"slides":[{}]}}"#,
                    ms, total_bytes, items.join(",")
                );
                ("application/json", j.into_bytes())
            } else if path == "/api/render/png?format=zip" {
                let (slides, _) = render_pngs_compressed(&rdoc, &kit);
                let entries: Vec<ZipEntry<'_>> = slides
                    .iter()
                    .map(|(n, d)| ZipEntry { name: n.as_str(), data: d.as_slice() })
                    .collect();
                let zip_bytes = build_zip(&entries);
                let j = format!(
                    r#"{{"size_bytes":{},"zip_base64":"{}"}}"#,
                    zip_bytes.len(),
                    base64_encode(&zip_bytes)
                );
                ("application/json", j.into_bytes())
            } else {
                let (pdf_bytes, _) = render_pdf_native(&rdoc, &kit);
                let (slides, _) = render_pngs_compressed(&rdoc, &kit);
                let mut entries: Vec<ZipEntry<'_>> = Vec::with_capacity(slides.len() + 1);
                entries.push(ZipEntry { name: "document.pdf", data: &pdf_bytes });
                for (n, d) in &slides {
                    entries.push(ZipEntry { name: n.as_str(), data: d.as_slice() });
                }
                let zip_bytes = build_zip(&entries);
                let j = format!(
                    r#"{{"size_bytes":{},"zip_base64":"{}"}}"#,
                    zip_bytes.len(),
                    base64_encode(&zip_bytes)
                );
                ("application/json", j.into_bytes())
            }
        }
        _ => ("application/json", br#"{"error":"Unknown RPC endpoint"}"#.to_vec()),
    }
}

pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub allow_quit: bool,
    pub port_file: Option<String>,
    pub open_browser: bool,
}

struct AppState {
    api_keys: Vec<String>,
    rate_limit: usize,
    rates: Mutex<HashMap<String, (Instant, usize)>>,
    rattle_elf: Option<PathBuf>,
    allow_quit: bool,
    quit_flag: AtomicBool,
    listen_addr: std::net::SocketAddr,
    started_at: Instant,
}

impl AppState {
    fn check_rate(&self, ip: &str) -> bool {
        if self.rate_limit == 0 {
            return true;
        }
        let mut map = self.rates.lock().unwrap();
        let now = Instant::now();
        let entry = map.entry(ip.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= Duration::from_secs(60) {
            *entry = (now, 1);
            return true;
        }
        if entry.1 >= self.rate_limit {
            return false;
        }
        entry.1 += 1;
        true
    }

    fn check_auth(&self, auth_header: Option<&str>) -> bool {
        if self.api_keys.is_empty() {
            return true;
        }
        let Some(h) = auth_header else { return false; };
        let token = h.strip_prefix("Bearer ").or_else(|| h.strip_prefix("bearer ")).unwrap_or(h).trim();
        self.api_keys.iter().any(|k| k == token)
    }
}

fn find_rattle_elf() -> Option<PathBuf> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return None;
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("rattle-doc"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("bin").join("rattle-doc"));
            }
        }
    }
    candidates.push(PathBuf::from("bin/rattle-doc"));
    candidates.push(PathBuf::from("/home/antigravity/rattle-engine/bin/rattle-doc"));
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

fn brand_kit_from_map(map: &HashMap<String, String>) -> BrandKit {
    let get_s = |k: &str| map.get(k).cloned().filter(|s| !s.is_empty());
    BrandKit {
        theme: get_s("theme"),
        page: get_s("page"),
        primary: get_s("primary"),
        accent: get_s("accent"),
        bg: get_s("bg"),
        surface: get_s("surface"),
        text: get_s("text"),
        muted: get_s("muted"),
        border: get_s("border"),
        footer: get_s("footer"),
        watermark: get_s("watermark"),
        font_path: get_s("font_path").or_else(|| get_s("font")),
        logo_base64: get_s("logo_base64"),
        frame_ms: get_s("frame_ms").or_else(|| get_s("frame")).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0),
        ..Default::default()
    }
}

fn brand_kit_from_json(v: &JsonValue) -> BrandKit {
    let get_s = |k: &str| v.get(k).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from);
    let pdfa3 = v.get("pdfa3").and_then(|x| x.as_bool()).unwrap_or(false)
        || v.get("facturx").and_then(|x| x.as_bool()).unwrap_or(false)
        || v.get("zugferd").and_then(|x| x.as_bool()).unwrap_or(false);
    let encrypt = get_s("password").or_else(|| get_s("user_password")).map(|pw| {
        let owner = get_s("owner_password");
        crate::pdf_crypto::PdfEncryptOptions::with_passwords(&pw, owner.as_deref())
    });
    let sign = match (get_s("sign_cert_pem"), get_s("sign_key_pem")) {
        (Some(cert_pem), Some(key_pem)) => Some(crate::pdf_crypto::PdfSignOptions {
            cert_pem,
            key_pem,
            signer_name: get_s("sign_name").unwrap_or_else(|| "RattleDoc Digital Signer".to_string()),
            reason: get_s("sign_reason").unwrap_or_else(|| "Document Integrity Verified".to_string()),
            location: get_s("sign_location").unwrap_or_default(),
        }),
        _ => None,
    };
    let frame_ms = v.get("frame_ms")
        .or_else(|| v.get("frame"))
        .and_then(|x| x.as_f64())
        .unwrap_or(0.0);
    BrandKit {
        theme: get_s("theme"),
        page: get_s("page"),
        primary: get_s("primary"),
        accent: get_s("accent"),
        bg: get_s("bg"),
        surface: get_s("surface"),
        text: get_s("text"),
        muted: get_s("muted"),
        border: get_s("border"),
        footer: get_s("footer"),
        watermark: get_s("watermark"),
        font_path: get_s("font_path").or_else(|| get_s("font")),
        logo_base64: get_s("logo_base64"),
        base_dir: None,
        pdfa3,
        attachments: Vec::new(),
        encrypt,
        sign,
        frame_ms,
    }
}

pub fn render_pdf_native(rdoc: &str, kit: &BrandKit) -> (Vec<u8>, f64) {
    let t0 = Instant::now();
    let fn_clean = crate::markdown::preprocess_footnotes(rdoc);
    let math_clean = crate::markdown::preprocess_math_blocks(&fn_clean);
    let branded = apply_brand_kit(&math_clean, kit);

    // 2-pass layout when `:::toc` is present so TOC page numbers & internal /GoTo links are 100% exact
    let (final_source, internal_links) = if crate::doc_features::has_toc_directive(&branded) {
        let (pass1_src, _) = crate::doc_features::expand_toc_directive(&branded, None);
        let (p1_links_clean, _) = preprocess_markdown_links(&pass1_src);
        let (p1_rich, _) = extract_rich_content_at_frame(
            &p1_links_clean,
            kit.base_dir.as_deref(),
            kit.font_path.as_deref(),
            kit.watermark.as_deref(),
            kit.logo_base64.as_deref(),
            kit.frame_ms,
        );
        let p1_doc = parser::parse_document(p1_rich.as_bytes());
        let p1_dl = layout::layout_document(&p1_doc);
        let p1_headings = crate::doc_features::resolve_heading_positions(&pass1_src, &p1_dl);
        crate::doc_features::expand_toc_directive(&branded, Some(&p1_headings))
    } else {
        (branded, Vec::new())
    };

    let (link_clean, links) = preprocess_markdown_links(&final_source);
    let (rich_rdoc, mut assets) = extract_rich_content_at_frame(
        &link_clean,
        kit.base_dir.as_deref(),
        kit.font_path.as_deref(),
        kit.watermark.as_deref(),
        kit.logo_base64.as_deref(),
        kit.frame_ms,
    );
    assets.links = links;
    assets.internal_links = internal_links;
    assets.code_blocks = crate::syntax::extract_code_block_langs(&link_clean);
    assets.pdfa3 = kit.pdfa3;
    assets.attachments = kit.attachments.clone();
    assets.encrypt = kit.encrypt.clone();
    assets.sign = kit.sign.clone();
    let doc = parser::parse_document(rich_rdoc.as_bytes());
    if !doc.meta.title.is_empty() {
        assets.doc_title = Some(String::from_utf8_lossy(doc.text.slice(doc.meta.title)).into_owned());
    }
    let doc_wm = if !doc.meta.watermark.is_empty() {
        Some(String::from_utf8_lossy(doc.text.slice(doc.meta.watermark)).into_owned())
    } else {
        None
    };
    let dl = layout::layout_document(&doc);
    assets.outlines = crate::doc_features::resolve_heading_positions(&link_clean, &dl);
    let pdf_bytes = emit_rich_pdf(&dl, &assets, doc_wm.as_deref());
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (pdf_bytes, ms)
}

pub fn render_pdf_via_rattle_elf(elf: &PathBuf, rdoc: &str, kit: &BrandKit) -> Result<(Vec<u8>, f64), String> {
    let branded = apply_brand_kit(rdoc, kit);
    let (clean_rdoc, _links) = preprocess_markdown_links(&branded);
    let t0 = Instant::now();
    let mut child = Command::new(elf)
        .args(["--pdf", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn Rattle ELF: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(clean_rdoc.as_bytes());
    }
    let output = child.wait_with_output().map_err(|e| format!("Rattle ELF wait failed: {}", e))?;
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }
    Ok((output.stdout, ms))
}

pub fn render_pngs_compressed(rdoc: &str, kit: &BrandKit) -> (Vec<(String, Vec<u8>)>, f64) {
    let t0 = Instant::now();
    let branded = apply_brand_kit(rdoc, kit);
    let (link_clean, _links) = preprocess_markdown_links(&branded);
    let (rich_rdoc, assets) = extract_rich_content_at_frame(
        &link_clean,
        kit.base_dir.as_deref(),
        kit.font_path.as_deref(),
        kit.watermark.as_deref(),
        kit.logo_base64.as_deref(),
        kit.frame_ms,
    );
    let doc = parser::parse_document(rich_rdoc.as_bytes());
    let dl = layout::layout_document(&doc);

    let mut slides = Vec::with_capacity(dl.pages.len().max(1));
    if dl.pages.is_empty() {
        let blank = png::canvas::Canvas::new(893, 1263, Rgb::WHITE);
        let bytes = encode_png_compressed(blank.w, blank.h, &blank.pixels);
        slides.push(("slide_01.png".to_string(), bytes));
    } else {
        for (idx, page) in dl.pages.iter().enumerate() {
            let (w, h) = png::default_pixel_dims(page);
            let mut canvas = png::canvas::Canvas::new(w, h, page.bg);
            render_scene_hd_rich(&mut canvas, page, &dl.text, &assets);
            let bytes = encode_png_compressed(canvas.w, canvas.h, &canvas.pixels);
            slides.push((format!("slide_{:02}.png", idx + 1), bytes));
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (slides, ms)
}

/// A single rasterized page in premultiplied-safe opaque RGBA8 ready for GPU upload (`rune::Pixels`).
#[derive(Clone)]
pub struct RenderedPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Rasterize every page directly into RGBA8 buffers with Retina Inter 4.1 typography (zero PNG/base64 roundtrip).
pub fn render_pages_rgba(rdoc: &str, kit: &BrandKit) -> (Vec<RenderedPage>, f64) {
    let t0 = Instant::now();
    let fn_clean = crate::markdown::preprocess_footnotes(rdoc);
    let math_clean = crate::markdown::preprocess_math_blocks(&fn_clean);
    let branded = apply_brand_kit(&math_clean, kit);

    let final_source = if crate::doc_features::has_toc_directive(&branded) {
        let (pass1_src, _) = crate::doc_features::expand_toc_directive(&branded, None);
        let (p1_links, _) = preprocess_markdown_links(&pass1_src);
        let (p1_rich, _) = extract_rich_content_at_frame(
            &p1_links,
            kit.base_dir.as_deref(),
            kit.font_path.as_deref(),
            kit.watermark.as_deref(),
            kit.logo_base64.as_deref(),
            kit.frame_ms,
        );
        let p1_doc = parser::parse_document(p1_rich.as_bytes());
        let p1_dl = layout::layout_document(&p1_doc);
        let p1_headings = crate::doc_features::resolve_heading_positions(&pass1_src, &p1_dl);
        crate::doc_features::expand_toc_directive(&branded, Some(&p1_headings)).0
    } else {
        branded
    };

    let (link_clean, _links) = preprocess_markdown_links(&final_source);
    let (rich_rdoc, mut assets) = extract_rich_content_at_frame(
        &link_clean,
        kit.base_dir.as_deref(),
        kit.font_path.as_deref(),
        kit.watermark.as_deref(),
        kit.logo_base64.as_deref(),
        kit.frame_ms,
    );
    assets.code_blocks = crate::syntax::extract_code_block_langs(&link_clean);
    let doc = parser::parse_document(rich_rdoc.as_bytes());
    let dl = layout::layout_document(&doc);

    let mut pages = Vec::with_capacity(dl.pages.len().max(1));
    if dl.pages.is_empty() {
        let blank = png::canvas::Canvas::new(893, 1263, Rgb::WHITE);
        let mut rgba = Vec::with_capacity((blank.w as usize) * (blank.h as usize) * 4);
        for rgb in blank.pixels.chunks_exact(3) {
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        pages.push(RenderedPage { width: blank.w, height: blank.h, rgba });
    } else {
        for page in &dl.pages {
            let (w, h) = png::default_pixel_dims(page);
            let mut canvas = png::canvas::Canvas::new(w, h, page.bg);
            render_scene_hd_rich(&mut canvas, page, &dl.text, &assets);
            let mut rgba = Vec::with_capacity((canvas.w as usize) * (canvas.h as usize) * 4);
            for rgb in canvas.pixels.chunks_exact(3) {
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            pages.push(RenderedPage { width: canvas.w, height: canvas.h, rgba });
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (pages, ms)
}

pub fn run_server(cfg: ServerConfig) -> Result<(), String> {
    let bind_addr = format!("{}:{}", cfg.host, cfg.port);
    let listener = TcpListener::bind(&bind_addr).map_err(|e| format!("Bind {} failed: {}", bind_addr, e))?;
    let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(cfg.port);

    if let Some(ref pf) = cfg.port_file {
        let _ = std::fs::write(pf, local_port.to_string());
    }

    let api_keys: Vec<String> = std::env::var("RATTLEDOC_API_KEYS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let rate_limit: usize = std::env::var("RATTLEDOC_RATE_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(180);

    let wake_ip = match listener.local_addr().map(|a| a.ip()) {
        Ok(std::net::IpAddr::V4(v4)) if v4.is_unspecified() => std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        Ok(std::net::IpAddr::V6(v6)) if v6.is_unspecified() => std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
        Ok(ip) => ip,
        Err(_) => std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
    };
    let listen_addr = std::net::SocketAddr::new(wake_ip, local_port);

    let state = Arc::new(AppState {
        api_keys,
        rate_limit,
        rates: Mutex::new(HashMap::new()),
        rattle_elf: find_rattle_elf(),
        allow_quit: cfg.allow_quit,
        quit_flag: AtomicBool::new(false),
        listen_addr,
        started_at: Instant::now(),
    });

    let url = format!("http://{}:{}", cfg.host, local_port);
    println!("RattleDoc Studio & API listening on {}", url);
    if !state.api_keys.is_empty() {
        println!("API auth enabled ({} key(s) configured)", state.api_keys.len());
    }

    if cfg.open_browser {
        open_url_os(&url);
    }

    // Blocking accept() — zero polling sleep, sub-millisecond dispatch latency!
    loop {
        if state.quit_flag.load(Ordering::Acquire) {
            break;
        }
        match listener.accept() {
            Ok((stream, addr)) => {
                if state.quit_flag.load(Ordering::Acquire) {
                    break;
                }
                let st = Arc::clone(&state);
                let ip = addr.ip().to_string();
                thread::spawn(move || {
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                    handle_conn(stream, &ip, &st);
                });
            }
            Err(_) => {
                if state.quit_flag.load(Ordering::Acquire) {
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
    Ok(())
}

fn open_url_os(url: &str) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(url).spawn();
}

thread_local! {
    static CONN_KEEP_ALIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn handle_conn(mut stream: TcpStream, ip: &str, state: &AppState) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    for _req_idx in 0..1000usize {
        if !handle_one_request(&mut reader, &mut stream, ip, state) {
            break;
        }
        if state.quit_flag.load(Ordering::Acquire) {
            break;
        }
    }
}

fn handle_one_request(
    reader: &mut BufReader<TcpStream>,
    stream: &mut TcpStream,
    ip: &str,
    state: &AppState,
) -> bool {
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
        return false;
    }
    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        return false;
    }
    let method = parts[0];
    let full_target = parts[1];
    let http_ver = parts.get(2).copied().unwrap_or("HTTP/1.1");
    let (path, query) = match full_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (full_target, ""),
    };

    let mut headers: HashMap<String, String> = HashMap::new();
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let conn_hdr = headers
        .get("connection")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let keep_alive = if conn_hdr.contains("close") {
        false
    } else if conn_hdr.contains("keep-alive") {
        true
    } else {
        http_ver.ends_with("1.1")
    };
    CONN_KEEP_ALIVE.with(|c| c.set(keep_alive));

    if method == "OPTIONS" {
        send_response(stream, 204, "No Content", "text/plain", &[], &[]);
        return keep_alive;
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_len > MAX_BODY_BYTES {
        CONN_KEEP_ALIVE.with(|c| c.set(false));
        send_json(stream, 413, r#"{"error":"Payload too large (max 16 MB)"}"#);
        return false;
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body).is_err() {
        return false;
    }
    dispatch_request(stream, method, path, query, &headers, &body, ip, state);
    keep_alive
}

fn dispatch_request(
    mut stream: &mut TcpStream,
    method: &str,
    path: &str,
    query: &str,
    headers: &HashMap<String, String>,
    body: &[u8],
    ip: &str,
    state: &AppState,
) {

    // Static embedded Studio UI & icons
    if method == "GET" {
        match path {
            "/" | "/index.html" => {
                send_response(&mut stream, 200, "OK", "text/html; charset=utf-8", STUDIO_HTML.as_bytes(), &[]);
                return;
            }
            "/icon.png" => {
                send_response(&mut stream, 200, "OK", "image/png", ICON_256, &[]);
                return;
            }
            "/favicon.png" => {
                send_response(&mut stream, 200, "OK", "image/png", ICON_64, &[]);
                return;
            }
            "/inter.woff2" => {
                send_response(&mut stream, 200, "OK", "font/woff2", INTER_WOFF2, &[]);
                return;
            }
            "/api/health" | "/v1/health" => {
                let up = state.started_at.elapsed().as_secs();
                let elf_avail = state.rattle_elf.is_some();
                let j = format!(
                    r#"{{"ok":true,"version":"2.2.1","uptime_secs":{},"engines":{{"native":true,"rattle_elf":{},"mcp":true,"pptx":true,"invoice_json":true,"statement_json":true,"report_json":true,"batch_invoices":true,"ttf_subsetting":true,"rtl_shaping":true,"gfm_markdown":true,"images":true,"qr_v20":true}},"auth_required":{}}}"#,
                    up, elf_avail, !state.api_keys.is_empty()
                );
                send_json(&mut stream, 200, &j);
                return;
            }
            "/v1/openapi.json" => {
                send_json(&mut stream, 200, OPENAPI_SPEC_JSON);
                return;
            }
            "/api/status" => {
                let elf_avail = state.rattle_elf.is_some();
                let label = if elf_avail {
                    "Native O3 + Verified Rattle ELF"
                } else {
                    "Native O3 Engine (Zero Docker)"
                };
                let j = format!(
                    r#"{{"runtime":{{"mode":"native","ready":true,"rattle_elf":{},"label":"{}","detail":"Single native binary — zero Docker, zero Chromium"}},"allow_quit":{}}}"#,
                    elf_avail, label, state.allow_quit
                );
                send_json(&mut stream, 200, &j);
                return;
            }
            "/api/templates" | "/v1/templates" => {
                let mut items = Vec::new();
                for t in TEMPLATES {
                    items.push(format!(
                        r#"{{"id":"{}","name":"{}","category":"{}","badge":"{}"}}"#,
                        t.id,
                        escape_json(t.name),
                        escape_json(t.category),
                        escape_json(t.badge)
                    ));
                }
                let j = format!(r#"{{"templates":[{}]}}"#, items.join(","));
                send_json(&mut stream, 200, &j);
                return;
            }
            "/api/benchmarks" => {
                send_json(&mut stream, 200, BENCH_JSON);
                return;
            }
            "/api/verification" => {
                let j = format!(r#"{{"markdown":"{}"}}"#, escape_json(VERIF_MD));
                send_json(&mut stream, 200, &j);
                return;
            }
            _ if path.starts_with("/api/templates/") || path.starts_with("/v1/templates/") || path.starts_with("/api/example/") => {
                let id = path.rsplit('/').next().unwrap_or("");
                let mapped = match id {
                    "report" => "board-report",
                    "deck" => "pitch-deck",
                    other => other,
                };
                if let Some(t) = find_template(mapped) {
                    let j = format!(
                        r#"{{"id":"{}","name":"{}","category":"{}","badge":"{}","content":"{}"}}"#,
                        t.id,
                        escape_json(t.name),
                        escape_json(t.category),
                        escape_json(t.badge),
                        escape_json(t.content)
                    );
                    send_json(&mut stream, 200, &j);
                } else {
                    send_json(&mut stream, 404, r#"{"error":"Template not found"}"#);
                }
                return;
            }
            _ => {
                send_json(&mut stream, 404, r#"{"error":"Not found"}"#);
                return;
            }
        }
    }

    if method == "POST" && path == "/api/quit" {
        if state.allow_quit {
            CONN_KEEP_ALIVE.with(|c| c.set(false));
            send_json(&mut stream, 200, r#"{"ok":true}"#);
            state.quit_flag.store(true, Ordering::Release);
            let _ = TcpStream::connect_timeout(&state.listen_addr, Duration::from_millis(50));
        } else {
            send_json(&mut stream, 403, r#"{"error":"Quit disabled in server mode"}"#);
        }
        return;
    }

    // Rate limit & optional API key auth for render endpoints
    if method == "POST" && (path.starts_with("/v1/render/") || path.starts_with("/api/render/")) {
        if path.starts_with("/v1/") && !state.check_auth(headers.get("authorization").map(|s| s.as_str())) {
            send_json(&mut stream, 401, r#"{"error":"Unauthorized — pass Authorization: Bearer <API_KEY>"}"#);
            return;
        }
        if !state.check_rate(ip) {
            send_json(&mut stream, 429, r#"{"error":"Rate limit exceeded — try again shortly"}"#);
            return;
        }

        let body_str = String::from_utf8_lossy(&body);

        // Structured JSON -> deterministic invoice PDF endpoint (zero LLM arithmetic errors)
        if path == "/api/render/invoice" || path == "/v1/render/invoice" {
            let parsed = match parse_json(&body_str) {
                Ok(v) => v,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                    return;
                }
            };
            let computed = match build_invoice_from_json(&parsed) {
                Ok(c) => c,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"{}"}}"#, escape_json(e)));
                    return;
                }
            };
            let mut kit = brand_kit_from_json(&parsed);
            if let Some(ref xml) = computed.facturx_xml {
                kit.pdfa3 = true;
                kit.attachments.push(crate::pdfa_facturx::PdfAttachment {
                    filename: "factur-x.xml".to_string(),
                    mime_type: "text/xml".to_string(),
                    description: "EN 16931 Factur-X / ZUGFeRD Electronic Invoice XML".to_string(),
                    relationship: "Alternative".to_string(),
                    bytes: xml.as_bytes().to_vec(),
                });
            }
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            let total_str = format!("{:.2}", computed.total);
            if query.contains("json=1") {
                let j = format!(
                    r#"{{"ok":true,"elapsed_ms":{:.2},"size_bytes":{},"currency":"{}","subtotal":{:.2},"discount":{:.2},"tax":{:.2},"total":{:.2},"pdf_base64":"{}"}}"#,
                    ms,
                    pdf_bytes.len(),
                    computed.currency_code,
                    computed.subtotal,
                    computed.discount_amount,
                    computed.tax_amount,
                    computed.total,
                    base64_encode(&pdf_bytes)
                );
                send_json(&mut stream, 200, &j);
            } else {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("X-Invoice-Total", total_str.as_str()),
                    ("X-Invoice-Currency", computed.currency_code.as_str()),
                    ("Content-Disposition", "inline; filename=\"invoice.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            }
            return;
        }

        // Structured JSON -> deterministic Account / Billing Statement PDF endpoint
        if path == "/api/render/statement" || path == "/v1/render/statement" {
            let parsed = match parse_json(&body_str) {
                Ok(v) => v,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                    return;
                }
            };
            let computed = match build_statement_from_json(&parsed) {
                Ok(c) => c,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"{}"}}"#, escape_json(e)));
                    return;
                }
            };
            let kit = brand_kit_from_json(&parsed);
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            let close_str = format!("{:.2}", computed.closing_balance);
            if query.contains("json=1") {
                let j = format!(
                    r#"{{"ok":true,"elapsed_ms":{:.2},"size_bytes":{},"currency":"{}","transactions":{},"opening_balance":{:.2},"total_debits":{:.2},"total_credits":{:.2},"closing_balance":{:.2},"pdf_base64":"{}"}}"#,
                    ms,
                    pdf_bytes.len(),
                    computed.currency_code,
                    computed.tx_count,
                    computed.opening_balance,
                    computed.total_debits,
                    computed.total_credits,
                    computed.closing_balance,
                    base64_encode(&pdf_bytes)
                );
                send_json(&mut stream, 200, &j);
            } else {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("X-Closing-Balance", close_str.as_str()),
                    ("X-Statement-Currency", computed.currency_code.as_str()),
                    ("Content-Disposition", "inline; filename=\"statement.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            }
            return;
        }

        // Structured JSON -> Executive Report PDF endpoint
        if path == "/api/render/report" || path == "/v1/render/report" {
            let parsed = match parse_json(&body_str) {
                Ok(v) => v,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                    return;
                }
            };
            let computed = match build_report_from_json(&parsed) {
                Ok(c) => c,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"{}"}}"#, escape_json(e)));
                    return;
                }
            };
            let kit = brand_kit_from_json(&parsed);
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            if query.contains("json=1") {
                let j = format!(
                    r#"{{"ok":true,"elapsed_ms":{:.2},"size_bytes":{},"title":"{}","sections":{},"pdf_base64":"{}"}}"#,
                    ms,
                    pdf_bytes.len(),
                    escape_json(&computed.title),
                    computed.section_count,
                    base64_encode(&pdf_bytes)
                );
                send_json(&mut stream, 200, &j);
            } else {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("Content-Disposition", "inline; filename=\"report.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            }
            return;
        }

        // 80/20 HTML + CSS (+ optional {{mustache}} data JSON) -> Vector PDF endpoint
        if path == "/api/render/html" || path == "/v1/render/html" {
            let trimmed_b = body_str.trim_start();
            let (html_src, kit) = if trimmed_b.starts_with('{') {
                let parsed = match parse_json(&body_str) {
                    Ok(v) => v,
                    Err(e) => {
                        send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                        return;
                    }
                };
                let raw_html = parsed.get("html").and_then(|v| v.as_str()).unwrap_or("");
                if raw_html.trim().is_empty() {
                    send_json(&mut stream, 400, r#"{"error":"Missing 'html' field"}"#);
                    return;
                }
                let rendered_html = if let Some(data) = parsed.get("data") {
                    crate::template_engine::render_template(raw_html, data)
                } else {
                    raw_html.to_string()
                };
                (rendered_html, brand_kit_from_json(&parsed))
            } else {
                (body_str.to_string(), BrandKit::default())
            };
            let rdoc = crate::html_css::html_to_rdoc_at_frame(&html_src, kit.frame_ms);
            let (pdf_bytes, ms) = render_pdf_native(&rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            if query.contains("json=1") {
                let j = format!(
                    r#"{{"ok":true,"elapsed_ms":{:.2},"size_bytes":{},"pdf_base64":"{}"}}"#,
                    ms,
                    pdf_bytes.len(),
                    base64_encode(&pdf_bytes)
                );
                send_json(&mut stream, 200, &j);
            } else {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("Content-Disposition", "inline; filename=\"document.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            }
            return;
        }

        // First-Class GitHub Flavored Markdown -> Vector PDF endpoint (Auto-TOC, Bookmarks, Math, Syntax Code, Footnotes)
        if path == "/api/render/markdown" || path == "/v1/render/markdown" {
            let trimmed_b = body_str.trim_start();
            let (md_src, force_toc, kit) = if trimmed_b.starts_with('{') {
                let parsed = match parse_json(&body_str) {
                    Ok(v) => v,
                    Err(e) => {
                        send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                        return;
                    }
                };
                let raw_md = parsed
                    .get("markdown")
                    .or_else(|| parsed.get("md"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if raw_md.trim().is_empty() {
                    send_json(&mut stream, 400, r#"{"error":"Missing 'markdown' field"}"#);
                    return;
                }
                let rendered_md = if let Some(data) = parsed.get("data") {
                    crate::template_engine::render_template(raw_md, data)
                } else {
                    raw_md.to_string()
                };
                let toc = parsed.get("toc").and_then(|v| v.as_bool()).unwrap_or(false);
                (rendered_md, toc, brand_kit_from_json(&parsed))
            } else {
                (body_str.to_string(), false, BrandKit::default())
            };
            let rdoc = crate::markdown::markdown_to_rdoc(&md_src, force_toc);
            let (pdf_bytes, ms) = render_pdf_native(&rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            if query.contains("json=1") {
                let j = format!(
                    r#"{{"ok":true,"elapsed_ms":{:.2},"size_bytes":{},"pdf_base64":"{}"}}"#,
                    ms,
                    pdf_bytes.len(),
                    base64_encode(&pdf_bytes)
                );
                send_json(&mut stream, 200, &j);
            } else {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("Content-Disposition", "inline; filename=\"document.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            }
            return;
        }

        // Pure-Rust ISO 32000-1 PDF Packet Merger (`POST /v1/merge` with {"pdfs_base64": [...]})
        if path == "/api/merge" || path == "/v1/merge" {
            let t0 = Instant::now();
            let parsed = match parse_json(&body_str) {
                Ok(v) => v,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                    return;
                }
            };
            let Some(arr) = parsed.get("pdfs_base64").and_then(|v| v.as_array()) else {
                send_json(&mut stream, 400, r#"{"error":"Missing 'pdfs_base64' array"}"#);
                return;
            };
            let mut decoded: Vec<Vec<u8>> = Vec::with_capacity(arr.len());
            for (idx, item) in arr.iter().enumerate() {
                let Some(b64) = item.as_str() else {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"pdfs_base64[{idx}] must be string"}}"#));
                    return;
                };
                match crate::media::base64_decode(b64) {
                    Some(raw) => decoded.push(raw),
                    None => {
                        send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid base64 at pdfs_base64[{idx}]"}}"#));
                        return;
                    }
                }
            }
            let slices: Vec<&[u8]> = decoded.iter().map(|v| v.as_slice()).collect();
            match crate::pdf_merge::merge_pdfs(&slices) {
                Ok(merged) => {
                    let ms_str = format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0);
                    let extra = [
                        ("X-Render-Time-Ms", ms_str.as_str()),
                        ("Content-Disposition", "inline; filename=\"merged.pdf\""),
                    ];
                    send_response(&mut stream, 200, "OK", "application/pdf", &merged, &extra);
                }
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"{}"}}"#, escape_json(&e)));
                }
            }
            return;
        }

        // Multi-threaded bulk invoice / credit note batch endpoint -> ZIP of PDFs
        if path == "/api/render/batch" || path == "/v1/render/batch" {
            let t0 = Instant::now();
            let parsed = match parse_json(&body_str) {
                Ok(v) => v,
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, escape_json(e)));
                    return;
                }
            };
            let (inv_slice, kit) = match &parsed {
                JsonValue::Array(arr) => (arr.as_slice(), BrandKit::default()),
                JsonValue::Object(_) => {
                    let Some(arr) = parsed.get("invoices").and_then(|x| x.as_array()) else {
                        send_json(&mut stream, 400, r#"{"error":"batch JSON requires 'invoices' array or top-level JSON array"}"#);
                        return;
                    };
                    (arr, brand_kit_from_json(&parsed))
                }
                _ => {
                    send_json(&mut stream, 400, r#"{"error":"batch JSON requires array of invoice objects"}"#);
                    return;
                }
            };
            if inv_slice.is_empty() {
                send_json(&mut stream, 400, r#"{"error":"invoices array cannot be empty"}"#);
                return;
            }
            let count = inv_slice.len();
            let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(count.max(1));
            let next_idx = AtomicUsize::new(0);
            let slots: Vec<Mutex<Option<(String, Vec<u8>)>>> = (0..count).map(|_| Mutex::new(None)).collect();
            let err_msg: Mutex<Option<String>> = Mutex::new(None);
            thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= inv_slice.len() { break; }
                        let inv_json = &inv_slice[idx];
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
                                *slots[idx].lock().unwrap() = Some((fname, pdf));
                            }
                            Err(e) => {
                                let mut em = err_msg.lock().unwrap();
                                if em.is_none() {
                                    *em = Some(format!("invoice #{idx}: {e}"));
                                }
                            }
                        }
                    });
                }
            });
            if let Some(e) = err_msg.into_inner().unwrap() {
                send_json(&mut stream, 400, &format!(r#"{{"error":"{}"}}"#, escape_json(&e)));
                return;
            }
            let rendered: Vec<(String, Vec<u8>)> = slots
                .into_iter()
                .filter_map(|m| m.into_inner().unwrap())
                .collect();
            let entries: Vec<ZipEntry<'_>> = rendered
                .iter()
                .map(|(n, d)| ZipEntry { name: n.as_str(), data: d.as_slice() })
                .collect();
            let zip_bytes = build_zip(&entries);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let rate = if ms > 0.0 { (rendered.len() as f64) * 1000.0 / ms } else { 0.0 };
            let ms_str = format!("{:.2}", ms);
            let cnt_str = rendered.len().to_string();
            let rate_str = format!("{:.1}", rate);
            let extra = [
                ("X-Render-Time-Ms", ms_str.as_str()),
                ("X-Batch-Count", cnt_str.as_str()),
                ("X-Throughput-Pdfs-Per-Sec", rate_str.as_str()),
                ("Content-Disposition", "attachment; filename=\"rattledoc-invoices-batch.zip\""),
            ];
            send_response(&mut stream, 200, "OK", "application/zip", &zip_bytes, &extra);
            return;
        }

        let ctype = headers.get("content-type").map(|s| s.as_str()).unwrap_or("");
        let (rdoc, kit, engine_pref) = if ctype.contains("application/json") || body_str.trim_start().starts_with('{') {
            match parse_flat_object(&body_str) {
                Ok(map) => {
                    let rdoc = if let Some(r) = map.get("rdoc").filter(|s| !s.is_empty()) {
                        r.clone()
                    } else if let Some(tid) = map.get("template") {
                        find_template(tid).map(|t| t.content.to_string()).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    let kit = brand_kit_from_map(&map);
                    let eng = map.get("engine").cloned().unwrap_or_else(|| "native".to_string());
                    (rdoc, kit, eng)
                }
                Err(e) => {
                    send_json(&mut stream, 400, &format!(r#"{{"error":"Invalid JSON: {}"}}"#, e));
                    return;
                }
            }
        } else {
            (body_str.into_owned(), BrandKit::default(), "native".to_string())
        };

        let want_raw_pdf = query.contains("raw=1")
            || headers.get("accept").map(|a| a.contains("application/pdf")).unwrap_or(false)
            || path == "/v1/render/pdf";

        if path == "/api/render/pdf" || path == "/v1/render/pdf" {
            let (pdf_bytes, ms, eng_used) = if engine_pref == "rattle-elf" {
                if let Some(ref elf) = state.rattle_elf {
                    match render_pdf_via_rattle_elf(elf, &rdoc, &kit) {
                        Ok((b, t)) => (b, t, "rattle-elf"),
                        Err(e) => {
                            send_json(&mut stream, 502, &format!(r#"{{"error":"{}"}}"#, escape_json(&e)));
                            return;
                        }
                    }
                } else {
                    let (b, t) = render_pdf_native(&rdoc, &kit);
                    (b, t, "native-o3")
                }
            } else {
                let (b, t) = render_pdf_native(&rdoc, &kit);
                (b, t, "native-o3")
            };

            let ms_str = format!("{:.2}", ms);
            if want_raw_pdf && !query.contains("json=1") {
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("X-Engine", eng_used),
                    ("Content-Disposition", "inline; filename=\"document.pdf\""),
                ];
                send_response(&mut stream, 200, "OK", "application/pdf", &pdf_bytes, &extra);
            } else {
                let b64 = base64_encode(&pdf_bytes);
                let j = format!(
                    r#"{{"engine":"{}","elapsed_ms":{:.2},"size_bytes":{},"pdf_base64":"{}"}}"#,
                    eng_used, ms, pdf_bytes.len(), b64
                );
                send_json(&mut stream, 200, &j);
            }
            return;
        }

        if path == "/api/render/pptx" || path == "/v1/render/pptx" {
            let (pptx_bytes, slides, ms) = render_pptx_native(&rdoc, &kit);
            let ms_str = format!("{:.2}", ms);
            let slides_str = slides.to_string();
            let extra = [
                ("X-Render-Time-Ms", ms_str.as_str()),
                ("X-Slide-Count", slides_str.as_str()),
                ("Content-Disposition", "attachment; filename=\"deck.pptx\""),
            ];
            send_response(
                &mut stream,
                200,
                "OK",
                "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                &pptx_bytes,
                &extra,
            );
            return;
        }

        if path == "/api/render/png" || path == "/v1/render/png" {
            let (slides, ms) = render_pngs_compressed(&rdoc, &kit);
            if query.contains("format=zip") {
                let entries: Vec<ZipEntry<'_>> = slides
                    .iter()
                    .map(|(n, d)| ZipEntry { name: n.as_str(), data: d.as_slice() })
                    .collect();
                let zip_bytes = build_zip(&entries);
                let ms_str = format!("{:.2}", ms);
                let extra = [
                    ("X-Render-Time-Ms", ms_str.as_str()),
                    ("Content-Disposition", "attachment; filename=\"rattledoc-slides.zip\""),
                ];
                send_response(&mut stream, 200, "OK", "application/zip", &zip_bytes, &extra);
                return;
            }
            let mut total_bytes = 0usize;
            let mut items = Vec::with_capacity(slides.len());
            for (name, bytes) in &slides {
                total_bytes += bytes.len();
                items.push(format!(
                    r#"{{"name":"{}","size_bytes":{},"data_url":"data:image/png;base64,{}"}}"#,
                    escape_json(name),
                    bytes.len(),
                    base64_encode(bytes)
                ));
            }
            let j = format!(
                r#"{{"engine":"native-o3-deflate","elapsed_ms":{:.2},"total_bytes":{},"slides":[{}]}}"#,
                ms,
                total_bytes,
                items.join(",")
            );
            send_json(&mut stream, 200, &j);
            return;
        }

        if path == "/api/render/zip" || path == "/v1/render/zip" {
            let (pdf_bytes, ms_pdf) = render_pdf_native(&rdoc, &kit);
            let (slides, ms_png) = render_pngs_compressed(&rdoc, &kit);
            let mut entries: Vec<ZipEntry<'_>> = Vec::with_capacity(slides.len() + 1);
            entries.push(ZipEntry { name: "document.pdf", data: &pdf_bytes });
            for (n, d) in &slides {
                entries.push(ZipEntry { name: n.as_str(), data: d.as_slice() });
            }
            let zip_bytes = build_zip(&entries);
            let ms_str = format!("{:.2}", ms_pdf + ms_png);
            let extra = [
                ("X-Render-Time-Ms", ms_str.as_str()),
                ("Content-Disposition", "attachment; filename=\"rattledoc-bundle.zip\""),
            ];
            send_response(&mut stream, 200, "OK", "application/zip", &zip_bytes, &extra);
            return;
        }
    }

    send_json(&mut stream, 404, r#"{"error":"Endpoint not found"}"#);
}

const OPENAPI_SPEC_JSON: &str = r#"{"openapi":"3.1.0","info":{"title":"RattleDoc Document & Slide Engine API","version":"2.2.1","description":"Zero-Chrome Subsetting TrueType Unicode PDF 1.4, Retina PNG, OOXML PPTX, exact i128 GST Invoice/Credit Note, Account Statement, Executive Report, and multi-threaded Bulk Batch engine. Core layout authored in Anthropic Rattle (.rt)."},"paths":{"/v1/health":{"get":{"summary":"Health & capabilities check"}},"/v1/templates":{"get":{"summary":"List all 8 built-in executive templates"}},"/v1/render/pdf":{"post":{"summary":"Render .rdoc or GFM Markdown to subsetted TrueType Unicode PDF 1.4"}},"/v1/render/invoice":{"post":{"summary":"Exact i128 GST (CGST+SGST/IGST) invoice & Credit Note PDF with HSN/SAC, words & UPI QR"}},"/v1/render/statement":{"post":{"summary":"Exact i128 running ledger Account / Billing Statement PDF"}},"/v1/render/report":{"post":{"summary":"Structured JSON Executive Report PDF (KPIs, tables, bar/hbar/line/pie charts, timelines, signatures)"}},"/v1/render/batch":{"post":{"summary":"Multi-threaded bulk invoice/credit-note batch generator returning a ZIP of PDFs"}},"/v1/render/pptx":{"post":{"summary":"Render .rdoc slide deck to PowerPoint/Google Slides .pptx"}},"/v1/render/png":{"post":{"summary":"Render Retina Inter 4.1 PNG slides (JSON data URLs or ?format=zip)"}},"/v1/render/zip":{"post":{"summary":"Render PDF + PNG slide deck bundle (.zip)"}}}}"#;

fn send_json(stream: &mut TcpStream, status: u16, json: &str) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        502 => "Bad Gateway",
        _ => "Error",
    };
    send_response(stream, status, reason, "application/json; charset=utf-8", json.as_bytes(), &[]);
}

fn send_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    extra_headers: &[(&str, &str)],
) {
    let keep_alive = CONN_KEEP_ALIVE.with(|c| c.get());
    let conn_line = if keep_alive {
        "Connection: keep-alive\r\nKeep-Alive: timeout=15, max=1000\r\n"
    } else {
        "Connection: close\r\n"
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization, Accept\r\nCache-Control: no-store\r\n{}",
        status, reason, content_type, body.len(), conn_line
    );
    for (k, v) in extra_headers {
        head.push_str(k);
        head.push_str(": ");
        head.push_str(v);
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}
