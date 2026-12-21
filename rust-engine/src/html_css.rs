//! 80/20 HTML + CSS Transactional Print Compiler (`html_to_rdoc`).
//! Compiles standard HTML5 + CSS invoices, statements, reports, and templates directly into
//! RattleDoc's native layout IR so teams migrating from Puppeteer/Playwright/WeasyPrint get
//! millisecond PDF rendering with HarfBuzz shaping, repeating table headers, and vector SVG.
//!
//! Supported subset:
//! - `<style>` (`@page { size; margin; }`, class/tag rules: `display: flex`, `text-align`,
//!   `page-break-before: always`, `break-before: page`, `background`, `color`)
//! - Headings (`h1`..`h6`), paragraphs (`p`), inline formatting (`strong`/`b`, `em`/`i`, `code`, `a`, `br`)
//! - Tables (`table`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td` with per-column alignment + repeating headers)
//! - Flex rows / 2-3 column layouts (`display: flex` / `.row` / `.columns` / `.grid`) -> `:::columns`
//! - KPI / metric cards (`.kpi` / `.metric`) -> `:::kpi`
//! - Lists (`ul`, `ol`, `li`, `<input type="checkbox">`), `blockquote`, `pre`/`code`, `hr`
//! - Images (`<img src="..." width="..." height="...">` incl. PNG, JPEG, `.svg`, `data:` URIs)
//! - Inline vector `<svg ...>...</svg>` -> infinite-DPI native PDF vectors!
//! - Full HTML entity decoding (`&amp;`, `&mdash;`, `&#8377;`/`&#x20B9;` -> `₹`, etc.)

use std::collections::HashMap;
use std::vec::Vec;

#[derive(Clone, Debug)]
enum Node {
    Text(String),
    RawSvg(String),
    Elem {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<Node>,
    },
}

#[derive(Default, Clone)]
struct CssRule {
    display_flex: bool,
    text_align: Option<String>,
    page_break_before: bool,
    is_callout: bool,
    is_card: bool,
    is_kpi: bool,
    is_toc: bool,
    is_math: bool,
    animation_name: Option<String>,
    animation_duration_ms: Option<f64>,
    animation_delay_ms: Option<f64>,
    opacity: Option<f64>,
    color: Option<String>,
    background: Option<String>,
}

#[derive(Default)]
struct Sheet {
    page_size: Option<String>,
    page_margin: Option<String>,
    theme: Option<String>,
    primary: Option<String>,
    accent: Option<String>,
    header: Option<String>,
    footer: Option<String>,
    rules: HashMap<String, CssRule>,
    keyframes_css: String,
}

#[derive(Clone, Debug)]
struct ScriptBlock {
    script_type: String,
    data_for: Option<String>,
    body: String,
}

struct HtmlCtx<'a> {
    sheet: &'a Sheet,
    scripts: &'a [ScriptBlock],
    canvas_count: usize,
    frame_ms: f64,
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    while i < n {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = s[i + 1..].find(';') {
                if semi_rel <= 12 {
                    let ent = &s[i + 1..i + 1 + semi_rel];
                    let decoded = match ent {
                        "amp" => Some("&".to_string()),
                        "lt" => Some("<".to_string()),
                        "gt" => Some(">".to_string()),
                        "quot" => Some("\"".to_string()),
                        "apos" | "#39" => Some("'".to_string()),
                        "nbsp" => Some(" ".to_string()),
                        "mdash" => Some("\u{2014}".to_string()),
                        "ndash" => Some("\u{2013}".to_string()),
                        "copy" => Some("\u{00A9}".to_string()),
                        "reg" => Some("\u{00AE}".to_string()),
                        "euro" => Some("\u{20AC}".to_string()),
                        "pound" => Some("\u{00A3}".to_string()),
                        "yen" => Some("\u{00A5}".to_string()),
                        "bull" => Some("\u{2022}".to_string()),
                        "times" => Some("\u{00D7}".to_string()),
                        _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                            u32::from_str_radix(&ent[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                        }
                        _ if ent.starts_with('#') => ent[1..]
                            .parse::<u32>()
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string()),
                        _ => None,
                    };
                    if let Some(d) = decoded {
                        out.push_str(&d);
                        i += semi_rel + 2;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn parse_attrs(raw: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let b = raw.as_bytes();
    let n = b.len();
    let mut i = 0usize;
    while i < n {
        while i < n && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let ks = i;
        while i < n && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' && b[i] != b'>' {
            i += 1;
        }
        if i == ks {
            i += 1;
            continue;
        }
        let key = raw[ks..i].to_ascii_lowercase();
        while i < n && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < n && b[i] == b'=' {
            i += 1;
            while i < n && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < n && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let vs = i;
                while i < n && b[i] != q {
                    i += 1;
                }
                out.push((key, decode_entities(&raw[vs..i])));
                if i < n {
                    i += 1;
                }
            } else {
                let vs = i;
                while i < n && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                out.push((key, decode_entities(&raw[vs..i])));
            }
        } else {
            out.push((key, String::new()));
        }
    }
    out
}

fn get_attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "br" | "hr" | "img" | "input" | "meta" | "link" | "col" | "area" | "base" | "source" | "wbr"
    )
}

fn parse_html_nodes(html: &str) -> Vec<Node> {
    let mut stack: Vec<(String, Vec<(String, String)>, Vec<Node>)> = Vec::new();
    let mut roots: Vec<Node> = Vec::new();

    let push_node = |stack: &mut Vec<(String, Vec<(String, String)>, Vec<Node>)>,
                     roots: &mut Vec<Node>,
                     node: Node| {
        if let Some((_, _, children)) = stack.last_mut() {
            children.push(node);
        } else {
            roots.push(node);
        }
    };

    let n = html.len();
    let mut i = 0usize;
    while i < n {
        let Some(lt_rel) = html[i..].find('<') else {
            let txt = &html[i..];
            if !txt.is_empty() {
                push_node(&mut stack, &mut roots, Node::Text(decode_entities(txt)));
            }
            break;
        };
        if lt_rel > 0 {
            let txt = &html[i..i + lt_rel];
            push_node(&mut stack, &mut roots, Node::Text(decode_entities(txt)));
        }
        i += lt_rel;

        if html[i..].starts_with("<!--") {
            if let Some(end) = html[i + 4..].find("-->") {
                i += 4 + end + 3;
                continue;
            }
            break;
        }
        // Raw `<svg ...>...</svg>` capture for native vector SVG pipeline
        if html[i..].len() >= 4 && html[i..i + 4].eq_ignore_ascii_case("<svg") {
            let lower = html[i..].to_ascii_lowercase();
            if let Some(end_svg) = lower.find("</svg>") {
                let raw_svg = html[i..i + end_svg + 6].to_string();
                push_node(&mut stack, &mut roots, Node::RawSvg(raw_svg));
                i += end_svg + 6;
                continue;
            }
        }

        let Some(gt_rel) = html[i..].find('>') else { break };
        let inside = &html[i + 1..i + gt_rel];
        i += gt_rel + 1;

        let trimmed = inside.trim();
        if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('?') {
            continue;
        }
        if let Some(closing) = trimmed.strip_prefix('/') {
            let cname = closing.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
            if let Some(pos) = stack.iter().rposition(|(t, _, _)| t == &cname) {
                while stack.len() > pos {
                    let (t, a, c) = stack.pop().unwrap();
                    push_node(&mut stack, &mut roots, Node::Elem { tag: t, attrs: a, children: c });
                }
            }
            continue;
        }

        let self_close = trimmed.ends_with('/');
        let inner = trimmed.trim_end_matches('/').trim();
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(inner.len());
        let tag = inner[..name_end].to_ascii_lowercase();
        let attrs = parse_attrs(&inner[name_end..]);

        // Raw-text elements: `<style>` and `<script>`
        if tag == "style" || tag == "script" {
            let end_needle = format!("</{tag}");
            let lower = html[i..].to_ascii_lowercase();
            if let Some(end_rel) = lower.find(&end_needle) {
                let content = html[i..i + end_rel].to_string();
                let after = html[i + end_rel..].find('>').map(|k| end_rel + k + 1).unwrap_or(end_rel);
                i += after;
                push_node(
                    &mut stack,
                    &mut roots,
                    Node::Elem {
                        tag,
                        attrs,
                        children: vec![Node::Text(content)],
                    },
                );
                continue;
            }
        }

        if self_close || is_void_tag(&tag) {
            push_node(
                &mut stack,
                &mut roots,
                Node::Elem {
                    tag,
                    attrs,
                    children: Vec::new(),
                },
            );
        } else {
            stack.push((tag, attrs, Vec::new()));
        }
    }

    while let Some((t, a, c)) = stack.pop() {
        push_node(&mut stack, &mut roots, Node::Elem { tag: t, attrs: a, children: c });
    }
    roots
}

fn parse_css_time_ms(tok: &str) -> Option<f64> {
    let t = tok.trim().to_ascii_lowercase();
    if let Some(ms) = t.strip_suffix("ms") {
        ms.trim().parse::<f64>().ok()
    } else if let Some(s) = t.strip_suffix('s') {
        s.trim().parse::<f64>().ok().map(|v| v * 1000.0)
    } else {
        None
    }
}

fn split_css_tokens(val: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = val.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let start = i;
        let mut depth = 0usize;
        while i < b.len() {
            match b[i] {
                b'(' => depth += 1,
                b')' => depth = depth.saturating_sub(1),
                c if c.is_ascii_whitespace() && depth == 0 => break,
                _ => {}
            }
            i += 1;
        }
        out.push(&val[start..i]);
    }
    out
}

fn parse_animation_shorthand(raw: &str, rule: &mut CssRule) {
    let first_anim = raw.split(',').next().unwrap_or(raw).trim();
    let mut times_seen = 0usize;
    for tok in split_css_tokens(first_anim) {
        if let Some(ms) = parse_css_time_ms(tok) {
            if times_seen == 0 {
                rule.animation_duration_ms = Some(ms);
            } else if times_seen == 1 {
                rule.animation_delay_ms = Some(ms);
            }
            times_seen += 1;
            continue;
        }
        let low = tok.to_ascii_lowercase();
        if low.contains('(') || low.parse::<f64>().is_ok() {
            continue;
        }
        if matches!(
            low.as_str(),
            "ease"
                | "linear"
                | "ease-in"
                | "ease-out"
                | "ease-in-out"
                | "step-start"
                | "step-end"
                | "infinite"
                | "normal"
                | "reverse"
                | "alternate"
                | "alternate-reverse"
                | "none"
                | "forwards"
                | "backwards"
                | "both"
                | "running"
                | "paused"
        ) {
            continue;
        }
        rule.animation_name = Some(tok.to_string());
    }
}

fn parse_css_declarations(decls: &str, rule: &mut CssRule) {
    for part in decls.split(';') {
        if let Some((k, v)) = part.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let raw_val = v.trim();
            let val = raw_val.to_ascii_lowercase();
            match key.as_str() {
                "display" if val == "flex" || val == "inline-flex" || val == "grid" => {
                    rule.display_flex = true;
                }
                "text-align" if matches!(val.as_str(), "left" | "right" | "center") => {
                    rule.text_align = Some(val);
                }
                "page-break-before" | "break-before" if val == "always" || val == "page" => {
                    rule.page_break_before = true;
                }
                "border-left" if !val.contains("none") => {
                    rule.is_callout = true;
                }
                "animation" => {
                    parse_animation_shorthand(raw_val, rule);
                }
                "animation-name" => {
                    let first = raw_val.split(',').next().unwrap_or("").trim();
                    if !first.is_empty() && !first.eq_ignore_ascii_case("none") {
                        rule.animation_name = Some(first.to_string());
                    }
                }
                "animation-duration" => {
                    if let Some(ms) = parse_css_time_ms(raw_val.split(',').next().unwrap_or(raw_val)) {
                        rule.animation_duration_ms = Some(ms);
                    }
                }
                "animation-delay" => {
                    if let Some(ms) = parse_css_time_ms(raw_val.split(',').next().unwrap_or(raw_val)) {
                        rule.animation_delay_ms = Some(ms);
                    }
                }
                "opacity" => {
                    if let Ok(op) = val.parse::<f64>() {
                        rule.opacity = Some(op);
                    }
                }
                "color" if !raw_val.is_empty() => {
                    rule.color = Some(raw_val.to_string());
                }
                "background" | "background-color" if !raw_val.is_empty() => {
                    rule.background = Some(raw_val.to_string());
                }
                _ => {}
            }
        }
    }
}

fn parse_page_margin_content(raw: &str) -> Option<String> {
    let idx = raw.to_ascii_lowercase().find("content:")?;
    let val = raw[idx + 8..].split(';').next()?.trim();
    let mut out = String::new();
    let mut i = 0usize;
    let bytes = val.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            out.push_str(&val[start..i]);
            if i < bytes.len() {
                i += 1;
            }
        } else if val[i..].to_ascii_lowercase().starts_with("counter(pages)") {
            out.push_str("{pages}");
            i += 14;
        } else if val[i..].to_ascii_lowercase().starts_with("counter(page)") {
            out.push_str("{page}");
            i += 13;
        } else {
            i += 1;
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

fn parse_stylesheet(css: &str, sheet: &mut Sheet) {
    // Strip CSS /* ... */ comments
    let mut clean = String::with_capacity(css.len());
    let mut i = 0usize;
    while i < css.len() {
        if css[i..].starts_with("/*") {
            if let Some(e) = css[i + 2..].find("*/") {
                i += 2 + e + 2;
                continue;
            }
            break;
        }
        let ch = css[i..].chars().next().unwrap();
        clean.push(ch);
        i += ch.len_utf8();
    }

    let mut pos = 0usize;
    while let Some(lb_rel) = clean[pos..].find('{') {
        let lb = pos + lb_rel;
        let sel_raw = clean[pos..lb].trim();
        // Match balanced braces so nested `@page { @bottom-center { content: ... } }` and `@keyframes` parse cleanly
        let mut depth = 1usize;
        let mut scan = lb + 1;
        let cb = clean.as_bytes();
        while scan < cb.len() && depth > 0 {
            if cb[scan] == b'{' {
                depth += 1;
            } else if cb[scan] == b'}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            scan += 1;
        }
        if depth != 0 {
            break;
        }
        let body = clean[lb + 1..scan].trim();
        pos = scan + 1;

        // Extract `@keyframes <name> { ... }` (and `@-webkit-keyframes`) into raw CSS text
        let sel_low = sel_raw.to_ascii_lowercase();
        if sel_low.starts_with("@keyframes") || sel_low.starts_with("@-webkit-keyframes") {
            if let Some(kf_name) = sel_raw.split_whitespace().nth(1) {
                sheet.keyframes_css.push_str(&format!("@keyframes {kf_name} {{\n{body}\n}}\n"));
            }
            continue;
        }

        if sel_raw.eq_ignore_ascii_case("@page") {
            // Extract nested @top-* / @bottom-* margin boxes
            let mut mpos = 0usize;
            while let Some(at_rel) = body[mpos..].find('@') {
                let at_abs = mpos + at_rel;
                let Some(mlb_rel) = body[at_abs..].find('{') else { break };
                let mlb = at_abs + mlb_rel;
                let Some(mrb_rel) = body[mlb + 1..].find('}') else { break };
                let mrb = mlb + 1 + mrb_rel;
                let mname = body[at_abs..mlb].trim().to_ascii_lowercase();
                let mbody = &body[mlb + 1..mrb];
                if let Some(txt) = parse_page_margin_content(mbody) {
                    if mname.starts_with("@top") {
                        sheet.header = Some(txt);
                    } else if mname.starts_with("@bottom") {
                        sheet.footer = Some(txt);
                    }
                }
                mpos = mrb + 1;
            }
            for decl in body.split(';') {
                if decl.contains('{') || decl.contains('}') {
                    continue;
                }
                if let Some((k, v)) = decl.split_once(':') {
                    let kl = k.trim().to_ascii_lowercase();
                    let vl = v.trim().to_ascii_lowercase();
                    if kl == "size" {
                        if vl.contains("letter") && vl.contains("landscape") {
                            sheet.page_size = Some("letter-landscape".to_string());
                        } else if vl.contains("a4") && vl.contains("landscape") {
                            sheet.page_size = Some("a4-landscape".to_string());
                        } else if vl.contains("letter") {
                            sheet.page_size = Some("letter".to_string());
                        } else if vl.contains("landscape") {
                            sheet.page_size = Some("16x9".to_string());
                        } else if vl.contains("a4") {
                            sheet.page_size = Some("a4".to_string());
                        }
                    } else if kl == "margin" {
                        if let Some(first) = vl.split_whitespace().next() {
                            if let Ok(mm) = first.trim_end_matches("mm").parse::<f64>() {
                                sheet.page_margin = Some(format!("{}", (mm * 2.8346).round() as u32));
                            } else if let Ok(pt) = first.trim_end_matches("pt").trim_end_matches("px").parse::<u32>() {
                                sheet.page_margin = Some(pt.clamp(18, 72).to_string());
                            }
                        }
                    }
                }
            }
            continue;
        }

        if sel_raw.contains(":root") || sel_raw == "body" {
            for decl in body.split(';') {
                if let Some((k, v)) = decl.split_once(':') {
                    let kl = k.trim().to_ascii_lowercase();
                    let vl = v.trim();
                    if (kl == "--primary" || kl == "--brand") && vl.starts_with('#') && vl.len() == 7 {
                        sheet.primary = Some(vl.to_string());
                    } else if kl == "--accent" && vl.starts_with('#') && vl.len() == 7 {
                        sheet.accent = Some(vl.to_string());
                    }
                }
            }
            let bl = body.to_ascii_lowercase();
            if bl.contains("#059669") || bl.contains("#10b981") {
                sheet.theme = Some("forest".to_string());
            } else if bl.contains("#2563eb") || bl.contains("#0ea5e9") {
                sheet.theme = Some("ocean".to_string());
            } else if bl.contains("#d97706") || bl.contains("#ea580c") {
                sheet.theme = Some("warm".to_string());
            }
        }

        for sel in sel_raw.split(',') {
            let s = sel.trim().to_ascii_lowercase();
            if s.is_empty() {
                continue;
            }
            let entry = sheet.rules.entry(s.clone()).or_default();
            parse_css_declarations(body, entry);
            if s.contains("kpi") || s.contains("metric") {
                entry.is_kpi = true;
            }
            if s.contains("callout") || s.contains("notice") || s.contains("alert") {
                entry.is_callout = true;
            }
            if s.contains("card") || s.contains("panel") {
                entry.is_card = true;
            }
        }
    }
}

fn collect_styles_scripts_and_title(
    nodes: &[Node],
    sheet: &mut Sheet,
    scripts: &mut Vec<ScriptBlock>,
    title: &mut String,
    canvas_count: &mut usize,
) {
    for node in nodes {
        if let Node::Elem { tag, attrs, children } = node {
            if tag == "style" {
                let css = extract_plain_text(children);
                parse_stylesheet(&css, sheet);
            } else if tag == "script" {
                let script_type = get_attr(attrs, "type")
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let data_for = get_attr(attrs, "data-for")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let body = extract_plain_text(children);
                if !body.trim().is_empty() {
                    scripts.push(ScriptBlock {
                        script_type,
                        data_for,
                        body,
                    });
                }
            } else if tag == "title" && title.is_empty() {
                *title = collapse_ws(&extract_plain_text(children));
            } else {
                if tag == "canvas" {
                    *canvas_count += 1;
                }
                collect_styles_scripts_and_title(children, sheet, scripts, title, canvas_count);
            }
        }
    }
}

fn compute_rule(tag: &str, attrs: &[(String, String)], sheet: &Sheet) -> CssRule {
    let mut rule = CssRule::default();
    if let Some(r) = sheet.rules.get(tag) {
        merge_rule(&mut rule, r);
    }
    if let Some(cls) = get_attr(attrs, "class") {
        for c in cls.split_whitespace() {
            let cl = c.to_ascii_lowercase();
            if cl == "flex" || cl == "row" || cl == "columns" || cl == "grid" || cl == "kpi-row" || cl.starts_with("grid-cols-") {
                rule.display_flex = true;
            }
            if cl == "page-break" || cl == "pagebreak" {
                rule.page_break_before = true;
            }
            if cl == "callout" || cl == "alert" || cl == "notice" {
                rule.is_callout = true;
            }
            if cl == "card" || cl == "box" || cl == "panel" {
                rule.is_card = true;
            }
            if cl == "kpi" || cl == "metric" || cl == "stat" {
                rule.is_kpi = true;
            }
            if cl == "toc" || cl == "table-of-contents" {
                rule.is_toc = true;
            }
            if cl == "math" || cl == "equation" {
                rule.is_math = true;
            }
            if let Some(r) = sheet.rules.get(&format!(".{cl}")) {
                merge_rule(&mut rule, r);
            }
        }
    }
    if let Some(id) = get_attr(attrs, "id") {
        let idl = id.trim().to_ascii_lowercase();
        if !idl.is_empty() {
            if let Some(r) = sheet.rules.get(&format!("#{idl}")) {
                merge_rule(&mut rule, r);
            }
        }
    }
    if let Some(align) = get_attr(attrs, "align") {
        let al = align.trim().to_ascii_lowercase();
        if matches!(al.as_str(), "left" | "right" | "center") {
            rule.text_align = Some(al);
        }
    }
    if let Some(st) = get_attr(attrs, "style") {
        parse_css_declarations(st, &mut rule);
    }
    rule
}

fn merge_rule(dst: &mut CssRule, src: &CssRule) {
    if src.display_flex { dst.display_flex = true; }
    if src.text_align.is_some() { dst.text_align = src.text_align.clone(); }
    if src.page_break_before { dst.page_break_before = true; }
    if src.is_callout { dst.is_callout = true; }
    if src.is_card { dst.is_card = true; }
    if src.is_kpi { dst.is_kpi = true; }
    if src.is_toc { dst.is_toc = true; }
    if src.is_math { dst.is_math = true; }
    if src.animation_name.is_some() { dst.animation_name = src.animation_name.clone(); }
    if src.animation_duration_ms.is_some() { dst.animation_duration_ms = src.animation_duration_ms; }
    if src.animation_delay_ms.is_some() { dst.animation_delay_ms = src.animation_delay_ms; }
    if src.opacity.is_some() { dst.opacity = src.opacity; }
    if src.color.is_some() { dst.color = src.color.clone(); }
    if src.background.is_some() { dst.background = src.background.clone(); }
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws && !out.is_empty() {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn extract_plain_text(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(t) => out.push_str(t),
            Node::RawSvg(_) => {}
            Node::Elem { tag, children, .. } => {
                if tag == "br" {
                    out.push(' ');
                } else if tag != "style" && tag != "script" {
                    out.push_str(&extract_plain_text(children));
                }
            }
        }
    }
    out
}

fn render_inline(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(t) => out.push_str(t),
            Node::RawSvg(_) => {}
            Node::Elem { tag, attrs, children } => match tag.as_str() {
                "strong" | "b" => {
                    let inner = collapse_ws(&render_inline(children));
                    if !inner.is_empty() {
                        out.push_str("**");
                        out.push_str(&inner);
                        out.push_str("**");
                    }
                }
                "em" | "i" => {
                    let inner = collapse_ws(&render_inline(children));
                    if !inner.is_empty() {
                        out.push('*');
                        out.push_str(&inner);
                        out.push('*');
                    }
                }
                "code" | "kbd" => {
                    let inner = collapse_ws(&extract_plain_text(children));
                    if !inner.is_empty() {
                        out.push('`');
                        out.push_str(&inner);
                        out.push('`');
                    }
                }
                "a" => {
                    let label = collapse_ws(&render_inline(children));
                    if let Some(href) = get_attr(attrs, "href") {
                        if !label.is_empty() && !href.is_empty() {
                            out.push_str(&format!("[{label}]({href})"));
                        } else {
                            out.push_str(&label);
                        }
                    } else {
                        out.push_str(&label);
                    }
                }
                "br" => out.push(' '),
                "input" => {
                    if get_attr(attrs, "type").map(|t| t.eq_ignore_ascii_case("checkbox")).unwrap_or(false) {
                        if attrs.iter().any(|(k, _)| k == "checked") {
                            out.push_str("[x] ");
                        } else {
                            out.push_str("[ ] ");
                        }
                    }
                }
                "span" | "small" | "label" | "mark" | "u" | "sub" | "sup" | "time" => {
                    out.push_str(&render_inline(children));
                }
                "style" | "script" => {}
                _ => out.push_str(&render_inline(children)),
            },
        }
    }
    out
}

fn collect_table_rows<'a>(nodes: &'a [Node], rows: &mut Vec<Vec<(String, Option<String>)>>, sheet: &Sheet, in_tfoot: bool) {
    for node in nodes {
        if let Node::Elem { tag, attrs, children } = node {
            match tag.as_str() {
                "thead" | "tbody" => collect_table_rows(children, rows, sheet, false),
                "tfoot" => collect_table_rows(children, rows, sheet, true),
                "tr" => {
                    let mut cells = Vec::new();
                    for ch in children {
                        if let Node::Elem { tag: ct, attrs: ca, children: cc } = ch {
                            if ct == "th" || ct == "td" {
                                let rule = compute_rule(ct, ca, sheet);
                                let raw_t = collapse_ws(&render_inline(cc)).replace('|', "\\|");
                                let text = if in_tfoot && !raw_t.is_empty() && !raw_t.starts_with("**") {
                                    format!("**{raw_t}**")
                                } else {
                                    raw_t
                                };
                                let span = get_attr(ca, "colspan")
                                    .and_then(|s| s.trim().parse::<usize>().ok())
                                    .unwrap_or(1)
                                    .clamp(1, 12);
                                cells.push((text, rule.text_align.clone()));
                                for _ in 1..span {
                                    cells.push((String::new(), rule.text_align.clone()));
                                }
                            }
                        }
                    }
                    if !cells.is_empty() {
                        rows.push(cells);
                    }
                }
                _ => {
                    let _ = attrs;
                }
            }
        }
    }
}

fn emit_table(children: &[Node], sheet: &Sheet, out: &mut String) {
    let mut rows: Vec<Vec<(String, Option<String>)>> = Vec::new();
    collect_table_rows(children, &mut rows, sheet, false);
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 {
        return;
    }
    let mut aligns: Vec<&str> = vec![":---"; cols];
    for r in &rows {
        for (c, (_, al)) in r.iter().enumerate() {
            if let Some(a) = al {
                aligns[c] = match a.as_str() {
                    "right" => "---:",
                    "center" => ":---:",
                    _ => ":---",
                };
            }
        }
    }
    out.push('\n');
    for (r_idx, row) in rows.iter().enumerate() {
        out.push('|');
        for c in 0..cols {
            let txt = row.get(c).map(|(t, _)| t.as_str()).unwrap_or("");
            out.push(' ');
            out.push_str(txt);
            out.push_str(" |");
        }
        out.push('\n');
        if r_idx == 0 {
            out.push('|');
            for a in &aligns {
                out.push(' ');
                out.push_str(a);
                out.push_str(" |");
            }
            out.push('\n');
        }
    }
    out.push('\n');
}

fn has_block_children(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| match n {
        Node::RawSvg(_) => true,
        Node::Elem { tag, .. } => matches!(
            tag.as_str(),
            "div" | "section" | "article" | "header" | "footer" | "main" | "aside" | "nav"
                | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "table" | "ul" | "ol"
                | "blockquote" | "pre" | "hr" | "img" | "figure" | "canvas"
        ),
        Node::Text(_) => false,
    })
}

fn format_frame_ms(ms: f64) -> String {
    if (ms - ms.round()).abs() < 1e-6 {
        format!("{}", ms.round() as i64)
    } else {
        format!("{ms:.2}")
    }
}

fn script_refs_id(body: &str, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    body.contains(&format!("'{id}'"))
        || body.contains(&format!("\"{id}\""))
        || body.contains(&format!("`{id}`"))
        || body.contains(&format!("#{id}"))
}

fn is_webgl_script(body: &str) -> bool {
    let low = body.to_ascii_lowercase();
    low.contains("getcontext('webgl")
        || low.contains("getcontext(\"webgl")
        || low.contains("getcontext('experimental-webgl")
        || low.contains("getcontext(\"experimental-webgl")
        || body.contains("THREE.")
}

fn is_2d_canvas_script(body: &str) -> bool {
    let low = body.to_ascii_lowercase();
    low.contains("getcontext('2d')")
        || low.contains("getcontext(\"2d\")")
        || body.contains("ctx.")
}

fn extract_balanced_braces(s: &str, open_pos: usize) -> Option<&str> {
    let b = s.as_bytes();
    if open_pos >= b.len() || b[open_pos] != b'{' {
        return None;
    }
    let mut depth = 0usize;
    let mut i = open_pos;
    while i < b.len() {
        let c = b[i];
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if c == b'"' || c == b'\'' || c == b'`' {
            let q = c;
            i += 1;
            while i < b.len() && b[i] != q {
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < b.len() {
                i += 1;
            }
            continue;
        }
        if c == b'{' {
            depth += 1;
        } else if c == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(&s[open_pos..=i]);
            }
        }
        i += 1;
    }
    None
}

fn find_first_top_level_comma(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'"' || c == b'\'' || c == b'`' {
            let q = c;
            i += 1;
            while i < b.len() && b[i] != q {
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < b.len() {
                i += 1;
            }
            continue;
        }
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
            }
            b',' if depth == 0 => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn var_assigned_from_id(script: &str, var_name: &str, id: &str) -> bool {
    if var_name.is_empty() || id.is_empty() {
        return false;
    }
    for line in script.lines() {
        let lt = line.trim();
        if let Some((lhs, rhs)) = lt.split_once('=') {
            let lhs_ident = lhs.split_whitespace().last().unwrap_or("").trim();
            if lhs_ident == var_name && script_refs_id(rhs, id) {
                return true;
            }
        }
    }
    false
}

fn find_var_object_literal<'a>(script: &'a str, var_name: &str) -> Option<&'a str> {
    if var_name.is_empty() {
        return None;
    }
    let mut search = 0usize;
    while let Some(rel) = script[search..].find(var_name) {
        let pos = search + rel;
        let before_ok = pos == 0
            || !script.as_bytes()[pos - 1].is_ascii_alphanumeric()
                && script.as_bytes()[pos - 1] != b'_';
        let after = pos + var_name.len();
        let after_ok = after >= script.len()
            || !script.as_bytes()[after].is_ascii_alphanumeric()
                && script.as_bytes()[after] != b'_';
        if before_ok && after_ok {
            let rest = &script[after..];
            let trimmed = rest.trim_start();
            if let Some(after_eq) = trimmed.strip_prefix('=') {
                if !after_eq.starts_with('=') {
                    let after_eq_trim = after_eq.trim_start();
                    if after_eq_trim.starts_with('{') {
                        let offset = after + (rest.len() - trimmed.len()) + 1
                            + (after_eq.len() - after_eq_trim.len());
                        if let Some(obj) = extract_balanced_braces(script, offset) {
                            return Some(obj);
                        }
                    }
                }
            }
        }
        search = after;
    }
    None
}

fn extract_chartjs_config_from_script(
    script: &str,
    canvas_id: &str,
    allow_unmatched: bool,
) -> Option<String> {
    let mut matches: Vec<(bool, usize)> = Vec::new();
    let mut search = 0usize;
    while let Some(rel) = script[search..].find("new Chart") {
        let pos = search + rel;
        let after_kw = pos + "new Chart".len();
        let rest = &script[after_kw..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with('(') {
            let paren_pos = after_kw + (rest.len() - trimmed.len());
            if let Some(comma_rel) = find_first_top_level_comma(&script[paren_pos + 1..]) {
                let first_arg = script[paren_pos + 1..paren_pos + 1 + comma_rel].trim();
                let arg_root = first_arg
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$')
                    .next()
                    .unwrap_or("");
                let exact = !canvas_id.is_empty()
                    && (script_refs_id(first_arg, canvas_id)
                        || var_assigned_from_id(script, arg_root, canvas_id));
                let after_comma = paren_pos + 1 + comma_rel + 1;
                matches.push((exact, after_comma));
            }
        }
        search = after_kw;
    }

    let chosen_after_comma = matches
        .iter()
        .find(|(exact, _)| *exact)
        .map(|(_, pos)| *pos)
        .or_else(|| {
            if allow_unmatched || (matches.len() == 1 && script_refs_id(script, canvas_id)) {
                matches.first().map(|(_, pos)| *pos)
            } else {
                None
            }
        })?;

    let tail = &script[chosen_after_comma..];
    let trimmed = tail.trim_start();
    if trimmed.starts_with('{') {
        let open_pos = chosen_after_comma + (tail.len() - trimmed.len());
        extract_balanced_braces(script, open_pos).map(String::from)
    } else {
        let ident = trimmed
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$')
            .next()
            .unwrap_or("");
        find_var_object_literal(script, ident).map(String::from)
    }
}

fn callout_tone_from_color(color: &str) -> Option<&'static str> {
    let rgba = crate::canvas_2d::parse_css_color(color);
    if rgba.a < 0.05 {
        return None;
    }
    let max_c = rgba.r.max(rgba.g).max(rgba.b);
    let min_c = rgba.r.min(rgba.g).min(rgba.b);
    if max_c - min_c < 0.08 {
        return None;
    }
    if rgba.g > rgba.r + 0.08 && rgba.g >= rgba.b {
        Some("success")
    } else if rgba.r > rgba.b + 0.15 && (rgba.r > rgba.g + 0.10 || rgba.g > 0.35) {
        Some("warn")
    } else {
        Some("info")
    }
}

fn emit_canvas_block(attrs: &[(String, String)], ctx: &HtmlCtx<'_>, out: &mut String) {
    let id = get_attr(attrs, "id").unwrap_or("").trim();
    let width = get_attr(attrs, "width")
        .and_then(|v| v.trim_end_matches("px").trim_end_matches("pt").trim().parse::<u32>().ok())
        .unwrap_or(640);
    let height = get_attr(attrs, "height")
        .and_then(|v| v.trim_end_matches("px").trim_end_matches("pt").trim().parse::<u32>().ok())
        .unwrap_or(340);
    let data_mode = get_attr(attrs, "data-mode").unwrap_or("").trim().to_ascii_lowercase();
    let data_scene = get_attr(attrs, "data-scene").unwrap_or("").trim();
    let data_title = get_attr(attrs, "data-title").unwrap_or("").trim();
    let data_palette = get_attr(attrs, "data-palette").unwrap_or("").trim();
    let data_yaw = get_attr(attrs, "data-yaw").unwrap_or("").trim();
    let data_pitch = get_attr(attrs, "data-pitch").unwrap_or("").trim();
    let data_caption = get_attr(attrs, "data-caption").unwrap_or("").trim();
    let only_canvas = ctx.canvas_count <= 1;

    // Case A: 3D / WebGL (`data-mode="3d"` / `"webgl"` / `data-scene` OR matching WebGL/Three.js script)
    let matching_webgl = ctx.scripts.iter().find(|s| {
        is_webgl_script(&s.body) && (script_refs_id(&s.body, id) || only_canvas)
    });
    if data_mode == "3d" || data_mode == "webgl" || !data_scene.is_empty() || matching_webgl.is_some() {
        let inferred_scene = if !data_scene.is_empty() {
            data_scene
        } else if let Some(sc) = matching_webgl {
            let low = sc.body.to_ascii_lowercase();
            if low.contains("torus") {
                "torus"
            } else if low.contains("icosahedron") || low.contains("sphere") {
                "icosahedron"
            } else {
                "surface"
            }
        } else {
            "surface"
        };
        out.push_str("\n:::3d\n");
        out.push_str(&format!("width: {width}\n"));
        out.push_str(&format!("height: {height}\n"));
        out.push_str(&format!("frame: {}\n", format_frame_ms(ctx.frame_ms)));
        out.push_str(&format!("scene: {inferred_scene}\n"));
        if !data_title.is_empty() {
            out.push_str(&format!("title: {data_title}\n"));
        }
        if !data_palette.is_empty() {
            out.push_str(&format!("palette: {data_palette}\n"));
        }
        if !data_yaw.is_empty() {
            out.push_str(&format!("yaw: {data_yaw}\n"));
        }
        if !data_pitch.is_empty() {
            out.push_str(&format!("pitch: {data_pitch}\n"));
        }
        if !data_caption.is_empty() {
            out.push_str(&format!("caption: {data_caption}\n"));
        }
        out.push_str(":::\n\n");
        return;
    }

    // Case B: Chart.js (`<script type="application/chart+json" data-for="...">` OR `new Chart(...)`)
    if let Some(chart_json) = ctx.scripts.iter().find(|s| {
        s.script_type == "application/chart+json"
            && ((s.data_for.as_deref() == Some(id) && !id.is_empty())
                || (s.data_for.is_none() && only_canvas))
    }) {
        let body_t = chart_json.body.trim();
        let cfg = body_t
            .find('{')
            .and_then(|pos| extract_balanced_braces(body_t, pos))
            .unwrap_or(body_t);
        out.push_str("\n:::chartjs\n");
        out.push_str(&format!("width: {width}\n"));
        out.push_str(&format!("height: {height}\n"));
        if !data_caption.is_empty() {
            out.push_str(&format!("caption: {data_caption}\n"));
        }
        out.push_str(cfg);
        out.push_str("\n:::\n\n");
        return;
    }

    // First look for an exact Chart.js match targeting this canvas ID, then fallback if only canvas
    for pass in 0..2 {
        let allow_unmatched = pass == 1 && only_canvas;
        if pass == 1 && !only_canvas {
            break;
        }
        for s in ctx.scripts {
            if !s.body.contains("new Chart") {
                continue;
            }
            if let Some(cfg) = extract_chartjs_config_from_script(&s.body, id, allow_unmatched) {
                out.push_str("\n:::chartjs\n");
                out.push_str(&format!("width: {width}\n"));
                out.push_str(&format!("height: {height}\n"));
                if !data_caption.is_empty() {
                    out.push_str(&format!("caption: {data_caption}\n"));
                }
                out.push_str(&cfg);
                out.push_str("\n:::\n\n");
                return;
            }
        }
    }

    // Case C: HTML5 2D `<canvas>` JS (`getContext('2d')` or `ctx.`)
    let matching_2d = ctx
        .scripts
        .iter()
        .find(|s| is_2d_canvas_script(&s.body) && script_refs_id(&s.body, id))
        .or_else(|| {
            if only_canvas {
                ctx.scripts.iter().find(|s| is_2d_canvas_script(&s.body))
            } else {
                None
            }
        });
    if let Some(sc) = matching_2d {
        out.push_str("\n:::canvas\n");
        out.push_str(&format!("width: {width}\n"));
        out.push_str(&format!("height: {height}\n"));
        out.push_str(&format!("frame: {}\n", format_frame_ms(ctx.frame_ms)));
        if !data_caption.is_empty() {
            out.push_str(&format!("caption: {data_caption}\n"));
        }
        out.push_str(sc.body.trim());
        out.push_str("\n:::\n\n");
    }
}

fn emit_blocks(nodes: &[Node], ctx: &HtmlCtx<'_>, out: &mut String, depth: usize) {
    let sheet = ctx.sheet;
    for node in nodes {
        match node {
            Node::RawSvg(svg) => {
                out.push_str("\n:::svg\nalign: left\n");
                out.push_str(svg);
                out.push_str("\n:::\n\n");
            }
            Node::Text(t) => {
                let s = collapse_ws(t);
                if !s.is_empty() {
                    out.push_str(&s);
                    out.push_str("\n\n");
                }
            }
            Node::Elem { tag, attrs, children } => {
                if matches!(tag.as_str(), "head" | "style" | "script" | "meta" | "link" | "title") {
                    continue;
                }
                let mut rule = compute_rule(tag, attrs, sheet);
                let mut anim_color_or_bg = false;
                if let Some(ref anim_name) = rule.animation_name {
                    if !sheet.keyframes_css.is_empty() {
                        let duration = rule.animation_duration_ms.unwrap_or(1000.0).max(1.0);
                        let delay = rule.animation_delay_ms.unwrap_or(0.0);
                        let progress = if ctx.frame_ms <= 0.0 {
                            1.0
                        } else {
                            ((ctx.frame_ms - delay) / duration).clamp(0.0, 1.0)
                        };
                        let kf = crate::canvas_2d::eval_keyframe_progress(
                            &sheet.keyframes_css,
                            anim_name,
                            progress,
                        );
                        if let Some(op_s) = kf.get("opacity") {
                            if let Ok(op) = op_s.trim().parse::<f64>() {
                                rule.opacity = Some(op);
                            }
                        }
                        if let Some(col) = kf.get("color") {
                            rule.color = Some(col.clone());
                            anim_color_or_bg = true;
                        }
                        if let Some(bg) = kf.get("background").or_else(|| kf.get("background-color")) {
                            rule.background = Some(bg.clone());
                            anim_color_or_bg = true;
                        }
                    }
                }
                if rule.opacity.map(|o| o < 0.05).unwrap_or(false) {
                    continue;
                }
                let animated_tone = if anim_color_or_bg {
                    rule.background
                        .as_deref()
                        .and_then(callout_tone_from_color)
                        .or_else(|| rule.color.as_deref().and_then(callout_tone_from_color))
                } else {
                    None
                };

                if rule.page_break_before {
                    out.push_str("\n:::pagebreak\n:::\n\n");
                }
                match tag.as_str() {
                    "html" | "body" | "main" | "article" | "header" | "footer" | "figure" => {
                        emit_blocks(children, ctx, out, depth);
                    }
                    "canvas" => {
                        emit_canvas_block(attrs, ctx, out);
                    }
                    "h1" => {
                        let txt = collapse_ws(&render_inline(children));
                        if !txt.is_empty() {
                            out.push_str(&format!("\n# {txt}\n\n"));
                        }
                    }
                    "h2" => {
                        let txt = collapse_ws(&render_inline(children));
                        if !txt.is_empty() {
                            out.push_str(&format!("\n## {txt}\n\n"));
                        }
                    }
                    "h3" | "h4" | "h5" | "h6" => {
                        let txt = collapse_ws(&render_inline(children));
                        if !txt.is_empty() {
                            out.push_str(&format!("\n### {txt}\n\n"));
                        }
                    }
                    "p" => {
                        let txt = collapse_ws(&render_inline(children));
                        if !txt.is_empty() {
                            if let Some(tone) = animated_tone.filter(|_| rule.background.is_some()) {
                                out.push_str(&format!("\n:::callout {tone}\n{txt}\n:::\n\n"));
                            } else {
                                out.push_str(&txt);
                                out.push_str("\n\n");
                            }
                        }
                    }
                    "hr" => out.push_str("\n---\n\n"),
                    "blockquote" => {
                        let txt = collapse_ws(&render_inline(children));
                        if !txt.is_empty() {
                            out.push_str(&format!("\n> {txt}\n\n"));
                        }
                    }
                    "pre" => {
                        let mut lang = String::new();
                        for ch in children {
                            if let Node::Elem { tag: ct, attrs: ca, .. } = ch {
                                if ct == "code" {
                                    if let Some(cls) = get_attr(ca, "class") {
                                        for tok in cls.split_whitespace() {
                                            if let Some(l) = tok.strip_prefix("language-").or_else(|| tok.strip_prefix("lang-")) {
                                                lang = l.to_string();
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let code = extract_plain_text(children);
                        out.push_str(&format!("\n```{lang}\n"));
                        out.push_str(code.trim_matches('\n'));
                        out.push_str("\n```\n\n");
                    }
                    "table" => emit_table(children, sheet, out),
                    "dl" => {
                        for ch in children {
                            if let Node::Elem { tag: dt_tag, children: dc, .. } = ch {
                                let txt = collapse_ws(&render_inline(dc));
                                if !txt.is_empty() {
                                    if dt_tag == "dt" {
                                        out.push_str(&format!("- **{txt}**\n"));
                                    } else if dt_tag == "dd" {
                                        out.push_str(&format!("  {txt}\n"));
                                    }
                                }
                            }
                        }
                        out.push('\n');
                    }
                    "ul" | "ol" => {
                        let ordered = tag == "ol";
                        let mut idx = 1usize;
                        for ch in children {
                            if let Node::Elem { tag: lt, children: lc, .. } = ch {
                                if lt == "li" {
                                    let txt = collapse_ws(&render_inline(lc));
                                    if !txt.is_empty() {
                                        if ordered {
                                            out.push_str(&format!("{idx}. {txt}\n"));
                                            idx += 1;
                                        } else {
                                            out.push_str(&format!("- {txt}\n"));
                                        }
                                    }
                                }
                            }
                        }
                        out.push('\n');
                    }
                    "img" => {
                        if let Some(src) = get_attr(attrs, "src") {
                            let alt = get_attr(attrs, "alt").unwrap_or("");
                            out.push_str("\n:::image\n");
                            out.push_str(&format!("src: {src}\n"));
                            if let Some(w) = get_attr(attrs, "width").and_then(|v| v.trim_end_matches("px").trim_end_matches("pt").parse::<u32>().ok()) {
                                out.push_str(&format!("width: {w}\n"));
                            }
                            if let Some(h) = get_attr(attrs, "height").and_then(|v| v.trim_end_matches("px").trim_end_matches("pt").parse::<u32>().ok()) {
                                out.push_str(&format!("height: {h}\n"));
                            }
                            if !alt.is_empty() {
                                out.push_str(&format!("caption: {alt}\n"));
                            }
                            out.push_str(":::\n\n");
                        }
                    }
                    "div" | "section" | "aside" => {
                        if rule.is_toc {
                            out.push_str("\n:::toc\n:::\n\n");
                            continue;
                        }
                        if rule.is_math {
                            let expr = extract_plain_text(children);
                            let expr_t = expr.trim();
                            if !expr_t.is_empty() {
                                out.push_str(&format!("\n:::math\n{expr_t}\n:::\n\n"));
                            }
                            continue;
                        }
                        if rule.is_callout || (rule.is_card && depth == 0 && !rule.display_flex) {
                            let txt = collapse_ws(&render_inline(children));
                            if !txt.is_empty() {
                                if rule.is_callout {
                                    let tone = animated_tone.unwrap_or("info");
                                    out.push_str(&format!("\n:::callout {tone}\n{txt}\n:::\n\n"));
                                } else if let Some(tone) = animated_tone {
                                    out.push_str(&format!("\n:::callout {tone}\n{txt}\n:::\n\n"));
                                } else {
                                    out.push_str(&format!("\n> {txt}\n\n"));
                                }
                            }
                            continue;
                        }
                        // Flex row / grid container -> native side-by-side `:::columns` (or `:::kpi` if metric cards!)
                        if rule.display_flex && depth == 0 {
                            let elem_kids: Vec<&Node> = children
                                .iter()
                                .filter(|c| matches!(c, Node::Elem { .. } | Node::RawSvg(_)))
                                .collect();
                            let all_kpi = !elem_kids.is_empty()
                                && elem_kids.iter().all(|c| {
                                    if let Node::Elem { tag: kt, attrs: ka, .. } = c {
                                        compute_rule(kt, ka, sheet).is_kpi
                                    } else {
                                        false
                                    }
                                });
                            if all_kpi {
                                out.push_str("\n:::kpi\n");
                                for k in elem_kids {
                                    if let Node::Elem { children: kc, .. } = k {
                                        let parts: Vec<String> = kc
                                            .iter()
                                            .filter_map(|n| {
                                                let t = collapse_ws(&extract_plain_text(std::slice::from_ref(n)));
                                                if t.is_empty() { None } else { Some(t) }
                                            })
                                            .collect();
                                        if parts.len() >= 2 {
                                            out.push_str(&format!("{} | {}\n", parts[0], parts[1]));
                                        } else if parts.len() == 1 {
                                            out.push_str(&format!("Metric | {}\n", parts[0]));
                                        }
                                    }
                                }
                                out.push_str(":::\n\n");
                                continue;
                            }
                            if elem_kids.len() >= 2 && elem_kids.len() <= 3 {
                                out.push_str(&format!("\n:::columns {}\n", elem_kids.len()));
                                for (k_idx, kid) in elem_kids.iter().enumerate() {
                                    if k_idx > 0 {
                                        out.push_str(":::col\n");
                                    }
                                    emit_blocks(std::slice::from_ref(*kid), ctx, out, depth + 1);
                                }
                                out.push_str(":::\n\n");
                                continue;
                            }
                        }
                        if has_block_children(children) {
                            emit_blocks(children, ctx, out, depth);
                        } else {
                            let txt = collapse_ws(&render_inline(children));
                            if !txt.is_empty() {
                                if let Some(tone) = animated_tone {
                                    out.push_str(&format!("\n:::callout {tone}\n{txt}\n:::\n\n"));
                                } else {
                                    out.push_str(&txt);
                                    out.push_str("\n\n");
                                }
                            }
                        }
                    }
                    _ => {
                        if has_block_children(children) {
                            emit_blocks(children, ctx, out, depth);
                        } else {
                            let txt = collapse_ws(&render_inline(children));
                            if !txt.is_empty() {
                                out.push_str(&txt);
                                out.push_str("\n\n");
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Compiles an HTML+CSS document into RattleDoc `.rdoc` source ready for layout & PDF emission.
pub fn html_to_rdoc(html: &str) -> String {
    html_to_rdoc_at_frame(html, 0.0)
}

/// Compiles an HTML+CSS document into RattleDoc `.rdoc` source evaluated at `frame_ms` milliseconds
/// for HTML5 `<canvas>`, Chart.js, 3D/WebGL scenes, and CSS `@keyframes` animations.
pub fn html_to_rdoc_at_frame(html: &str, frame_ms: f64) -> String {
    let nodes = parse_html_nodes(html);
    let mut sheet = Sheet::default();
    let mut scripts = Vec::new();
    let mut title = String::new();
    let mut canvas_count = 0usize;
    collect_styles_scripts_and_title(&nodes, &mut sheet, &mut scripts, &mut title, &mut canvas_count);

    let mut out = String::with_capacity(html.len() + 256);
    out.push_str("---\n");
    if !title.is_empty() {
        out.push_str(&format!("title: {title}\n"));
    }
    out.push_str(&format!(
        "page: {}\n",
        sheet.page_size.as_deref().unwrap_or("a4")
    ));
    if let Some(m) = &sheet.page_margin {
        out.push_str(&format!("margin: {m}\n"));
    }
    if let Some(th) = &sheet.theme {
        out.push_str(&format!("theme: {th}\n"));
    }
    if let Some(p) = &sheet.primary {
        out.push_str(&format!("primary: {p}\n"));
    }
    if let Some(a) = &sheet.accent {
        out.push_str(&format!("accent: {a}\n"));
    }
    if let Some(h) = &sheet.header {
        out.push_str(&format!("header: {h}\n"));
    }
    if let Some(f) = &sheet.footer {
        out.push_str(&format!("footer: {f}\n"));
    }
    out.push_str("---\n\n");

    let ctx = HtmlCtx {
        sheet: &sheet,
        scripts: &scripts,
        canvas_count,
        frame_ms,
    };
    emit_blocks(&nodes, &ctx, &mut out, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_html_invoice_with_flex_table_svg_and_entities() {
        let html = r##"<!DOCTYPE html>
<html><head><title>HTML Invoice</title>
<style>@page { size: a4; margin: 14mm; } .row { display: flex; } .num { text-align: right; }</style>
</head><body>
  <svg viewBox="0 0 40 40"><rect x="0" y="0" width="40" height="40" rx="8" fill="#2563EB"/></svg>
  <h1>Tax Invoice</h1>
  <div class="row"><div><strong>Seller:</strong> Acme</div><div><strong>Buyer:</strong> Beta</div></div>
  <table><thead><tr><th>Item</th><th class="num">Total</th></tr></thead>
  <tbody><tr><td>API Platform</td><td class="num">&#8377;1,50,000.00</td></tr></tbody></table>
</body></html>"##;
        let rdoc = html_to_rdoc(html);
        assert!(rdoc.contains("title: HTML Invoice"));
        assert!(rdoc.contains(":::svg"));
        assert!(rdoc.contains(":::columns 2"));
        assert!(rdoc.contains(":::col"));
        assert!(rdoc.contains("₹1,50,000.00"));
        assert!(rdoc.contains("---:"));
    }

    #[test]
    fn compiles_html_canvas_2d_chartjs_and_webgl_into_rdoc_blocks() {
        let html = r##"<!DOCTYPE html>
<html><head><title>Graphics Report</title></head><body>
  <h1>Live Graphics</h1>
  <canvas id="revChart" width="520" height="240" data-caption="Quarterly Revenue"></canvas>
  <canvas id="wave2d" width="480" height="180" data-caption="Signal Wave"></canvas>
  <canvas id="surf3d" width="500" height="260" data-mode="3d" data-scene="torus" data-title="Flux Torus" data-palette="cobalt" data-yaw="45" data-pitch="25"></canvas>
  <script>
    const c1 = document.getElementById('revChart').getContext('2d');
    new Chart(c1, {
      type: 'bar',
      data: {
        labels: ['Q1', 'Q2', 'Q3', 'Q4'],
        datasets: [{ label: 'ARR', data: [120, 180, 260, 340], backgroundColor: '#2563EB' }]
      }
    });
  </script>
  <script>
    const ctx = document.getElementById('wave2d').getContext('2d');
    ctx.fillStyle = '#0F172A';
    ctx.fillRect(0, 0, 480, 180);
    ctx.fillStyle = '#FFFFFF';
    ctx.fillText('Frame ' + frame, 16, 28);
  </script>
</body></html>"##;
        let rdoc = html_to_rdoc_at_frame(html, 500.0);
        assert!(rdoc.contains(":::chartjs\n"));
        assert!(rdoc.contains("caption: Quarterly Revenue"));
        assert!(rdoc.contains("labels: ['Q1', 'Q2', 'Q3', 'Q4']"));
        assert!(rdoc.contains(":::canvas\n"));
        assert!(rdoc.contains("frame: 500\n"));
        assert!(rdoc.contains("caption: Signal Wave"));
        assert!(rdoc.contains("ctx.fillRect(0, 0, 480, 180);"));
        assert!(rdoc.contains(":::3d\n"));
        assert!(rdoc.contains("scene: torus\n"));
        assert!(rdoc.contains("title: Flux Torus\n"));
        assert!(rdoc.contains("palette: cobalt\n"));
        assert!(rdoc.contains("yaw: 45\n"));
        assert!(rdoc.contains("pitch: 25\n"));

        // Verify full end-to-end compilation through img_embed!
        let (rewritten, assets) = crate::img_embed::extract_rich_content_at_frame(&rdoc, None, None, None, None, 500.0);
        assert_eq!(assets.slots.len(), 3);
        assert!(rewritten.contains(":::media\nid: 0\n"));
        assert!(rewritten.contains(":::media\nid: 1\n"));
        assert!(rewritten.contains(":::media\nid: 2\n"));
    }

    #[test]
    fn compiles_application_chart_json_and_webgl_script_detection() {
        let html = r##"<!DOCTYPE html>
<html><body>
  <canvas id="donut1" width="400" height="220"></canvas>
  <canvas id="mesh1" width="440" height="240"></canvas>
  <script type="application/chart+json" data-for="donut1">
    { "type": "doughnut", "data": { "labels": ["A", "B"], "datasets": [{ "data": [60, 40] }] } }
  </script>
  <script>
    const gl = document.getElementById('mesh1').getContext('webgl');
    const geo = new THREE.IcosahedronGeometry(1, 0);
  </script>
</body></html>"##;
        let rdoc = html_to_rdoc_at_frame(html, 250.0);
        assert!(rdoc.contains(":::chartjs\n"));
        assert!(rdoc.contains("\"doughnut\""));
        assert!(rdoc.contains(":::3d\n"));
        assert!(rdoc.contains("scene: icosahedron\n"));
    }

    #[test]
    fn evaluates_css_keyframes_at_frame_0_vs_frame_500() {
        let html = r##"<!DOCTYPE html>
<html><head><style>
@keyframes fadeIn {
  from { opacity: 0; }
  to { opacity: 1; }
}
@keyframes statusShift {
  from { background: #EF4444; }
  to { background: #10B981; }
}
.delayed-banner {
  animation: fadeIn 1000ms ease-out 600ms forwards;
}
.status-box {
  animation: statusShift 1000ms linear;
}
</style></head><body>
  <div class="delayed-banner">Revealed After Delay</div>
  <div class="status-box callout">Pipeline Status</div>
</body></html>"##;
        // At frame_ms = 0.0 -> settles to final visible state (progress = 1.0)
        let rdoc_static = html_to_rdoc_at_frame(html, 0.0);
        assert!(rdoc_static.contains("Revealed After Delay"));
        assert!(rdoc_static.contains(":::callout success\nPipeline Status"));

        // At frame_ms = 500.0 -> delayed-banner has delay=600ms so progress=0.0 -> opacity=0 -> skipped!
        // Meanwhile status-box at progress=0.5 steps to end color (#10B981 -> success), while at 200ms it is #EF4444 -> warn!
        let rdoc_500 = html_to_rdoc_at_frame(html, 500.0);
        assert!(!rdoc_500.contains("Revealed After Delay"));
        assert!(rdoc_500.contains(":::callout success\nPipeline Status"));

        let rdoc_200 = html_to_rdoc_at_frame(html, 200.0);
        assert!(!rdoc_200.contains("Revealed After Delay"));
        assert!(rdoc_200.contains(":::callout warn\nPipeline Status"));
    }
}
