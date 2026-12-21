//! Pure-Rust zero-dependency Vector SVG to PDF 1.4 emitter.
//! Parses `<svg>` viewBox/dimensions and renders `<rect>`, `<circle>`, `<ellipse>`, `<line>`,
//! `<polyline>`, `<polygon>`, `<path d="...">` (M/L/H/V/C/S/Q/T/A/Z), and nested `<g transform="...">`
//! directly as infinite-DPI native PDF vector paths inside a clipped, aspect-ratio-preserving box.

use std::vec::Vec;

#[derive(Clone, Debug)]
pub struct VectorLabel {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub size_pt: f64,
    pub bold: bool,
    /// 0 = left, 1 = center, 2 = right
    pub align: u8,
    pub rgb: (u8, u8, u8),
}

#[derive(Clone, Debug)]
pub struct VectorSvg {
    pub vb_x: f64,
    pub vb_y: f64,
    pub vb_w: f64,
    pub vb_h: f64,
    pub pdf_ops: String,
    pub labels: Vec<VectorLabel>,
}

#[derive(Clone, Copy)]
struct Style {
    fill: Option<(f64, f64, f64)>,
    stroke: Option<(f64, f64, f64)>,
    stroke_w: f64,
    evenodd: bool,
    font_size: f64,
    font_bold: bool,
    /// 0 = start/left, 1 = middle/center, 2 = end/right
    text_align: u8,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Some((0.0, 0.0, 0.0)),
            stroke: None,
            stroke_w: 1.0,
            evenodd: false,
            font_size: 12.0,
            font_bold: false,
            text_align: 0,
        }
    }
}

fn parse_color(raw: &str) -> Option<Option<(f64, f64, f64)>> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s == "inherit" {
        return None;
    }
    if s == "none" || s == "transparent" {
        return Some(None);
    }
    if let Some(hex) = s.strip_prefix('#') {
        let b = hex.as_bytes();
        if b.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let bl = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(Some((r as f64 / 255.0, g as f64 / 255.0, bl as f64 / 255.0)));
        }
        if b.len() >= 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let bl = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Some((r as f64 / 255.0, g as f64 / 255.0, bl as f64 / 255.0)));
        }
    }
    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<f64> = inner
            .split(',')
            .filter_map(|p| p.trim().trim_end_matches('%').parse::<f64>().ok())
            .collect();
        if parts.len() >= 3 {
            if parts.len() >= 4 && parts[3] <= 0.01 {
                return Some(None);
            }
            return Some(Some((
                (parts[0] / 255.0).clamp(0.0, 1.0),
                (parts[1] / 255.0).clamp(0.0, 1.0),
                (parts[2] / 255.0).clamp(0.0, 1.0),
            )));
        }
    }
    let named = match s.as_str() {
        "black" => (0.0, 0.0, 0.0),
        "white" => (1.0, 1.0, 1.0),
        "red" => (0.937, 0.267, 0.267),
        "green" => (0.063, 0.725, 0.506),
        "blue" => (0.145, 0.388, 0.922),
        "navy" => (0.059, 0.090, 0.165),
        "teal" => (0.051, 0.580, 0.533),
        "orange" => (0.976, 0.451, 0.086),
        "yellow" | "gold" => (0.918, 0.702, 0.031),
        "purple" | "indigo" => (0.388, 0.400, 0.945),
        "gray" | "grey" => (0.392, 0.455, 0.545),
        "lightgray" | "lightgrey" | "silver" => (0.886, 0.910, 0.941),
        "currentcolor" => (0.059, 0.090, 0.165),
        _ => return None,
    };
    Some(Some(named))
}

fn color_to_u8(c: (f64, f64, f64)) -> (u8, u8, u8) {
    (
        (c.0.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.1.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.2.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn parse_num(s: &str) -> Option<f64> {
    let trimmed = s
        .trim()
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim_end_matches('%');
    trimmed.parse::<f64>().ok()
}

fn parse_len_with_em(s: &str, font_size: f64) -> Option<f64> {
    let trimmed = s.trim();
    if let Some(em) = trimmed.strip_suffix("em") {
        em.trim().parse::<f64>().ok().map(|v| v * font_size)
    } else {
        parse_num(trimmed)
    }
}

fn parse_font_weight_bold(raw: &str) -> Option<bool> {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "bold" | "bolder" => Some(true),
        "normal" | "lighter" => Some(false),
        _ => s.parse::<u32>().ok().map(|n| n >= 600),
    }
}

fn parse_text_anchor(raw: &str) -> Option<u8> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "start" | "left" => Some(0),
        "middle" | "center" => Some(1),
        "end" | "right" => Some(2),
        _ => None,
    }
}

fn parse_attrs(tag_body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = tag_body.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    while i < n {
        while i < n && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let ks = i;
        while i < n && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' && bytes[i] != b'>' {
            i += 1;
        }
        if i == ks {
            i += 1;
            continue;
        }
        let key = tag_body[ks..i].to_ascii_lowercase();
        while i < n && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < n && bytes[i] == b'=' {
            i += 1;
            while i < n && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < n && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < n && bytes[i] != q {
                    i += 1;
                }
                out.push((key, tag_body[vs..i].to_string()));
                if i < n {
                    i += 1;
                }
            } else {
                let vs = i;
                while i < n && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                out.push((key, tag_body[vs..i].to_string()));
            }
        }
    }
    out
}

fn get_attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn apply_style(base: Style, attrs: &[(String, String)]) -> Style {
    let mut st = base;
    if let Some(v) = get_attr(attrs, "fill") {
        if let Some(c) = parse_color(v) {
            st.fill = c;
        }
    }
    if let Some(v) = get_attr(attrs, "stroke") {
        if let Some(c) = parse_color(v) {
            st.stroke = c;
        }
    }
    if let Some(v) = get_attr(attrs, "stroke-width").and_then(parse_num) {
        st.stroke_w = v.max(0.0);
    }
    if let Some(v) = get_attr(attrs, "fill-rule") {
        st.evenodd = v.trim().eq_ignore_ascii_case("evenodd");
    }
    if let Some(v) = get_attr(attrs, "font-size").and_then(parse_num) {
        if v > 0.0 {
            st.font_size = v;
        }
    }
    if let Some(v) = get_attr(attrs, "font-weight").and_then(parse_font_weight_bold) {
        st.font_bold = v;
    }
    if let Some(v) = get_attr(attrs, "text-anchor").and_then(parse_text_anchor) {
        st.text_align = v;
    }
    if let Some(css) = get_attr(attrs, "style") {
        for decl in css.split(';') {
            if let Some((k, v)) = decl.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                match key.as_str() {
                    "fill" => {
                        if let Some(c) = parse_color(val) {
                            st.fill = c;
                        }
                    }
                    "stroke" => {
                        if let Some(c) = parse_color(val) {
                            st.stroke = c;
                        }
                    }
                    "stroke-width" => {
                        if let Some(w) = parse_num(val) {
                            st.stroke_w = w.max(0.0);
                        }
                    }
                    "fill-rule" => {
                        st.evenodd = val.eq_ignore_ascii_case("evenodd");
                    }
                    "font-size" => {
                        if let Some(fs) = parse_num(val) {
                            if fs > 0.0 {
                                st.font_size = fs;
                            }
                        }
                    }
                    "font-weight" => {
                        if let Some(b) = parse_font_weight_bold(val) {
                            st.font_bold = b;
                        }
                    }
                    "text-anchor" => {
                        if let Some(a) = parse_text_anchor(val) {
                            st.text_align = a;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    st
}

#[derive(Clone, Copy, Debug)]
struct Transform2D {
    /// Standard SVG/PDF affine matrix `[a, b, c, d, e, f]`:
    /// `x' = a*x + c*y + e`, `y' = b*x + d*y + f`.
    m: [f64; 6],
}

impl Transform2D {
    fn identity() -> Self {
        Self { m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0] }
    }

    fn concat(self, rhs: Self) -> Self {
        let [a1, b1, c1, d1, e1, f1] = self.m;
        let [a2, b2, c2, d2, e2, f2] = rhs.m;
        Self {
            m: [
                a1 * a2 + c1 * b2,
                b1 * a2 + d1 * b2,
                a1 * c2 + c1 * d2,
                b1 * c2 + d1 * d2,
                a1 * e2 + c1 * f2 + e1,
                b1 * e2 + d1 * f2 + f1,
            ],
        }
    }

    fn apply(self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.m;
        (a * x + c * y + e, b * x + d * y + f)
    }

    fn scale_factor(self) -> f64 {
        let [a, b, c, d, _, _] = self.m;
        let sy = c.hypot(d);
        let sx = a.hypot(b);
        if sy > 1e-6 {
            sy
        } else if sx > 1e-6 {
            sx
        } else {
            1.0
        }
    }
}

fn parse_transform_matrix(raw: &str) -> Transform2D {
    let mut acc = Transform2D::identity();
    let mut rest = raw.trim();
    while !rest.is_empty() {
        let Some(lp) = rest.find('(') else { break };
        let Some(rp_rel) = rest[lp + 1..].find(')') else { break };
        let rp = lp + 1 + rp_rel;
        let op = rest[..lp].trim().to_ascii_lowercase();
        let nums: Vec<f64> = rest[lp + 1..rp]
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .collect();
        match op.as_str() {
            "translate" if !nums.is_empty() => {
                let tx = nums[0];
                let ty = nums.get(1).copied().unwrap_or(0.0);
                acc = acc.concat(Transform2D { m: [1.0, 0.0, 0.0, 1.0, tx, ty] });
            }
            "scale" if !nums.is_empty() => {
                let sx = nums[0];
                let sy = nums.get(1).copied().unwrap_or(sx);
                acc = acc.concat(Transform2D { m: [sx, 0.0, 0.0, sy, 0.0, 0.0] });
            }
            "rotate" if !nums.is_empty() => {
                let rad = nums[0].to_radians();
                let (c, s) = (rad.cos(), rad.sin());
                if nums.len() >= 3 {
                    let (cx, cy) = (nums[1], nums[2]);
                    acc = acc
                        .concat(Transform2D { m: [1.0, 0.0, 0.0, 1.0, cx, cy] })
                        .concat(Transform2D { m: [c, s, -s, c, 0.0, 0.0] })
                        .concat(Transform2D { m: [1.0, 0.0, 0.0, 1.0, -cx, -cy] });
                } else {
                    acc = acc.concat(Transform2D { m: [c, s, -s, c, 0.0, 0.0] });
                }
            }
            "matrix" if nums.len() >= 6 => {
                acc = acc.concat(Transform2D {
                    m: [nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]],
                });
            }
            _ => {}
        }
        rest = rest[rp + 1..].trim_start();
    }
    acc
}

fn find_closing_tag(haystack: &str, tag_lower: &str) -> Option<(usize, usize)> {
    let bytes = haystack.as_bytes();
    let n = bytes.len();
    let tbytes = tag_lower.as_bytes();
    let tlen = tbytes.len();
    let mut pos = 0usize;
    while pos + 2 + tlen < n {
        if bytes[pos] == b'<' && bytes[pos + 1] == b'/' {
            let name_start = pos + 2;
            let name_end = name_start + tlen;
            if name_end <= n && bytes[name_start..name_end].eq_ignore_ascii_case(tbytes) {
                let mut k = name_end;
                while k < n && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < n && bytes[k] == b'>' {
                    return Some((pos, k + 1));
                }
            }
        }
        pos += 1;
    }
    None
}

fn strip_xml_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_xml_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            let mut ent = String::new();
            let mut closed = false;
            for c in chars.by_ref() {
                if c == ';' {
                    closed = true;
                    break;
                }
                ent.push(c);
                if ent.len() > 12 {
                    break;
                }
            }
            if closed {
                match ent.as_str() {
                    "amp" => out.push('&'),
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "quot" => out.push('"'),
                    "apos" => out.push('\''),
                    "nbsp" => out.push(' '),
                    s if s.starts_with("#x") || s.starts_with("#X") => {
                        if let Some(decoded) = u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32) {
                            out.push(decoded);
                        }
                    }
                    s if s.starts_with('#') => {
                        if let Some(decoded) = s[1..].parse::<u32>().ok().and_then(char::from_u32) {
                            out.push(decoded);
                        }
                    }
                    _ => {
                        out.push('&');
                        out.push_str(&ent);
                        out.push(';');
                    }
                }
            } else {
                out.push('&');
                out.push_str(&ent);
            }
        } else {
            out.push(ch);
        }
    }
    let mut collapsed = String::with_capacity(out.len());
    let mut prev_ws = true;
    for ch in out.chars() {
        if ch.is_ascii_whitespace() {
            if !prev_ws {
                collapsed.push(' ');
                prev_ws = true;
            }
        } else {
            collapsed.push(ch);
            prev_ws = false;
        }
    }
    if collapsed.ends_with(' ') {
        collapsed.pop();
    }
    collapsed
}

fn parse_transform(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = raw.trim();
    while !rest.is_empty() {
        let lp = rest.find('(')?;
        let rp = rest[lp + 1..].find(')')? + lp + 1;
        let op = rest[..lp].trim().to_ascii_lowercase();
        let nums: Vec<f64> = rest[lp + 1..rp]
            .split(|c: char| c == ',' || c.is_ascii_whitespace())
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .collect();
        match op.as_str() {
            "translate" if !nums.is_empty() => {
                let tx = nums[0];
                let ty = nums.get(1).copied().unwrap_or(0.0);
                out.push_str(&format!("1 0 0 1 {tx:.3} {ty:.3} cm\n"));
            }
            "scale" if !nums.is_empty() => {
                let sx = nums[0];
                let sy = nums.get(1).copied().unwrap_or(sx);
                out.push_str(&format!("{sx:.4} 0 0 {sy:.4} 0 0 cm\n"));
            }
            "rotate" if !nums.is_empty() => {
                let rad = nums[0].to_radians();
                let (c, s) = (rad.cos(), rad.sin());
                if nums.len() >= 3 {
                    let (cx, cy) = (nums[1], nums[2]);
                    out.push_str(&format!(
                        "1 0 0 1 {cx:.3} {cy:.3} cm {c:.4} {s:.4} {:.4} {c:.4} 0 0 cm 1 0 0 1 {:.3} {:.3} cm\n",
                        -s, -cx, -cy
                    ));
                } else {
                    out.push_str(&format!("{c:.4} {s:.4} {:.4} {c:.4} 0 0 cm\n", -s));
                }
            }
            "matrix" if nums.len() >= 6 => {
                out.push_str(&format!(
                    "{:.4} {:.4} {:.4} {:.4} {:.3} {:.3} cm\n",
                    nums[0], nums[1], nums[2], nums[3], nums[4], nums[5]
                ));
            }
            _ => {}
        }
        rest = rest[rp + 1..].trim_start();
    }
    if out.is_empty() { None } else { Some(out) }
}

fn emit_paint(out: &mut String, st: Style) {
    let has_fill = st.fill.is_some();
    let has_stroke = st.stroke.is_some() && st.stroke_w > 0.0;
    if !has_fill && !has_stroke {
        out.push_str("n\n");
        return;
    }
    match (has_fill, has_stroke, st.evenodd) {
        (true, true, true) => out.push_str("B*\n"),
        (true, true, false) => out.push_str("B\n"),
        (true, false, true) => out.push_str("f*\n"),
        (true, false, false) => out.push_str("f\n"),
        (false, true, _) => out.push_str("S\n"),
        _ => out.push_str("n\n"),
    }
}

fn emit_style_prefix(out: &mut String, st: Style) {
    if let Some((r, g, b)) = st.fill {
        out.push_str(&format!("{r:.3} {g:.3} {b:.3} rg "));
    }
    if let Some((r, g, b)) = st.stroke {
        out.push_str(&format!("{r:.3} {g:.3} {b:.3} RG {:.3} w ", st.stroke_w));
    }
}

fn emit_ellipse_path(out: &mut String, cx: f64, cy: f64, rx: f64, ry: f64) {
    let kx = rx * 0.5522847498;
    let ky = ry * 0.5522847498;
    out.push_str(&format!("{:.3} {:.3} m\n", cx + rx, cy));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry
    ));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy
    ));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry
    ));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c h\n",
        cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy
    ));
}

fn emit_rounded_rect_svg(out: &mut String, x: f64, y: f64, w: f64, h: f64, rx: f64, ry: f64) {
    let rx = rx.min(w * 0.5).max(0.0);
    let ry = ry.min(h * 0.5).max(0.0);
    if rx <= 0.001 || ry <= 0.001 {
        out.push_str(&format!("{x:.3} {y:.3} {w:.3} {h:.3} re\n"));
        return;
    }
    let kx = rx * 0.5522847498;
    let ky = ry * 0.5522847498;
    out.push_str(&format!("{:.3} {:.3} m\n", x + rx, y));
    out.push_str(&format!("{:.3} {:.3} l\n", x + w - rx, y));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        x + w - rx + kx, y, x + w, y + ry - ky, x + w, y + ry
    ));
    out.push_str(&format!("{:.3} {:.3} l\n", x + w, y + h - ry));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        x + w, y + h - ry + ky, x + w - rx + kx, y + h, x + w - rx, y + h
    ));
    out.push_str(&format!("{:.3} {:.3} l\n", x + rx, y + h));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c\n",
        x + rx - kx, y + h, x, y + h - ry + ky, x, y + h - ry
    ));
    out.push_str(&format!("{:.3} {:.3} l\n", x, y + ry));
    out.push_str(&format!(
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c h\n",
        x, y + ry - ky, x + rx - kx, y, x + rx, y
    ));
}

struct PathScanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> PathScanner<'a> {
    fn skip_sep(&mut self) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_whitespace() || self.bytes[self.pos] == b',')
        {
            self.pos += 1;
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        let b = *self.bytes.get(self.pos)?;
        if b.is_ascii_alphabetic() {
            Some(b)
        } else {
            None
        }
    }

    fn next_f64(&mut self) -> Option<f64> {
        self.skip_sep();
        let start = self.pos;
        if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-') {
            self.pos += 1;
        }
        let mut saw_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !saw_dot {
                saw_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'e' || self.bytes[self.pos] == b'E') {
            let exp_pos = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'+' || self.bytes[self.pos] == b'-') {
                self.pos += 1;
            }
            let dstart = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == dstart {
                self.pos = exp_pos;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse::<f64>().ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_sep();
        let b = *self.bytes.get(self.pos)?;
        if b == b'0' || b == b'1' {
            self.pos += 1;
            Some(b == b'1')
        } else {
            None
        }
    }
}

/// Converts an SVG elliptical arc command into cubic Bezier curves.
#[allow(clippy::too_many_arguments)]
fn emit_svg_arc(
    out: &mut String,
    x1: f64,
    y1: f64,
    mut rx: f64,
    mut ry: f64,
    phi_deg: f64,
    large_arc: bool,
    sweep: bool,
    x2: f64,
    y2: f64,
) {
    if (x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6 {
        return;
    }
    rx = rx.abs();
    ry = ry.abs();
    if rx < 1e-6 || ry < 1e-6 {
        out.push_str(&format!("{x2:.3} {y2:.3} l\n"));
        return;
    }
    let phi = phi_deg.to_radians();
    let (cos_p, sin_p) = (phi.cos(), phi.sin());
    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let mut rx2 = rx * rx;
    let mut ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let lam = x1p2 / rx2 + y1p2 / ry2;
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
        rx2 = rx * rx;
        ry2 = ry * ry;
    }
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-12);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;

    let angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-12);
        let a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut dtheta = angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }

    let segs = (dtheta.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let dt = dtheta / (segs as f64);
    let k = (4.0 / 3.0) * (dt * 0.25).tan();

    let mut t = theta1;
    for _ in 0..segs {
        let t2 = t + dt;
        let (c0, s0) = (t.cos(), t.sin());
        let (c1, s1) = (t2.cos(), t2.sin());
        let pts = [
            (c0 - k * s0, s0 + k * c0),
            (c1 + k * s1, s1 - k * c1),
            (c1, s1),
        ];
        let map = |(px, py): (f64, f64)| -> (f64, f64) {
            (
                cx + cos_p * rx * px - sin_p * ry * py,
                cy + sin_p * rx * px + cos_p * ry * py,
            )
        };
        let (p1x, p1y) = map(pts[0]);
        let (p2x, p2y) = map(pts[1]);
        let (p3x, p3y) = map(pts[2]);
        out.push_str(&format!("{p1x:.3} {p1y:.3} {p2x:.3} {p2y:.3} {p3x:.3} {p3y:.3} c\n"));
        t = t2;
    }
}

fn emit_svg_path_d(out: &mut String, d: &str) {
    let mut sc = PathScanner { bytes: d.as_bytes(), pos: 0 };
    let mut cmd = 0u8;
    let (mut cx, mut cy) = (0.0_f64, 0.0_f64);
    let (mut sx, mut sy) = (0.0_f64, 0.0_f64);
    let (mut last_cpx, mut last_cpy) = (0.0_f64, 0.0_f64);
    let (mut last_qpx, mut last_qpy) = (0.0_f64, 0.0_f64);
    let mut prev_cmd = 0u8;

    loop {
        if let Some(next_c) = sc.peek_cmd() {
            cmd = next_c;
            sc.pos += 1;
        } else if cmd == 0 {
            break;
        }
        match cmd {
            b'M' | b'm' => {
                let Some(x) = sc.next_f64() else { break };
                let Some(y) = sc.next_f64() else { break };
                if cmd == b'm' { cx += x; cy += y; } else { cx = x; cy = y; }
                sx = cx; sy = cy;
                out.push_str(&format!("{cx:.3} {cy:.3} m\n"));
                prev_cmd = cmd;
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let Some(x) = sc.next_f64() else { break };
                let Some(y) = sc.next_f64() else { break };
                if cmd == b'l' { cx += x; cy += y; } else { cx = x; cy = y; }
                out.push_str(&format!("{cx:.3} {cy:.3} l\n"));
                prev_cmd = cmd;
            }
            b'H' | b'h' => {
                let Some(x) = sc.next_f64() else { break };
                if cmd == b'h' { cx += x; } else { cx = x; }
                out.push_str(&format!("{cx:.3} {cy:.3} l\n"));
                prev_cmd = cmd;
            }
            b'V' | b'v' => {
                let Some(y) = sc.next_f64() else { break };
                if cmd == b'v' { cy += y; } else { cy = y; }
                out.push_str(&format!("{cx:.3} {cy:.3} l\n"));
                prev_cmd = cmd;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    sc.next_f64(), sc.next_f64(), sc.next_f64(), sc.next_f64(), sc.next_f64(), sc.next_f64()
                ) else { break };
                let (ax1, ay1, ax2, ay2, ax, ay) = if cmd == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                out.push_str(&format!("{ax1:.3} {ay1:.3} {ax2:.3} {ay2:.3} {ax:.3} {ay:.3} c\n"));
                last_cpx = ax2; last_cpy = ay2;
                cx = ax; cy = ay;
                prev_cmd = cmd;
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    sc.next_f64(), sc.next_f64(), sc.next_f64(), sc.next_f64()
                ) else { break };
                let (ax1, ay1) = if matches!(prev_cmd, b'C' | b'c' | b'S' | b's') {
                    (2.0 * cx - last_cpx, 2.0 * cy - last_cpy)
                } else {
                    (cx, cy)
                };
                let (ax2, ay2, ax, ay) = if cmd == b's' {
                    (cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x2, y2, x, y)
                };
                out.push_str(&format!("{ax1:.3} {ay1:.3} {ax2:.3} {ay2:.3} {ax:.3} {ay:.3} c\n"));
                last_cpx = ax2; last_cpy = ay2;
                cx = ax; cy = ay;
                prev_cmd = cmd;
            }
            b'Q' | b'q' => {
                let (Some(qx), Some(qy), Some(x), Some(y)) = (
                    sc.next_f64(), sc.next_f64(), sc.next_f64(), sc.next_f64()
                ) else { break };
                let (aqx, aqy, ax, ay) = if cmd == b'q' {
                    (cx + qx, cy + qy, cx + x, cy + y)
                } else {
                    (qx, qy, x, y)
                };
                let c1x = cx + (2.0 / 3.0) * (aqx - cx);
                let c1y = cy + (2.0 / 3.0) * (aqy - cy);
                let c2x = ax + (2.0 / 3.0) * (aqx - ax);
                let c2y = ay + (2.0 / 3.0) * (aqy - ay);
                out.push_str(&format!("{c1x:.3} {c1y:.3} {c2x:.3} {c2y:.3} {ax:.3} {ay:.3} c\n"));
                last_qpx = aqx; last_qpy = aqy;
                cx = ax; cy = ay;
                prev_cmd = cmd;
            }
            b'T' | b't' => {
                let (Some(x), Some(y)) = (sc.next_f64(), sc.next_f64()) else { break };
                let (aqx, aqy) = if matches!(prev_cmd, b'Q' | b'q' | b'T' | b't') {
                    (2.0 * cx - last_qpx, 2.0 * cy - last_qpy)
                } else {
                    (cx, cy)
                };
                let (ax, ay) = if cmd == b't' { (cx + x, cy + y) } else { (x, y) };
                let c1x = cx + (2.0 / 3.0) * (aqx - cx);
                let c1y = cy + (2.0 / 3.0) * (aqy - cy);
                let c2x = ax + (2.0 / 3.0) * (aqx - ax);
                let c2y = ay + (2.0 / 3.0) * (aqy - ay);
                out.push_str(&format!("{c1x:.3} {c1y:.3} {c2x:.3} {c2y:.3} {ax:.3} {ay:.3} c\n"));
                last_qpx = aqx; last_qpy = aqy;
                cx = ax; cy = ay;
                prev_cmd = cmd;
            }
            b'A' | b'a' => {
                let (Some(rx), Some(ry), Some(rot), Some(la), Some(sw), Some(x), Some(y)) = (
                    sc.next_f64(), sc.next_f64(), sc.next_f64(),
                    sc.next_flag(), sc.next_flag(), sc.next_f64(), sc.next_f64()
                ) else { break };
                let (ax, ay) = if cmd == b'a' { (cx + x, cy + y) } else { (x, y) };
                emit_svg_arc(out, cx, cy, rx, ry, rot, la, sw, ax, ay);
                cx = ax; cy = ay;
                prev_cmd = cmd;
            }
            b'Z' | b'z' => {
                out.push_str("h\n");
                cx = sx; cy = sy;
                prev_cmd = cmd;
                cmd = 0;
            }
            _ => break,
        }
    }
}

fn push_svg_text_labels(
    labels: &mut Vec<VectorLabel>,
    inner_raw: &str,
    attrs: &[(String, String)],
    st: Style,
    elem_tf: Transform2D,
) {
    let base_x = get_attr(attrs, "x").and_then(parse_num).unwrap_or(0.0)
        + get_attr(attrs, "dx")
            .and_then(|v| parse_len_with_em(v, st.font_size))
            .unwrap_or(0.0);
    let baseline_adj = match get_attr(attrs, "dominant-baseline")
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("middle") | Some("central") => st.font_size * 0.35,
        Some("hanging") | Some("text-before-edge") => st.font_size * 0.75,
        _ => 0.0,
    };
    let base_y = get_attr(attrs, "y").and_then(parse_num).unwrap_or(0.0)
        + get_attr(attrs, "dy")
            .and_then(|v| parse_len_with_em(v, st.font_size))
            .unwrap_or(0.0)
        + baseline_adj;

    let explicit_fill_none = get_attr(attrs, "fill")
        .map(|v| v.trim().eq_ignore_ascii_case("none"))
        .unwrap_or(false);

    let emit_one = |labels: &mut Vec<VectorLabel>,
                    raw_txt: &str,
                    lx: f64,
                    ly: f64,
                    lst: Style,
                    skip_none: bool| {
        let text = decode_xml_text(&strip_xml_tags(raw_txt));
        if text.is_empty() {
            return;
        }
        let col = if let Some(c) = lst.fill {
            c
        } else if skip_none {
            return;
        } else if let Some(c) = lst.stroke {
            c
        } else {
            return;
        };
        let (px, py) = elem_tf.apply(lx, ly);
        let size_pt = (lst.font_size * elem_tf.scale_factor()).max(1.0);
        labels.push(VectorLabel {
            x: px,
            y: py,
            text,
            size_pt,
            bold: lst.font_bold,
            align: lst.text_align,
            rgb: color_to_u8(col),
        });
    };

    let has_tspan = inner_raw
        .as_bytes()
        .windows(6)
        .any(|w| w.eq_ignore_ascii_case(b"<tspan"));

    if has_tspan {
        let mut positioned_spans: Vec<(String, f64, f64, Style, bool)> = Vec::new();
        let mut any_positioned = false;
        let mut cur_x = base_x;
        let mut cur_y = base_y;
        let b = inner_raw.as_bytes();
        let mut p = 0usize;
        while p < b.len() {
            if b[p] == b'<' && p + 6 <= b.len() && b[p..p + 6].eq_ignore_ascii_case(b"<tspan") {
                if let Some(gt_rel) = inner_raw[p..].find('>') {
                    let open_tag = &inner_raw[p + 1..p + gt_rel];
                    let self_close = open_tag.trim_end().ends_with('/');
                    let t_attrs = parse_attrs(open_tag.trim_end_matches('/').get(5..).unwrap_or(""));
                    let t_st = apply_style(st, &t_attrs);
                    let mut span_pos = false;
                    if let Some(vx) = get_attr(&t_attrs, "x").and_then(parse_num) {
                        cur_x = vx;
                        span_pos = true;
                    }
                    if let Some(vy) = get_attr(&t_attrs, "y").and_then(parse_num) {
                        cur_y = vy + baseline_adj;
                        span_pos = true;
                    }
                    if let Some(dx) =
                        get_attr(&t_attrs, "dx").and_then(|v| parse_len_with_em(v, t_st.font_size))
                    {
                        cur_x += dx;
                        span_pos = true;
                    }
                    if let Some(dy) =
                        get_attr(&t_attrs, "dy").and_then(|v| parse_len_with_em(v, t_st.font_size))
                    {
                        cur_y += dy;
                        span_pos = true;
                    }
                    if span_pos {
                        any_positioned = true;
                    }
                    p += gt_rel + 1;
                    if !self_close {
                        if let Some((cend, cafter)) = find_closing_tag(&inner_raw[p..], "tspan") {
                            let span_body = &inner_raw[p..p + cend];
                            let span_none = get_attr(&t_attrs, "fill")
                                .map(|v| v.trim().eq_ignore_ascii_case("none"))
                                .unwrap_or(explicit_fill_none);
                            positioned_spans.push((span_body.to_string(), cur_x, cur_y, t_st, span_none));
                            p += cafter;
                            continue;
                        }
                    }
                    continue;
                }
            }
            p += 1;
        }
        if any_positioned && !positioned_spans.is_empty() {
            for (body, sx, sy, sst, snone) in positioned_spans {
                emit_one(labels, &body, sx, sy, sst, snone);
            }
            return;
        }
    }

    emit_one(labels, inner_raw, base_x, base_y, st, explicit_fill_none);
}

/// Parses an SVG XML document into a native PDF vector drawing ready for infinite-DPI embedding.
pub fn parse_svg(svg_xml: &str) -> Option<VectorSvg> {
    let start_idx = svg_xml.find("<svg")?;
    let body = &svg_xml[start_idx..];

    let mut vb_x = 0.0_f64;
    let mut vb_y = 0.0_f64;
    let mut vb_w = 0.0_f64;
    let mut vb_h = 0.0_f64;
    let mut ops = String::new();
    let mut labels: Vec<VectorLabel> = Vec::new();
    let mut style_stack: Vec<(Style, Transform2D, bool)> =
        vec![(Style::default(), Transform2D::identity(), false)];

    let bytes = body.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut in_defs = false;

    while i < n {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if body[i..].starts_with("<!--") {
            if let Some(end) = body[i + 4..].find("-->") {
                i += 4 + end + 3;
                continue;
            }
            break;
        }
        let Some(gt_rel) = body[i..].find('>') else { break };
        let tag_raw = &body[i + 1..i + gt_rel];
        i += gt_rel + 1;
        let trimmed = tag_raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('?') || trimmed.starts_with('!') {
            continue;
        }
        if let Some(closing) = trimmed.strip_prefix('/') {
            let cname = closing.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
            if cname == "defs" || cname == "clippath" || cname == "mask" {
                in_defs = false;
            } else if cname == "g" && style_stack.len() > 1 {
                if let Some((_, _, pushed_q)) = style_stack.pop() {
                    if pushed_q {
                        ops.push_str("Q\n");
                    }
                }
            }
            continue;
        }

        let self_closing = trimmed.ends_with('/');
        let inner = trimmed.trim_end_matches('/').trim();
        let name_end = inner
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(inner.len());
        let tag_name = inner[..name_end].to_ascii_lowercase();
        let attrs = parse_attrs(&inner[name_end..]);

        if tag_name == "defs" || tag_name == "clippath" || tag_name == "mask" {
            if !self_closing {
                in_defs = true;
            }
            continue;
        }
        if in_defs {
            continue;
        }

        let (parent_style, parent_tf) = style_stack
            .last()
            .map(|(s, tf, _)| (*s, *tf))
            .unwrap_or((Style::default(), Transform2D::identity()));
        let st = apply_style(parent_style, &attrs);

        match tag_name.as_str() {
            "svg" => {
                if let Some(vb) = get_attr(&attrs, "viewbox") {
                    let nums: Vec<f64> = vb
                        .split(|c: char| c == ',' || c.is_ascii_whitespace())
                        .filter_map(|s| s.trim().parse::<f64>().ok())
                        .collect();
                    if nums.len() >= 4 && nums[2] > 0.0 && nums[3] > 0.0 {
                        vb_x = nums[0];
                        vb_y = nums[1];
                        vb_w = nums[2];
                        vb_h = nums[3];
                    }
                }
                if vb_w <= 0.0 {
                    vb_w = get_attr(&attrs, "width").and_then(parse_num).unwrap_or(100.0);
                }
                if vb_h <= 0.0 {
                    vb_h = get_attr(&attrs, "height").and_then(parse_num).unwrap_or(100.0);
                }
                if let Some(last) = style_stack.last_mut() {
                    last.0 = st;
                }
            }
            "g" => {
                let mut pushed_q = false;
                let cur_tf = match get_attr(&attrs, "transform") {
                    Some(raw_tf) => {
                        if let Some(tf_ops) = parse_transform(raw_tf) {
                            ops.push_str("q\n");
                            ops.push_str(&tf_ops);
                            pushed_q = true;
                        }
                        parent_tf.concat(parse_transform_matrix(raw_tf))
                    }
                    None => parent_tf,
                };
                if !self_closing {
                    style_stack.push((st, cur_tf, pushed_q));
                } else if pushed_q {
                    ops.push_str("Q\n");
                }
            }
            "text" => {
                if !self_closing {
                    if let Some((content_end, after_close)) = find_closing_tag(&body[i..], "text") {
                        let inner_raw = &body[i..i + content_end];
                        i += after_close;
                        let elem_tf = match get_attr(&attrs, "transform") {
                            Some(raw_tf) => parent_tf.concat(parse_transform_matrix(raw_tf)),
                            None => parent_tf,
                        };
                        push_svg_text_labels(&mut labels, inner_raw, &attrs, st, elem_tf);
                    }
                }
            }
            "rect" => {
                let x = get_attr(&attrs, "x").and_then(parse_num).unwrap_or(0.0);
                let y = get_attr(&attrs, "y").and_then(parse_num).unwrap_or(0.0);
                let w = get_attr(&attrs, "width").and_then(parse_num).unwrap_or(0.0);
                let h = get_attr(&attrs, "height").and_then(parse_num).unwrap_or(0.0);
                let rx = get_attr(&attrs, "rx").and_then(parse_num).unwrap_or(0.0);
                let ry = get_attr(&attrs, "ry").and_then(parse_num).unwrap_or(rx);
                if w > 0.0 && h > 0.0 {
                    ops.push_str("q\n");
                    if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                        ops.push_str(&tf);
                    }
                    emit_style_prefix(&mut ops, st);
                    emit_rounded_rect_svg(&mut ops, x, y, w, h, rx, ry);
                    emit_paint(&mut ops, st);
                    ops.push_str("Q\n");
                }
            }
            "circle" => {
                let cx = get_attr(&attrs, "cx").and_then(parse_num).unwrap_or(0.0);
                let cy = get_attr(&attrs, "cy").and_then(parse_num).unwrap_or(0.0);
                let r = get_attr(&attrs, "r").and_then(parse_num).unwrap_or(0.0);
                if r > 0.0 {
                    ops.push_str("q\n");
                    if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                        ops.push_str(&tf);
                    }
                    emit_style_prefix(&mut ops, st);
                    emit_ellipse_path(&mut ops, cx, cy, r, r);
                    emit_paint(&mut ops, st);
                    ops.push_str("Q\n");
                }
            }
            "ellipse" => {
                let cx = get_attr(&attrs, "cx").and_then(parse_num).unwrap_or(0.0);
                let cy = get_attr(&attrs, "cy").and_then(parse_num).unwrap_or(0.0);
                let rx = get_attr(&attrs, "rx").and_then(parse_num).unwrap_or(0.0);
                let ry = get_attr(&attrs, "ry").and_then(parse_num).unwrap_or(0.0);
                if rx > 0.0 && ry > 0.0 {
                    ops.push_str("q\n");
                    if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                        ops.push_str(&tf);
                    }
                    emit_style_prefix(&mut ops, st);
                    emit_ellipse_path(&mut ops, cx, cy, rx, ry);
                    emit_paint(&mut ops, st);
                    ops.push_str("Q\n");
                }
            }
            "line" => {
                let x1 = get_attr(&attrs, "x1").and_then(parse_num).unwrap_or(0.0);
                let y1 = get_attr(&attrs, "y1").and_then(parse_num).unwrap_or(0.0);
                let x2 = get_attr(&attrs, "x2").and_then(parse_num).unwrap_or(0.0);
                let y2 = get_attr(&attrs, "y2").and_then(parse_num).unwrap_or(0.0);
                let mut lst = st;
                lst.fill = None;
                if lst.stroke.is_some() {
                    ops.push_str("q\n");
                    if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                        ops.push_str(&tf);
                    }
                    emit_style_prefix(&mut ops, lst);
                    ops.push_str(&format!("{x1:.3} {y1:.3} m {x2:.3} {y2:.3} l S\nQ\n"));
                }
            }
            "polyline" | "polygon" => {
                if let Some(pts) = get_attr(&attrs, "points") {
                    let nums: Vec<f64> = pts
                        .split(|c: char| c == ',' || c.is_ascii_whitespace())
                        .filter_map(|s| s.trim().parse::<f64>().ok())
                        .collect();
                    if nums.len() >= 4 {
                        ops.push_str("q\n");
                        if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                            ops.push_str(&tf);
                        }
                        let mut pst = st;
                        if tag_name == "polyline" && get_attr(&attrs, "fill").is_none() {
                            pst.fill = None;
                        }
                        emit_style_prefix(&mut ops, pst);
                        ops.push_str(&format!("{:.3} {:.3} m\n", nums[0], nums[1]));
                        let mut k = 2usize;
                        while k + 1 < nums.len() {
                            ops.push_str(&format!("{:.3} {:.3} l\n", nums[k], nums[k + 1]));
                            k += 2;
                        }
                        if tag_name == "polygon" {
                            ops.push_str("h\n");
                        }
                        emit_paint(&mut ops, pst);
                        ops.push_str("Q\n");
                    }
                }
            }
            "path" => {
                if let Some(d) = get_attr(&attrs, "d") {
                    ops.push_str("q\n");
                    if let Some(tf) = get_attr(&attrs, "transform").and_then(parse_transform) {
                        ops.push_str(&tf);
                    }
                    emit_style_prefix(&mut ops, st);
                    emit_svg_path_d(&mut ops, d);
                    emit_paint(&mut ops, st);
                    ops.push_str("Q\n");
                }
            }
            _ => {}
        }
    }

    if vb_w <= 0.0 || vb_h <= 0.0 {
        return None;
    }
    Some(VectorSvg {
        vb_x,
        vb_y,
        vb_w,
        vb_h,
        pdf_ops: ops,
        labels,
    })
}

impl VectorSvg {
    /// Computes the exact aspect-preserving fit transform `(scale, ox_pt, oy_top_pt)` in top-down
    /// PDF page points for a MediaBox `(x, y, w, h)` in centipoints:
    /// - `px_pt = ox_pt + (svg_x - self.vb_x) * scale`
    /// - `py_pt = oy_top_pt + (svg_y - self.vb_y) * scale`
    pub fn compute_fit_transform(&self, x: u32, y: u32, w: u32, h: u32) -> (f64, f64, f64) {
        let x_pt = x as f64 / 100.0;
        let y_pt = y as f64 / 100.0;
        let w_pt = w as f64 / 100.0;
        let h_pt = h as f64 / 100.0;

        let scale = (w_pt / self.vb_w.max(1e-6)).min(h_pt / self.vb_h.max(1e-6));
        let draw_w = self.vb_w * scale;
        let draw_h = self.vb_h * scale;
        let ox_pt = x_pt + (w_pt - draw_w) * 0.5;
        let oy_top_pt = y_pt + (h_pt - draw_h) * 0.5;
        (scale, ox_pt, oy_top_pt)
    }

    /// Emits this vector SVG directly into a PDF page stream inside `(x_cpt, y_cpt, w_cpt, h_cpt)`
    /// (top-down layout centipoints), preserving aspect ratio and clipping cleanly to the box.
    pub fn emit_pdf(&self, out: &mut Vec<u8>, page_h_cpt: u32, x_cpt: u32, y_cpt: u32, w_cpt: u32, h_cpt: u32) {
        let x_pt = x_cpt as f64 / 100.0;
        let w_pt = w_cpt as f64 / 100.0;
        let h_pt = h_cpt as f64 / 100.0;
        let page_h_pt = page_h_cpt as f64 / 100.0;
        let y_bot = (page_h_cpt.saturating_sub(y_cpt + h_cpt)) as f64 / 100.0;

        let (scale, ox_pt, oy_top_pt) = self.compute_fit_transform(x_cpt, y_cpt, w_cpt, h_cpt);
        let oy_top_pdf = page_h_pt - oy_top_pt;

        // Clip to bounding box, then transform SVG top-down (vb_x, vb_y) -> PDF bottom-up
        let tx = ox_pt - self.vb_x * scale;
        let ty = oy_top_pdf + self.vb_y * scale;
        out.extend_from_slice(
            format!(
                "q {x_pt:.2} {y_bot:.2} {w_pt:.2} {h_pt:.2} re W n {scale:.5} 0 0 {:.5} {tx:.3} {ty:.3} cm\n",
                -scale
            )
            .as_bytes(),
        );
        out.extend_from_slice(self.pdf_ops.as_bytes());
        out.extend_from_slice(b"Q\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_svg_shapes_and_paths() {
        let xml = r##"<svg viewBox="0 0 120 40" xmlns="http://www.w3.org/2000/svg">
            <rect x="2" y="2" width="36" height="36" rx="8" fill="#2563EB"/>
            <path d="M12 20 L18 26 L29 13" fill="none" stroke="#FFFFFF" stroke-width="3"/>
            <circle cx="80" cy="20" r="14" fill="#10B981"/>
        </svg>"##;
        let svg = parse_svg(xml).expect("svg must parse");
        assert_eq!(svg.vb_w, 120.0);
        assert_eq!(svg.vb_h, 40.0);
        assert!(svg.pdf_ops.contains("0.145 0.388 0.922 rg"));
        assert!(svg.pdf_ops.contains("12.000 20.000 m"));
        assert!(svg.pdf_ops.contains("f\n"));
        assert!(svg.labels.is_empty());
    }

    #[test]
    fn parses_svg_text_elements_and_group_transforms() {
        let xml = r##"<svg viewBox="0 0 400 200" xmlns="http://www.w3.org/2000/svg">
            <rect x="0" y="0" width="400" height="200" fill="#FFFFFF"/>
            <text x="200" y="28" font-size="16" font-weight="bold" text-anchor="middle" fill="#0F172A">Q4 Revenue &amp; Margin ($1.4M)</text>
            <g transform="translate(50, 80) scale(2)">
                <text x="10" y="15" font-size="10" text-anchor="end" fill="#2563EB">98.4%</text>
            </g>
            <text x="24" y="170" style="font-size: 11px; font-weight: 700; fill: #10B981; text-anchor: start">α/β • ₹420 • €99 • 36° • π</text>
        </svg>"##;
        let svg = parse_svg(xml).expect("svg with text must parse");
        assert_eq!(svg.labels.len(), 3);

        let title = &svg.labels[0];
        assert_eq!(title.text, "Q4 Revenue & Margin ($1.4M)");
        assert!((title.x - 200.0).abs() < 1e-6);
        assert!((title.y - 28.0).abs() < 1e-6);
        assert!((title.size_pt - 16.0).abs() < 1e-6);
        assert!(title.bold);
        assert_eq!(title.align, 1);
        assert_eq!(title.rgb, (0x0F, 0x17, 0x2A));

        let transformed = &svg.labels[1];
        assert_eq!(transformed.text, "98.4%");
        assert!((transformed.x - 70.0).abs() < 1e-6); // 50 + 10*2
        assert!((transformed.y - 110.0).abs() < 1e-6); // 80 + 15*2
        assert!((transformed.size_pt - 20.0).abs() < 1e-6); // 10 * 2
        assert!(!transformed.bold);
        assert_eq!(transformed.align, 2);
        assert_eq!(transformed.rgb, (0x25, 0x63, 0xEB));

        let uni = &svg.labels[2];
        assert_eq!(uni.text, "α/β • ₹420 • €99 • 36° • π");
        assert!(uni.bold);
        assert_eq!(uni.align, 0);
        assert_eq!(uni.rgb, (0x10, 0xB9, 0x81));
    }

    #[test]
    fn compute_fit_transform_matches_emit_pdf_ctm() {
        let xml = r##"<svg viewBox="10 20 200 100"><rect x="10" y="20" width="200" height="100" fill="#000"/></svg>"##;
        let svg = parse_svg(xml).expect("svg must parse");
        let page_h = 84189u32;
        let (x, y, w, h) = (5000u32, 10000u32, 40000u32, 30000u32);
        let (scale, ox_pt, oy_top_pt) = svg.compute_fit_transform(x, y, w, h);
        // Box is 400x300 pt, viewBox is 200x100 -> scale = min(400/200, 300/100) = 2.0
        assert!((scale - 2.0).abs() < 1e-9);
        assert!((ox_pt - 50.0).abs() < 1e-9);
        // draw_h = 200, h_pt = 300 -> centered vertically at y_pt + 50 = 150.0
        assert!((oy_top_pt - 150.0).abs() < 1e-9);

        let mut pdf_stream = Vec::new();
        svg.emit_pdf(&mut pdf_stream, page_h, x, y, w, h);
        let s = String::from_utf8(pdf_stream).expect("utf8 pdf ops");
        let expected_tx = ox_pt - svg.vb_x * scale;
        let expected_ty = (page_h as f64 / 100.0 - oy_top_pt) + svg.vb_y * scale;
        let expected_cm = format!("{scale:.5} 0 0 {:.5} {expected_tx:.3} {expected_ty:.3} cm", -scale);
        assert!(s.contains(&expected_cm), "expected CTM '{expected_cm}' in stream:\n{s}");
    }

    #[test]
    fn parses_svg_tspan_and_nested_transforms() {
        let xml = r##"<svg viewBox="0 0 300 150">
            <g transform="translate(10, 20)" fill="rgba(30, 41, 59, 0.9)" font-size="14">
                <g transform="scale(1.5)">
                    <text x="10" y="20" text-anchor="middle">
                        <tspan x="10" dy="0" font-weight="bold">Line 1</tspan>
                        <tspan x="10" dy="1.2em">Line 2</tspan>
                    </text>
                </g>
            </g>
        </svg>"##;
        let svg = parse_svg(xml).expect("svg must parse");
        assert_eq!(svg.labels.len(), 2);
        assert_eq!(svg.labels[0].text, "Line 1");
        assert!(svg.labels[0].bold);
        assert_eq!(svg.labels[0].align, 1);
        assert_eq!(svg.labels[0].rgb, (30, 41, 59));
        assert!((svg.labels[0].x - 25.0).abs() < 1e-6); // 10 + 10*1.5
        assert!((svg.labels[0].y - 50.0).abs() < 1e-6); // 20 + 20*1.5
        assert!((svg.labels[0].size_pt - 21.0).abs() < 1e-6); // 14 * 1.5

        assert_eq!(svg.labels[1].text, "Line 2");
        assert!(!svg.labels[1].bold);
        // dy = 1.2 * 14 = 16.8 in local coords -> 20 + (20 + 16.8) * 1.5 = 75.2
        assert!((svg.labels[1].y - 75.2).abs() < 1e-6);
    }
}
