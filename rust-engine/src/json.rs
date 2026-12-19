//! Minimal, zero-dependency JSON parser and escaper for the RattleDoc HTTP API.

use std::collections::HashMap;

pub fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

/// Parses a flat JSON object (`{"key":"val", ...}`) extracting string, bool, and number values as strings.
pub fn parse_flat_object(input: &str) -> Result<HashMap<String, String>, &'static str> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    skip_ws(bytes, &mut i);
    if i >= bytes.len() || bytes[i] != b'{' {
        return Err("expected '{'");
    }
    i += 1;
    let mut map = HashMap::new();

    loop {
        skip_ws(bytes, &mut i);
        if i >= bytes.len() {
            return Err("unexpected EOF in object");
        }
        if bytes[i] == b'}' {
            return Ok(map);
        }
        let key = parse_string(input, &mut i)?;
        skip_ws(bytes, &mut i);
        if i >= bytes.len() || bytes[i] != b':' {
            return Err("expected ':'");
        }
        i += 1;
        skip_ws(bytes, &mut i);
        if i >= bytes.len() {
            return Err("expected value");
        }
        let val = match bytes[i] {
            b'"' => parse_string(input, &mut i)?,
            b'{' | b'[' => {
                skip_nested(bytes, &mut i)?;
                String::new()
            }
            _ => {
                let start = i;
                while i < bytes.len() && !matches!(bytes[i], b',' | b'}' | b' ' | b'\t' | b'\r' | b'\n') {
                    i += 1;
                }
                let raw = &input[start..i];
                if raw == "null" {
                    String::new()
                } else {
                    raw.to_string()
                }
            }
        };
        map.insert(key, val);
        skip_ws(bytes, &mut i);
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
        } else if i < bytes.len() && bytes[i] == b'}' {
            return Ok(map);
        } else {
            return Err("expected ',' or '}'");
        }
    }
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\r' | b'\n') {
        *i += 1;
    }
}

fn parse_string(s: &str, i: &mut usize) -> Result<String, &'static str> {
    let b = s.as_bytes();
    if *i >= b.len() || b[*i] != b'"' {
        return Err("expected '\"'");
    }
    *i += 1;
    let mut out = String::new();
    while *i < b.len() {
        let ch = b[*i];
        if ch == b'"' {
            *i += 1;
            return Ok(out);
        }
        if ch == b'\\' {
            *i += 1;
            if *i >= b.len() {
                return Err("unterminated escape");
            }
            match b[*i] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'u' => {
                    if *i + 4 >= b.len() {
                        return Err("bad \\u escape");
                    }
                    let hex = &s[*i + 1..*i + 5];
                    if let Ok(code) = u32::from_str_radix(hex, 16) {
                        if let Some(c) = char::from_u32(code) {
                            out.push(c);
                        }
                    }
                    *i += 4;
                }
                other => out.push(other as char),
            }
            *i += 1;
        } else {
            let c = s[*i..].chars().next().ok_or("utf8 error")?;
            out.push(c);
            *i += c.len_utf8();
        }
    }
    Err("unterminated string")
}

fn skip_nested(b: &[u8], i: &mut usize) -> Result<(), &'static str> {
    let mut depth = 0usize;
    let mut in_str = false;
    while *i < b.len() {
        let ch = b[*i];
        if in_str {
            if ch == b'\\' {
                *i += 2;
                continue;
            }
            if ch == b'"' {
                in_str = false;
            }
        } else {
            match ch {
                b'"' => in_str = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        *i += 1;
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        *i += 1;
    }
    Err("unterminated nested value")
}
