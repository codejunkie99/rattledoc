//! Zero-dependency publication-grade syntax highlighter for RattleDoc PDF code blocks.
//! Supports Rust, Python, TypeScript/JS, Go, SQL, JSON, Bash/Shell, YAML, TOML, HTML, CSS, C/C++, Java.

use crate::rt_core::model::Rgb;

#[derive(Clone)]
pub struct HighlightSpan {
    pub text: String,
    pub color: Rgb,
}

#[derive(Clone, Copy)]
struct Palette {
    plain: Rgb,
    keyword: Rgb,
    string: Rgb,
    comment: Rgb,
    number: Rgb,
    ty: Rgb,
    func: Rgb,
    key: Rgb,
    punct: Rgb,
}

const LIGHT_PALETTE: Palette = Palette {
    plain: Rgb { r: 30, g: 41, b: 59 },    // #1E293B Slate 800
    keyword: Rgb { r: 130, g: 80, b: 223 }, // #8250DF Purple
    string: Rgb { r: 10, g: 108, b: 69 },   // #0A6C45 Emerald
    comment: Rgb { r: 110, g: 119, b: 129 },// #6E7781 Muted Slate
    number: Rgb { r: 5, g: 80, b: 174 },    // #0550AE Cobalt
    ty: Rgb { r: 149, g: 56, b: 0 },        // #953800 Warm Amber
    func: Rgb { r: 29, g: 78, b: 216 },     // #1D4ED8 Blue
    key: Rgb { r: 15, g: 118, b: 110 },     // #0F766E Teal
    punct: Rgb { r: 71, g: 85, b: 105 },    // #475569 Slate 600
};

const DARK_PALETTE: Palette = Palette {
    plain: Rgb { r: 226, g: 232, b: 240 },  // #E2E8F0
    keyword: Rgb { r: 198, g: 120, b: 221 },// #C678DD
    string: Rgb { r: 152, g: 195, b: 121 }, // #98C379
    comment: Rgb { r: 127, g: 132, b: 142 },// #7F848E
    number: Rgb { r: 209, g: 154, b: 102 }, // #D19A66
    ty: Rgb { r: 229, g: 192, b: 123 },     // #E5C07B
    func: Rgb { r: 97, g: 175, b: 239 },    // #61AFEF
    key: Rgb { r: 224, g: 108, b: 117 },    // #E06C75
    punct: Rgb { r: 148, g: 163, b: 184 },  // #94A3B8
};

fn is_keyword(lang: &str, word: &str) -> bool {
    match lang {
        "rust" | "rs" => matches!(
            word,
            "fn" | "let" | "mut" | "pub" | "struct" | "enum" | "impl" | "trait" | "for" | "in"
                | "while" | "loop" | "if" | "else" | "match" | "return" | "use" | "mod" | "crate"
                | "const" | "static" | "type" | "where" | "async" | "await" | "move" | "ref"
                | "as" | "break" | "continue" | "unsafe" | "extern" | "true" | "false" | "self"
                | "Self"
        ),
        "python" | "py" => matches!(
            word,
            "def" | "class" | "import" | "from" | "as" | "return" | "if" | "elif" | "else"
                | "for" | "in" | "while" | "try" | "except" | "finally" | "with" | "yield"
                | "lambda" | "pass" | "break" | "continue" | "raise" | "async" | "await" | "and"
                | "or" | "not" | "is" | "None" | "True" | "False" | "self" | "global" | "nonlocal"
        ),
        "ts" | "tsx" | "typescript" | "js" | "jsx" | "javascript" => matches!(
            word,
            "function" | "const" | "let" | "var" | "return" | "if" | "else" | "for" | "of"
                | "in" | "while" | "switch" | "case" | "default" | "break" | "continue" | "class"
                | "extends" | "implements" | "interface" | "type" | "enum" | "import" | "export"
                | "from" | "async" | "await" | "try" | "catch" | "finally" | "throw" | "new"
                | "this" | "true" | "false" | "null" | "undefined" | "typeof" | "keyof" | "readonly"
        ),
        "go" | "golang" => matches!(
            word,
            "func" | "package" | "import" | "return" | "var" | "const" | "type" | "struct"
                | "interface" | "map" | "chan" | "go" | "defer" | "select" | "case" | "default"
                | "if" | "else" | "for" | "range" | "switch" | "break" | "continue" | "nil"
                | "true" | "false" | "make" | "len" | "append"
        ),
        "sql" => matches!(
            word.to_ascii_uppercase().as_str(),
            "SELECT" | "FROM" | "WHERE" | "JOIN" | "LEFT" | "RIGHT" | "INNER" | "OUTER" | "ON"
                | "GROUP" | "BY" | "ORDER" | "ASC" | "DESC" | "LIMIT" | "OFFSET" | "INSERT"
                | "INTO" | "VALUES" | "UPDATE" | "SET" | "DELETE" | "CREATE" | "TABLE" | "INDEX"
                | "DROP" | "ALTER" | "AS" | "AND" | "OR" | "NOT" | "NULL" | "IS" | "IN" | "HAVING"
                | "DISTINCT" | "COUNT" | "SUM" | "AVG" | "MIN" | "MAX" | "WITH" | "UNION" | "CASE"
                | "WHEN" | "THEN" | "ELSE" | "END" | "PRIMARY" | "KEY"
        ),
        "bash" | "sh" | "zsh" | "shell" => matches!(
            word,
            "if" | "then" | "else" | "elif" | "fi" | "for" | "do" | "done" | "while" | "case"
                | "esac" | "in" | "function" | "export" | "local" | "return" | "echo" | "exit"
                | "curl" | "git" | "cargo" | "docker" | "npm" | "python3" | "rattledoc" | "sudo"
        ),
        "json" => matches!(word, "true" | "false" | "null"),
        "c" | "cpp" | "c++" | "java" | "cs" | "swift" | "kotlin" => matches!(
            word,
            "int" | "long" | "float" | "double" | "char" | "void" | "bool" | "auto" | "const"
                | "static" | "struct" | "class" | "public" | "private" | "protected" | "return"
                | "if" | "else" | "for" | "while" | "switch" | "case" | "break" | "continue"
                | "new" | "delete" | "namespace" | "using" | "template" | "typename" | "include"
                | "true" | "false" | "nullptr" | "null" | "fn" | "fun" | "val" | "var"
        ),
        _ => matches!(
            word,
            "fn" | "def" | "func" | "function" | "class" | "struct" | "impl" | "let" | "const"
                | "var" | "pub" | "import" | "export" | "from" | "return" | "if" | "else" | "for"
                | "while" | "match" | "async" | "await" | "true" | "false" | "null" | "None"
                | "SELECT" | "FROM" | "WHERE" | "use"
        ),
    }
}

fn is_builtin_type(word: &str) -> bool {
    matches!(
        word,
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "i8" | "i16" | "i32" | "i64" | "i128"
            | "isize" | "f32" | "f64" | "bool" | "str" | "String" | "Vec" | "Option" | "Result"
            | "HashMap" | "BTreeMap" | "Arc" | "Box" | "Path" | "PathBuf" | "Promise" | "Record"
            | "Array" | "Number" | "Boolean" | "Buffer" | "Uint8Array" | "dict" | "list" | "tuple"
            | "bytes" | "error" | "any" | "void" | "never"
    )
}

fn hash_comments(lang: &str) -> bool {
    matches!(
        lang,
        "python" | "py" | "bash" | "sh" | "zsh" | "shell" | "yaml" | "yml" | "toml" | "ruby" | "rb" | ""
    )
}

fn slash_comments(lang: &str) -> bool {
    matches!(
        lang,
        "rust" | "rs" | "ts" | "tsx" | "typescript" | "js" | "jsx" | "javascript" | "go" | "golang"
            | "c" | "cpp" | "c++" | "java" | "swift" | "kotlin" | "css" | "json" | ""
    )
}

/// Extract ordered `(lang, code_lines)` for every fenced code block in a `.rdoc` source.
/// Used to give `ttf_pdf.rs` the exact language context for each rendered `FontId::Mono` code line.
pub fn extract_code_block_langs(rdoc: &str) -> Vec<(String, Vec<String>)> {
    let mut blocks = Vec::new();
    let mut in_code = false;
    let mut cur_lang = String::new();
    let mut cur_lines: Vec<String> = Vec::new();
    for line in rdoc.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if !in_code {
                in_code = true;
                cur_lang = trimmed[3..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                cur_lines.clear();
            } else {
                in_code = false;
                blocks.push((cur_lang.clone(), std::mem::take(&mut cur_lines)));
            }
        } else if in_code {
            cur_lines.push(line.to_string());
        }
    }
    if in_code && !cur_lines.is_empty() {
        blocks.push((cur_lang, cur_lines));
    }
    blocks
}

/// Tokenize a single source code line into syntax-highlighted spans.
pub fn highlight_line(line: &str, lang: &str, is_dark_bg: bool) -> Vec<HighlightSpan> {
    let pal = if is_dark_bg { DARK_PALETTE } else { LIGHT_PALETTE };
    let lang_l = lang.to_ascii_lowercase();
    let lang = lang_l.as_str();

    // YAML/TOML key: value fast path
    if matches!(lang, "yaml" | "yml" | "toml") {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            return vec![HighlightSpan { text: line.to_string(), color: pal.comment }];
        }
        if let Some(sep) = line.find(if lang == "toml" { '=' } else { ':' }) {
            let lhs = &line[..sep];
            let rhs = &line[sep + 1..];
            if !lhs.trim().is_empty() && !lhs.contains('"') {
                let mut out = vec![
                    HighlightSpan { text: lhs.to_string(), color: pal.key },
                    HighlightSpan { text: line[sep..sep + 1].to_string(), color: pal.punct },
                ];
                out.extend(highlight_line(rhs, "json", is_dark_bg));
                return out;
            }
        }
    }

    let bytes = line.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut spans: Vec<HighlightSpan> = Vec::new();

    let push_span = |spans: &mut Vec<HighlightSpan>, text: &str, color: Rgb| {
        if text.is_empty() {
            return;
        }
        if let Some(last) = spans.last_mut() {
            if last.color.r == color.r && last.color.g == color.g && last.color.b == color.b {
                last.text.push_str(text);
                return;
            }
        }
        spans.push(HighlightSpan { text: text.to_string(), color });
    };

    while i < n {
        let b = bytes[i];

        // Line comments: //, -- (SQL), # (Python/Bash/YAML)
        if b == b'/' && i + 1 < n && bytes[i + 1] == b'/' && slash_comments(lang) {
            push_span(&mut spans, &line[i..], pal.comment);
            break;
        }
        if b == b'-' && i + 1 < n && bytes[i + 1] == b'-' && lang == "sql" {
            push_span(&mut spans, &line[i..], pal.comment);
            break;
        }
        if b == b'#' && hash_comments(lang) && !(lang == "rust" || lang == "rs") {
            push_span(&mut spans, &line[i..], pal.comment);
            break;
        }
        // Rust attribute `#[derive(...)]`
        if b == b'#' && i + 1 < n && bytes[i + 1] == b'[' && (lang == "rust" || lang == "rs") {
            let start = i;
            while i < n && bytes[i] != b']' {
                i += 1;
            }
            if i < n {
                i += 1;
            }
            push_span(&mut spans, &line[start..i], pal.ty);
            continue;
        }
        // Python decorator `@app.route`
        if b == b'@' && matches!(lang, "python" | "py" | "ts" | "typescript" | "java") {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.') {
                i += 1;
            }
            push_span(&mut spans, &line[start..i], pal.ty);
            continue;
        }

        // String literals: "...", '...', `...`
        if b == b'"' || b == b'\'' || b == b'`' {
            // Skip Rust lifetime `'a`
            if b == b'\'' && (lang == "rust" || lang == "rs") && i + 1 < n && bytes[i + 1].is_ascii_alphabetic() {
                let mut end_lt = i + 1;
                while end_lt < n && (bytes[end_lt].is_ascii_alphanumeric() || bytes[end_lt] == b'_') {
                    end_lt += 1;
                }
                if end_lt >= n || bytes[end_lt] != b'\'' {
                    push_span(&mut spans, &line[i..end_lt], pal.ty);
                    i = end_lt;
                    continue;
                }
            }
            let quote = b;
            let start = i;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            // JSON property key `"foo":`
            let mut k = i;
            while k < n && bytes[k] == b' ' {
                k += 1;
            }
            let col = if quote == b'"' && k < n && bytes[k] == b':' && (lang == "json" || lang.is_empty()) {
                pal.key
            } else {
                pal.string
            };
            push_span(&mut spans, &line[start..i], col);
            continue;
        }

        // HTML/XML tags `<div` or `</div>`
        if b == b'<' && matches!(lang, "html" | "xml" | "svg") {
            let start = i;
            i += 1;
            if i < n && bytes[i] == b'/' {
                i += 1;
            }
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b':') {
                i += 1;
            }
            push_span(&mut spans, &line[start..i], pal.keyword);
            continue;
        }

        // Numbers
        if b.is_ascii_digit()
            && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
        {
            let start = i;
            i += 1;
            while i < n
                && (bytes[i].is_ascii_hexdigit()
                    || bytes[i] == b'.'
                    || bytes[i] == b'_'
                    || bytes[i] == b'x'
                    || bytes[i] == b'X')
            {
                i += 1;
            }
            push_span(&mut spans, &line[start..i], pal.number);
            continue;
        }

        // Identifiers, keywords, types, functions, Rust macros
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < n && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            // Rust macro `println!`
            if i < n && bytes[i] == b'!' && matches!(lang, "rust" | "rs" | "") {
                i += 1;
                push_span(&mut spans, &line[start..i], pal.func);
                continue;
            }
            let word = &line[start..i];
            let next_non_ws = bytes[i..].iter().find(|&&c| c != b' ').copied();
            let color = if is_keyword(lang, word) {
                pal.keyword
            } else if is_builtin_type(word) {
                pal.ty
            } else if next_non_ws == Some(b'(') {
                pal.func
            } else if word.len() >= 2
                && word.as_bytes()[0].is_ascii_uppercase()
                && word.bytes().any(|c| c.is_ascii_lowercase())
            {
                pal.ty
            } else {
                pal.plain
            };
            push_span(&mut spans, word, color);
            continue;
        }

        // Whitespace or punctuation (UTF-8 safe char advance)
        let ch = line[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();
        let col = if ch.is_ascii_punctuation() { pal.punct } else { pal.plain };
        push_span(&mut spans, &line[i..i + ch_len], col);
        i += ch_len;
    }

    if spans.is_empty() {
        spans.push(HighlightSpan { text: line.to_string(), color: pal.plain });
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_line_into_typed_tokens() {
        let spans = highlight_line("pub fn compute(n: usize) -> f64 { return 3.14; } // fast", "rust", false);
        assert!(spans.len() >= 6);
        assert!(spans.iter().any(|s| s.text.contains("pub") && s.color.r == LIGHT_PALETTE.keyword.r));
        assert!(spans.iter().any(|s| s.text.contains("3.14") && s.color.b == LIGHT_PALETTE.number.b));
        assert!(spans.iter().any(|s| s.text.contains("// fast") && s.color.r == LIGHT_PALETTE.comment.r));
    }

    #[test]
    fn highlights_json_keys_and_strings() {
        let spans = highlight_line(r#"  "engine": "rattledoc", "ms": 3.4"#, "json", false);
        assert!(spans.iter().any(|s| s.text.contains("\"engine\"") && s.color.g == LIGHT_PALETTE.key.g));
        assert!(spans.iter().any(|s| s.text.contains("\"rattledoc\"") && s.color.g == LIGHT_PALETTE.string.g));
    }
}
