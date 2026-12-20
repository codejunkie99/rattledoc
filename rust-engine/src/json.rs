//! Zero-dependency RFC 8259 JSON parser & serializer for RattleDoc's REST API, MCP server, and CLI.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64, String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(entries) => entries.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Number(n, _) => Some(*n),
            JsonValue::Str(s) => s.trim().parse::<f64>().ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            JsonValue::Str(s) => match s.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn to_json_string(&self) -> String {
        match self {
            JsonValue::Null => "null".to_string(),
            JsonValue::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
            JsonValue::Number(_, raw) => raw.clone(),
            JsonValue::Str(s) => format!("\"{}\"", escape_json(s)),
            JsonValue::Array(arr) => {
                let items: Vec<String> = arr.iter().map(|v| v.to_json_string()).collect();
                format!("[{}]", items.join(","))
            }
            JsonValue::Object(entries) => {
                let items: Vec<String> = entries
                    .iter()
                    .map(|(k, v)| format!("\"{}\":{}", escape_json(k), v.to_json_string()))
                    .collect();
                format!("{{{}}}", items.join(","))
            }
        }
    }
}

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

pub fn parse_json(input: &str) -> Result<JsonValue, &'static str> {
    let mut i = 0usize;
    let val = parse_value(input, &mut i, 0)?;
    skip_ws(input.as_bytes(), &mut i);
    Ok(val)
}

/// Parses a flat JSON object (`{"key":"val", ...}`) extracting primitive values as strings.
pub fn parse_flat_object(input: &str) -> Result<HashMap<String, String>, &'static str> {
    let val = parse_json(input)?;
    let JsonValue::Object(entries) = val else {
        return Err("expected '{'");
    };
    let mut map = HashMap::with_capacity(entries.len());
    for (k, v) in entries {
        let s = match v {
            JsonValue::Str(s) => s,
            JsonValue::Bool(b) => b.to_string(),
            JsonValue::Number(_, raw) => raw,
            _ => String::new(),
        };
        map.insert(k, s);
    }
    Ok(map)
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\r' | b'\n') {
        *i += 1;
    }
}

fn parse_value(s: &str, i: &mut usize, depth: usize) -> Result<JsonValue, &'static str> {
    if depth > 64 {
        return Err("JSON nesting too deep");
    }
    let b = s.as_bytes();
    skip_ws(b, i);
    if *i >= b.len() {
        return Err("unexpected EOF");
    }
    match b[*i] {
        b'"' => Ok(JsonValue::Str(parse_string(s, i)?)),
        b'{' => parse_object(s, i, depth + 1),
        b'[' => parse_array(s, i, depth + 1),
        b't' => {
            if s[*i..].starts_with("true") {
                *i += 4;
                Ok(JsonValue::Bool(true))
            } else {
                Err("invalid token")
            }
        }
        b'f' => {
            if s[*i..].starts_with("false") {
                *i += 5;
                Ok(JsonValue::Bool(false))
            } else {
                Err("invalid token")
            }
        }
        b'n' => {
            if s[*i..].starts_with("null") {
                *i += 4;
                Ok(JsonValue::Null)
            } else {
                Err("invalid token")
            }
        }
        b'-' | b'0'..=b'9' => {
            let start = *i;
            while *i < b.len()
                && !matches!(b[*i], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
            {
                *i += 1;
            }
            let raw = &s[start..*i];
            let n = raw.parse::<f64>().map_err(|_| "invalid number")?;
            Ok(JsonValue::Number(n, raw.to_string()))
        }
        _ => Err("unexpected character in JSON"),
    }
}

fn parse_object(s: &str, i: &mut usize, depth: usize) -> Result<JsonValue, &'static str> {
    let b = s.as_bytes();
    *i += 1; // '{'
    let mut entries = Vec::new();
    skip_ws(b, i);
    if *i < b.len() && b[*i] == b'}' {
        *i += 1;
        return Ok(JsonValue::Object(entries));
    }
    loop {
        skip_ws(b, i);
        let key = parse_string(s, i)?;
        skip_ws(b, i);
        if *i >= b.len() || b[*i] != b':' {
            return Err("expected ':'");
        }
        *i += 1;
        let val = parse_value(s, i, depth)?;
        entries.push((key, val));
        skip_ws(b, i);
        if *i >= b.len() {
            return Err("unexpected EOF in object");
        }
        if b[*i] == b',' {
            *i += 1;
        } else if b[*i] == b'}' {
            *i += 1;
            return Ok(JsonValue::Object(entries));
        } else {
            return Err("expected ',' or '}'");
        }
    }
}

fn parse_array(s: &str, i: &mut usize, depth: usize) -> Result<JsonValue, &'static str> {
    let b = s.as_bytes();
    *i += 1; // '['
    let mut items = Vec::new();
    skip_ws(b, i);
    if *i < b.len() && b[*i] == b']' {
        *i += 1;
        return Ok(JsonValue::Array(items));
    }
    loop {
        let val = parse_value(s, i, depth)?;
        items.push(val);
        skip_ws(b, i);
        if *i >= b.len() {
            return Err("unexpected EOF in array");
        }
        if b[*i] == b',' {
            *i += 1;
        } else if b[*i] == b']' {
            *i += 1;
            return Ok(JsonValue::Array(items));
        } else {
            return Err("expected ',' or ']'");
        }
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
                        // Handle UTF-16 surrogate pairs
                        if (0xD800..=0xDBFF).contains(&code)
                            && *i + 10 < b.len()
                            && &s[*i + 5..*i + 7] == "\\u"
                        {
                            if let Ok(low) = u32::from_str_radix(&s[*i + 7..*i + 11], 16) {
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let cp = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                    if let Some(c) = char::from_u32(cp) {
                                        out.push(c);
                                    }
                                    *i += 10;
                                    *i += 1;
                                    continue;
                                }
                            }
                        }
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
