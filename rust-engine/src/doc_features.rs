//! Universal Long-Form Document Features:
//! - Automatic heading extraction & PDF `/Outlines` (clickable sidebar bookmarks in Preview/Acrobat/Chrome)
//! - Two-pass `:::toc` Auto-Generated Table of Contents with exact rendered page numbers
//! - Internal `/GoTo` PDF link annotations so clicking any TOC entry jumps straight to the heading

use crate::rt_core::model::{DisplayList, DisplayOp, FontId};

#[derive(Clone, Debug)]
pub struct DocHeading {
    pub level: u8, // 1 = H1, 2 = H2, 3 = H3
    pub title: String,
    pub page_idx: usize,
    pub y_cpt: u32,
}

#[derive(Clone, Debug)]
pub struct InternalLink {
    pub match_text: String,
    pub target_page_idx: usize,
    pub target_y_cpt: u32,
}

/// Strip basic inline markdown markers (`**`, `*`, `` ` ``) to compare plain rendered heading text.
fn strip_inline_md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '`' => continue,
            '[' => {
                // Keep link label in `[Label](url)`
                let mut label = String::new();
                let mut closed = false;
                while let Some(&nc) = chars.peek() {
                    chars.next();
                    if nc == ']' {
                        closed = true;
                        break;
                    }
                    label.push(nc);
                }
                if closed && chars.peek() == Some(&'(') {
                    chars.next();
                    let mut depth = 1usize;
                    while let Some(uc) = chars.next() {
                        if uc == '(' {
                            depth += 1;
                        } else if uc == ')' {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                    out.push_str(&label);
                } else {
                    out.push('[');
                    out.push_str(&label);
                    if closed {
                        out.push(']');
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// Extract ordered Markdown/RattleDoc headings (`#`, `##`, `###`) from source while ignoring
/// YAML frontmatter, fenced code blocks, and directive blocks (`:::...:::`).
pub fn extract_source_headings(rdoc: &str) -> Vec<(u8, String)> {
    let mut out = Vec::new();
    let lines: Vec<&str> = rdoc.lines().collect();
    let mut i = 0usize;

    // Skip optional YAML frontmatter
    if lines.first().map(|l| l.trim() == "---").unwrap_or(false) {
        i = 1;
        while i < lines.len() {
            if lines[i].trim() == "---" {
                i += 1;
                break;
            }
            i += 1;
        }
    }

    let mut in_code = false;
    let mut directive_depth: usize = 0;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            i += 1;
            continue;
        }
        if in_code {
            i += 1;
            continue;
        }
        if trimmed == ":::" {
            directive_depth = directive_depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if trimmed.starts_with(":::") {
            // Allow headings inside `:::columns` / `:::col`, skip inside callout/table/cover/toc/math/svg
            let lower = trimmed.to_ascii_lowercase();
            if !(lower.starts_with(":::columns") || lower == ":::col") {
                directive_depth += 1;
            }
            i += 1;
            continue;
        }
        if directive_depth > 0 {
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            let t = strip_inline_md(rest);
            if !t.is_empty() && !t.eq_ignore_ascii_case("table of contents") {
                out.push((3, t));
            }
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            let t = strip_inline_md(rest);
            if !t.is_empty() && !t.eq_ignore_ascii_case("table of contents") {
                out.push((2, t));
            }
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            let t = strip_inline_md(rest);
            if !t.is_empty() && !t.eq_ignore_ascii_case("table of contents") {
                out.push((1, t));
            }
        }
        i += 1;
    }

    out
}

/// Match extracted source headings to their exact rendered `(page_idx, y_cpt)` inside `DisplayList`.
pub fn resolve_heading_positions(rdoc: &str, dl: &DisplayList) -> Vec<DocHeading> {
    let raw = extract_source_headings(rdoc);
    if raw.is_empty() {
        return Vec::new();
    }

    // Gather all rendered bold/heading text ops in page order: (page_idx, baseline_y, font_size_cpt, text)
    let mut candidates: Vec<(usize, u32, u32, String)> = Vec::new();
    for (p_idx, page) in dl.pages.iter().enumerate() {
        for op in &page.ops {
            if let DisplayOp::DrawText {
                baseline_y,
                font,
                font_size_cpt,
                text,
                ..
            } = *op
            {
                if matches!(font, FontId::SansBold) && font_size_cpt >= 1100 {
                    let s = String::from_utf8_lossy(dl.text.slice(text)).trim().to_string();
                    if !s.is_empty() {
                        candidates.push((p_idx, baseline_y, font_size_cpt, s));
                    }
                }
            }
        }
    }

    let mut resolved = Vec::with_capacity(raw.len());
    let mut cursor = 0usize;

    for (level, title) in raw {
        let mut found: Option<(usize, u32)> = None;
        let t_norm = title.trim();
        // Search forward from cursor so duplicate section names map in true document order
        for (idx, (p_idx, y_cpt, _fsize, text)) in candidates.iter().enumerate().skip(cursor) {
            if text == t_norm
                || t_norm.starts_with(text.as_str()) && text.len() >= 6
                || text.starts_with(t_norm) && t_norm.len() >= 4
            {
                found = Some((*p_idx, *y_cpt));
                cursor = idx + 1;
                break;
            }
        }
        if let Some((page_idx, y_cpt)) = found {
            resolved.push(DocHeading {
                level,
                title,
                page_idx,
                y_cpt,
            });
        }
    }

    resolved
}

/// Returns true if the source contains a `:::toc` block directive.
pub fn has_toc_directive(rdoc: &str) -> bool {
    let mut in_code = false;
    for line in rdoc.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if !in_code
            && (t.eq_ignore_ascii_case(":::toc")
                || t.to_ascii_lowercase().starts_with(":::toc "))
        {
            return true;
        }
    }
    false
}

/// Expand `:::toc` directives in `.rdoc` using either placeholder page numbers (pass 1)
/// or exact resolved heading page numbers (pass 2), returning `(expanded_rdoc, internal_links)`.
pub fn expand_toc_directive(
    rdoc: &str,
    resolved: Option<&[DocHeading]>,
) -> (String, Vec<InternalLink>) {
    let source_headings = extract_source_headings(rdoc);
    let mut internal_links = Vec::new();
    let mut out = String::with_capacity(rdoc.len() + 1024);

    let lines: Vec<&str> = rdoc.lines().collect();
    let mut i = 0usize;
    let mut in_code = false;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            out.push_str(lines[i]);
            out.push('\n');
            i += 1;
            continue;
        }
        if !in_code
            && (trimmed.eq_ignore_ascii_case(":::toc")
                || trimmed.to_ascii_lowercase().starts_with(":::toc "))
        {
            let mut toc_title = "Table of Contents".to_string();
            let mut max_depth: u8 = 3;
            // Check inline title like `:::toc Contents`
            let rest = trimmed[6..].trim();
            if !rest.is_empty() {
                toc_title = rest.to_string();
            }
            // Consume optional key:value lines until `:::` (if block form is used)
            let mut j = i + 1;
            let mut consumed_block = false;
            while j < lines.len() {
                let lt = lines[j].trim();
                if lt == ":::" {
                    consumed_block = true;
                    j += 1;
                    break;
                }
                if let Some((k, v)) = lt.split_once(':') {
                    let kl = k.trim().to_ascii_lowercase();
                    if kl == "title" {
                        toc_title = v.trim().to_string();
                        j += 1;
                        continue;
                    } else if kl == "depth" || kl == "max_depth" {
                        if let Ok(d) = v.trim().parse::<u8>() {
                            max_depth = d.clamp(1, 3);
                        }
                        j += 1;
                        continue;
                    }
                }
                break;
            }
            if consumed_block {
                i = j;
            } else {
                i += 1;
            }

            // Emit a clean styled TOC section as a 2-column RattleDoc table (Section | Page)
            out.push_str(&format!("## {}\n\n", toc_title));
            out.push_str(":::table\nalign: l,r\nSection | Page\n");

            if let Some(headings) = resolved {
                for h in headings.iter().filter(|h| h.level <= max_depth) {
                    let indent = match h.level {
                        1 => "",
                        2 => "   ",
                        _ => "      ",
                    };
                    let clean_t = h.title.replace('|', "/");
                    let page_num = h.page_idx + 1;
                    let label_cell = if h.level == 1 {
                        format!("**{clean_t}**")
                    } else {
                        format!("{indent}{clean_t}")
                    };
                    out.push_str(&format!("{label_cell} | {page_num}\n"));
                    internal_links.push(InternalLink {
                        match_text: clean_t,
                        target_page_idx: h.page_idx,
                        target_y_cpt: h.y_cpt,
                    });
                }
            } else {
                for (lvl, title) in source_headings.iter().filter(|(l, _)| *l <= max_depth) {
                    let indent = match lvl {
                        1 => "",
                        2 => "   ",
                        _ => "      ",
                    };
                    let clean_t = title.replace('|', "/");
                    let label_cell = if *lvl == 1 {
                        format!("**{clean_t}**")
                    } else {
                        format!("{indent}{clean_t}")
                    };
                    out.push_str(&format!("{label_cell} | 00\n"));
                }
            }
            out.push_str(":::\n\n");
            continue;
        }

        out.push_str(lines[i]);
        out.push('\n');
        i += 1;
    }

    (out, internal_links)
}

/// Encode a UTF-8 string as a PDF UTF-16BE hex string `<FEFF...>` so bookmarks support every Unicode script.
pub fn encode_pdf_utf16be_hex(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 4 + 6);
    out.push_str("<FEFF");
    for unit in s.encode_utf16() {
        use std::fmt::Write;
        let _ = write!(&mut out, "{:04X}", unit);
    }
    out.push('>');
    out
}

/// Emits ISO 32000-1 PDF `/Outlines` hierarchical bookmark objects and returns the root Outline object ID.
pub fn emit_pdf_outlines(
    headings: &[DocHeading],
    page_ids: &[u32],
    page_heights_cpt: &[u32],
    next_id: &mut u32,
) -> Option<(u32, Vec<(u32, Vec<u8>)>)> {
    if headings.is_empty() || page_ids.is_empty() {
        return None;
    }

    let root_id = *next_id;
    *next_id += 1;

    // Build a flat-or-2-level clean tree: H1 nodes are top-level; H2/H3 nest under the latest H1 (or root if none)
    let mut item_ids: Vec<u32> = Vec::with_capacity(headings.len());
    for _ in headings {
        item_ids.push(*next_id);
        *next_id += 1;
    }

    // Assign parent index (None = root) for each heading based on heading level stack
    let mut parents: Vec<Option<usize>> = vec![None; headings.len()];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); headings.len()];
    let mut root_children: Vec<usize> = Vec::new();
    let mut stack: Vec<(u8, usize)> = Vec::new(); // (level, heading_idx)

    for (idx, h) in headings.iter().enumerate() {
        while let Some(&(top_lvl, _)) = stack.last() {
            if top_lvl >= h.level {
                stack.pop();
            } else {
                break;
            }
        }
        if let Some(&(_, parent_idx)) = stack.last() {
            parents[idx] = Some(parent_idx);
            children[parent_idx].push(idx);
        } else {
            parents[idx] = None;
            root_children.push(idx);
        }
        stack.push((h.level, idx));
    }

    if root_children.is_empty() {
        return None;
    }

    let mut objs: Vec<(u32, Vec<u8>)> = Vec::with_capacity(headings.len() + 1);

    // Root /Outlines object
    let first_root = item_ids[*root_children.first().unwrap()];
    let last_root = item_ids[*root_children.last().unwrap()];
    let root_body = format!(
        "<< /Type /Outlines /First {first_root} 0 R /Last {last_root} 0 R /Count {} >>",
        headings.len()
    );
    objs.push((root_id, root_body.into_bytes()));

    // Helper to count descendants (positive = open by default)
    fn count_desc(idx: usize, children: &[Vec<usize>]) -> usize {
        let mut c = children[idx].len();
        for &ch in &children[idx] {
            c += count_desc(ch, children);
        }
        c
    }

    for (idx, h) in headings.iter().enumerate() {
        let my_id = item_ids[idx];
        let parent_obj_id = match parents[idx] {
            Some(pidx) => item_ids[pidx],
            None => root_id,
        };
        let siblings: &[usize] = match parents[idx] {
            Some(pidx) => &children[pidx],
            None => &root_children,
        };
        let pos = siblings.iter().position(|&x| x == idx).unwrap_or(0);
        let prev_kv = if pos > 0 {
            format!(" /Prev {} 0 R", item_ids[siblings[pos - 1]])
        } else {
            String::new()
        };
        let next_kv = if pos + 1 < siblings.len() {
            format!(" /Next {} 0 R", item_ids[siblings[pos + 1]])
        } else {
            String::new()
        };
        let child_kv = if !children[idx].is_empty() {
            let f = item_ids[*children[idx].first().unwrap()];
            let l = item_ids[*children[idx].last().unwrap()];
            let cnt = count_desc(idx, &children);
            format!(" /First {f} 0 R /Last {l} 0 R /Count {cnt}")
        } else {
            String::new()
        };

        let p_idx = h.page_idx.min(page_ids.len() - 1);
        let target_page_id = page_ids[p_idx];
        let ph_cpt = page_heights_cpt.get(p_idx).copied().unwrap_or(84189);
        let y_pt = ((ph_cpt.saturating_sub(h.y_cpt)) as f64 / 100.0 + 20.0).min(ph_cpt as f64 / 100.0);
        let title_hex = encode_pdf_utf16be_hex(&h.title);

        let body = format!(
            "<< /Title {title_hex} /Parent {parent_obj_id} 0 R{prev_kv}{next_kv}{child_kv} \
             /Dest [{target_page_id} 0 R /XYZ 0 {y_pt:.2} 0] >>"
        );
        objs.push((my_id, body.into_bytes()));
    }

    Some((root_id, objs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_headings_and_skips_code_fences() {
        let src = "---\ntitle: Paper\n---\n# 1. Introduction\n```rust\n# not a heading\n```\n## 1.1 Background\n### Details\n";
        let hs = extract_source_headings(src);
        assert_eq!(hs.len(), 3);
        assert_eq!(hs[0], (1, "1. Introduction".to_string()));
        assert_eq!(hs[1], (2, "1.1 Background".to_string()));
        assert_eq!(hs[2], (3, "Details".to_string()));
    }

    #[test]
    fn builds_valid_outline_tree() {
        let hs = vec![
            DocHeading { level: 1, title: "Intro".into(), page_idx: 0, y_cpt: 10000 },
            DocHeading { level: 2, title: "Details".into(), page_idx: 1, y_cpt: 20000 },
        ];
        let mut next_id = 10u32;
        let (root, objs) = emit_pdf_outlines(&hs, &[3, 4], &[84189, 84189], &mut next_id).unwrap();
        assert_eq!(root, 10);
        assert_eq!(objs.len(), 3);
        let root_s = String::from_utf8_lossy(&objs[0].1);
        assert!(root_s.contains("/Type /Outlines"));
        assert!(root_s.contains("/Count 2"));
    }
}
