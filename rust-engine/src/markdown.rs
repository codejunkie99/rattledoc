//! First-Class GitHub Flavored Markdown (GFM) Compiler & Universal Footnote Processor.
//! Drop ANY `.md` file, Notion/Obsidian note, README, or LLM Markdown output directly into
//! RattleDoc (`rattledoc doc.md out.pdf` / `--md` / `/v1/render/markdown` / MCP `render_markdown`)
//! to get a publication-grade PDF with:
//! - Automatic YAML frontmatter & title/footer detection
//! - GitHub Alerts (`> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`)
//! - `[TOC]` / `<!-- toc -->` / `toc: true` -> clickable Auto-TOC + PDF `/Outlines` bookmarks
//! - Footnotes (`[^1]` inline + `[^1]: definition`) -> superscript citations + clean Footnotes section
//! - Display math (`$$...$$`) -> native 2D vector equations + inline `$...$` Unicode math
//! - Fenced code blocks (` ```lang `) -> multi-language syntax-highlighted PDF code blocks

use std::collections::HashMap;

fn num_to_superscript(n: usize) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
            '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
            other => other,
        })
        .collect()
}

/// Process Markdown/RattleDoc footnotes (`[^id]` inline refs + `[^id]: definition` blocks).
/// Works universally across both `.md` and `.rdoc` inputs while ignoring code fences.
pub fn preprocess_footnotes(src: &str) -> String {
    if !src.contains("[^") {
        return src.to_string();
    }

    // Pass 1: extract `[^id]: definition` lines (preserving order) and remove them from main body
    let lines: Vec<&str> = src.lines().collect();
    let mut defs: HashMap<String, String> = HashMap::new();
    let mut def_order: Vec<String> = Vec::new();
    let mut body_lines: Vec<String> = Vec::with_capacity(lines.len());

    let mut i = 0usize;
    let mut in_code = false;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            body_lines.push(line.to_string());
            i += 1;
            continue;
        }
        if !in_code && trimmed.starts_with("[^") {
            if let Some(close) = trimmed.find("]:") {
                let key = trimmed[2..close].trim().to_string();
                if !key.is_empty() && !key.contains(' ') {
                    let mut val = trimmed[close + 2..].trim().to_string();
                    i += 1;
                    // Collect indented continuation lines (2+ spaces or tab)
                    while i < lines.len() {
                        let next = lines[i];
                        if (next.starts_with("  ") || next.starts_with('\t')) && !next.trim().is_empty() {
                            if !val.is_empty() {
                                val.push(' ');
                            }
                            val.push_str(next.trim());
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    if !defs.contains_key(&key) {
                        def_order.push(key.clone());
                    }
                    defs.insert(key, val);
                    continue;
                }
            }
        }
        body_lines.push(line.to_string());
        i += 1;
    }

    if defs.is_empty() {
        return src.to_string();
    }

    // Pass 2: assign sequential 1-based numbers in order of citation and replace inline `[^key]`
    let mut key_to_num: HashMap<String, usize> = HashMap::new();
    let mut cited_order: Vec<String> = Vec::new();
    let mut out = String::with_capacity(src.len() + 256);
    in_code = false;

    for line in &body_lines {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_code || !line.contains("[^") {
            out.push_str(line);
            out.push('\n');
            continue;
        }

        let bytes = line.as_bytes();
        let mut p = 0usize;
        let mut in_inline_code = false;
        while p < bytes.len() {
            if bytes[p] == b'`' {
                in_inline_code = !in_inline_code;
                out.push('`');
                p += 1;
                continue;
            }
            if !in_inline_code && bytes[p] == b'[' && p + 2 < bytes.len() && bytes[p + 1] == b'^' {
                if let Some(rel_end) = line[p + 2..].find(']') {
                    let key = &line[p + 2..p + 2 + rel_end];
                    if defs.contains_key(key) {
                        let num = if let Some(&n) = key_to_num.get(key) {
                            n
                        } else {
                            let n = cited_order.len() + 1;
                            key_to_num.insert(key.to_string(), n);
                            cited_order.push(key.to_string());
                            n
                        };
                        out.push_str(&num_to_superscript(num));
                        p = p + 2 + rel_end + 1;
                        continue;
                    }
                }
            }
            let ch = line[p..].chars().next().unwrap();
            out.push(ch);
            p += ch.len_utf8();
        }
        out.push('\n');
    }

    // Include any uncited definitions at the end in definition order
    for key in def_order {
        if !key_to_num.contains_key(&key) {
            let n = cited_order.len() + 1;
            key_to_num.insert(key.clone(), n);
            cited_order.push(key);
        }
    }

    // Emit clean Footnotes block at end of document
    out.push_str("\n---\n\n### Footnotes\n\n");
    for (idx, key) in cited_order.iter().enumerate() {
        if let Some(val) = defs.get(key) {
            let num = idx + 1;
            out.push_str(&format!("{num}. {val}\n"));
        }
    }

    out
}

/// Rewrite single-line and multi-line `$$...$$` display math blocks into `:::math ... :::`
/// and apply inline `$...$` Unicode math expansion across prose/tables/bullets (skipping code blocks).
pub fn preprocess_math_blocks(src: &str) -> String {
    if !src.contains('$') {
        return src.to_string();
    }
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::with_capacity(src.len() + 128);
    let mut i = 0usize;
    let mut in_code = false;
    let mut in_frontmatter = false;

    if lines.first().map(|l| l.trim() == "---").unwrap_or(false) {
        in_frontmatter = true;
        out.push_str(lines[0]);
        out.push('\n');
        i = 1;
    }

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        if in_frontmatter {
            out.push_str(line);
            out.push('\n');
            if trimmed == "---" {
                in_frontmatter = false;
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }
        if in_code {
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }

        // Single-line display math: `$$ E = mc^2 $$`
        if trimmed.starts_with("$$") && trimmed.ends_with("$$") && trimmed.len() > 4 {
            let expr = trimmed[2..trimmed.len() - 2].trim();
            out.push_str(":::math\n");
            out.push_str(expr);
            out.push_str("\n:::\n");
            i += 1;
            continue;
        }

        // Multi-line display math: `$$` ... `$$`
        if trimmed == "$$" || (trimmed.starts_with("$$") && !trimmed[2..].contains("$$")) {
            let mut buf = String::new();
            let first_rest = trimmed[2..].trim();
            if !first_rest.is_empty() {
                buf.push_str(first_rest);
                buf.push(' ');
            }
            i += 1;
            while i < lines.len() {
                let lt = lines[i].trim();
                if lt == "$$" {
                    i += 1;
                    break;
                }
                if let Some(before) = lt.strip_suffix("$$") {
                    if !before.trim().is_empty() {
                        buf.push_str(before.trim());
                    }
                    i += 1;
                    break;
                }
                buf.push_str(lt);
                buf.push(' ');
                i += 1;
            }
            out.push_str(":::math\n");
            out.push_str(buf.trim());
            out.push_str("\n:::\n");
            continue;
        }

        // Inline `$...$` expansion (currency-safe!)
        out.push_str(&crate::math_render::expand_inline_math_line(line));
        out.push('\n');
        i += 1;
    }

    out
}

/// Convert any standard GitHub Flavored Markdown document into crisp RattleDoc `.rdoc`.
/// Supports YAML frontmatter, GitHub Alerts (`> [!NOTE]`/`TIP`/`IMPORTANT`/`WARNING`/`CAUTION`),
/// `[TOC]` / `<!-- toc -->` / `toc: true`, GFM tables, checkboxes, footnotes, display/inline math,
/// fenced code blocks, horizontal rules, images, and links.
pub fn markdown_to_rdoc(md: &str, force_toc: bool) -> String {
    let trimmed_all = md.trim_start_matches('\u{feff}');
    let lines: Vec<&str> = trimmed_all.lines().collect();

    let mut fm_lines: Vec<String> = Vec::new();
    let mut has_fm = false;
    let mut has_title = false;
    let mut has_footer = false;
    let mut has_theme = false;
    let mut has_page = false;
    let mut want_toc = force_toc;
    let mut body_start = 0usize;

    if lines.first().map(|l| l.trim() == "---").unwrap_or(false) {
        let mut j = 1usize;
        while j < lines.len() {
            if lines[j].trim() == "---" {
                has_fm = true;
                body_start = j + 1;
                break;
            }
            let l = lines[j];
            if let Some((k, v)) = l.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                let vl = v.trim().trim_matches('"').trim_matches('\'');
                match kl.as_str() {
                    "title" => { has_title = true; fm_lines.push(format!("title: {vl}")); }
                    "subtitle" | "author" | "date" | "header" | "watermark" | "primary" | "accent" | "bg" | "surface" | "text" => {
                        fm_lines.push(format!("{kl}: {vl}"));
                    }
                    "footer" => { has_footer = true; fm_lines.push(format!("footer: {vl}")); }
                    "theme" => { has_theme = true; fm_lines.push(format!("theme: {vl}")); }
                    "page" => { has_page = true; fm_lines.push(format!("page: {vl}")); }
                    "toc" => {
                        if vl.eq_ignore_ascii_case("true") || vl == "1" || vl.eq_ignore_ascii_case("yes") {
                            want_toc = true;
                        }
                    }
                    _ => {
                        fm_lines.push(l.to_string());
                    }
                }
            }
            j += 1;
        }
    }

    // Auto-extract document title from first `# H1` if frontmatter didn't specify one
    let mut auto_title = String::new();
    if !has_title {
        let mut in_c = false;
        for &l in &lines[body_start..] {
            let t = l.trim();
            if t.starts_with("```") {
                in_c = !in_c;
                continue;
            }
            if !in_c {
                if let Some(h1) = t.strip_prefix("# ") {
                    auto_title = h1.trim().to_string();
                    break;
                }
            }
        }
    }

    let mut out = String::with_capacity(md.len() + 512);
    out.push_str("---\n");
    if !has_fm {
        out.push_str("mode: report\n");
    }
    if !has_page {
        out.push_str("page: a4\n");
    }
    if !has_theme {
        out.push_str("theme: slate\n");
    }
    if !has_title && !auto_title.is_empty() {
        out.push_str(&format!("title: {}\n", auto_title));
    }
    if !has_footer {
        let ftitle = if !auto_title.is_empty() {
            format!("{auto_title} · Page {{page}} of {{pages}}")
        } else {
            "Page {page} of {pages}".to_string()
        };
        out.push_str(&format!("footer: {ftitle}\n"));
    }
    for fl in &fm_lines {
        out.push_str(fl);
        out.push('\n');
    }
    out.push_str("---\n\n");

    let body = &lines[body_start..];
    let mut inserted_toc = false;
    let body_has_explicit_toc = body.iter().any(|l| {
        let t = l.trim();
        t.eq_ignore_ascii_case("[TOC]")
            || t.eq_ignore_ascii_case("[[_TOC_]]")
            || t.eq_ignore_ascii_case("<!-- toc -->")
            || t.eq_ignore_ascii_case(":::toc")
    });

    if want_toc && !body_has_explicit_toc {
        out.push_str(":::toc\n:::\n\n");
        inserted_toc = true;
    }

    let mut i = 0usize;
    let mut in_code = false;
    while i < body.len() {
        let line = body[i];
        let trimmed = line.trim();

        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }
        if in_code {
            out.push_str(line);
            out.push('\n');
            i += 1;
            continue;
        }

        // `[TOC]`, `[[_TOC_]]`, or `<!-- toc -->`
        if trimmed.eq_ignore_ascii_case("[TOC]")
            || trimmed.eq_ignore_ascii_case("[[_TOC_]]")
            || trimmed.eq_ignore_ascii_case("<!-- toc -->")
        {
            if !inserted_toc {
                out.push_str(":::toc\n:::\n\n");
                inserted_toc = true;
            }
            i += 1;
            continue;
        }

        // Page break comment `<!-- pagebreak -->` or `\newpage`
        if trimmed.eq_ignore_ascii_case("<!-- pagebreak -->")
            || trimmed.eq_ignore_ascii_case("\\newpage")
            || trimmed.eq_ignore_ascii_case("\\pagebreak")
        {
            out.push_str("===\n");
            i += 1;
            continue;
        }

        // GitHub Alerts: `> [!NOTE]`, `> [!TIP]`, `> [!IMPORTANT]`, `> [!WARNING]`, `> [!CAUTION]`
        if let Some(qrest) = trimmed.strip_prefix('>') {
            let qt = qrest.trim();
            let alert = if qt.eq_ignore_ascii_case("[!NOTE]") {
                Some(("info", "Note"))
            } else if qt.eq_ignore_ascii_case("[!TIP]") {
                Some(("success", "Tip"))
            } else if qt.eq_ignore_ascii_case("[!IMPORTANT]") {
                Some(("info", "Important"))
            } else if qt.eq_ignore_ascii_case("[!WARNING]") {
                Some(("warn", "Warning"))
            } else if qt.eq_ignore_ascii_case("[!CAUTION]") {
                Some(("warn", "Caution"))
            } else {
                None
            };
            if let Some((tone, title)) = alert {
                let mut alert_body = Vec::new();
                i += 1;
                while i < body.len() {
                    let lt = body[i].trim();
                    if let Some(qr) = lt.strip_prefix('>') {
                        let c = qr.trim();
                        if !c.is_empty() {
                            alert_body.push(c.to_string());
                        }
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push_str(&format!(":::callout {tone}\ntitle: {title}\n"));
                out.push_str(&alert_body.join(" "));
                out.push_str("\n:::\n\n");
                continue;
            }
        }

        // Normalize `####` / `#####` / `######` headings cleanly to `###`
        if trimmed.starts_with("#### ") || trimmed.starts_with("##### ") || trimmed.starts_with("###### ") {
            let text = trimmed.trim_start_matches('#').trim();
            out.push_str(&format!("### **{text}**\n"));
            i += 1;
            continue;
        }

        out.push_str(line);
        out.push('\n');
        i += 1;
    }

    out
}

pub fn is_markdown_path(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    l.ends_with(".md") || l.ends_with(".markdown") || l.ends_with(".mdx")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_github_alerts_toc_and_footnotes() {
        let md = "# Architecture Spec\n\n[TOC]\n\n> [!WARNING]\n> Always pin deterministic builds.[^1]\n\n## Core Engine\n\nRuns in $O(n)$ time.\n\n[^1]: Verified with 86 theorems.\n";
        let rdoc = markdown_to_rdoc(md, false);
        let with_fn = preprocess_footnotes(&rdoc);
        assert!(with_fn.contains(":::toc"));
        assert!(with_fn.contains(":::callout warn\ntitle: Warning"));
        assert!(with_fn.contains("Always pin deterministic builds.¹"));
        assert!(with_fn.contains("### Footnotes"));
        assert!(with_fn.contains("1. Verified with 86 theorems."));
    }
}
