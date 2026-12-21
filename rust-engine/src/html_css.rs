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

fn parse_css_declarations(decls: &str, rule: &mut CssRule) {
    for part in decls.split(';') {
        if let Some((k, v)) = part.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_ascii_lowercase();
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
        // Match balanced braces so nested `@page { @bottom-center { content: ... } }` parses cleanly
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

fn collect_styles_and_title(nodes: &[Node], sheet: &mut Sheet, title: &mut String) {
    for node in nodes {
        if let Node::Elem { tag, children, .. } = node {
            if tag == "style" {
                let css = extract_plain_text(children);
                parse_stylesheet(&css, sheet);
            } else if tag == "title" && title.is_empty() {
                *title = collapse_ws(&extract_plain_text(children));
            } else {
                collect_styles_and_title(children, sheet, title);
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
                | "blockquote" | "pre" | "hr" | "img" | "figure"
        ),
        Node::Text(_) => false,
    })
}

fn emit_blocks(nodes: &[Node], sheet: &Sheet, out: &mut String, depth: usize) {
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
                let rule = compute_rule(tag, attrs, sheet);
                if rule.page_break_before {
                    out.push_str("\n:::pagebreak\n:::\n\n");
                }
                match tag.as_str() {
                    "html" | "body" | "main" | "article" | "header" | "footer" | "figure" => {
                        emit_blocks(children, sheet, out, depth);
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
                            out.push_str(&txt);
                            out.push_str("\n\n");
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
                                    out.push_str(&format!("\n:::callout info\n{txt}\n:::\n\n"));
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
                                    emit_blocks(std::slice::from_ref(*kid), sheet, out, depth + 1);
                                }
                                out.push_str(":::\n\n");
                                continue;
                            }
                        }
                        if has_block_children(children) {
                            emit_blocks(children, sheet, out, depth);
                        } else {
                            let txt = collapse_ws(&render_inline(children));
                            if !txt.is_empty() {
                                out.push_str(&txt);
                                out.push_str("\n\n");
                            }
                        }
                    }
                    _ => {
                        if has_block_children(children) {
                            emit_blocks(children, sheet, out, depth);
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
    let nodes = parse_html_nodes(html);
    let mut sheet = Sheet::default();
    let mut title = String::new();
    collect_styles_and_title(&nodes, &mut sheet, &mut title);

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

    emit_blocks(&nodes, &sheet, &mut out, 0);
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
}
