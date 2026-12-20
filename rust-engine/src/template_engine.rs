//! Pure-Rust zero-dependency Mustache / Handlebars template renderer backed by `crate::json::JsonVal`.
//! Supports:
//! - Variable interpolation & nested dot paths: `{{name}}`, `{{seller.gstin}}`, `{{.}}`, `{{this}}`
//! - Loops: `{{#each items}} ... {{/each}}` (exposes `{{@index}}` 0-based and `{{@index1}}` 1-based)
//! - Conditionals & inverse blocks: `{{#if cond}} ... {{else}} ... {{/if}}`, `{{^cond}} ... {{/cond}}`
//! - Works seamlessly on both `.html` and `.rdoc` templates via `--data data.json`.

use crate::json::JsonValue;
use std::vec::Vec;

fn lookup_path<'a>(stack: &[&'a JsonValue], path: &str) -> Option<&'a JsonValue> {
    let p = path.trim();
    if p == "." || p == "this" {
        return stack.last().copied();
    }
    let parts: Vec<&str> = p.split('.').collect();
    for &ctx in stack.iter().rev() {
        let mut cur = ctx;
        let mut matched = true;
        for part in &parts {
            match cur {
                JsonValue::Object(map) => {
                    if let Some((_, v)) = map.iter().rev().find(|(k, _)| k == part) {
                        cur = v;
                    } else {
                        matched = false;
                        break;
                    }
                }
                JsonValue::Array(arr) => {
                    if let Ok(idx) = part.parse::<usize>() {
                        if let Some(v) = arr.get(idx) {
                            cur = v;
                        } else {
                            matched = false;
                            break;
                        }
                    } else {
                        matched = false;
                        break;
                    }
                }
                _ => {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            return Some(cur);
        }
    }
    None
}

fn is_truthy(val: Option<&JsonValue>) -> bool {
    match val {
        None | Some(JsonValue::Null) => false,
        Some(JsonValue::Bool(b)) => *b,
        Some(JsonValue::Number(n, _)) => n.abs() > 1e-12,
        Some(JsonValue::Str(s)) => !s.is_empty(),
        Some(JsonValue::Array(a)) => !a.is_empty(),
        Some(JsonValue::Object(o)) => !o.is_empty(),
    }
}

fn format_val(val: &JsonValue) -> String {
    match val {
        JsonValue::Null => String::new(),
        JsonValue::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
        JsonValue::Str(s) => s.clone(),
        JsonValue::Number(_, raw) => raw.clone(),
        JsonValue::Array(a) => format!("[{} items]", a.len()),
        JsonValue::Object(_) => "[object]".to_string(),
    }
}

fn find_matching_close(tpl: &str, start: usize, open_prefix: &str, close_tag: &str) -> Option<(usize, usize, Option<(usize, usize)>)> {
    let mut pos = start;
    let mut depth = 0usize;
    let mut else_pos: Option<(usize, usize)> = None;
    while let Some(rel) = tpl[pos..].find("{{") {
        let tag_start = pos + rel;
        let Some(end_rel) = tpl[tag_start + 2..].find("}}") else { break };
        let tag_end = tag_start + 2 + end_rel + 2;
        let inner = tpl[tag_start + 2..tag_start + 2 + end_rel].trim();
        if inner.starts_with(open_prefix) {
            depth += 1;
        } else if inner == close_tag {
            if depth == 0 {
                return Some((tag_start, tag_end, else_pos));
            }
            depth -= 1;
        } else if depth == 0 && inner == "else" && else_pos.is_none() {
            else_pos = Some((tag_start, tag_end));
        }
        pos = tag_end;
    }
    None
}

fn render_inner(tpl: &str, stack: &mut Vec<&JsonValue>, loop_idx: Option<usize>, out: &mut String) {
    let mut pos = 0usize;
    while let Some(rel) = tpl[pos..].find("{{") {
        let tag_start = pos + rel;
        out.push_str(&tpl[pos..tag_start]);
        let Some(end_rel) = tpl[tag_start + 2..].find("}}") else {
            out.push_str(&tpl[tag_start..]);
            return;
        };
        let tag_end = tag_start + 2 + end_rel + 2;
        let inner = tpl[tag_start + 2..tag_start + 2 + end_rel].trim();

        if inner.starts_with('!') {
            pos = tag_end;
            continue;
        }
        if let Some(expr) = inner.strip_prefix("#each ").map(str::trim) {
            if let Some((close_s, close_e, else_opt)) = find_matching_close(tpl, tag_end, "#each ", "/each") {
                let (body, else_body) = match else_opt {
                    Some((es, ee)) => (&tpl[tag_end..es], Some(&tpl[ee..close_s])),
                    None => (&tpl[tag_end..close_s], None),
                };
                if let Some(JsonValue::Array(arr)) = lookup_path(stack, expr) {
                    if arr.is_empty() {
                        if let Some(eb) = else_body {
                            render_inner(eb, stack, loop_idx, out);
                        }
                    } else {
                        for (idx, item) in arr.iter().enumerate() {
                            stack.push(item);
                            render_inner(body, stack, Some(idx), out);
                            stack.pop();
                        }
                    }
                } else if let Some(eb) = else_body {
                    render_inner(eb, stack, loop_idx, out);
                }
                pos = close_e;
                continue;
            }
        }
        if let Some(expr) = inner.strip_prefix("#if ").map(str::trim) {
            if let Some((close_s, close_e, else_opt)) = find_matching_close(tpl, tag_end, "#if ", "/if") {
                let cond = is_truthy(lookup_path(stack, expr));
                let (then_b, else_b) = match else_opt {
                    Some((es, ee)) => (&tpl[tag_end..es], Some(&tpl[ee..close_s])),
                    None => (&tpl[tag_end..close_s], None),
                };
                if cond {
                    render_inner(then_b, stack, loop_idx, out);
                } else if let Some(eb) = else_b {
                    render_inner(eb, stack, loop_idx, out);
                }
                pos = close_e;
                continue;
            }
        }
        if let Some(expr) = inner.strip_prefix('^').map(str::trim) {
            let close_name = format!("/{expr}");
            let open_name = format!("^{expr}");
            if let Some((close_s, close_e, _)) = find_matching_close(tpl, tag_end, &open_name, &close_name) {
                if !is_truthy(lookup_path(stack, expr)) {
                    render_inner(&tpl[tag_end..close_s], stack, loop_idx, out);
                }
                pos = close_e;
                continue;
            }
        }
        if let Some(expr) = inner.strip_prefix('#').map(str::trim) {
            let close_name = format!("/{expr}");
            let open_name = format!("#{expr}");
            if let Some((close_s, close_e, _)) = find_matching_close(tpl, tag_end, &open_name, &close_name) {
                let body = &tpl[tag_end..close_s];
                match lookup_path(stack, expr) {
                    Some(JsonValue::Array(arr)) => {
                        for (idx, item) in arr.iter().enumerate() {
                            stack.push(item);
                            render_inner(body, stack, Some(idx), out);
                            stack.pop();
                        }
                    }
                    Some(v) if is_truthy(Some(v)) => {
                        stack.push(v);
                        render_inner(body, stack, loop_idx, out);
                        stack.pop();
                    }
                    _ => {}
                }
                pos = close_e;
                continue;
            }
        }

        if inner == "@index" {
            if let Some(idx) = loop_idx {
                out.push_str(&idx.to_string());
            }
        } else if inner == "@index1" {
            if let Some(idx) = loop_idx {
                out.push_str(&(idx + 1).to_string());
            }
        } else if let Some(val) = lookup_path(stack, inner) {
            out.push_str(&format_val(val));
        }
        pos = tag_end;
    }
    out.push_str(&tpl[pos..]);
}

/// Renders a Mustache/Handlebars template string using a parsed `JsonValue` root context.
pub fn render_template(tpl: &str, data: &JsonValue) -> String {
    let mut out = String::with_capacity(tpl.len() + 256);
    let mut stack = vec![data];
    render_inner(tpl, &mut stack, None, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse_json;

    #[test]
    fn renders_mustache_each_if_and_nested_paths() {
        let data = parse_json(
            r#"{"company":{"name":"Acme Pvt Ltd"},"paid":true,"items":[{"desc":"Cloud","amt":"$100"},{"desc":"Support","amt":"$50"}]}"#,
        )
        .unwrap();
        let tpl = "# {{company.name}}\n{{#if paid}}PAID{{else}}DUE{{/if}}\n{{#each items}}{{@index1}}. {{desc}}: {{amt}}\n{{/each}}";
        let rendered = render_template(tpl, &data);
        assert!(rendered.contains("# Acme Pvt Ltd"));
        assert!(rendered.contains("PAID"));
        assert!(rendered.contains("1. Cloud: $100"));
        assert!(rendered.contains("2. Support: $50"));
    }
}
