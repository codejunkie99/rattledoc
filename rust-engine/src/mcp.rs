//! Zero-dependency Model Context Protocol (MCP) JSON-RPC 2.0 stdio server (`rattledoc mcp`).
//! Compatible with Claude Desktop, Claude Code (`claude mcp add`), Cursor, Windsurf, and Antigravity.

use crate::invoice::{build_invoice_from_json, build_report_from_json, build_statement_from_json};
use crate::json::{escape_json, parse_json, JsonValue};
use crate::media::{base64_encode, BrandKit};
use crate::pptx::render_pptx_native;
use crate::server::{render_pdf_native, render_pngs_compressed};
use crate::templates::{find_template, TEMPLATES};
use crate::zip::{build_zip, ZipEntry};

use std::io::{self, BufRead, Write};
use std::path::Path;
#[cfg(target_os = "macos")]
use std::process::Command;

const SERVER_NAME: &str = "rattledoc";
const SERVER_VERSION: &str = "3.0.0";
const PROTOCOL_VERSION: &str = "2024-11-05";

const TOOLS_SCHEMA_JSON: &str = r#"[
  {
    "name": "list_templates",
    "description": "List all 15 built-in universal RattleDoc templates (including Canvas/Chart.js/3D WebGL dashboard, academic papers, whitepapers, NDAs/contracts, certificates, API docs, newsletters, pitch decks, reports, resumes, proposals, and invoices).",
    "inputSchema": {
      "type": "object",
      "properties": {},
      "additionalProperties": false
    }
  },
  {
    "name": "get_template",
    "description": "Fetch the full .rdoc source of a built-in template by ID so you can customize it and render to PDF, PNG slides, or PPTX.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "template_id": {
          "type": "string",
          "description": "Template ID: canvas-3d-dashboard, academic-paper, whitepaper, contract-nda, certificate, api-docs, newsletter, pitch-deck, board-report, proposal, investor-update, one-pager, tech-spec, resume, or invoice"
        }
      },
      "required": ["template_id"]
    }
  },
  {
    "name": "render_pdf",
    "description": "Render .rdoc markup into a crisp TrueType Unicode PDF 1.4 with native HTML5 <canvas> 2D JS, Chart.js, :::3d WebGL shaded surfaces, CSS @keyframes --frame timestamp capture, custom .ttf web/non-Latin fonts, inline PNG/JPEG/SVG, vector QR codes, and watermarks in milliseconds with zero Chrome.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "rdoc": { "type": "string", "description": "Full .rdoc markup source (supports :::canvas, :::chartjs, :::3d/:::webgl, :::svg, :::math, :::chart, :::kpi, :::table)" },
        "template": { "type": "string", "description": "Optional built-in template ID if rdoc is omitted" },
        "output_path": { "type": "string", "description": "File path to write the generated .pdf (recommended)" },
        "theme": { "type": "string", "description": "Optional theme override: slate, ocean, forest, warm, dark" },
        "page": { "type": "string", "description": "Optional page preset: a4, a4-landscape, letter, letter-landscape, 16x9, square" },
        "primary": { "type": "string", "description": "Optional hex primary color e.g. #0F172A" },
        "accent": { "type": "string", "description": "Optional hex accent color e.g. #2563EB" },
        "bg": { "type": "string", "description": "Optional hex background color e.g. #FFFFFF" },
        "surface": { "type": "string", "description": "Optional hex card surface color e.g. #F4F6F9" },
        "text": { "type": "string", "description": "Optional hex body text color e.g. #1E293B" },
        "font_path": { "type": "string", "description": "Optional path to a custom .ttf font (Google Fonts, Noto Sans Devanagari/Hindi, CJK, FreeSans)" },
        "watermark": { "type": "string", "description": "Optional diagonal page watermark e.g. PAID, DRAFT, CONFIDENTIAL" },
        "logo_base64": { "type": "string", "description": "Optional base64 PNG/JPEG logo for Page 1" },
        "base_dir": { "type": "string", "description": "Optional directory to resolve relative image paths in :::image or ![alt](path)" },
        "footer": { "type": "string", "description": "Optional page footer template" },
        "frame_ms": { "type": "number", "description": "Optional timestamp in milliseconds for deterministic HTML5 <canvas>, :::3d rotation, and CSS @keyframes frame capture" },
        "frame": { "type": "number", "description": "Alias for frame_ms (milliseconds)" },
        "preview": { "type": "boolean", "description": "If true, also return a rendered PNG image of Page 1 inline for visual verification" },
        "open_app": { "type": "boolean", "description": "If true on macOS, also open the generated PDF" }
      }
    }
  },
  {
    "name": "render_slides",
    "description": "Render a .rdoc slide deck (with native HTML5 <canvas>, Chart.js, :::3d WebGL surfaces & --frame timestamp capture) into Retina Inter 4.1 PNG images, a .zip bundle, or a native PowerPoint/Google Slides .pptx file.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "rdoc": { "type": "string", "description": "Full .rdoc markup source" },
        "template": { "type": "string", "description": "Optional built-in template ID if rdoc is omitted" },
        "format": { "type": "string", "enum": ["pptx", "png", "zip"], "description": "Output format: pptx, png (directory), or zip (PDF+PNG bundle)" },
        "output_path": { "type": "string", "description": "Target file path (.pptx or .zip) or directory path (for png)" },
        "theme": { "type": "string" },
        "page": { "type": "string" },
        "accent": { "type": "string" },
        "watermark": { "type": "string" },
        "base_dir": { "type": "string" },
        "frame_ms": { "type": "number", "description": "Optional timestamp in milliseconds for deterministic HTML5 <canvas>, :::3d rotation, and animation frame capture" },
        "frame": { "type": "number", "description": "Alias for frame_ms (milliseconds)" }
      },
      "required": ["format", "output_path"]
    }
  },
  {
    "name": "render_invoice",
    "description": "Generate a GST/international compliant invoice PDF from structured JSON. Deterministically computes line totals, CGST+SGST or IGST, HSN/SAC, native ₹/€/£/¥, amount in words, and automatic scannable UPI payment QR code.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "invoice_number": { "type": "string", "description": "Invoice number e.g. INV-IND-2026-108" },
        "currency": { "type": "string", "description": "INR, USD, EUR, GBP, or JPY" },
        "issued": { "type": "string", "description": "Issue date e.g. 2026-12-20" },
        "due": { "type": "string", "description": "Due date e.g. 2027-01-19" },
        "terms": { "type": "string", "description": "Payment terms e.g. Net 30" },
        "from": { "type": "string", "description": "Sender details separated by semicolons" },
        "to": { "type": "string", "description": "Client billing details separated by semicolons" },
        "gstin": { "type": "string", "description": "Optional supplier Indian GSTIN or Tax ID" },
        "buyer_gstin": { "type": "string", "description": "Optional buyer Indian GSTIN" },
        "place_of_supply": { "type": "string", "description": "Optional place of supply e.g. Karnataka (29)" },
        "gst_mode": { "type": "string", "description": "Optional: intra (splits CGST+SGST) or inter (IGST)" },
        "upi_id": { "type": "string", "description": "Optional UPI ID — automatically embeds a scannable vector UPI payment QR code" },
        "bank_details": { "type": "string", "description": "Optional bank/IFSC details" },
        "signatory": { "type": "string", "description": "Optional authorized signatory name" },
        "watermark": { "type": "string", "description": "Optional diagonal watermark e.g. PAID or DRAFT" },
        "font_path": { "type": "string", "description": "Optional custom .ttf font path" },
        "logo_base64": { "type": "string", "description": "Optional base64 PNG/JPEG logo" },
        "tax_pct": { "type": "number", "description": "Tax/GST percentage e.g. 18 for 18% GST" },
        "tax_label": { "type": "string", "description": "Custom tax label e.g. GST, VAT, Sales Tax" },
        "discount_pct": { "type": "number", "description": "Optional discount percentage" },
        "notes": { "type": "string", "description": "Optional payment notes" },
        "items": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "description": { "type": "string" },
              "hsn": { "type": "string" },
              "qty": { "type": "number" },
              "unit_price": { "type": "number" }
            },
            "required": ["description", "qty", "unit_price"]
          }
        },
        "output_path": { "type": "string", "description": "File path to write the generated invoice .pdf" },
        "save_rdoc_path": { "type": "string", "description": "Optional file path to also save editable .rdoc source" },
        "preview": { "type": "boolean", "description": "If true, also return a rendered PNG image of Page 1 inline" }
      },
      "required": ["items"]
    }
  },
  {
    "name": "render_statement",
    "description": "Generate a deterministic Account / Billing Statement PDF from structured JSON with exact opening balance, running ledger balances, total debits/credits, and closing balance.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "title": { "type": "string" },
        "issuer": { "type": "string" },
        "account_name": { "type": "string" },
        "account_number": { "type": "string" },
        "period": { "type": "string" },
        "currency": { "type": "string" },
        "opening_balance": { "type": "number" },
        "watermark": { "type": "string" },
        "font_path": { "type": "string" },
        "transactions": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "date": { "type": "string" },
              "description": { "type": "string" },
              "reference": { "type": "string" },
              "debit": { "type": "number" },
              "credit": { "type": "number" }
            }
          }
        },
        "output_path": { "type": "string" },
        "save_rdoc_path": { "type": "string" },
        "preview": { "type": "boolean", "description": "If true, also return a rendered PNG image of Page 1 inline" }
      },
      "required": ["transactions"]
    }
  },
  {
    "name": "render_report",
    "description": "Generate a polished executive/operational PDF report directly from structured JSON (title, KPIs, sections with body, bullets, GFM task lists, tables, bar/hbar/line/pie charts, progress bars, timelines, callouts, images, QR codes, and signatures) — zero custom markup needed.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "title": { "type": "string", "description": "Report title" },
        "subtitle": { "type": "string" },
        "badge": { "type": "string", "description": "Optional uppercase badge pill e.g. BOARD PACK or Q4 REVIEW" },
        "author": { "type": "string" },
        "date": { "type": "string" },
        "theme": { "type": "string", "description": "slate, ocean, forest, warm, or dark" },
        "page": { "type": "string", "description": "a4, a4-landscape, letter, letter-landscape, 16x9, square" },
        "watermark": { "type": "string" },
        "font_path": { "type": "string" },
        "kpis": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "label": { "type": "string" },
              "value": { "type": "string" },
              "delta": { "type": "string" },
              "tone": { "type": "string", "enum": ["up", "down", "neutral"] }
            }
          }
        },
        "sections": {
          "type": "array",
          "description": "Ordered report sections with heading, body, bullets, tasks, table, chart (bar/hbar/line/pie), progress, timeline, callout, image, or qr",
          "items": { "type": "object" }
        },
        "signatories": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "name": { "type": "string" },
              "role": { "type": "string" },
              "date": { "type": "string" }
            }
          }
        },
        "output_path": { "type": "string" },
        "save_rdoc_path": { "type": "string" },
        "preview": { "type": "boolean", "description": "If true, also return a rendered PNG image of Page 1 inline" }
      },
      "required": ["title"]
    }
  },
  {
    "name": "open_in_studio",
    "description": "Save a .rdoc document to disk and open it in the native RattleDoc desktop studio app for human visual polish.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "rdoc": { "type": "string", "description": "Full .rdoc markup source" },
        "file_path": { "type": "string", "description": "Path to save the .rdoc file" }
      },
      "required": ["rdoc", "file_path"]
    }
  },
  {
    "name": "render_html",
    "description": "Compile an HTML5+CSS document with native HTML5 <canvas> 2D JS, Chart.js, :::3d WebGL surfaces, CSS @keyframes evaluated at frame_ms (--frame), {{mustache}} data JSON, @page headers/footers, flex/grid columns, repeating-header tables, inline vector <svg>, and HarfBuzz OpenType shaping directly to a compact PDF in ~3 ms with zero Chrome.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "html": { "type": "string", "description": "HTML+CSS document or fragment (supports <canvas> 2D JS, Chart.js, data-mode=\"3d\" WebGL, CSS @keyframes, {{var}}, {{#each}}, {{#if}}, @page, display:flex/grid, tables, inline <svg>, <img>)." },
        "data": { "type": "object", "description": "Optional JSON context for {{mustache}} template interpolation." },
        "output_path": { "type": "string", "description": "Optional path to write the PDF; omit to return pdf_base64." },
        "font": { "type": "string", "description": "Optional font path or comma-separated fallback chain (.ttf, .ttc, .otf)." },
        "watermark": { "type": "string", "description": "Optional diagonal translucent watermark text." },
        "password": { "type": "string", "description": "Optional AES-128 user password to encrypt the PDF." },
        "base_dir": { "type": "string", "description": "Optional base directory for resolving relative <img> paths." },
        "frame_ms": { "type": "number", "description": "Optional animation timestamp in milliseconds for deterministic HTML5 <canvas>, 3D rotation, and CSS @keyframes capture." },
        "frame": { "type": "number", "description": "Alias for frame_ms (milliseconds)." },
        "preview": { "type": "boolean", "description": "If true, also return page 1 as an inline PNG image." }
      },
      "required": ["html"]
    }
  },
  {
    "name": "render_markdown",
    "description": "Render any GitHub Flavored Markdown document into a publication-grade PDF with automatic PDF /Outlines sidebar bookmarks, clickable 2-pass Table of Contents, native 2D vector LaTeX math ($$...$$ and $...$), HTML5 <canvas>/Chart.js/:::3d blocks, multi-language syntax-highlighted code blocks, GitHub Alerts, and footnotes.",
    "inputSchema": {
      "type": "object",
      "properties": {
        "markdown": { "type": "string", "description": "Full GitHub Flavored Markdown source (supports YAML frontmatter, [TOC], $$math$$, ```lang code, > [!NOTE] alerts, [^1] footnotes, tables, and task lists)." },
        "toc": { "type": "boolean", "description": "If true, auto-insert a clickable 2-pass Table of Contents at the top of the document." },
        "data": { "type": "object", "description": "Optional JSON context for {{mustache}} template interpolation." },
        "theme": { "type": "string", "description": "Optional theme: slate, ocean, forest, warm, or dark." },
        "page": { "type": "string", "description": "Optional page preset: a4, a4-landscape, letter, letter-landscape, 16x9, square." },
        "font": { "type": "string", "description": "Optional font path or comma-separated fallback chain (.ttf, .ttc, .otf)." },
        "watermark": { "type": "string", "description": "Optional diagonal translucent watermark text." },
        "password": { "type": "string", "description": "Optional AES-128 user password to encrypt the PDF." },
        "frame_ms": { "type": "number", "description": "Optional timestamp in milliseconds for deterministic <canvas> & :::3d frame capture." },
        "frame": { "type": "number", "description": "Alias for frame_ms (milliseconds)." },
        "output_path": { "type": "string", "description": "Optional path to write the PDF; omit to return pdf_base64." },
        "base_dir": { "type": "string", "description": "Optional base directory for resolving relative image paths." },
        "preview": { "type": "boolean", "description": "If true, also return page 1 as an inline PNG image." }
      },
      "required": ["markdown"]
    }
  }
]"#;

fn extract_brand_kit(args: &JsonValue) -> BrandKit {
    let get_s = |k: &str| args.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from);
    let base_dir = get_s("base_dir")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            get_s("output_path").and_then(|p| {
                Path::new(&p)
                    .parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .map(|d| d.to_path_buf())
            })
        });
    let pdfa3 = args.get("pdfa3").and_then(|v| v.as_bool()).unwrap_or(false)
        || args.get("facturx").and_then(|v| v.as_bool()).unwrap_or(false);
    let encrypt = get_s("password").map(|pw| {
        let owner = get_s("owner_password");
        crate::pdf_crypto::PdfEncryptOptions::with_passwords(&pw, owner.as_deref())
    });
    let frame_ms = args
        .get("frame_ms")
        .or_else(|| args.get("frame"))
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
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
        base_dir,
        pdfa3,
        encrypt,
        frame_ms,
        ..Default::default()
    }
}

fn resolve_rdoc(args: &JsonValue) -> Result<String, String> {
    if let Some(r) = args.get("rdoc").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        return Ok(r.to_string());
    }
    if let Some(tid) = args.get("template").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
        return find_template(tid)
            .map(|t| t.content.to_string())
            .ok_or_else(|| format!("Unknown template '{tid}'"));
    }
    Err("Provide either 'rdoc' markup or 'template' ID".to_string())
}

fn write_file_creating_dirs(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
        }
    }
    std::fs::write(path, bytes).map_err(|e| format!("Failed to write '{path}': {e}"))
}

fn try_open_path(path: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").args(["-a", "RattleDoc", path]).spawn().or_else(|_| {
            Command::new("open").arg(path).spawn()
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
    }
}

const RDOC_SYNTAX_GUIDE: &str = r#"# RattleDoc v3.0 `.rdoc` & GFM Syntax Reference

## Frontmatter (`---` ... `---`)
- `mode`: `report` | `deck` | `invoice`
- `page`: `a4` | `a4-landscape` | `letter` | `letter-landscape` | `16x9` | `square` (or custom `width:` + `height:` in pt)
- `theme`: `slate` | `ocean` | `forest` | `warm` | `dark`
- Palette hex overrides: `primary`, `accent`, `bg`, `surface`, `text`, `muted`, `border`
- `font`: `/path/to/AnyFont.ttf` (subsetted automatically — Google Fonts, DejaVuSans for Arabic/Hebrew RTL, FreeSans for Devanagari/Hindi, ipag for Japanese CJK)
- `watermark`: auto-fitted diagonal translucent watermark text (`PAID`, `DRAFT`, `CONFIDENTIAL`)
- `title`, `subtitle`, `author`, `date`, `header`, `footer` (supports `{page}` and `{pages}`)

## Standard Markdown (GFM) & Rich Vector Graphics Blocks
- `===` slide / page break, `---` horizontal rule, `# / ## / ###` headings, `[Label](https://...)` clickable links
- Inline: `***bold italic***`, `**bold**`, `*italic*`, `` `code` ``, backslash escapes (`\*`, `\|`, `\\`)
- GFM pipe tables (`| Col1 | Col2 |\n| :--- | ---: |`), `> blockquotes`, and `- [x]` / `- [ ]` vector checkboxes
- `:::canvas` (`width:`, `height:`, `frame:`, `caption:` + HTML5 2D JS using `ctx`, `Math`, `frame`, `time` — zero V8!)
- `:::chartjs` (`width:`, `height:`, `caption:` + Chart.js config for `line`, `area`, `bar`, `doughnut`, `pie`, `radar`, `scatter`, `polarArea`)
- `:::3d` / `:::webgl` (`scene: surface|torus|icosahedron|helix|terrain|sphere`, `palette: cobalt|emerald|inferno|plasma|viridis`, `yaw:`, `pitch:`, `title:`, `caption:`)
- `:::cover` (`badge:`, `title:`, `subtitle:`, `meta:`)
- `:::kpi` (`Label | Value | Delta | up|down|neutral`)
- `:::table` (`align: l,c,r`, pipe-separated header + rows; auto-shrinks wide 6–12+ column tables)
- `:::chart bar|hbar|line|pie` (`title:`, `unit:`, `Label | Value | #HEX`)
- `:::progress` (`title:`, `Label | Value | Max | RightLabelOrHex`)
- `:::timeline` (`title:`, `Date | Milestone | Detail`)
- `:::signature` (`Name | Role | Date` — 1 or 2 lines for single/dual column)
- `:::image` (`src:` PNG/1-16bit/Adam7/RGB/CMYK JPEG or data URI, `width:`, `height:`, `align:`, `caption:`) or `![caption](path)`
- `:::qr` (`data:` up to 666 bytes v1–v20 ECC-M, `size:`, `align:`, `caption:`)
- `:::callout info|warn|success|quote` (`title:` + body)
- `:::columns 2` / `:::columns 3` with `:::col` separator (paginates cleanly across multiple pages!)
- Structured JSON tools (zero custom syntax): `render_invoice` (exact i128 GST & Credit Notes), `render_statement`, and `render_report`
"#;

fn tool_ok(text: &str) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":"{}"}}],"isError":false}}"#,
        escape_json(text)
    )
}

fn tool_ok_with_preview(text: &str, rdoc: &str, kit: &BrandKit, want_preview: bool) -> String {
    if !want_preview {
        return tool_ok(text);
    }
    let (slides, _) = render_pngs_compressed(rdoc, kit);
    if let Some((_, first_png)) = slides.first() {
        format!(
            r#"{{"content":[{{"type":"text","text":"{}"}},{{"type":"image","data":"{}","mimeType":"image/png"}}],"isError":false}}"#,
            escape_json(text),
            base64_encode(first_png)
        )
    } else {
        tool_ok(text)
    }
}

fn tool_err(msg: &str) -> String {
    format!(
        r#"{{"content":[{{"type":"text","text":"{}"}}],"isError":true}}"#,
        escape_json(msg)
    )
}

fn call_tool(name: &str, args: &JsonValue) -> String {
    match name {
        "list_templates" => {
            let mut out = String::from("Available RattleDoc v3.0 Templates:\n");
            for t in TEMPLATES {
                out.push_str(&format!("- {} — {} [{}] ({})\n", t.id, t.name, t.category, t.badge));
            }
            out.push_str("\n");
            out.push_str(RDOC_SYNTAX_GUIDE);
            tool_ok(&out)
        }
        "get_template" => {
            let tid = args.get("template_id").and_then(|v| v.as_str()).unwrap_or("");
            match find_template(tid) {
                Some(t) => tool_ok(t.content),
                None => tool_err(&format!("Template '{tid}' not found")),
            }
        }
        "render_pdf" => {
            let rdoc = match resolve_rdoc(args) {
                Ok(r) => r,
                Err(e) => return tool_err(&e),
            };
            let kit = extract_brand_kit(args);
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&rdoc, &kit);
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                if args.get("open_app").and_then(|v| v.as_bool()).unwrap_or(false) {
                    try_open_path(path);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0","pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            }
        }
        "render_slides" => {
            let rdoc = match resolve_rdoc(args) {
                Ok(r) => r,
                Err(e) => return tool_err(&e),
            };
            let kit = extract_brand_kit(args);
            let fmt = args.get("format").and_then(|v| v.as_str()).unwrap_or("pptx");
            let out_path = args.get("output_path").and_then(|v| v.as_str()).unwrap_or("");
            if out_path.is_empty() {
                return tool_err("output_path is required");
            }
            match fmt {
                "pptx" => {
                    let (bytes, slides, ms) = render_pptx_native(&rdoc, &kit);
                    if let Err(e) = write_file_creating_dirs(out_path, &bytes) {
                        return tool_err(&e);
                    }
                    tool_ok(&format!(
                        r#"{{"ok":true,"format":"pptx","output_path":"{}","slides":{},"size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                        escape_json(out_path),
                        slides,
                        bytes.len(),
                        ms
                    ))
                }
                "zip" => {
                    let (pdf_bytes, _) = render_pdf_native(&rdoc, &kit);
                    let (slides, ms) = render_pngs_compressed(&rdoc, &kit);
                    let mut entries: Vec<ZipEntry<'_>> = Vec::with_capacity(slides.len() + 1);
                    entries.push(ZipEntry { name: "document.pdf", data: &pdf_bytes });
                    for (n, d) in &slides {
                        entries.push(ZipEntry { name: n.as_str(), data: d.as_slice() });
                    }
                    let zip_bytes = build_zip(&entries);
                    if let Err(e) = write_file_creating_dirs(out_path, &zip_bytes) {
                        return tool_err(&e);
                    }
                    tool_ok(&format!(
                        r#"{{"ok":true,"format":"zip","output_path":"{}","slides":{},"size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                        escape_json(out_path),
                        slides.len(),
                        zip_bytes.len(),
                        ms
                    ))
                }
                _ => {
                    if let Err(e) = std::fs::create_dir_all(out_path) {
                        return tool_err(&format!("Failed to create dir '{out_path}': {e}"));
                    }
                    let (slides, ms) = render_pngs_compressed(&rdoc, &kit);
                    let mut total_bytes = 0usize;
                    for (name, bytes) in &slides {
                        total_bytes += bytes.len();
                        let p = Path::new(out_path).join(name);
                        if let Err(e) = std::fs::write(&p, bytes) {
                            return tool_err(&format!("Failed to write '{}': {e}", p.display()));
                        }
                    }
                    tool_ok(&format!(
                        r#"{{"ok":true,"format":"png","output_dir":"{}","slides":{},"total_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                        escape_json(out_path),
                        slides.len(),
                        total_bytes,
                        ms
                    ))
                }
            }
        }
        "render_invoice" => {
            let computed = match build_invoice_from_json(args) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            let mut kit = extract_brand_kit(args);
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
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            if let Some(rdoc_path) = args.get("save_rdoc_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let _ = write_file_creating_dirs(rdoc_path, computed.rdoc.as_bytes());
            }
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"currency":"{}","line_items":{},"subtotal":{:.2},"discount":{:.2},"tax":{:.2},"total":{:.2}}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms,
                    computed.currency_code,
                    computed.line_count,
                    computed.subtotal,
                    computed.discount_amount,
                    computed.tax_amount,
                    computed.total
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"currency":"{}","subtotal":{:.2},"discount":{:.2},"tax":{:.2},"total":{:.2},"pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    computed.currency_code,
                    computed.subtotal,
                    computed.discount_amount,
                    computed.tax_amount,
                    computed.total,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            }
        }
        "render_statement" => {
            let computed = match build_statement_from_json(args) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            let kit = extract_brand_kit(args);
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            if let Some(rdoc_path) = args.get("save_rdoc_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let _ = write_file_creating_dirs(rdoc_path, computed.rdoc.as_bytes());
            }
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"currency":"{}","transactions":{},"opening_balance":{:.2},"total_debits":{:.2},"total_credits":{:.2},"closing_balance":{:.2}}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms,
                    computed.currency_code,
                    computed.tx_count,
                    computed.opening_balance,
                    computed.total_debits,
                    computed.total_credits,
                    computed.closing_balance
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"currency":"{}","closing_balance":{:.2},"pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    computed.currency_code,
                    computed.closing_balance,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            }
        }
        "render_report" => {
            let computed = match build_report_from_json(args) {
                Ok(c) => c,
                Err(e) => return tool_err(e),
            };
            let kit = extract_brand_kit(args);
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&computed.rdoc, &kit);
            if let Some(rdoc_path) = args.get("save_rdoc_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let _ = write_file_creating_dirs(rdoc_path, computed.rdoc.as_bytes());
            }
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"title":"{}","sections":{}}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms,
                    escape_json(&computed.title),
                    computed.section_count
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"title":"{}","sections":{},"pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    escape_json(&computed.title),
                    computed.section_count,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &computed.rdoc, &kit, want_preview)
            }
        }
        "open_in_studio" => {
            let rdoc = args.get("rdoc").and_then(|v| v.as_str()).unwrap_or("");
            let path = args.get("file_path").and_then(|v| v.as_str()).unwrap_or("");
            if rdoc.is_empty() || path.is_empty() {
                return tool_err("Both 'rdoc' and 'file_path' are required");
            }
            if let Err(e) = write_file_creating_dirs(path, rdoc.as_bytes()) {
                return tool_err(&e);
            }
            // Mirror to Live Studio Sync path so any running RattleDoc Studio window updates live
            if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
                let sync_path = std::path::PathBuf::from(home)
                    .join(".rattledoc")
                    .join("live-studio.rdoc");
                if let Some(parent) = sync_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&sync_path, rdoc.as_bytes());
            }
            try_open_path(path);
            tool_ok(&format!(
                r#"{{"ok":true,"file_path":"{}","opened":true,"live_studio_synced":true}}"#,
                escape_json(path)
            ))
        }
        "render_html" => {
            let raw_html = args.get("html").and_then(|v| v.as_str()).unwrap_or("");
            if raw_html.trim().is_empty() {
                return tool_err("Missing required 'html' string");
            }
            let html = if let Some(data) = args.get("data") {
                crate::template_engine::render_template(raw_html, data)
            } else {
                raw_html.to_string()
            };
            let kit = extract_brand_kit(args);
            let rdoc = crate::html_css::html_to_rdoc_at_frame(&html, kit.frame_ms);
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&rdoc, &kit);
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0","pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            }
        }
        "render_markdown" => {
            let raw_md = args.get("markdown").and_then(|v| v.as_str()).unwrap_or("");
            if raw_md.trim().is_empty() {
                return tool_err("Missing required 'markdown' string");
            }
            let md = if let Some(data) = args.get("data") {
                crate::template_engine::render_template(raw_md, data)
            } else {
                raw_md.to_string()
            };
            let force_toc = args.get("toc").and_then(|v| v.as_bool()).unwrap_or(false);
            let rdoc = crate::markdown::markdown_to_rdoc(&md, force_toc);
            let kit = extract_brand_kit(args);
            let want_preview = args.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
            let (pdf_bytes, ms) = render_pdf_native(&rdoc, &kit);
            if let Some(path) = args.get("output_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                if let Err(e) = write_file_creating_dirs(path, &pdf_bytes) {
                    return tool_err(&e);
                }
                let meta = format!(
                    r#"{{"ok":true,"output_path":"{}","size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0"}}"#,
                    escape_json(path),
                    pdf_bytes.len(),
                    ms
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            } else {
                let meta = format!(
                    r#"{{"ok":true,"size_bytes":{},"elapsed_ms":{:.2},"engine":"rattledoc-3.0","pdf_base64":"{}"}}"#,
                    pdf_bytes.len(),
                    ms,
                    base64_encode(&pdf_bytes)
                );
                tool_ok_with_preview(&meta, &rdoc, &kit, want_preview)
            }
        }
        other => tool_err(&format!("Unknown MCP tool '{other}'")),
    }
}

fn resources_list_json() -> String {
    let mut items = Vec::with_capacity(TEMPLATES.len() + 1);
    items.push(r#"{"uri":"rattledoc://syntax","name":"RattleDoc v3.0 Syntax Reference","description":"Complete .rdoc + GFM markup, HTML5 <canvas>, Chart.js, :::3d WebGL surfaces, bar/hbar/line/pie charts, subsetted TrueType fonts, RTL/CJK, images, QR v1-v20, and structured JSON report/invoice reference","mimeType":"text/markdown"}"#.to_string());
    for t in TEMPLATES {
        items.push(format!(
            r#"{{"uri":"rattledoc://templates/{}","name":"{}","description":"{} ({})","mimeType":"text/plain"}}"#,
            t.id,
            escape_json(t.name),
            escape_json(t.category),
            escape_json(t.badge)
        ));
    }
    format!(r#"{{"resources":[{}]}}"#, items.join(","))
}

fn read_resource_json(uri: &str) -> Result<String, String> {
    if uri == "rattledoc://syntax" {
        return Ok(format!(
            r#"{{"contents":[{{"uri":"rattledoc://syntax","mimeType":"text/markdown","text":"{}"}}]}}"#,
            escape_json(RDOC_SYNTAX_GUIDE)
        ));
    }
    if let Some(tid) = uri.strip_prefix("rattledoc://templates/") {
        if let Some(t) = find_template(tid) {
            return Ok(format!(
                r#"{{"contents":[{{"uri":"{}","mimeType":"text/plain","text":"{}"}}]}}"#,
                escape_json(uri),
                escape_json(t.content)
            ));
        }
    }
    Err(format!("Resource not found: {uri}"))
}

/// Handle a single JSON-RPC 2.0 MCP message line. Returns `Some(json_response)` or `None` for notifications.
pub fn handle_mcp_message(line: &str) -> Option<String> {
    let req = match parse_json(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(format!(
                r#"{{"jsonrpc":"2.0","id":null,"error":{{"code":-32700,"message":"Parse error: {}"}}}}"#,
                escape_json(e)
            ));
        }
    };

    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = req.get("id");

    // Notifications (no id) require no response
    let id_json = match id {
        Some(v) => v.to_json_string(),
        None => return None,
    };

    match method {
        "initialize" => {
            let client_ver = req
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|v| v.as_str())
                .unwrap_or(PROTOCOL_VERSION);
            let proto = match client_ver {
                "2025-03-26" | "2025-06-18" | "2024-11-05" => client_ver,
                _ => PROTOCOL_VERSION,
            };
            Some(format!(
                r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"protocolVersion":"{proto}","capabilities":{{"tools":{{"listChanged":false}},"resources":{{"subscribe":false,"listChanged":false}}}},"serverInfo":{{"name":"{SERVER_NAME}","version":"{SERVER_VERSION}"}}}}}}"#
            ))
        }
        "ping" => Some(format!(r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{}}}}"#)),
        "tools/list" => {
            let compact_tools = parse_json(TOOLS_SCHEMA_JSON)
                .map(|v| v.to_json_string())
                .unwrap_or_else(|_| "[]".to_string());
            Some(format!(
                r#"{{"jsonrpc":"2.0","id":{id_json},"result":{{"tools":{compact_tools}}}}}"#
            ))
        }
        "tools/call" => {
            let params = req.get("params");
            let tool_name = params
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let empty_obj = JsonValue::Object(Vec::new());
            let args = params.and_then(|p| p.get("arguments")).unwrap_or(&empty_obj);
            let res = call_tool(tool_name, args);
            Some(format!(r#"{{"jsonrpc":"2.0","id":{id_json},"result":{res}}}"#))
        }
        "resources/list" => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"result":{}}}"#,
            resources_list_json()
        )),
        "resources/read" => {
            let uri = req
                .get("params")
                .and_then(|p| p.get("uri"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match read_resource_json(uri) {
                Ok(r) => Some(format!(r#"{{"jsonrpc":"2.0","id":{id_json},"result":{r}}}"#)),
                Err(e) => Some(format!(
                    r#"{{"jsonrpc":"2.0","id":{id_json},"error":{{"code":-32602,"message":"{}"}}}}"#,
                    escape_json(&e)
                )),
            }
        }
        _ => Some(format!(
            r#"{{"jsonrpc":"2.0","id":{id_json},"error":{{"code":-32601,"message":"Method not found: {}"}}}}"#,
            escape_json(method)
        )),
    }
}

/// Run the stdio newline-delimited JSON-RPC 2.0 MCP server loop until EOF.
pub fn run_mcp_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = line_res.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_mcp_message(trimmed) {
            writeln!(out, "{resp}").map_err(|e| format!("stdout write error: {e}"))?;
            out.flush().map_err(|e| format!("stdout flush error: {e}"))?;
        }
    }
    Ok(())
}

/// Print copy-pasteable MCP client configurations for Claude Desktop, Claude Code, and Cursor.
pub fn print_mcp_config() {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.to_str().map(String::from))
        .unwrap_or_else(|| "rattledoc".to_string());

    println!(
        r#"# 1) Claude Code (1-line CLI install):
claude mcp add rattledoc -- "{exe}" mcp

# 2) Claude Desktop (~/.claude.json or claude_desktop_config.json) / Cursor (.cursor/mcp.json):
{{
  "mcpServers": {{
    "rattledoc": {{
      "command": "{exe}",
      "args": ["mcp"]
    }}
  }}
}}"#
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_tools_schema_parses_and_exposes_frame_ms() {
        let parsed = parse_json(TOOLS_SCHEMA_JSON).expect("TOOLS_SCHEMA_JSON must be valid JSON");
        let tools = parsed.as_array().expect("tools must be an array");
        for target in ["render_pdf", "render_html", "render_slides"] {
            let tool = tools
                .iter()
                .find(|t| t.get("name").and_then(|v| v.as_str()) == Some(target))
                .unwrap_or_else(|| panic!("missing tool {target}"));
            let props = tool
                .get("inputSchema")
                .and_then(|s| s.get("properties"))
                .expect("inputSchema.properties");
            assert!(props.get("frame_ms").is_some(), "{target} missing frame_ms");
            assert!(props.get("frame").is_some(), "{target} missing frame alias");
        }
    }

    #[test]
    fn mcp_renders_canvas_3d_dashboard_and_html_at_frame() {
        let req0 = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"render_pdf","arguments":{"template":"canvas-3d-dashboard","frame_ms":0}}}"#;
        let req500 = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"render_pdf","arguments":{"template":"canvas-3d-dashboard","frame_ms":500}}}"#;
        let r0 = handle_mcp_message(req0).expect("response for frame 0");
        let r500 = handle_mcp_message(req500).expect("response for frame 500");
        assert!(r0.contains("rattledoc-3.0"), "render_pdf should report rattledoc-3.0");
        assert!(r500.contains("rattledoc-3.0"), "render_pdf@500 should report rattledoc-3.0");
        assert_ne!(r0, r500, "different frame_ms should produce distinct animated canvas/3D PDF output");

        let html_req = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"render_html","arguments":{"html":"<style>@keyframes fade { from { opacity: 0; } to { opacity: 1; } }</style><h1 style=\"animation: fade 1s\">Live</h1><canvas id=\"c\" width=\"300\" height=\"120\"></canvas><script>const ctx = document.getElementById('c').getContext('2d'); ctx.fillStyle = '#2563EB'; ctx.fillRect(0, 0, 120 + frame * 0.1, 60);</script>","frame":500}}}"#;
        let hr = handle_mcp_message(html_req).expect("response for render_html");
        assert!(hr.contains("rattledoc-3.0"), "render_html should report rattledoc-3.0");
        assert!(hr.contains("pdf_base64"), "render_html should return pdf_base64");
    }
}
