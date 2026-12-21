//! Pure-Rust LaTeX Math Parser & Vector Typesetter for RattleDoc.
//! - Display math (`$$...$$` / `:::math ... :::`): recursive-descent AST laid out into exact 2D
//!   `MathLayout` (fractions with crisp horizontal rules, square roots with vector radical signs,
//!   summations/integrals with stacked limits, superscripts/subscripts, matrices with tall brackets,
//!   and optional right-aligned equation numbers `\tag{1}`).
//! - Inline math (`$...$`): transforms LaTeX into crisp Unicode math typography (`E = mc²`,
//!   `α + β ≤ π`, `O(n log n)`) while strictly preserving currency like `$100` and `$1,250.00`.

use std::vec::Vec;

#[derive(Clone, Debug)]
pub struct MathGlyph {
    pub x_pt: f64,
    pub y_pt: f64, // baseline offset from top of MathLayout box (downward positive)
    pub size_pt: f64,
    pub italic: bool,
    pub bold: bool,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct MathLine {
    pub x1_pt: f64,
    pub y1_pt: f64,
    pub x2_pt: f64,
    pub y2_pt: f64,
    pub stroke_pt: f64,
}

#[derive(Clone, Debug)]
pub struct MathLayout {
    pub width_pt: f64,
    pub height_pt: f64,
    pub glyphs: Vec<MathGlyph>,
    pub lines: Vec<MathLine>,
    pub tag: Option<String>,
}

/// Map common LaTeX symbol commands to crisp Unicode glyphs.
pub fn latex_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Greek lowercase
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ",
        "epsilon" | "varepsilon" => "ε", "zeta" => "ζ", "eta" => "η",
        "theta" | "vartheta" => "θ", "iota" => "ι", "kappa" => "κ",
        "lambda" => "λ", "mu" => "μ", "nu" => "ν", "xi" => "ξ",
        "pi" | "varpi" => "π", "rho" | "varrho" => "ρ", "sigma" | "varsigma" => "σ",
        "tau" => "τ", "upsilon" => "υ", "phi" | "varphi" => "φ", "chi" => "χ",
        "psi" => "ψ", "omega" => "ω",
        // Greek uppercase
        "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ",
        "Xi" => "Ξ", "Pi" => "Π", "Sigma" => "Σ", "Upsilon" => "Υ",
        "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω",
        // Operators & relations
        "pm" => "±", "mp" => "∓", "times" => "×", "div" => "÷",
        "cdot" => "·", "ast" => "∗", "star" => "⋆", "circ" => "∘",
        "le" | "leq" => "≤", "ge" | "geq" => "≥", "ne" | "neq" => "≠",
        "approx" => "≈", "equiv" => "≡", "sim" => "∼", "simeq" => "≃",
        "cong" => "≅", "propto" => "∝", "ll" => "≪", "gg" => "≫",
        "in" => " in ", "notin" => " ∉ ", "ni" => " ∋ ",
        "subset" => " ⊂ ", "subseteq" => " ⊆ ", "supset" => " ⊃ ", "supseteq" => " ⊇ ",
        "cup" => " ∪ ", "cap" => " ∩ ", "setminus" => " \\ ", "emptyset" | "varnothing" => "Ø",
        "forall" => "∀", "exists" => "∃", "neg" | "lnot" => "¬",
        "land" | "wedge" => "∧", "lor" | "vee" => "∨",
        "to" | "rightarrow" => "→", "leftarrow" => "←", "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒", "Leftarrow" => "⇐", "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦", "uparrow" => "↑", "downarrow" => "↓",
        "infty" => "∞", "partial" => "∂", "nabla" => "∇", "hbar" => "ħ",
        "ell" => "ℓ", "Re" => "Re", "Im" => "Im", "aleph" => "ℵ",
        "degree" => "°", "angle" => "∠", "perp" => "⊥", "parallel" => "||", "|" => "||",
        "ldots" | "dots" => "…", "cdots" => "···", "vdots" => "⋮", "ddots" => "⋱",
        "sum" => "∑", "prod" => "∏", "int" => "∫", "iint" => "∬", "oint" => "∮",
        "bigcup" => "⋃", "bigcap" => "⋂", "bigoplus" => "⊕", "oplus" => "⊕", "otimes" => "⊗",
        "quad" => "  ", "qquad" => "    ", "," | ";" | ":" | " " => " ", "!" => "",
        "%" => "%", "{" => "{", "}" => "}", "_" => "_", "$" => "$", "&" => "&",
        // Inter-safe bold/italic set notation
        "R" => "R", "N" => "N", "Z" => "Z", "Q" => "Q", "C" => "C", "E" => "E", "P" => "P",
        _ => return None,
    })
}

fn is_upright_func(cmd: &str) -> bool {
    matches!(
        cmd,
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
            | "sinh" | "cosh" | "tanh" | "log" | "ln" | "exp" | "lim" | "sup" | "inf"
            | "max" | "min" | "arg" | "det" | "dim" | "gcd" | "lcm" | "Pr" | "mod" | "deg"
            | "argmax" | "argmin" | "softmax" | "ReLU"
    )
}

fn is_big_op(cmd: &str) -> bool {
    matches!(cmd, "sum" | "prod" | "int" | "iint" | "oint" | "bigcup" | "bigcap" | "lim")
}

fn blackboard_char(c: char) -> Option<&'static str> {
    Some(match c {
        'R' => "R", 'N' => "N", 'Z' => "Z", 'Q' => "Q", 'C' => "C",
        'E' => "E", 'P' => "P", 'H' => "H", 'F' => "F",
        _ => return None,
    })
}

fn to_superscript_unicode(s: &str) -> Option<String> {
    let mut out = String::new();
    for ch in s.chars() {
        let rep = match ch {
            '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
            '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
            '+' => '⁺', '-' => '⁻', '=' => '⁼', '(' => '⁽', ')' => '⁾',
            'n' => 'ⁿ', 'i' => 'ⁱ', 'T' => 'ᵀ', ' ' => ' ',
            _ => return None,
        };
        out.push(rep);
    }
    Some(out)
}

fn to_subscript_unicode(s: &str) -> Option<String> {
    let mut out = String::new();
    for ch in s.chars() {
        let rep = match ch {
            '0' => '₀', '1' => '₁', '2' => '₂', '3' => '₃', '4' => '₄',
            '5' => '₅', '6' => '₆', '7' => '₇', '8' => '₈', '9' => '₉',
            '+' => '₊', '-' => '₋', '=' => '₌', '(' => '₍', ')' => '₎',
            'a' => 'ₐ', 'e' => 'ₑ', 'i' => 'ᵢ', 'j' => 'ⱼ', 'k' => 'ₖ',
            'm' => 'ₘ', 'n' => 'ₙ', 'o' => 'ₒ', 'p' => 'ₚ', 'r' => 'ᵣ',
            's' => 'ₛ', 't' => 'ₜ', 'u' => 'ᵤ', 'v' => 'ᵥ', 'x' => 'ₓ',
            ' ' => ' ',
            _ => return None,
        };
        out.push(rep);
    }
    Some(out)
}

/// Convert a single inline LaTeX expression (without surrounding `$...$`) into crisp Unicode math text.
pub fn inline_latex_to_unicode(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len() + 8);
    let chars: Vec<char> = expr.chars().collect();
    let n = chars.len();
    let mut i = 0usize;

    fn read_group(chars: &[char], i: &mut usize) -> String {
        while *i < chars.len() && chars[*i] == ' ' {
            *i += 1;
        }
        if *i >= chars.len() {
            return String::new();
        }
        if chars[*i] == '{' {
            *i += 1;
            let mut depth = 1usize;
            let mut buf = String::new();
            while *i < chars.len() && depth > 0 {
                let c = chars[*i];
                *i += 1;
                if c == '{' {
                    depth += 1;
                    buf.push(c);
                } else if c == '}' {
                    depth -= 1;
                    if depth > 0 {
                        buf.push(c);
                    }
                } else {
                    buf.push(c);
                }
            }
            buf
        } else if chars[*i] == '\\' {
            let start = *i;
            *i += 1;
            while *i < chars.len() && chars[*i].is_ascii_alphabetic() {
                *i += 1;
            }
            chars[start..*i].iter().collect()
        } else {
            let c = chars[*i];
            *i += 1;
            c.to_string()
        }
    }

    while i < n {
        let c = chars[i];
        if c == '\\' {
            i += 1;
            if i < n && !chars[i].is_ascii_alphabetic() {
                let sym = chars[i].to_string();
                i += 1;
                if let Some(rep) = latex_symbol(&sym) {
                    out.push_str(rep);
                } else {
                    out.push_str(&sym);
                }
                continue;
            }
            let start = i;
            while i < n && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let cmd: String = chars[start..i].iter().collect();
            match cmd.as_str() {
                "frac" | "dfrac" | "tfrac" => {
                    let num = inline_latex_to_unicode(&read_group(&chars, &mut i));
                    let den = inline_latex_to_unicode(&read_group(&chars, &mut i));
                    match (num.trim(), den.trim()) {
                        ("1", "2") => out.push('½'),
                        ("1", "4") => out.push('¼'),
                        ("3", "4") => out.push('¾'),
                        _ => {
                            let n_wrap = if num.contains(' ') || num.contains('+') || num.contains('-') {
                                format!("({num})")
                            } else {
                                num
                            };
                            let d_wrap = if den.contains(' ') || den.contains('+') || den.contains('-') {
                                format!("({den})")
                            } else {
                                den
                            };
                            out.push_str(&format!("{n_wrap}/{d_wrap}"));
                        }
                    }
                }
                "sqrt" => {
                    let body = inline_latex_to_unicode(&read_group(&chars, &mut i));
                    if body.chars().count() == 1 {
                        out.push_str(&format!("√{body}"));
                    } else {
                        out.push_str(&format!("√({body})"));
                    }
                }
                "text" | "mathrm" | "operatorname" | "mathbf" | "textbf" | "mathit" => {
                    let g = read_group(&chars, &mut i);
                    out.push_str(&g);
                }
                "mathbb" => {
                    let g = read_group(&chars, &mut i);
                    for ch in g.chars() {
                        if let Some(bb) = blackboard_char(ch) {
                            out.push_str(bb);
                        } else {
                            out.push(ch);
                        }
                    }
                }
                "hat" => {
                    let g = inline_latex_to_unicode(&read_group(&chars, &mut i));
                    out.push_str(&g);
                    out.push('\u{0302}');
                }
                "bar" | "overline" => {
                    let g = inline_latex_to_unicode(&read_group(&chars, &mut i));
                    out.push_str(&g);
                    out.push('\u{0304}');
                }
                "left" | "right" => {}
                other if is_upright_func(other) => {
                    out.push_str(other);
                }
                other => {
                    if let Some(sym) = latex_symbol(other) {
                        out.push_str(sym);
                    } else {
                        out.push_str(other);
                    }
                }
            }
        } else if c == '^' {
            i += 1;
            let raw = inline_latex_to_unicode(&read_group(&chars, &mut i));
            if let Some(sup) = to_superscript_unicode(&raw) {
                out.push_str(&sup);
            } else {
                out.push_str(&format!("^({raw})"));
            }
        } else if c == '_' {
            i += 1;
            let raw = inline_latex_to_unicode(&read_group(&chars, &mut i));
            if let Some(sub) = to_subscript_unicode(&raw) {
                out.push_str(&sub);
            } else {
                out.push_str(&format!("_({raw})"));
            }
        } else if c == '{' || c == '}' {
            i += 1;
        } else if c == '-' && i + 1 < n && chars[i + 1] != '>' {
            out.push('−');
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Replace inline `$...$` LaTeX math spans across a text line while strictly preserving
/// currency amounts like `$100`, `$1,250.00`, `$49/mo`, and code spans `` `$x$` ``.
pub fn expand_inline_math_line(line: &str) -> String {
    if !line.contains('$') {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(line.len() + 16);
    let mut i = 0usize;
    let mut in_code = false;

    while i < n {
        if chars[i] == '`' {
            in_code = !in_code;
            out.push('`');
            i += 1;
            continue;
        }
        if !in_code && chars[i] == '$' && (i == 0 || chars[i - 1] != '\\') {
            // Skip `$$` (display math handled at block level)
            if i + 1 < n && chars[i + 1] == '$' {
                out.push_str("$$");
                i += 2;
                continue;
            }
            // Currency guard: `$ ` or `$100` where closing `$` does not form a valid math expression
            if i + 1 < n && !chars[i + 1].is_whitespace() {
                // Find closing unescaped `$`
                let mut j = i + 1;
                while j < n {
                    if chars[j] == '$' && chars[j - 1] != '\\' && !(j + 1 < n && chars[j + 1] == '$') {
                        break;
                    }
                    if chars[j] == '`' {
                        j = n;
                        break;
                    }
                    j += 1;
                }
                if j < n && j > i + 1 && !chars[j - 1].is_whitespace() {
                    let inner: String = chars[i + 1..j].iter().collect();
                    // Currency guard: if inner starts with a digit and has no math operators/backslash/letters
                    // OR looks like "$100 and $200" (contains space + prose words without LaTeX)
                    let starts_digit = inner.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
                    let has_latex = inner.contains('\\')
                        || inner.contains('^')
                        || inner.contains('_')
                        || inner.contains('=')
                        || inner.contains('<')
                        || inner.contains('>')
                        || inner.contains('+')
                        || inner.contains('*');
                    let looks_like_two_prices = starts_digit && !has_latex && inner.contains(' ');
                    if !looks_like_two_prices && (has_latex || inner.len() <= 24) && !(starts_digit && !has_latex) {
                        out.push_str(&inline_latex_to_unicode(&inner));
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Recursive-Descent Display Math AST & 2D Box-Model Layout Engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum MathNode {
    Row(Vec<MathNode>),
    Sym { text: String, italic: bool, bold: bool },
    Op(String),
    Frac { num: Box<MathNode>, den: Box<MathNode> },
    Sqrt { index: Option<Box<MathNode>>, body: Box<MathNode> },
    SupSub {
        base: Box<MathNode>,
        sup: Option<Box<MathNode>>,
        sub: Option<Box<MathNode>>,
    },
    BigOp {
        sym: String,
        lower: Option<Box<MathNode>>,
        upper: Option<Box<MathNode>>,
    },
    Matrix {
        left: char,
        right: char,
        rows: Vec<Vec<MathNode>>,
    },
    Delim {
        left: char,
        right: char,
        inner: Box<MathNode>,
    },
    Accent {
        kind: char, // '^', '-', '~', '>'
        body: Box<MathNode>,
    },
    Space(f64),
}

struct MathParser {
    chars: Vec<char>,
    pos: usize,
    tag: Option<String>,
}

impl MathParser {
    fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            pos: 0,
            tag: None,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.pos += 1;
        }
    }

    fn read_cmd(&mut self) -> String {
        let mut s = String::new();
        if let Some(c) = self.peek() {
            if !c.is_ascii_alphabetic() {
                self.pos += 1;
                s.push(c);
                return s;
            }
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                self.pos += 1;
                s.push(c);
            } else {
                break;
            }
        }
        s
    }

    fn read_raw_group(&mut self) -> String {
        self.skip_ws();
        if self.peek() == Some('{') {
            self.pos += 1;
            let mut depth = 1usize;
            let mut out = String::new();
            while let Some(c) = self.next() {
                if c == '{' {
                    depth += 1;
                    out.push(c);
                } else if c == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    out.push(c);
                } else {
                    out.push(c);
                }
            }
            out
        } else {
            self.next().map(|c| c.to_string()).unwrap_or_default()
        }
    }

    fn parse_seq(&mut self, stop: Option<&str>) -> MathNode {
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            let Some(c) = self.peek() else { break };
            if c == '}' && stop == Some("}") {
                self.pos += 1;
                break;
            }
            if c == ']' && stop == Some("]") {
                self.pos += 1;
                break;
            }
            if stop == Some("cell") && (c == '&' || (c == '\\' && self.chars.get(self.pos + 1) == Some(&'\\'))) {
                break;
            }
            if stop == Some("cell") && c == '\\' && self.starts_with("\\end{") {
                break;
            }
            if stop == Some("right") && c == '\\' && self.starts_with("\\right") {
                break;
            }
            if let Some(atom) = self.parse_scripted() {
                items.push(atom);
            } else {
                break;
            }
        }
        if items.len() == 1 {
            items.pop().unwrap()
        } else {
            MathNode::Row(items)
        }
    }

    fn starts_with(&self, pat: &str) -> bool {
        let p: Vec<char> = pat.chars().collect();
        self.pos + p.len() <= self.chars.len() && self.chars[self.pos..self.pos + p.len()] == p[..]
    }

    fn parse_scripted(&mut self) -> Option<MathNode> {
        let base = self.parse_atom()?;
        let mut sup: Option<Box<MathNode>> = None;
        let mut sub: Option<Box<MathNode>> = None;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('^') => {
                    self.pos += 1;
                    if let Some(a) = self.parse_atom() {
                        sup = Some(Box::new(a));
                    }
                }
                Some('_') => {
                    self.pos += 1;
                    if let Some(a) = self.parse_atom() {
                        sub = Some(Box::new(a));
                    }
                }
                _ => break,
            }
        }
        if sup.is_none() && sub.is_none() {
            return Some(base);
        }
        if let MathNode::BigOp { sym, .. } = base {
            return Some(MathNode::BigOp { sym, lower: sub, upper: sup });
        }
        Some(MathNode::SupSub { base: Box::new(base), sup, sub })
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        self.skip_ws();
        let c = self.peek()?;
        match c {
            '{' => {
                self.pos += 1;
                Some(self.parse_seq(Some("}")))
            }
            '\\' => {
                self.pos += 1;
                let cmd = self.read_cmd();
                match cmd.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let num = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        let den = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Frac { num: Box::new(num), den: Box::new(den) })
                    }
                    "sqrt" => {
                        self.skip_ws();
                        let index = if self.peek() == Some('[') {
                            self.pos += 1;
                            Some(Box::new(self.parse_seq(Some("]"))))
                        } else {
                            None
                        };
                        let body = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Sqrt { index, body: Box::new(body) })
                    }
                    "text" | "mathrm" | "operatorname" => {
                        let t = self.read_raw_group();
                        Some(MathNode::Sym { text: t, italic: false, bold: false })
                    }
                    "mathcal" | "mathscr" | "mathit" => {
                        let t = self.read_raw_group();
                        Some(MathNode::Sym { text: t, italic: true, bold: false })
                    }
                    "mathbf" | "textbf" | "boldsymbol" | "mathfrak" => {
                        let t = self.read_raw_group();
                        Some(MathNode::Sym { text: t, italic: false, bold: true })
                    }
                    "mathbb" => {
                        let t = self.read_raw_group();
                        let mapped: String = t
                            .chars()
                            .map(|ch| blackboard_char(ch).map(|s| s.to_string()).unwrap_or_else(|| ch.to_string()))
                            .collect();
                        Some(MathNode::Sym { text: mapped, italic: false, bold: true })
                    }
                    "tag" => {
                        let t = self.read_raw_group();
                        self.tag = Some(t);
                        Some(MathNode::Space(0.0))
                    }
                    "hat" => {
                        let body = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Accent { kind: '^', body: Box::new(body) })
                    }
                    "bar" | "overline" => {
                        let body = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Accent { kind: '-', body: Box::new(body) })
                    }
                    "vec" => {
                        let body = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Accent { kind: '>', body: Box::new(body) })
                    }
                    "tilde" => {
                        let body = self.parse_atom().unwrap_or(MathNode::Row(vec![]));
                        Some(MathNode::Accent { kind: '~', body: Box::new(body) })
                    }
                    "left" => {
                        self.skip_ws();
                        let lch = self.read_delim_char();
                        let inner = self.parse_seq(Some("right"));
                        let rch = if self.starts_with("\\right") {
                            self.pos += 6;
                            self.skip_ws();
                            self.read_delim_char()
                        } else {
                            '.'
                        };
                        Some(MathNode::Delim { left: lch, right: rch, inner: Box::new(inner) })
                    }
                    "begin" => {
                        let env = self.read_raw_group();
                        let (l, r) = match env.as_str() {
                            "pmatrix" => ('(', ')'),
                            "bmatrix" => ('[', ']'),
                            "Bmatrix" | "cases" => ('{', if env == "cases" { '.' } else { '}' }),
                            "vmatrix" => ('|', '|'),
                            _ => ('.', '.'),
                        };
                        let mut rows = Vec::new();
                        let mut cur_row = Vec::new();
                        loop {
                            let cell = self.parse_seq(Some("cell"));
                            cur_row.push(cell);
                            self.skip_ws();
                            if self.peek() == Some('&') {
                                self.pos += 1;
                                continue;
                            }
                            if self.starts_with("\\\\") {
                                self.pos += 2;
                                rows.push(std::mem::take(&mut cur_row));
                                continue;
                            }
                            if self.starts_with("\\end{") {
                                self.pos += 4;
                                let _ = self.read_raw_group();
                                rows.push(cur_row);
                                break;
                            }
                            if self.peek().is_none() {
                                rows.push(cur_row);
                                break;
                            }
                            self.pos += 1;
                        }
                        Some(MathNode::Matrix { left: l, right: r, rows })
                    }
                    "quad" => Some(MathNode::Space(10.0)),
                    "qquad" => Some(MathNode::Space(20.0)),
                    "," | ";" | ":" => Some(MathNode::Space(3.5)),
                    "!" => Some(MathNode::Space(0.0)),
                    other if is_big_op(other) => {
                        let sym = latex_symbol(other).unwrap_or(other).to_string();
                        Some(MathNode::BigOp { sym, lower: None, upper: None })
                    }
                    other if is_upright_func(other) => {
                        Some(MathNode::Sym { text: other.to_string(), italic: false, bold: false })
                    }
                    other => {
                        let sym = latex_symbol(other).unwrap_or(other).to_string();
                        let is_op = matches!(
                            sym.as_str(),
                            "=" | "+" | "−" | "±" | "×" | "÷" | "·" | "≤" | "≥" | "≠" | "≈" | "≡"
                                | "→" | "⇒" | "⇔" | "∈" | "∉" | "⊂" | "⊆" | "∪" | "∩"
                        );
                        if is_op {
                            Some(MathNode::Op(sym))
                        } else {
                            Some(MathNode::Sym { text: sym, italic: false, bold: false })
                        }
                    }
                }
            }
            '0'..='9' => {
                let mut num = String::new();
                while let Some(d) = self.peek() {
                    if d.is_ascii_digit() || d == '.' {
                        self.pos += 1;
                        num.push(d);
                    } else {
                        break;
                    }
                }
                Some(MathNode::Sym { text: num, italic: false, bold: false })
            }
            '+' | '-' | '=' | '<' | '>' => {
                self.pos += 1;
                let s = if c == '-' { "−".to_string() } else { c.to_string() };
                Some(MathNode::Op(s))
            }
            ',' | ';' | ':' | '(' | ')' | '[' | ']' | '|' | '/' | '!' | '.' => {
                self.pos += 1;
                Some(MathNode::Sym { text: c.to_string(), italic: false, bold: false })
            }
            _ => {
                self.pos += 1;
                let italic = c.is_ascii_alphabetic();
                Some(MathNode::Sym { text: c.to_string(), italic, bold: false })
            }
        }
    }

    fn read_delim_char(&mut self) -> char {
        match self.peek() {
            Some('\\') => {
                self.pos += 1;
                let cmd = self.read_cmd();
                match cmd.as_str() {
                    "{" => '{',
                    "}" => '}',
                    "|" => '|',
                    _ => '.',
                }
            }
            Some(c) => {
                self.pos += 1;
                c
            }
            None => '.',
        }
    }
}

struct Box2D {
    w: f64,
    ascent: f64,  // height above math baseline (axis + ascender)
    descent: f64, // depth below math baseline
    glyphs: Vec<MathGlyph>, // y_pt relative to baseline (negative = above, positive = below)
    lines: Vec<MathLine>,   // y relative to baseline
}

impl Box2D {
    fn empty() -> Self {
        Self { w: 0.0, ascent: 0.0, descent: 0.0, glyphs: vec![], lines: vec![] }
    }

    fn shift(&mut self, dx: f64, dy: f64) {
        for g in &mut self.glyphs {
            g.x_pt += dx;
            g.y_pt += dy;
        }
        for l in &mut self.lines {
            l.x1_pt += dx;
            l.y1_pt += dy;
            l.x2_pt += dx;
            l.y2_pt += dy;
        }
    }
}

fn est_text_w(text: &str, size_pt: f64) -> f64 {
    let mut w = 0.0_f64;
    for ch in text.chars() {
        let factor = match ch {
            ' ' => 0.30,
            'i' | 'l' | 'j' | '!' | '|' | '.' | ',' | ':' | ';' => 0.30,
            '(' | ')' | '[' | ']' | '1' | 'f' | 't' | 'r' => 0.40,
            'm' | 'w' | 'M' | 'W' | '∑' | '∏' | 'Ω' | 'Σ' | '∞' | '⇒' | '⇔' => 0.82,
            '∫' | '∬' | '∮' => 0.56,
            _ if ch.is_ascii_uppercase() => 0.68,
            _ => 0.56,
        };
        w += size_pt * factor;
    }
    w.max(size_pt * 0.25)
}

fn draw_stretchy_delim(lines: &mut Vec<MathLine>, ch: char, x: f64, top_y: f64, bot_y: f64, w: f64) {
    let stroke = 0.95;
    let h = (bot_y - top_y).max(10.0);
    match ch {
        '[' => {
            let tick = (w * 0.65).min(4.2);
            lines.push(MathLine { x1_pt: x + tick, y1_pt: top_y, x2_pt: x + 0.8, y2_pt: top_y, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: x + 0.8, y1_pt: top_y, x2_pt: x + 0.8, y2_pt: bot_y, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: x + 0.8, y1_pt: bot_y, x2_pt: x + tick, y2_pt: bot_y, stroke_pt: stroke });
        }
        ']' => {
            let tick = (w * 0.65).min(4.2);
            let xr = x + w - 0.8;
            lines.push(MathLine { x1_pt: xr - tick, y1_pt: top_y, x2_pt: xr, y2_pt: top_y, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xr, y1_pt: top_y, x2_pt: xr, y2_pt: bot_y, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xr - tick, y1_pt: bot_y, x2_pt: xr, y2_pt: bot_y, stroke_pt: stroke });
        }
        '(' => {
            let mid = (top_y + bot_y) * 0.5;
            let bow = (w * 0.55).min(4.0);
            let steps = 6usize;
            let mut px = x + w * 0.85;
            let mut py = top_y;
            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let y = top_y + t * h;
                let curve = (t * std::f64::consts::PI).sin();
                let nx = x + w * 0.85 - bow * curve;
                lines.push(MathLine { x1_pt: px, y1_pt: py, x2_pt: nx, y2_pt: y, stroke_pt: stroke });
                px = nx;
                py = y;
            }
            let _ = mid;
        }
        ')' => {
            let bow = (w * 0.55).min(4.0);
            let steps = 6usize;
            let mut px = x + w * 0.15;
            let mut py = top_y;
            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let y = top_y + t * h;
                let curve = (t * std::f64::consts::PI).sin();
                let nx = x + w * 0.15 + bow * curve;
                lines.push(MathLine { x1_pt: px, y1_pt: py, x2_pt: nx, y2_pt: y, stroke_pt: stroke });
                px = nx;
                py = y;
            }
        }
        '|' => {
            let xc = x + w * 0.5;
            lines.push(MathLine { x1_pt: xc, y1_pt: top_y, x2_pt: xc, y2_pt: bot_y, stroke_pt: stroke });
        }
        '{' => {
            let mid = (top_y + bot_y) * 0.5;
            let xc = x + w * 0.55;
            lines.push(MathLine { x1_pt: x + w * 0.9, y1_pt: top_y, x2_pt: xc, y2_pt: top_y + 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: top_y + 2.5, x2_pt: xc, y2_pt: mid - 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: mid - 2.5, x2_pt: x + 0.8, y2_pt: mid, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: x + 0.8, y1_pt: mid, x2_pt: xc, y2_pt: mid + 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: mid + 2.5, x2_pt: xc, y2_pt: bot_y - 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: bot_y - 2.5, x2_pt: x + w * 0.9, y2_pt: bot_y, stroke_pt: stroke });
        }
        '}' => {
            let mid = (top_y + bot_y) * 0.5;
            let xc = x + w * 0.45;
            lines.push(MathLine { x1_pt: x + w * 0.1, y1_pt: top_y, x2_pt: xc, y2_pt: top_y + 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: top_y + 2.5, x2_pt: xc, y2_pt: mid - 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: mid - 2.5, x2_pt: x + w - 0.8, y2_pt: mid, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: x + w - 0.8, y1_pt: mid, x2_pt: xc, y2_pt: mid + 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: mid + 2.5, x2_pt: xc, y2_pt: bot_y - 2.5, stroke_pt: stroke });
            lines.push(MathLine { x1_pt: xc, y1_pt: bot_y - 2.5, x2_pt: x + w * 0.1, y2_pt: bot_y, stroke_pt: stroke });
        }
        _ => {}
    }
}

fn layout_node(node: &MathNode, size_pt: f64) -> Box2D {
    let axis = size_pt * 0.28; // vertical math axis above baseline
    match node {
        MathNode::Space(sp) => Box2D { w: *sp, ascent: size_pt * 0.7, descent: size_pt * 0.2, glyphs: vec![], lines: vec![] },
        MathNode::Sym { text, italic, bold } => {
            let w = est_text_w(text, size_pt);
            Box2D {
                w,
                ascent: size_pt * 0.78,
                descent: size_pt * 0.22,
                glyphs: vec![MathGlyph {
                    x_pt: 0.0,
                    y_pt: 0.0,
                    size_pt,
                    italic: *italic,
                    bold: *bold,
                    text: text.clone(),
                }],
                lines: vec![],
            }
        }
        MathNode::Op(sym) => {
            let pad = size_pt * 0.24;
            let gw = est_text_w(sym, size_pt);
            Box2D {
                w: gw + pad * 2.0,
                ascent: size_pt * 0.78,
                descent: size_pt * 0.22,
                glyphs: vec![MathGlyph {
                    x_pt: pad,
                    y_pt: 0.0,
                    size_pt,
                    italic: false,
                    bold: false,
                    text: sym.clone(),
                }],
                lines: vec![],
            }
        }
        MathNode::Row(items) => {
            let mut out = Box2D::empty();
            let mut x = 0.0_f64;
            for (idx, it) in items.iter().enumerate() {
                let mut b = layout_node(it, size_pt);
                b.shift(x, 0.0);
                x += b.w;
                if idx + 1 < items.len() {
                    x += size_pt * 0.06;
                }
                out.ascent = out.ascent.max(b.ascent);
                out.descent = out.descent.max(b.descent);
                out.glyphs.extend(b.glyphs);
                out.lines.extend(b.lines);
            }
            out.w = x;
            out
        }
        MathNode::Frac { num, den } => {
            let sub_sz = (size_pt * 0.82).max(7.5);
            let mut nb = layout_node(num, sub_sz);
            let mut db = layout_node(den, sub_sz);
            let pad_x = 4.0;
            let gap = 3.2;
            let bar_w = nb.w.max(db.w) + pad_x * 2.0;
            let nx = (bar_w - nb.w) * 0.5;
            let dx = (bar_w - db.w) * 0.5;
            // Fraction bar sits on math axis (`y = -axis`)
            let bar_y = -axis;
            let num_dy = bar_y - gap - nb.descent;
            let den_dy = bar_y + gap + db.ascent;
            nb.shift(nx, num_dy);
            db.shift(dx, den_dy);

            let ascent = (-(num_dy - nb.ascent)).max(size_pt * 0.9);
            let descent = (den_dy + db.descent).max(size_pt * 0.4);
            let mut glyphs = nb.glyphs;
            glyphs.extend(db.glyphs);
            let mut lines = nb.lines;
            lines.extend(db.lines);
            lines.push(MathLine {
                x1_pt: 0.0,
                y1_pt: bar_y,
                x2_pt: bar_w,
                y2_pt: bar_y,
                stroke_pt: 0.75,
            });
            Box2D { w: bar_w + 2.0, ascent, descent, glyphs, lines }
        }
        MathNode::Sqrt { index, body } => {
            let mut bb = layout_node(body, size_pt);
            let pad_l = 3.0;
            let idx_w = if index.is_some() { size_pt * 0.45 } else { 0.0 };
            let hook_w = size_pt * 0.65;
            let top_y = -(bb.ascent + 2.6);
            let bot_y = bb.descent + 1.0;
            let mid_y = (top_y + bot_y) * 0.52;
            bb.shift(pad_l + idx_w + hook_w + 2.5, 0.0);

            let mut glyphs = bb.glyphs;
            let mut lines = bb.lines;
            if let Some(ref idx_node) = index {
                let mut ib = layout_node(idx_node, (size_pt * 0.58).max(6.5));
                ib.shift(pad_l + 0.5, mid_y - 2.0);
                glyphs.extend(ib.glyphs);
                lines.extend(ib.lines);
            }
            let x0 = pad_l + idx_w;
            // Crisp vector radical hook + horizontal vinculum overbar
            lines.push(MathLine { x1_pt: x0, y1_pt: mid_y + 1.5, x2_pt: x0 + hook_w * 0.28, y2_pt: mid_y, stroke_pt: 0.75 });
            lines.push(MathLine { x1_pt: x0 + hook_w * 0.28, y1_pt: mid_y, x2_pt: x0 + hook_w * 0.58, y2_pt: bot_y, stroke_pt: 1.05 });
            lines.push(MathLine { x1_pt: x0 + hook_w * 0.58, y1_pt: bot_y, x2_pt: x0 + hook_w + 0.8, y2_pt: top_y, stroke_pt: 0.85 });
            lines.push(MathLine { x1_pt: x0 + hook_w + 0.8, y1_pt: top_y, x2_pt: x0 + hook_w + 4.0 + bb.w, y2_pt: top_y, stroke_pt: 0.75 });
            Box2D {
                w: pad_l + idx_w + hook_w + 5.0 + bb.w,
                ascent: bb.ascent + 3.8,
                descent: bb.descent + 1.5,
                glyphs,
                lines,
            }
        }
        MathNode::SupSub { base, sup, sub } => {
            let mut b = layout_node(base, size_pt);
            let sc_sz = (size_pt * 0.66).max(6.5);
            let mut extra_w = 0.0_f64;
            let base_w = b.w;
            if let Some(ref sp) = sup {
                let mut sb = layout_node(sp, sc_sz);
                let dy = -(b.ascent * 0.55 + sb.descent * 0.3);
                sb.shift(base_w + 0.8, dy);
                b.ascent = b.ascent.max(-(dy - sb.ascent));
                extra_w = extra_w.max(sb.w + 1.2);
                b.glyphs.extend(sb.glyphs);
                b.lines.extend(sb.lines);
            }
            if let Some(ref sb_node) = sub {
                let mut lb = layout_node(sb_node, sc_sz);
                let dy = b.descent + lb.ascent * 0.45;
                lb.shift(base_w + 0.8, dy);
                b.descent = b.descent.max(dy + lb.descent);
                extra_w = extra_w.max(lb.w + 1.2);
                b.glyphs.extend(lb.glyphs);
                b.lines.extend(lb.lines);
            }
            b.w = base_w + extra_w;
            b
        }
        MathNode::BigOp { sym, lower, upper } => {
            let op_sz = if sym == "lim" { size_pt * 1.0 } else { size_pt * 1.65 };
            let op_w = est_text_w(sym, op_sz);
            let lim_sz = (size_pt * 0.65).max(6.8);
            let mut ub = upper.as_ref().map(|n| layout_node(n, lim_sz));
            let mut lb = lower.as_ref().map(|n| layout_node(n, lim_sz));

            let col_w = op_w
                .max(ub.as_ref().map(|b| b.w).unwrap_or(0.0))
                .max(lb.as_ref().map(|b| b.w).unwrap_or(0.0))
                + 4.0;
            let op_y = if sym == "lim" { 0.0 } else { op_sz * 0.14 };
            let mut ascent = op_sz * 0.66;
            let mut descent = op_sz * 0.34;
            let mut glyphs = vec![MathGlyph {
                x_pt: (col_w - op_w) * 0.5,
                y_pt: op_y,
                size_pt: op_sz,
                italic: false,
                bold: false,
                text: sym.clone(),
            }];
            let mut lines = Vec::new();
            if let Some(mut u) = ub.take() {
                let dy = -(ascent + 2.2 + u.descent);
                u.shift((col_w - u.w) * 0.5, dy);
                ascent = (-(dy - u.ascent)).max(ascent);
                glyphs.extend(u.glyphs);
                lines.extend(u.lines);
            }
            if let Some(mut l) = lb.take() {
                let dy = descent + 2.2 + l.ascent;
                l.shift((col_w - l.w) * 0.5, dy);
                descent = (dy + l.descent).max(descent);
                glyphs.extend(l.glyphs);
                lines.extend(l.lines);
            }
            Box2D { w: col_w + 3.0, ascent, descent, glyphs, lines }
        }
        MathNode::Delim { left, right, inner } => {
            let mut ib = layout_node(inner, size_pt);
            let lw = if *left == '.' { 0.0 } else { 7.5 };
            let rw = if *right == '.' { 0.0 } else { 7.5 };
            ib.shift(lw + 1.5, 0.0);
            let top_y = -(ib.ascent + 1.5);
            let bot_y = ib.descent + 1.5;
            let mut lines = ib.lines;
            if *left != '.' {
                draw_stretchy_delim(&mut lines, *left, 0.0, top_y, bot_y, lw);
            }
            if *right != '.' {
                draw_stretchy_delim(&mut lines, *right, lw + ib.w + 3.0, top_y, bot_y, rw);
            }
            Box2D {
                w: lw + ib.w + rw + 3.0,
                ascent: ib.ascent + 2.0,
                descent: ib.descent + 2.0,
                glyphs: ib.glyphs,
                lines,
            }
        }
        MathNode::Matrix { left, right, rows } => {
            let cell_sz = (size_pt * 0.90).max(8.0);
            let mut laid: Vec<Vec<Box2D>> = Vec::with_capacity(rows.len());
            let mut max_cols = 0usize;
            for r in rows {
                max_cols = max_cols.max(r.len());
                laid.push(r.iter().map(|c| layout_node(c, cell_sz)).collect());
            }
            let mut col_w = vec![0.0_f64; max_cols];
            let mut row_h = vec![0.0_f64; laid.len()];
            let mut row_asc = vec![0.0_f64; laid.len()];
            for (ri, r) in laid.iter().enumerate() {
                for (ci, b) in r.iter().enumerate() {
                    col_w[ci] = col_w[ci].max(b.w);
                    row_asc[ri] = row_asc[ri].max(b.ascent);
                    row_h[ri] = row_h[ri].max(b.ascent + b.descent);
                }
            }
            let col_gap = 12.0;
            let row_gap = 6.0;
            let inner_w: f64 = col_w.iter().sum::<f64>() + col_gap * max_cols.saturating_sub(1) as f64;
            let total_h: f64 = row_h.iter().sum::<f64>() + row_gap * laid.len().saturating_sub(1) as f64;
            let lw = if *left == '.' { 0.0 } else { 8.0 };
            let rw = if *right == '.' { 0.0 } else { 8.0 };
            let top_y = -(total_h * 0.5 + axis);
            let bot_y = top_y + total_h;

            let mut glyphs = Vec::new();
            let mut lines = Vec::new();
            let mut cur_y = top_y;
            for (ri, r) in laid.into_iter().enumerate() {
                let mut cur_x = lw + 4.0;
                for (ci, mut b) in r.into_iter().enumerate() {
                    let dx = cur_x + (col_w[ci] - b.w) * 0.5;
                    let dy = cur_y + row_asc[ri];
                    b.shift(dx, dy);
                    glyphs.extend(b.glyphs);
                    lines.extend(b.lines);
                    cur_x += col_w[ci] + col_gap;
                }
                cur_y += row_h[ri] + row_gap;
            }
            if *left != '.' {
                draw_stretchy_delim(&mut lines, *left, 0.0, top_y - 2.0, bot_y + 2.0, lw);
            }
            if *right != '.' {
                draw_stretchy_delim(&mut lines, *right, lw + inner_w + 8.0, top_y - 2.0, bot_y + 2.0, rw);
            }
            Box2D {
                w: lw + inner_w + rw + 8.0,
                ascent: (-top_y + 3.0).max(size_pt),
                descent: (bot_y + 3.0).max(size_pt * 0.4),
                glyphs,
                lines,
            }
        }
        MathNode::Accent { kind, body } => {
            let mut b = layout_node(body, size_pt);
            let y_acc = -(b.ascent + 2.0);
            match *kind {
                '-' => b.lines.push(MathLine { x1_pt: 0.5, y1_pt: y_acc, x2_pt: b.w - 0.5, y2_pt: y_acc, stroke_pt: 0.75 }),
                '^' => {
                    let mid = b.w * 0.5;
                    b.lines.push(MathLine { x1_pt: mid - 3.0, y1_pt: y_acc + 1.5, x2_pt: mid, y2_pt: y_acc - 1.5, stroke_pt: 0.75 });
                    b.lines.push(MathLine { x1_pt: mid, y1_pt: y_acc - 1.5, x2_pt: mid + 3.0, y2_pt: y_acc + 1.5, stroke_pt: 0.75 });
                }
                '>' => {
                    b.lines.push(MathLine { x1_pt: 0.5, y1_pt: y_acc, x2_pt: b.w - 0.5, y2_pt: y_acc, stroke_pt: 0.7 });
                    b.lines.push(MathLine { x1_pt: b.w - 2.6, y1_pt: y_acc - 1.6, x2_pt: b.w - 0.5, y2_pt: y_acc, stroke_pt: 0.7 });
                    b.lines.push(MathLine { x1_pt: b.w - 2.6, y1_pt: y_acc + 1.6, x2_pt: b.w - 0.5, y2_pt: y_acc, stroke_pt: 0.7 });
                }
                _ => {
                    b.glyphs.push(MathGlyph {
                        x_pt: b.w * 0.25,
                        y_pt: y_acc + 1.5,
                        size_pt: size_pt * 0.75,
                        italic: false,
                        bold: false,
                        text: "~".to_string(),
                    });
                }
            }
            b.ascent += 4.0;
            b
        }
    }
}

/// Compile a display LaTeX math expression into a crisp 2D vector `MathLayout`.
pub fn layout_display_math(latex: &str, base_size_pt: f64, explicit_tag: Option<&str>) -> MathLayout {
    let mut parser = MathParser::new(latex.trim());
    let ast = parser.parse_seq(None);
    let mut b = layout_node(&ast, base_size_pt);
    let pad_x = 12.0;
    let pad_y = 8.0;
    let baseline_y = pad_y + b.ascent;
    b.shift(pad_x, baseline_y);

    let tag = explicit_tag
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(parser.tag);

    MathLayout {
        width_pt: (b.w + pad_x * 2.0).max(40.0),
        height_pt: (b.ascent + b.descent + pad_y * 2.0).max(24.0),
        glyphs: b.glyphs,
        lines: b.lines,
        tag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_math_converts_latex_and_preserves_currency() {
        let s = expand_inline_math_line(
            "Pricing starts at $100 and scales to $2,500 while $E = mc^2$ and $\\alpha + \\beta \\le \\pi$.",
        );
        assert!(s.contains("$100"));
        assert!(s.contains("$2,500"));
        assert!(s.contains("E = mc²"));
        assert!(s.contains("α + β ≤ π"));
    }

    #[test]
    fn display_math_lays_out_fraction_sqrt_sum_and_matrix() {
        let m = layout_display_math(
            r"\mathcal{L}(\theta) = \sum_{i=1}^{n} \frac{\sqrt{x_i^2 + \epsilon}}{n} + \begin{bmatrix} a & b \\ c & d \end{bmatrix} \tag{1}",
            13.0,
            None,
        );
        assert!(m.width_pt > 80.0);
        assert!(m.height_pt > 32.0);
        assert!(m.lines.len() >= 5); // fraction bar + sqrt hook + matrix brackets
        assert_eq!(m.tag.as_deref(), Some("1"));
    }
}
