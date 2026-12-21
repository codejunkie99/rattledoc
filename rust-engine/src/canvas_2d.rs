//! Pure-Rust Zero-Dependency HTML5 `<canvas>` 2D JS Runtime, Chart.js Vector Compiler,
//! 3D Perspective Shaded Mesh/Surface Vector Renderer, and CSS `@keyframes` Frame Evaluator.
//!
//! Zero V8 · Zero Chromium · Zero GPU/Vulkan Drivers · Sub-Millisecond · Infinite-DPI PDF Vectors.

use std::collections::HashMap;
use std::f64::consts::{E, PI};

use crate::json::{parse_json, JsonValue};
use crate::svg_embed::{VectorLabel, VectorSvg};

// ═════════════════════════════════════════════════════════════════════════════
// 1. Color & Alpha Helpers (Premultiplied over crisp white background for PDF 1.4)
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
    pub fn over_white(self, global_alpha: f64) -> (f64, f64, f64) {
        let a = (self.a * global_alpha).clamp(0.0, 1.0);
        (
            self.r * a + 1.0 * (1.0 - a),
            self.g * a + 1.0 * (1.0 - a),
            self.b * a + 1.0 * (1.0 - a),
        )
    }
    pub fn to_u8(self, global_alpha: f64) -> (u8, u8, u8) {
        let (r, g, b) = self.over_white(global_alpha);
        (
            (r * 255.0).round().clamp(0.0, 255.0) as u8,
            (g * 255.0).round().clamp(0.0, 255.0) as u8,
            (b * 255.0).round().clamp(0.0, 255.0) as u8,
        )
    }
}

pub fn parse_css_color(raw: &str) -> Rgba {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        let b = hex.as_bytes();
        if b.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).unwrap_or(0) * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).unwrap_or(0) * 17;
            let bl = u8::from_str_radix(&hex[2..3], 16).unwrap_or(0) * 17;
            return Rgba::new(r as f64 / 255.0, g as f64 / 255.0, bl as f64 / 255.0, 1.0);
        }
        if b.len() >= 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
            let bl = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
            let a = if b.len() >= 8 {
                u8::from_str_radix(&hex[6..8], 16).unwrap_or(255) as f64 / 255.0
            } else {
                1.0
            };
            return Rgba::new(r as f64 / 255.0, g as f64 / 255.0, bl as f64 / 255.0, a);
        }
    }
    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<f64> = inner
            .split(|c| c == ',' || c == '/')
            .filter_map(|p| p.trim().trim_end_matches('%').parse::<f64>().ok())
            .collect();
        if parts.len() >= 3 {
            let a = if parts.len() >= 4 { parts[3] } else { 1.0 };
            return Rgba::new(
                (parts[0] / 255.0).clamp(0.0, 1.0),
                (parts[1] / 255.0).clamp(0.0, 1.0),
                (parts[2] / 255.0).clamp(0.0, 1.0),
                a.clamp(0.0, 1.0),
            );
        }
    }
    if let Some(inner) = s
        .strip_prefix("hsla(")
        .or_else(|| s.strip_prefix("hsl("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<f64> = inner
            .split(|c| c == ',' || c == '/')
            .filter_map(|p| {
                p.trim()
                    .trim_end_matches('%')
                    .trim_end_matches("deg")
                    .parse::<f64>()
                    .ok()
            })
            .collect();
        if parts.len() >= 3 {
            let h = ((parts[0] % 360.0) + 360.0) % 360.0;
            let sat = (parts[1] / 100.0).clamp(0.0, 1.0);
            let l = (parts[2] / 100.0).clamp(0.0, 1.0);
            let a = if parts.len() >= 4 { parts[3].clamp(0.0, 1.0) } else { 1.0 };
            let c = (1.0 - (2.0 * l - 1.0).abs()) * sat;
            let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
            let m = l - c / 2.0;
            let (r1, g1, b1) = match (h as u32) / 60 {
                0 => (c, x, 0.0),
                1 => (x, c, 0.0),
                2 => (0.0, c, x),
                3 => (0.0, x, c),
                4 => (x, 0.0, c),
                _ => (c, 0.0, x),
            };
            return Rgba::new(r1 + m, g1 + m, b1 + m, a);
        }
    }
    match s.as_str() {
        "white" => Rgba::new(1.0, 1.0, 1.0, 1.0),
        "black" => Rgba::new(0.0, 0.0, 0.0, 1.0),
        "transparent" | "none" => Rgba::new(0.0, 0.0, 0.0, 0.0),
        "red" => Rgba::new(0.937, 0.267, 0.267, 1.0),
        "green" => Rgba::new(0.086, 0.639, 0.290, 1.0),
        "blue" => Rgba::new(0.145, 0.388, 0.922, 1.0),
        "cyan" | "teal" => Rgba::new(0.024, 0.714, 0.831, 1.0),
        "purple" | "indigo" => Rgba::new(0.486, 0.227, 0.929, 1.0),
        "orange" | "amber" => Rgba::new(0.961, 0.620, 0.043, 1.0),
        "gray" | "grey" | "slate" => Rgba::new(0.392, 0.455, 0.545, 1.0),
        _ => Rgba::new(0.059, 0.090, 0.165, 1.0),
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 2. Native PDF Vector Canvas Context (Infinite-DPI Vector Emitter)
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Debug)]
struct LinearGradient {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    stops: Vec<(f64, Rgba)>,
}

impl LinearGradient {
    fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x0,
            y0,
            x1,
            y1,
            stops: Vec::new(),
        }
    }

    fn add_stop(&mut self, offset: f64, color: Rgba) {
        self.stops.push((offset.clamp(0.0, 1.0), color));
        self.stops
            .sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }

    fn sample(&self, t: f64) -> Rgba {
        if self.stops.is_empty() {
            return Rgba::new(0.059, 0.090, 0.165, 1.0);
        }
        let t = t.clamp(0.0, 1.0);
        if t <= self.stops[0].0 || self.stops.len() == 1 {
            return self.stops[0].1;
        }
        let last = self.stops.len() - 1;
        if t >= self.stops[last].0 {
            return self.stops[last].1;
        }
        for i in 0..last {
            let (t0, c0) = self.stops[i];
            let (t1, c1) = self.stops[i + 1];
            if t >= t0 && t <= t1 {
                let span = (t1 - t0).max(1e-9);
                let u = ((t - t0) / span).clamp(0.0, 1.0);
                return Rgba::new(
                    c0.r + (c1.r - c0.r) * u,
                    c0.g + (c1.g - c0.g) * u,
                    c0.b + (c1.b - c0.b) * u,
                    c0.a + (c1.a - c0.a) * u,
                );
            }
        }
        self.stops[last].1
    }
}

#[derive(Clone, Copy)]
struct CtxState {
    fill: Rgba,
    stroke: Rgba,
    fill_grad: Option<usize>,
    stroke_grad: Option<usize>,
    line_width: f64,
    line_cap: u8,  // 0=butt, 1=round, 2=square
    line_join: u8, // 0=miter, 1=round, 2=bevel
    global_alpha: f64,
    font_size: f64,
    font_bold: bool,
    text_align: u8, // 0=left, 1=center, 2=right
    /// 2D affine matrix [a, b, c, d, e, f] mapping canvas (x,y) -> viewBox (x',y')
    mat: [f64; 6],
    dash: [f64; 2],
    has_dash: bool,
}

impl Default for CtxState {
    fn default() -> Self {
        Self {
            fill: Rgba::new(0.059, 0.090, 0.165, 1.0),
            stroke: Rgba::new(0.059, 0.090, 0.165, 1.0),
            fill_grad: None,
            stroke_grad: None,
            line_width: 1.5,
            line_cap: 1,
            line_join: 1,
            global_alpha: 1.0,
            font_size: 11.0,
            font_bold: false,
            text_align: 0,
            mat: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            dash: [0.0, 0.0],
            has_dash: false,
        }
    }
}

pub struct VectorCanvas {
    pub width: f64,
    pub height: f64,
    ops: String,
    labels: Vec<VectorLabel>,
    cur_path: String,
    cur_pt: (f64, f64),
    has_pt: bool,
    st: CtxState,
    stack: Vec<CtxState>,
    gradients: Vec<LinearGradient>,
}

impl VectorCanvas {
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            width: width.max(16.0),
            height: height.max(16.0),
            ops: String::with_capacity(2048),
            labels: Vec::new(),
            cur_path: String::new(),
            cur_pt: (0.0, 0.0),
            has_pt: false,
            st: CtxState::default(),
            stack: Vec::new(),
            gradients: Vec::new(),
        }
    }

    #[inline]
    fn tx(&self, x: f64, y: f64) -> (f64, f64) {
        let m = self.st.mat;
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    pub fn save(&mut self) {
        self.stack.push(self.st);
    }

    pub fn restore(&mut self) {
        if let Some(prev) = self.stack.pop() {
            self.st = prev;
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        let m = &mut self.st.mat;
        m[4] += m[0] * dx + m[2] * dy;
        m[5] += m[1] * dx + m[3] * dy;
    }

    pub fn scale(&mut self, sx: f64, sy: f64) {
        let m = &mut self.st.mat;
        m[0] *= sx;
        m[1] *= sx;
        m[2] *= sy;
        m[3] *= sy;
    }

    pub fn rotate(&mut self, rad: f64) {
        let (s, c) = rad.sin_cos();
        let m = self.st.mat;
        self.st.mat = [
            m[0] * c + m[2] * s,
            m[1] * c + m[3] * s,
            -m[0] * s + m[2] * c,
            -m[1] * s + m[3] * c,
            m[4],
            m[5],
        ];
    }

    pub fn set_fill(&mut self, color: &str) {
        self.st.fill_grad = None;
        self.st.fill = parse_css_color(color);
    }

    pub fn set_stroke(&mut self, color: &str) {
        self.st.stroke_grad = None;
        self.st.stroke = parse_css_color(color);
    }

    pub fn create_linear_gradient(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> usize {
        let id = self.gradients.len();
        self.gradients.push(LinearGradient::new(x0, y0, x1, y1));
        id
    }

    pub fn add_gradient_stop(&mut self, id: usize, offset: f64, color: &str) {
        if let Some(g) = self.gradients.get_mut(id) {
            g.add_stop(offset, parse_css_color(color));
        }
    }

    pub fn set_fill_gradient(&mut self, id: usize) {
        if let Some(g) = self.gradients.get(id) {
            self.st.fill_grad = Some(id);
            self.st.fill = g.sample(0.5);
        }
    }

    pub fn set_stroke_gradient(&mut self, id: usize) {
        if let Some(g) = self.gradients.get(id) {
            self.st.stroke_grad = Some(id);
            self.st.stroke = g.sample(0.5);
        }
    }

    pub fn set_line_width(&mut self, w: f64) {
        self.st.line_width = w.clamp(0.1, 64.0);
    }

    pub fn set_line_cap(&mut self, cap: &str) {
        self.st.line_cap = match cap.trim().to_ascii_lowercase().as_str() {
            "butt" => 0,
            "square" => 2,
            _ => 1,
        };
    }

    pub fn set_line_join(&mut self, join: &str) {
        self.st.line_join = match join.trim().to_ascii_lowercase().as_str() {
            "miter" => 0,
            "bevel" => 2,
            _ => 1,
        };
    }

    pub fn set_alpha(&mut self, a: f64) {
        self.st.global_alpha = a.clamp(0.0, 1.0);
    }

    pub fn set_font(&mut self, spec: &str) {
        let low = spec.to_ascii_lowercase();
        self.st.font_bold = low.contains("bold")
            || low.contains("600")
            || low.contains("700")
            || low.contains("800")
            || low.contains("900");
        for tok in low.split_whitespace() {
            let base = tok.split('/').next().unwrap_or(tok);
            if let Some(num) = base.strip_suffix("px").or_else(|| base.strip_suffix("pt")) {
                if let Ok(sz) = num.parse::<f64>() {
                    self.st.font_size = sz.clamp(4.0, 96.0);
                }
            }
        }
    }

    pub fn set_text_align(&mut self, align: &str) {
        self.st.text_align = match align.trim().to_ascii_lowercase().as_str() {
            "center" => 1,
            "right" | "end" => 2,
            _ => 0,
        };
    }

    pub fn set_line_dash(&mut self, a: f64, b: f64) {
        if a > 0.0 {
            self.st.dash = [a, if b > 0.0 { b } else { a }];
            self.st.has_dash = true;
        } else {
            self.st.has_dash = false;
        }
    }

    pub fn begin_path(&mut self) {
        self.cur_path.clear();
        self.has_pt = false;
    }

    pub fn close_path(&mut self) {
        self.cur_path.push_str("h\n");
    }

    pub fn move_to(&mut self, x: f64, y: f64) {
        let (px, py) = self.tx(x, y);
        self.cur_path.push_str(&format!("{px:.3} {py:.3} m\n"));
        self.cur_pt = (x, y);
        self.has_pt = true;
    }

    pub fn line_to(&mut self, x: f64, y: f64) {
        let (px, py) = self.tx(x, y);
        if !self.has_pt {
            self.cur_path.push_str(&format!("{px:.3} {py:.3} m\n"));
        } else {
            self.cur_path.push_str(&format!("{px:.3} {py:.3} l\n"));
        }
        self.cur_pt = (x, y);
        self.has_pt = true;
    }

    pub fn quad_to(&mut self, cpx: f64, cpy: f64, x: f64, y: f64) {
        let (x0, y0) = if self.has_pt { self.cur_pt } else { (cpx, cpy) };
        let c1x = x0 + (2.0 / 3.0) * (cpx - x0);
        let c1y = y0 + (2.0 / 3.0) * (cpy - y0);
        let c2x = x + (2.0 / 3.0) * (cpx - x);
        let c2y = y + (2.0 / 3.0) * (cpy - y);
        self.bezier_to(c1x, c1y, c2x, c2y, x, y);
    }

    pub fn bezier_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
        let (p1x, p1y) = self.tx(c1x, c1y);
        let (p2x, p2y) = self.tx(c2x, c2y);
        let (px, py) = self.tx(x, y);
        self.cur_path
            .push_str(&format!("{p1x:.3} {p1y:.3} {p2x:.3} {p2y:.3} {px:.3} {py:.3} c\n"));
        self.cur_pt = (x, y);
        self.has_pt = true;
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }

    pub fn round_rect(&mut self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w.abs() * 0.5).min(h.abs() * 0.5).max(0.0);
        if r <= 0.1 {
            self.rect(x, y, w, h);
            return;
        }
        let k = r * 0.552_284_749_8;
        self.move_to(x + r, y);
        self.line_to(x + w - r, y);
        self.bezier_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
        self.line_to(x + w, y + h - r);
        self.bezier_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
        self.line_to(x + r, y + h);
        self.bezier_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
        self.line_to(x, y + r);
        self.bezier_to(x, y + r - k, x + r - k, y, x + r, y);
        self.close_path();
    }

    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, start: f64, end: f64, ccw: bool) {
        if r <= 0.0 {
            return;
        }
        let mut sweep = end - start;
        if ccw {
            if sweep >= 0.0 {
                sweep -= 2.0 * PI;
            }
        } else if sweep <= 0.0 {
            sweep += 2.0 * PI;
        }
        if sweep.abs() > 2.0 * PI {
            sweep = if sweep > 0.0 { 2.0 * PI } else { -2.0 * PI };
        }
        let segs = ((sweep.abs() / (PI / 4.0)).ceil() as usize).clamp(1, 16);
        let step = sweep / segs as f64;
        let alpha = (4.0 / 3.0) * (step / 4.0).tan();

        let sx = cx + r * start.cos();
        let sy = cy + r * start.sin();
        if self.has_pt {
            self.line_to(sx, sy);
        } else {
            self.move_to(sx, sy);
        }
        for i in 0..segs {
            let a0 = start + step * i as f64;
            let a1 = a0 + step;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let x0 = cx + r * c0;
            let y0 = cy + r * s0;
            let x1 = cx + r * c1;
            let y1 = cy + r * s1;
            let c1x = x0 - alpha * r * s0;
            let c1y = y0 + alpha * r * c0;
            let c2x = x1 + alpha * r * s1;
            let c2y = y1 - alpha * r * c1;
            self.bezier_to(c1x, c1y, c2x, c2y, x1, y1);
        }
    }

    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, rot: f64, start: f64, end: f64) {
        self.save();
        self.translate(cx, cy);
        if rot.abs() > 1e-6 {
            self.rotate(rot);
        }
        self.scale(rx, ry);
        self.arc(0.0, 0.0, 1.0, start, end, false);
        self.restore();
    }

    fn emit_gradient_strip(
        &mut self,
        gx0: f64,
        gy0: f64,
        ux: f64,
        uy: f64,
        nx: f64,
        ny: f64,
        d0: f64,
        d1: f64,
        span: f64,
        col: Rgba,
    ) {
        let (r, g, b) = col.over_white(self.st.global_alpha);
        let p0 = self.tx(gx0 + ux * d0 - nx * span, gy0 + uy * d0 - ny * span);
        let p1 = self.tx(gx0 + ux * d1 - nx * span, gy0 + uy * d1 - ny * span);
        let p2 = self.tx(gx0 + ux * d1 + nx * span, gy0 + uy * d1 + ny * span);
        let p3 = self.tx(gx0 + ux * d0 + nx * span, gy0 + uy * d0 + ny * span);
        self.ops.push_str(&format!(
            "{r:.3} {g:.3} {b:.3} rg\n{:.3} {:.3} m {:.3} {:.3} l {:.3} {:.3} l {:.3} {:.3} l h f\n",
            p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1
        ));
    }

    pub fn fill(&mut self) {
        if self.cur_path.is_empty() {
            return;
        }
        if let Some(gid) = self.st.fill_grad {
            if let Some(grad) = self.gradients.get(gid).cloned() {
                if grad.stops.is_empty() {
                    return;
                }
                let dx = grad.x1 - grad.x0;
                let dy = grad.y1 - grad.y0;
                let len = dx.hypot(dy);
                if grad.stops.len() >= 2 && len > 1e-3 {
                    let ux = dx / len;
                    let uy = dy / len;
                    let nx = -uy;
                    let ny = ux;
                    let span = (self.width + self.height).max(len) * 2.0;
                    self.ops.push_str("q\n");
                    self.ops.push_str(&self.cur_path);
                    self.ops.push_str("W n\n");
                    // Lead-in clamp region before stop 0
                    self.emit_gradient_strip(
                        grad.x0, grad.y0, ux, uy, nx, ny, -span, 0.5, span, grad.sample(0.0),
                    );
                    let bands = 24usize;
                    let step = len / bands as f64;
                    let overlap = (step * 0.08).max(0.25);
                    for i in 0..bands {
                        let t_mid = (i as f64 + 0.5) / bands as f64;
                        let d0 = i as f64 * step;
                        let d1 = (i + 1) as f64 * step + overlap;
                        self.emit_gradient_strip(
                            grad.x0,
                            grad.y0,
                            ux,
                            uy,
                            nx,
                            ny,
                            d0,
                            d1,
                            span,
                            grad.sample(t_mid),
                        );
                    }
                    // Lead-out clamp region after stop 1
                    self.emit_gradient_strip(
                        grad.x0,
                        grad.y0,
                        ux,
                        uy,
                        nx,
                        ny,
                        len - 0.5,
                        len + span,
                        span,
                        grad.sample(1.0),
                    );
                    self.ops.push_str("Q\n");
                    return;
                }
                let c = grad.sample(0.5);
                if c.a * self.st.global_alpha <= 0.001 {
                    return;
                }
                let (r, g, b) = c.over_white(self.st.global_alpha);
                self.ops.push_str(&format!("q {r:.3} {g:.3} {b:.3} rg\n"));
                self.ops.push_str(&self.cur_path);
                self.ops.push_str("f Q\n");
                return;
            }
        }
        if self.st.fill.a * self.st.global_alpha <= 0.001 {
            return;
        }
        let (r, g, b) = self.st.fill.over_white(self.st.global_alpha);
        self.ops.push_str(&format!("q {r:.3} {g:.3} {b:.3} rg\n"));
        self.ops.push_str(&self.cur_path);
        self.ops.push_str("f Q\n");
    }

    pub fn stroke(&mut self) {
        if self.cur_path.is_empty() {
            return;
        }
        let stroke_col = self
            .st
            .stroke_grad
            .and_then(|gid| self.gradients.get(gid))
            .map(|g| g.sample(0.5))
            .unwrap_or(self.st.stroke);
        if stroke_col.a * self.st.global_alpha <= 0.001 {
            return;
        }
        let (r, g, b) = stroke_col.over_white(self.st.global_alpha);
        let w = self.st.line_width;
        let cap = self.st.line_cap;
        let join = self.st.line_join;
        self.ops
            .push_str(&format!("q {r:.3} {g:.3} {b:.3} RG {w:.2} w {cap} J {join} j\n"));
        if self.st.has_dash {
            self.ops
                .push_str(&format!("[{:.2} {:.2}] 0 d\n", self.st.dash[0], self.st.dash[1]));
        }
        self.ops.push_str(&self.cur_path);
        self.ops.push_str("S Q\n");
    }

    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let saved = std::mem::take(&mut self.cur_path);
        let saved_pt = (self.cur_pt, self.has_pt);
        self.rect(x, y, w, h);
        self.fill();
        self.cur_path = saved;
        self.cur_pt = saved_pt.0;
        self.has_pt = saved_pt.1;
    }

    pub fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let saved = std::mem::take(&mut self.cur_path);
        let saved_pt = (self.cur_pt, self.has_pt);
        self.rect(x, y, w, h);
        self.stroke();
        self.cur_path = saved;
        self.cur_pt = saved_pt.0;
        self.has_pt = saved_pt.1;
    }

    pub fn clear_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let prev_fill = self.st.fill;
        let prev_grad = self.st.fill_grad;
        let prev_a = self.st.global_alpha;
        self.st.fill_grad = None;
        self.st.fill = Rgba::new(1.0, 1.0, 1.0, 1.0);
        self.st.global_alpha = 1.0;
        self.fill_rect(x, y, w, h);
        self.st.fill = prev_fill;
        self.st.fill_grad = prev_grad;
        self.st.global_alpha = prev_a;
    }

    pub fn fill_text(&mut self, txt: &str, x: f64, y: f64) {
        let clean = txt.trim();
        if clean.is_empty() {
            return;
        }
        let (px, py) = self.tx(x, y);
        let fill_col = self
            .st
            .fill_grad
            .and_then(|gid| self.gradients.get(gid))
            .map(|g| g.sample(0.5))
            .unwrap_or(self.st.fill);
        self.labels.push(VectorLabel {
            x: px,
            y: py,
            text: clean.to_string(),
            size_pt: self.st.font_size,
            bold: self.st.font_bold,
            align: self.st.text_align,
            rgb: fill_col.to_u8(self.st.global_alpha),
        });
    }

    pub fn into_vector_svg(self) -> VectorSvg {
        VectorSvg {
            vb_x: 0.0,
            vb_y: 0.0,
            vb_w: self.width,
            vb_h: self.height,
            pdf_ops: self.ops,
            labels: self.labels,
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// 3. Zero-Dependency JavaScript `<canvas>` 2D Evaluator
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Sym(String),
}

fn tokenize_js(src: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Comments
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        // Strings ('...', "...", `...`)
        if c == '\'' || c == '"' || c == '`' {
            let quote = b[i];
            i += 1;
            let mut s = String::new();
            while i < b.len() && b[i] != quote {
                if b[i] == b'\\' && i + 1 < b.len() {
                    i += 1;
                    match b[i] {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        other => s.push(other as char),
                    }
                    i += 1;
                } else {
                    let ch = src[i..].chars().next().unwrap();
                    s.push(ch);
                    i += ch.len_utf8();
                }
            }
            if i < b.len() {
                i += 1;
            }
            out.push(Tok::Str(s));
            continue;
        }
        // Numbers (including scientific notation like 1e-5 or 2.5E+3)
        if c.is_ascii_digit() || (c == '.' && i + 1 < b.len() && (b[i + 1] as char).is_ascii_digit())
        {
            let start = i;
            while i < b.len()
                && ((b[i] as char).is_ascii_digit()
                    || b[i] == b'.'
                    || b[i] == b'e'
                    || b[i] == b'E')
            {
                if (b[i] == b'e' || b[i] == b'E')
                    && i + 1 < b.len()
                    && (b[i + 1] == b'+' || b[i + 1] == b'-')
                {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let v = src[start..i].parse::<f64>().unwrap_or(0.0);
            out.push(Tok::Num(v));
            continue;
        }
        // Identifiers
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < b.len()
                && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$')
            {
                i += 1;
            }
            out.push(Tok::Ident(src[start..i].to_string()));
            continue;
        }
        // Multi-char operators
        let rem = &src[i..];
        let mut matched = None;
        for op in [
            "===", "!==", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=",
            "=>",
        ] {
            if rem.starts_with(op) {
                matched = Some(op);
                break;
            }
        }
        if let Some(op) = matched {
            out.push(Tok::Sym(op.to_string()));
            i += op.len();
        } else {
            out.push(Tok::Sym(c.to_string()));
            i += 1;
        }
    }
    out
}

#[derive(Clone, Debug)]
struct JsFn {
    params: Vec<String>,
    body_start: usize,
}

#[derive(Clone, Debug)]
enum Val {
    Num(f64),
    Str(String),
    Bool(bool),
    Arr(Vec<Val>),
    Obj(HashMap<String, Val>),
    Grad(usize),
    Fn(JsFn),
    Ctx,
    Math,
    Null,
}

impl Val {
    fn as_num(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Bool(b) => if *b { 1.0 } else { 0.0 },
            Val::Str(s) => s.trim().parse::<f64>().unwrap_or(0.0),
            _ => 0.0,
        }
    }
    fn as_bool(&self) -> bool {
        match self {
            Val::Bool(b) => *b,
            Val::Num(n) => *n != 0.0 && !n.is_nan(),
            Val::Str(s) => !s.is_empty(),
            Val::Null => false,
            _ => true,
        }
    }
    fn as_str(&self) -> String {
        match self {
            Val::Str(s) => s.clone(),
            Val::Num(n) => {
                if (n - n.round()).abs() < 1e-9 {
                    format!("{}", n.round() as i64)
                } else {
                    format!("{n:.2}")
                }
            }
            Val::Bool(b) => b.to_string(),
            _ => String::new(),
        }
    }
}

struct JsRunner {
    toks: Vec<Tok>,
    pos: usize,
    vars: HashMap<String, Val>,
    locals_stack: Vec<HashMap<String, Option<Val>>>,
    ctx: VectorCanvas,
    steps: usize,
    max_steps: usize,
    call_depth: usize,
    break_flag: bool,
    continue_flag: bool,
    return_flag: bool,
    return_val: Val,
}

impl JsRunner {
    fn new(width: f64, height: f64, script: &str, frame_ms: f64) -> Self {
        let mut vars = HashMap::new();
        vars.insert("ctx".into(), Val::Ctx);
        vars.insert("Math".into(), Val::Math);
        vars.insert("PI".into(), Val::Num(PI));
        vars.insert("width".into(), Val::Num(width));
        vars.insert("height".into(), Val::Num(height));
        vars.insert("W".into(), Val::Num(width));
        vars.insert("H".into(), Val::Num(height));
        vars.insert("frame".into(), Val::Num(frame_ms));
        vars.insert("time".into(), Val::Num(frame_ms / 1000.0));
        vars.insert("t".into(), Val::Num(frame_ms / 1000.0));
        let mut canvas_obj = HashMap::new();
        canvas_obj.insert("width".into(), Val::Num(width));
        canvas_obj.insert("height".into(), Val::Num(height));
        vars.insert("canvas".into(), Val::Obj(canvas_obj));

        let mut runner = Self {
            toks: tokenize_js(script),
            pos: 0,
            vars,
            locals_stack: Vec::new(),
            ctx: VectorCanvas::new(width, height),
            steps: 0,
            max_steps: 50_000,
            call_depth: 0,
            break_flag: false,
            continue_flag: false,
            return_flag: false,
            return_val: Val::Null,
        };
        runner.hoist_functions();
        runner
    }

    fn hoist_functions(&mut self) {
        let mut i = 0usize;
        let mut brace_depth = 0usize;
        while i < self.toks.len() {
            match &self.toks[i] {
                Tok::Sym(s) if s == "{" => {
                    brace_depth += 1;
                    i += 1;
                }
                Tok::Sym(s) if s == "}" => {
                    brace_depth = brace_depth.saturating_sub(1);
                    i += 1;
                }
                Tok::Ident(kw) if kw == "function" && brace_depth == 0 => {
                    if let Some(Tok::Ident(name)) = self.toks.get(i + 1).cloned() {
                        if self.toks.get(i + 2) == Some(&Tok::Sym("(".into())) {
                            let mut j = i + 3;
                            let mut params = Vec::new();
                            while j < self.toks.len() && self.toks[j] != Tok::Sym(")".into()) {
                                if let Tok::Ident(p) = &self.toks[j] {
                                    params.push(p.clone());
                                }
                                j += 1;
                            }
                            if j < self.toks.len() && self.toks[j] == Tok::Sym(")".into()) {
                                j += 1;
                            }
                            if self.toks.get(j) == Some(&Tok::Sym("{".into())) {
                                self.vars.insert(
                                    name,
                                    Val::Fn(JsFn {
                                        params,
                                        body_start: j,
                                    }),
                                );
                                i = j;
                                continue;
                            }
                        }
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
    }

    fn declare_var(&mut self, name: String, val: Val) {
        if let Some(frame) = self.locals_stack.last_mut() {
            frame
                .entry(name.clone())
                .or_insert_with(|| self.vars.get(&name).cloned());
        }
        self.vars.insert(name, val);
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if x == s)
    }

    fn is_ident(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(x)) if x == s)
    }

    fn eat_sym(&mut self, s: &str) -> bool {
        if self.is_sym(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn run_all(&mut self) {
        while self.pos < self.toks.len() && self.steps < self.max_steps {
            let before = self.pos;
            self.exec_stmt();
            if self.pos == before {
                self.pos += 1;
            }
        }
    }

    fn skip_block(&mut self) {
        if !self.eat_sym("{") {
            while self.pos < self.toks.len() && !self.is_sym(";") {
                self.pos += 1;
            }
            self.eat_sym(";");
            return;
        }
        let mut depth = 1usize;
        while self.pos < self.toks.len() && depth > 0 {
            if self.eat_sym("{") {
                depth += 1;
            } else if self.eat_sym("}") {
                depth -= 1;
            } else {
                self.pos += 1;
            }
        }
    }

    fn exec_block(&mut self) {
        if self.eat_sym("{") {
            while self.pos < self.toks.len() && !self.is_sym("}") && self.steps < self.max_steps {
                if self.break_flag || self.continue_flag || self.return_flag {
                    // skip remainder of block
                    let mut d = 1usize;
                    while self.pos < self.toks.len() && d > 0 {
                        if self.eat_sym("{") {
                            d += 1;
                        } else if self.eat_sym("}") {
                            d -= 1;
                        } else {
                            self.pos += 1;
                        }
                    }
                    return;
                }
                let before = self.pos;
                self.exec_stmt();
                if self.pos == before {
                    self.pos += 1;
                }
            }
            self.eat_sym("}");
        } else {
            self.exec_stmt();
        }
    }

    fn parse_fn_params(&mut self) -> Vec<String> {
        let mut params = Vec::new();
        self.eat_sym("(");
        while self.pos < self.toks.len() && !self.is_sym(")") {
            if let Some(Tok::Ident(p)) = self.next() {
                params.push(p);
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        self.eat_sym(")");
        params
    }

    fn exec_stmt(&mut self) {
        self.steps += 1;
        if self.steps >= self.max_steps {
            return;
        }
        while self.eat_sym(";") {}
        if self.pos >= self.toks.len() || self.is_sym("}") {
            return;
        }
        if self.is_ident("function") {
            self.pos += 1;
            let name = match self.peek().cloned() {
                Some(Tok::Ident(n)) => {
                    self.pos += 1;
                    Some(n)
                }
                _ => None,
            };
            let params = self.parse_fn_params();
            let body_start = self.pos;
            self.skip_block();
            if let Some(n) = name {
                self.declare_var(n, Val::Fn(JsFn { params, body_start }));
            }
            return;
        }
        if self.is_ident("return") {
            self.pos += 1;
            if !self.is_sym(";") && !self.is_sym("}") && self.pos < self.toks.len() {
                self.return_val = self.eval_expr();
            } else {
                self.return_val = Val::Null;
            }
            self.eat_sym(";");
            self.return_flag = true;
            return;
        }
        if self.is_ident("break") {
            self.pos += 1;
            self.eat_sym(";");
            self.break_flag = true;
            return;
        }
        if self.is_ident("continue") {
            self.pos += 1;
            self.eat_sym(";");
            self.continue_flag = true;
            return;
        }
        if self.is_ident("const") || self.is_ident("let") || self.is_ident("var") {
            self.pos += 1;
            loop {
                if let Some(Tok::Ident(name)) = self.next() {
                    let val = if self.eat_sym("=") {
                        self.eval_expr()
                    } else {
                        Val::Null
                    };
                    self.declare_var(name, val);
                } else {
                    break;
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
            self.eat_sym(";");
            return;
        }
        if self.is_ident("if") {
            self.pos += 1;
            self.eat_sym("(");
            let cond = self.eval_expr().as_bool();
            self.eat_sym(")");
            if cond {
                self.exec_block();
                while self.is_ident("else") {
                    self.pos += 1;
                    let is_else_if = self.is_ident("if");
                    if is_else_if {
                        self.pos += 1;
                        self.eat_sym("(");
                        let mut pd = 1usize;
                        while self.pos < self.toks.len() && pd > 0 {
                            if self.eat_sym("(") {
                                pd += 1;
                            } else if self.eat_sym(")") {
                                pd -= 1;
                            } else {
                                self.pos += 1;
                            }
                        }
                    }
                    self.skip_block();
                    if !is_else_if {
                        break;
                    }
                }
            } else {
                self.skip_block();
                if self.is_ident("else") {
                    self.pos += 1;
                    self.exec_block();
                }
            }
            return;
        }
        if self.is_ident("for") {
            self.pos += 1;
            self.eat_sym("(");
            // init
            if !self.is_sym(";") {
                self.exec_stmt();
            } else {
                self.eat_sym(";");
            }
            let cond_pos = self.pos;
            while self.pos < self.toks.len() && !self.is_sym(";") {
                self.pos += 1;
            }
            self.eat_sym(";");
            let step_pos = self.pos;
            let mut pd = 1usize;
            while self.pos < self.toks.len() && pd > 0 {
                if self.eat_sym("(") {
                    pd += 1;
                } else if self.eat_sym(")") {
                    pd -= 1;
                } else {
                    self.pos += 1;
                }
            }
            let body_pos = self.pos;
            // Find end of body so we know where to resume after loop
            self.skip_block();
            let after_pos = self.pos;

            let mut iters = 0usize;
            while self.steps < self.max_steps && iters < 2000 {
                iters += 1;
                self.pos = cond_pos;
                let cond_ok = if self.is_sym(";") {
                    true
                } else {
                    self.eval_expr().as_bool()
                };
                if !cond_ok {
                    break;
                }
                self.pos = body_pos;
                self.continue_flag = false;
                self.exec_block();
                if self.return_flag {
                    break;
                }
                if self.break_flag {
                    self.break_flag = false;
                    break;
                }
                self.continue_flag = false;
                self.pos = step_pos;
                if !self.is_sym(")") {
                    let _ = self.eval_expr();
                }
            }
            self.pos = after_pos;
            return;
        }
        if self.is_ident("while") {
            self.pos += 1;
            self.eat_sym("(");
            let cond_pos = self.pos;
            let mut pd = 1usize;
            while self.pos < self.toks.len() && pd > 0 {
                if self.eat_sym("(") {
                    pd += 1;
                } else if self.eat_sym(")") {
                    pd -= 1;
                } else {
                    self.pos += 1;
                }
            }
            let body_pos = self.pos;
            self.skip_block();
            let after_pos = self.pos;
            let mut iters = 0usize;
            while self.steps < self.max_steps && iters < 2000 {
                iters += 1;
                self.pos = cond_pos;
                if !self.eval_expr().as_bool() {
                    break;
                }
                self.pos = body_pos;
                self.continue_flag = false;
                self.exec_block();
                if self.return_flag {
                    break;
                }
                if self.break_flag {
                    self.break_flag = false;
                    break;
                }
            }
            self.pos = after_pos;
            return;
        }
        let _ = self.eval_expr();
        self.eat_sym(";");
    }

    fn skip_ternary_branch(&mut self, stop_at_colon: bool) {
        let mut paren_d = 0usize;
        let mut bracket_d = 0usize;
        let mut brace_d = 0usize;
        let mut ternary_d = 0usize;
        while self.pos < self.toks.len() {
            match self.toks[self.pos] {
                Tok::Sym(ref s) => match s.as_str() {
                    "(" => paren_d += 1,
                    ")" => {
                        if paren_d == 0 {
                            break;
                        }
                        paren_d -= 1;
                    }
                    "[" => bracket_d += 1,
                    "]" => {
                        if bracket_d == 0 {
                            break;
                        }
                        bracket_d -= 1;
                    }
                    "{" => brace_d += 1,
                    "}" => {
                        if brace_d == 0 {
                            break;
                        }
                        brace_d -= 1;
                    }
                    ";" if paren_d == 0 && bracket_d == 0 && brace_d == 0 => break,
                    "," if !stop_at_colon && paren_d == 0 && bracket_d == 0 && brace_d == 0 => {
                        break
                    }
                    "?" if paren_d == 0 && bracket_d == 0 && brace_d == 0 => ternary_d += 1,
                    ":" if paren_d == 0 && bracket_d == 0 && brace_d == 0 => {
                        if ternary_d > 0 {
                            ternary_d -= 1;
                        } else {
                            break;
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
            self.pos += 1;
        }
    }

    fn eval_expr(&mut self) -> Val {
        self.eval_assign()
    }

    fn eval_assign(&mut self) -> Val {
        // Handle ctx.prop = expr, obj.prop = expr, arr[idx] = expr, ident = expr, ident += expr
        if let Some(Tok::Ident(name)) = self.peek().cloned() {
            if self.toks.get(self.pos + 1) == Some(&Tok::Sym(".".into())) {
                if let Some(Tok::Ident(prop)) = self.toks.get(self.pos + 2).cloned() {
                    if let Some(Tok::Sym(op)) = self.toks.get(self.pos + 3).cloned() {
                        if op == "=" {
                            let target = self.vars.get(&name).cloned().unwrap_or(Val::Null);
                            self.pos += 4;
                            let v = self.eval_expr();
                            if matches!(target, Val::Ctx) {
                                self.apply_ctx_prop(&prop, &v);
                            } else if let Val::Obj(mut map) = target {
                                map.insert(prop, v.clone());
                                self.vars.insert(name, Val::Obj(map));
                            }
                            return v;
                        }
                    }
                }
            }
            if self.toks.get(self.pos + 1) == Some(&Tok::Sym("[".into())) {
                // Check if `ident [ expr ] = rhs`
                let saved = self.pos;
                self.pos += 2;
                let idx_val = self.eval_expr();
                if self.eat_sym("]") && self.eat_sym("=") {
                    let rhs = self.eval_expr();
                    if let Some(Val::Arr(mut arr)) = self.vars.get(&name).cloned() {
                        let i = idx_val.as_num().max(0.0) as usize;
                        if i >= arr.len() && i < 4096 {
                            arr.resize(i + 1, Val::Null);
                        }
                        if i < arr.len() {
                            arr[i] = rhs.clone();
                        }
                        self.vars.insert(name, Val::Arr(arr));
                    } else if let Some(Val::Obj(mut map)) = self.vars.get(&name).cloned() {
                        map.insert(idx_val.as_str(), rhs.clone());
                        self.vars.insert(name, Val::Obj(map));
                    }
                    return rhs;
                }
                self.pos = saved;
            }
            if let Some(Tok::Sym(op)) = self.toks.get(self.pos + 1).cloned() {
                if matches!(op.as_str(), "=" | "+=" | "-=" | "*=" | "/=") {
                    self.pos += 2;
                    let rhs = self.eval_expr();
                    let cur = self.vars.get(&name).cloned().unwrap_or(Val::Num(0.0));
                    let next_v = match op.as_str() {
                        "=" => rhs,
                        "+=" => match (&cur, &rhs) {
                            (Val::Str(a), b) => Val::Str(format!("{a}{}", b.as_str())),
                            _ => Val::Num(cur.as_num() + rhs.as_num()),
                        },
                        "-=" => Val::Num(cur.as_num() - rhs.as_num()),
                        "*=" => Val::Num(cur.as_num() * rhs.as_num()),
                        "/=" => {
                            let d = rhs.as_num();
                            Val::Num(if d.abs() > 1e-12 { cur.as_num() / d } else { 0.0 })
                        }
                        _ => rhs,
                    };
                    self.vars.insert(name, next_v.clone());
                    return next_v;
                }
                if op == "++" || op == "--" {
                    self.pos += 2;
                    let cur = self.vars.get(&name).map(|v| v.as_num()).unwrap_or(0.0);
                    let nxt = if op == "++" { cur + 1.0 } else { cur - 1.0 };
                    self.vars.insert(name, Val::Num(nxt));
                    return Val::Num(cur);
                }
            }
        }
        let cond = self.eval_or();
        if self.eat_sym("?") {
            if cond.as_bool() {
                let t_val = self.eval_expr();
                if self.eat_sym(":") {
                    self.skip_ternary_branch(false);
                }
                t_val
            } else {
                self.skip_ternary_branch(true);
                if self.eat_sym(":") {
                    self.eval_expr()
                } else {
                    Val::Null
                }
            }
        } else {
            cond
        }
    }

    fn apply_ctx_prop(&mut self, prop: &str, v: &Val) {
        match prop {
            "fillStyle" => match v {
                Val::Grad(id) => self.ctx.set_fill_gradient(*id),
                _ => self.ctx.set_fill(&v.as_str()),
            },
            "strokeStyle" => match v {
                Val::Grad(id) => self.ctx.set_stroke_gradient(*id),
                _ => self.ctx.set_stroke(&v.as_str()),
            },
            "lineWidth" => self.ctx.set_line_width(v.as_num()),
            "lineCap" => self.ctx.set_line_cap(&v.as_str()),
            "lineJoin" => self.ctx.set_line_join(&v.as_str()),
            "globalAlpha" => self.ctx.set_alpha(v.as_num()),
            "font" => self.ctx.set_font(&v.as_str()),
            "textAlign" => self.ctx.set_text_align(&v.as_str()),
            _ => {}
        }
    }

    fn eval_or(&mut self) -> Val {
        let mut lhs = self.eval_and();
        while self.eat_sym("||") {
            let rhs = self.eval_and();
            lhs = Val::Bool(lhs.as_bool() || rhs.as_bool());
        }
        lhs
    }

    fn eval_and(&mut self) -> Val {
        let mut lhs = self.eval_cmp();
        while self.eat_sym("&&") {
            let rhs = self.eval_cmp();
            lhs = Val::Bool(lhs.as_bool() && rhs.as_bool());
        }
        lhs
    }

    fn eval_cmp(&mut self) -> Val {
        let mut lhs = self.eval_add();
        loop {
            let op = match self.peek() {
                Some(Tok::Sym(s))
                    if matches!(s.as_str(), "<" | "<=" | ">" | ">=" | "==" | "===" | "!=" | "!==") =>
                {
                    s.clone()
                }
                _ => break,
            };
            self.pos += 1;
            let rhs = self.eval_add();
            let b = match op.as_str() {
                "<" => lhs.as_num() < rhs.as_num(),
                "<=" => lhs.as_num() <= rhs.as_num(),
                ">" => lhs.as_num() > rhs.as_num(),
                ">=" => lhs.as_num() >= rhs.as_num(),
                "==" | "===" => match (&lhs, &rhs) {
                    (Val::Str(a), Val::Str(b)) => a == b,
                    _ => (lhs.as_num() - rhs.as_num()).abs() < 1e-9,
                },
                "!=" | "!==" => match (&lhs, &rhs) {
                    (Val::Str(a), Val::Str(b)) => a != b,
                    _ => (lhs.as_num() - rhs.as_num()).abs() >= 1e-9,
                },
                _ => false,
            };
            lhs = Val::Bool(b);
        }
        lhs
    }

    fn eval_add(&mut self) -> Val {
        let mut lhs = self.eval_mul();
        loop {
            if self.eat_sym("+") {
                let rhs = self.eval_mul();
                lhs = match (&lhs, &rhs) {
                    (Val::Str(_), _) | (_, Val::Str(_)) => {
                        Val::Str(format!("{}{}", lhs.as_str(), rhs.as_str()))
                    }
                    _ => Val::Num(lhs.as_num() + rhs.as_num()),
                };
            } else if self.eat_sym("-") {
                let rhs = self.eval_mul();
                lhs = Val::Num(lhs.as_num() - rhs.as_num());
            } else {
                break;
            }
        }
        lhs
    }

    fn eval_mul(&mut self) -> Val {
        let mut lhs = self.eval_unary();
        loop {
            if self.eat_sym("*") {
                let rhs = self.eval_unary();
                lhs = Val::Num(lhs.as_num() * rhs.as_num());
            } else if self.eat_sym("/") {
                let rhs = self.eval_unary();
                let d = rhs.as_num();
                lhs = Val::Num(if d.abs() > 1e-12 { lhs.as_num() / d } else { 0.0 });
            } else if self.eat_sym("%") {
                let rhs = self.eval_unary();
                let d = rhs.as_num();
                lhs = Val::Num(if d.abs() > 1e-12 { lhs.as_num() % d } else { 0.0 });
            } else {
                break;
            }
        }
        lhs
    }

    fn eval_unary(&mut self) -> Val {
        if self.eat_sym("-") {
            return Val::Num(-self.eval_unary().as_num());
        }
        if self.eat_sym("+") {
            return Val::Num(self.eval_unary().as_num());
        }
        if self.eat_sym("!") {
            return Val::Bool(!self.eval_unary().as_bool());
        }
        if self.eat_sym("++") {
            if let Some(Tok::Ident(name)) = self.next() {
                let v = self.vars.get(&name).map(|x| x.as_num()).unwrap_or(0.0) + 1.0;
                self.vars.insert(name, Val::Num(v));
                return Val::Num(v);
            }
        }
        if self.eat_sym("--") {
            if let Some(Tok::Ident(name)) = self.next() {
                let v = self.vars.get(&name).map(|x| x.as_num()).unwrap_or(0.0) - 1.0;
                self.vars.insert(name, Val::Num(v));
                return Val::Num(v);
            }
        }
        self.eval_postfix()
    }

    fn parse_call_args(&mut self) -> Vec<Val> {
        let mut args = Vec::new();
        self.eat_sym("(");
        while self.pos < self.toks.len() && !self.is_sym(")") {
            args.push(self.eval_expr());
            if !self.eat_sym(",") {
                break;
            }
        }
        self.eat_sym(")");
        args
    }

    fn call_fn_val(&mut self, callee: Val, args: &[Val]) -> Val {
        if self.call_depth >= 64 || self.steps >= self.max_steps {
            return Val::Null;
        }
        let Val::Fn(func) = callee else {
            return Val::Null;
        };
        self.call_depth += 1;
        self.steps += 1;
        self.locals_stack.push(HashMap::new());
        for (i, p) in func.params.iter().enumerate() {
            let arg_v = args.get(i).cloned().unwrap_or(Val::Null);
            self.declare_var(p.clone(), arg_v);
        }

        let saved_pos = self.pos;
        let saved_break = self.break_flag;
        let saved_cont = self.continue_flag;
        let saved_ret_flag = self.return_flag;
        let saved_ret_val = std::mem::replace(&mut self.return_val, Val::Null);

        self.break_flag = false;
        self.continue_flag = false;
        self.return_flag = false;
        self.pos = func.body_start;
        self.exec_block();

        let result = std::mem::replace(&mut self.return_val, saved_ret_val);
        self.pos = saved_pos;
        self.break_flag = saved_break;
        self.continue_flag = saved_cont;
        self.return_flag = saved_ret_flag;

        if let Some(frame) = self.locals_stack.pop() {
            for (k, prev) in frame {
                if let Some(v) = prev {
                    self.vars.insert(k, v);
                } else {
                    self.vars.remove(&k);
                }
            }
        }
        self.call_depth -= 1;
        result
    }

    fn eval_postfix(&mut self) -> Val {
        let mut val = self.eval_primary();
        loop {
            if self.eat_sym(".") {
                let prop = match self.next() {
                    Some(Tok::Ident(s)) => s,
                    _ => break,
                };
                if self.is_sym("(") {
                    let args = self.parse_call_args();
                    val = self.eval_method_call(val, &prop, &args);
                } else {
                    val = match val {
                        Val::Math => match prop.as_str() {
                            "PI" => Val::Num(PI),
                            "E" => Val::Num(E),
                            "TAU" => Val::Num(2.0 * PI),
                            "SQRT2" => Val::Num(std::f64::consts::SQRT_2),
                            "LN2" => Val::Num(std::f64::consts::LN_2),
                            "LN10" => Val::Num(std::f64::consts::LN_10),
                            _ => Val::Num(0.0),
                        },
                        Val::Arr(ref a) if prop == "length" => Val::Num(a.len() as f64),
                        Val::Str(ref s) if prop == "length" => Val::Num(s.chars().count() as f64),
                        Val::Obj(ref m) => m.get(&prop).cloned().unwrap_or(Val::Null),
                        _ => Val::Null,
                    };
                }
            } else if self.eat_sym("[") {
                let idx = self.eval_expr();
                self.eat_sym("]");
                val = match val {
                    Val::Arr(ref a) => a
                        .get(idx.as_num().max(0.0) as usize)
                        .cloned()
                        .unwrap_or(Val::Null),
                    Val::Obj(ref m) => m.get(&idx.as_str()).cloned().unwrap_or(Val::Null),
                    _ => Val::Null,
                };
            } else if self.is_sym("(") {
                let args = self.parse_call_args();
                val = self.call_fn_val(val, &args);
            } else {
                break;
            }
        }
        val
    }

    fn eval_method_call(&mut self, recv: Val, method: &str, args: &[Val]) -> Val {
        // Handle document.getElementById(...).getContext('2d') -> Val::Ctx
        if method == "getContext" {
            return Val::Ctx;
        }
        if method == "getElementById" || method == "querySelector" {
            return self.vars.get("canvas").cloned().unwrap_or(Val::Null);
        }
        match recv {
            Val::Ctx => {
                let n = |i: usize| args.get(i).map(|v| v.as_num()).unwrap_or(0.0);
                match method {
                    "createLinearGradient" => {
                        let id = self.ctx.create_linear_gradient(n(0), n(1), n(2), n(3));
                        return Val::Grad(id);
                    }
                    "createRadialGradient" => {
                        let id = self
                            .ctx
                            .create_linear_gradient(n(0), n(1), n(3) + n(5), n(4));
                        return Val::Grad(id);
                    }
                    "beginPath" => self.ctx.begin_path(),
                    "closePath" => self.ctx.close_path(),
                    "moveTo" => self.ctx.move_to(n(0), n(1)),
                    "lineTo" => self.ctx.line_to(n(0), n(1)),
                    "quadraticCurveTo" => self.ctx.quad_to(n(0), n(1), n(2), n(3)),
                    "bezierCurveTo" => self.ctx.bezier_to(n(0), n(1), n(2), n(3), n(4), n(5)),
                    "rect" => self.ctx.rect(n(0), n(1), n(2), n(3)),
                    "roundRect" => self.ctx.round_rect(n(0), n(1), n(2), n(3), n(4)),
                    "arc" => {
                        let ccw = args.get(5).map(|v| v.as_bool()).unwrap_or(false);
                        self.ctx.arc(n(0), n(1), n(2), n(3), n(4), ccw);
                    }
                    "ellipse" => self.ctx.ellipse(n(0), n(1), n(2), n(3), n(4), n(5), n(6)),
                    "fill" => self.ctx.fill(),
                    "stroke" => self.ctx.stroke(),
                    "fillRect" => self.ctx.fill_rect(n(0), n(1), n(2), n(3)),
                    "strokeRect" => self.ctx.stroke_rect(n(0), n(1), n(2), n(3)),
                    "clearRect" => self.ctx.clear_rect(n(0), n(1), n(2), n(3)),
                    "fillText" | "strokeText" => {
                        let s = args.first().map(|v| v.as_str()).unwrap_or_default();
                        self.ctx.fill_text(&s, n(1), n(2));
                    }
                    "save" => self.ctx.save(),
                    "restore" => self.ctx.restore(),
                    "translate" => self.ctx.translate(n(0), n(1)),
                    "rotate" => self.ctx.rotate(n(0)),
                    "scale" => self.ctx.scale(n(0), n(1)),
                    "setLineDash" => {
                        if let Some(Val::Arr(arr)) = args.first() {
                            let a = arr.first().map(|v| v.as_num()).unwrap_or(0.0);
                            let b = arr.get(1).map(|v| v.as_num()).unwrap_or(a);
                            self.ctx.set_line_dash(a, b);
                        }
                    }
                    _ => {}
                }
                Val::Null
            }
            Val::Grad(id) => {
                if method == "addColorStop" {
                    let off = args.first().map(|v| v.as_num()).unwrap_or(0.0);
                    let col = args.get(1).map(|v| v.as_str()).unwrap_or_default();
                    self.ctx.add_gradient_stop(id, off, &col);
                }
                Val::Null
            }
            Val::Math => {
                let a = args.first().map(|v| v.as_num()).unwrap_or(0.0);
                let b = args.get(1).map(|v| v.as_num()).unwrap_or(0.0);
                let r = match method {
                    "sin" => a.sin(),
                    "cos" => a.cos(),
                    "tan" => a.tan(),
                    "asin" => a.clamp(-1.0, 1.0).asin(),
                    "acos" => a.clamp(-1.0, 1.0).acos(),
                    "atan" => a.atan(),
                    "atan2" => a.atan2(b),
                    "sqrt" => a.max(0.0).sqrt(),
                    "cbrt" => a.cbrt(),
                    "hypot" => args
                        .iter()
                        .map(|v| {
                            let x = v.as_num();
                            x * x
                        })
                        .sum::<f64>()
                        .sqrt(),
                    "sign" => {
                        if a > 0.0 {
                            1.0
                        } else if a < 0.0 {
                            -1.0
                        } else {
                            0.0
                        }
                    }
                    "trunc" => a.trunc(),
                    "abs" => a.abs(),
                    "floor" => a.floor(),
                    "ceil" => a.ceil(),
                    "round" => a.round(),
                    "pow" => a.powf(b),
                    "exp" => a.exp(),
                    "log" => a.max(1e-9).ln(),
                    "log2" => a.max(1e-9).log2(),
                    "log10" => a.max(1e-9).log10(),
                    "min" => args.iter().map(|v| v.as_num()).fold(f64::INFINITY, f64::min),
                    "max" => args.iter().map(|v| v.as_num()).fold(f64::NEG_INFINITY, f64::max),
                    _ => 0.0,
                };
                Val::Num(r)
            }
            Val::Num(x) if method == "toFixed" => {
                let d = args.first().map(|v| v.as_num() as usize).unwrap_or(0).min(6);
                Val::Str(format!("{x:.d$}"))
            }
            Val::Obj(ref m) => {
                if let Some(f) = m.get(method).cloned() {
                    self.call_fn_val(f, args)
                } else {
                    Val::Null
                }
            }
            _ => Val::Null,
        }
    }

    fn eval_primary(&mut self) -> Val {
        match self.next() {
            Some(Tok::Num(n)) => Val::Num(n),
            Some(Tok::Str(s)) => Val::Str(s),
            Some(Tok::Ident(id)) => match id.as_str() {
                "true" => Val::Bool(true),
                "false" => Val::Bool(false),
                "null" | "undefined" => Val::Null,
                "document" | "window" => Val::Obj(HashMap::new()),
                "function" => {
                    // Anonymous or named function expression: `const f = function(a, b) { ... }`
                    if matches!(self.peek(), Some(Tok::Ident(_))) {
                        let _ = self.next();
                    }
                    let params = self.parse_fn_params();
                    let body_start = self.pos;
                    self.skip_block();
                    Val::Fn(JsFn { params, body_start })
                }
                "new" => {
                    // Skip `new ...(...)` gracefully if encountered inside canvas script
                    let _ = self.next();
                    if self.is_sym("(") {
                        let _ = self.parse_call_args();
                    }
                    Val::Null
                }
                _ => self.vars.get(&id).cloned().unwrap_or(Val::Null),
            },
            Some(Tok::Sym(s)) if s == "(" => {
                let v = self.eval_expr();
                self.eat_sym(")");
                v
            }
            Some(Tok::Sym(s)) if s == "[" => {
                let mut arr = Vec::new();
                while self.pos < self.toks.len() && !self.is_sym("]") {
                    arr.push(self.eval_expr());
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.eat_sym("]");
                Val::Arr(arr)
            }
            Some(Tok::Sym(s)) if s == "{" => {
                let mut map = HashMap::new();
                while self.pos < self.toks.len() && !self.is_sym("}") {
                    let key = match self.next() {
                        Some(Tok::Ident(k)) | Some(Tok::Str(k)) => k,
                        _ => break,
                    };
                    self.eat_sym(":");
                    let v = self.eval_expr();
                    map.insert(key, v);
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                self.eat_sym("}");
                Val::Obj(map)
            }
            _ => Val::Null,
        }
    }
}

/// Execute an HTML5 JavaScript `<canvas>` 2D script into infinite-DPI PDF vectors + TrueType labels.
pub fn eval_canvas_js(width: f64, height: f64, script: &str, frame_ms: f64) -> VectorSvg {
    let mut runner = JsRunner::new(width, height, script, frame_ms);
    runner.run_all();
    runner.ctx.into_vector_svg()
}

// ═════════════════════════════════════════════════════════════════════════════
// 4. Native Chart.js Config Compiler (`new Chart(ctx, { ... })` / `:::chartjs`)
// ═════════════════════════════════════════════════════════════════════════════

/// Converts relaxed JS object literals (unquoted keys, single-quoted strings, trailing commas)
/// into strict JSON so `parse_json` handles real Chart.js `<script>` snippets directly.
pub fn js_object_to_json(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 64);
    let b = raw.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        // Strip // comments
        if c == '/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Double-quoted strings verbatim
        if c == '"' {
            out.push('"');
            i += 1;
            while i < b.len() {
                let ch = raw[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
                if ch == '\\' && i < b.len() {
                    let esc = raw[i..].chars().next().unwrap();
                    out.push(esc);
                    i += esc.len_utf8();
                } else if ch == '"' {
                    break;
                }
            }
            continue;
        }
        // Single-quoted strings -> double-quoted JSON strings
        if c == '\'' {
            out.push('"');
            i += 1;
            while i < b.len() && b[i] != b'\'' {
                let ch = raw[i..].chars().next().unwrap();
                if ch == '"' {
                    out.push_str("\\\"");
                } else if ch == '\\' && i + 1 < b.len() {
                    i += 1;
                    let esc = raw[i..].chars().next().unwrap();
                    if esc == '\'' {
                        out.push('\'');
                    } else {
                        out.push('\\');
                        out.push(esc);
                    }
                    i += esc.len_utf8();
                    continue;
                } else {
                    out.push(ch);
                }
                i += ch.len_utf8();
            }
            if i < b.len() {
                i += 1;
            }
            out.push('"');
            continue;
        }
        // Unquoted object key (`foo:` -> `"foo":`)
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$') {
                i += 1;
            }
            let ident = &raw[start..i];
            let mut j = i;
            while j < b.len() && (b[j] as char).is_ascii_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j] == b':' {
                out.push('"');
                out.push_str(ident);
                out.push('"');
            } else {
                out.push_str(ident);
            }
            continue;
        }
        out.push(c);
        i += 1;
    }
    // Strip trailing commas before `}` or `]`
    let mut cleaned = String::with_capacity(out.len());
    let cb = out.as_bytes();
    let mut k = 0;
    while k < cb.len() {
        if cb[k] == b',' {
            let mut m = k + 1;
            while m < cb.len() && (cb[m] as char).is_ascii_whitespace() {
                m += 1;
            }
            if m < cb.len() && (cb[m] == b'}' || cb[m] == b']') {
                k += 1;
                continue;
            }
        }
        let ch = out[k..].chars().next().unwrap();
        cleaned.push(ch);
        k += ch.len_utf8();
    }
    cleaned
}

const CHART_PALETTE: &[&str] = &[
    "#2563EB", "#0EA5E9", "#10B981", "#7C3AED", "#F59E0B", "#EF4444", "#14B8A6", "#6366F1",
];

fn ds_color(ds: &JsonValue, idx: usize, key: &str) -> String {
    if let Some(v) = ds.get(key) {
        if let Some(s) = v.as_str() {
            return s.to_string();
        }
        if let Some(arr) = v.as_array() {
            if let Some(s) = arr.get(idx).or_else(|| arr.first()).and_then(|x| x.as_str()) {
                return s.to_string();
            }
        }
    }
    CHART_PALETTE[idx % CHART_PALETTE.len()].to_string()
}

fn nice_max(v: f64) -> f64 {
    if v <= 0.0 {
        return 10.0;
    }
    let exp = v.log10().floor();
    let base = 10.0f64.powf(exp);
    let f = v / base;
    let nice = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 2.5 {
        2.5
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * base
}

fn chart_is_stacked(cfg: &JsonValue) -> bool {
    let check_obj = |v: Option<&JsonValue>| -> bool {
        v.and_then(|o| o.get("stacked"))
            .and_then(|b| b.as_bool())
            .unwrap_or(false)
    };
    if check_obj(Some(cfg)) {
        return true;
    }
    let opts = cfg.get("options");
    if check_obj(opts) {
        return true;
    }
    if let Some(scales) = opts.and_then(|o| o.get("scales")) {
        if check_obj(scales.get("x")) || check_obj(scales.get("y")) {
            return true;
        }
        for axis_key in ["xAxes", "yAxes"] {
            if let Some(arr) = scales.get(axis_key).and_then(|a| a.as_array()) {
                if arr.iter().any(|ax| check_obj(Some(ax))) {
                    return true;
                }
            }
        }
    }
    false
}

fn chart_is_horizontal(cfg: &JsonValue, chart_type: &str) -> bool {
    if chart_type == "horizontalbar" || chart_type == "horizontal_bar" {
        return true;
    }
    let idx_axis = cfg
        .get("options")
        .and_then(|o| o.get("indexAxis"))
        .and_then(|v| v.as_str())
        .or_else(|| cfg.get("indexAxis").and_then(|v| v.as_str()))
        .unwrap_or("x");
    idx_axis.eq_ignore_ascii_case("y")
}

fn emit_smooth_curve_segments(
    vc: &mut VectorCanvas,
    pts: &[(f64, f64)],
    tension: f64,
    y_min: f64,
    y_max: f64,
) {
    let n = pts.len();
    for i in 0..n - 1 {
        let p0 = pts[i];
        let p1 = pts[i + 1];
        if tension > 0.01 {
            let prev = if i > 0 { pts[i - 1] } else { p0 };
            let next = if i + 2 < n { pts[i + 2] } else { p1 };
            let scale = (tension * 0.5).clamp(0.0, 0.5);
            let c1x = p0.0 + (p1.0 - prev.0) * scale;
            let c1y = (p0.1 + (p1.1 - prev.1) * scale).clamp(y_min, y_max);
            let c2x = p1.0 - (next.0 - p0.0) * scale;
            let c2y = (p1.1 - (next.1 - p0.1) * scale).clamp(y_min, y_max);
            vc.bezier_to(c1x, c1y, c2x, c2y, p1.0, p1.1);
        } else {
            vc.line_to(p1.0, p1.1);
        }
    }
}

/// Compile a Chart.js configuration (`bar`, `horizontalBar`, `line`, `area`, `doughnut`, `pie`,
/// `polarArea`, `radar`, `scatter`) into infinite-DPI native PDF vectors + TrueType labels.
pub fn compile_chartjs(width: f64, height: f64, raw_cfg: &str) -> Option<VectorSvg> {
    let json_str = js_object_to_json(raw_cfg.trim());
    let cfg = parse_json(&json_str).ok()?;
    let chart_type = cfg
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("bar")
        .to_ascii_lowercase();
    let data = cfg.get("data")?;
    let labels: Vec<String> = data
        .get("labels")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .map(|x| x.as_str().map(String::from).unwrap_or_else(|| format!("{}", x.as_f64().unwrap_or(0.0))))
                .collect()
        })
        .unwrap_or_default();
    let datasets = data.get("datasets").and_then(|v| v.as_array())?;
    if datasets.is_empty() {
        return None;
    }

    let title = cfg
        .get("options")
        .and_then(|o| o.get("plugins"))
        .and_then(|p| p.get("title"))
        .and_then(|t| t.get("text"))
        .and_then(|v| v.as_str())
        .or_else(|| cfg.get("title").and_then(|v| v.as_str()))
        .unwrap_or("");

    let mut vc = VectorCanvas::new(width, height);
    // Clean crisp card frame
    vc.set_fill("#FFFFFF");
    vc.set_stroke("#E2E8F0");
    vc.set_line_width(1.0);
    vc.begin_path();
    vc.round_rect(1.0, 1.0, width - 2.0, height - 2.0, 8.0);
    vc.fill();
    vc.stroke();

    let mut top_y = 16.0;
    if !title.is_empty() {
        vc.set_fill("#0F172A");
        vc.set_font("bold 11px Inter");
        vc.set_text_align("left");
        vc.fill_text(title, 16.0, 20.0);
        top_y = 34.0;
    }

    // Legend bar for multi-dataset charts
    let show_legend = datasets.len() > 1
        && !matches!(chart_type.as_str(), "pie" | "doughnut" | "polararea" | "polar_area" | "polar");
    if show_legend {
        let mut lx = width - 16.0;
        for (di, ds) in datasets.iter().enumerate().rev() {
            let lbl = ds.get("label").and_then(|v| v.as_str()).unwrap_or("Series");
            let col = ds_color(ds, di, "borderColor");
            let col = if ds.get("borderColor").is_none() {
                ds_color(ds, di, "backgroundColor")
            } else {
                col
            };
            let approx_w = (lbl.len() as f64) * 5.2 + 18.0;
            lx -= approx_w;
            vc.set_fill(&col);
            vc.begin_path();
            vc.round_rect(lx, top_y - 10.0, 8.0, 8.0, 2.0);
            vc.fill();
            vc.set_fill("#475569");
            vc.set_font("9px Inter");
            vc.set_text_align("left");
            vc.fill_text(lbl, lx + 12.0, top_y - 3.0);
            lx -= 8.0;
        }
        top_y += 10.0;
    }

    match chart_type.as_str() {
        "doughnut" | "pie" => {
            let ds = &datasets[0];
            let vals: Vec<f64> = ds
                .get("data")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0).max(0.0)).collect())
                .unwrap_or_default();
            let total: f64 = vals.iter().sum::<f64>().max(1e-6);
            let r = ((height - top_y - 18.0) * 0.46).min(width * 0.24).max(24.0);
            let cx = width * 0.30;
            let cy = top_y + (height - top_y - 12.0) * 0.5;
            let mut angle = -PI / 2.0;
            for (i, &val) in vals.iter().enumerate() {
                let sweep = (val / total) * 2.0 * PI;
                let col = ds_color(ds, i, "backgroundColor");
                vc.set_fill(&col);
                vc.set_stroke("#FFFFFF");
                vc.set_line_width(1.5);
                vc.begin_path();
                vc.move_to(cx, cy);
                vc.arc(cx, cy, r, angle, angle + sweep, false);
                vc.close_path();
                vc.fill();
                vc.stroke();
                angle += sweep;
            }
            if chart_type == "doughnut" {
                vc.set_fill("#FFFFFF");
                vc.begin_path();
                vc.arc(cx, cy, r * 0.56, 0.0, 2.0 * PI, false);
                vc.fill();
                vc.set_fill("#0F172A");
                vc.set_font("bold 11px Inter");
                vc.set_text_align("center");
                vc.fill_text(&format!("{total:.0}"), cx, cy + 4.0);
            }
            // Side legend
            let lx = cx + r + 28.0;
            let row_h = ((height - top_y - 24.0) / vals.len().max(1) as f64).clamp(15.0, 24.0);
            for (i, &val) in vals.iter().enumerate() {
                let ly = top_y + 16.0 + i as f64 * row_h;
                let col = ds_color(ds, i, "backgroundColor");
                vc.set_fill(&col);
                vc.begin_path();
                vc.round_rect(lx, ly - 7.0, 8.0, 8.0, 2.0);
                vc.fill();
                let name = labels.get(i).map(|s| s.as_str()).unwrap_or("Item");
                let pct = (val / total) * 100.0;
                vc.set_fill("#1E293B");
                vc.set_font("9.5px Inter");
                vc.set_text_align("left");
                vc.fill_text(&format!("{name}  ({pct:.1}%)"), lx + 14.0, ly);
            }
        }
        "polararea" | "polar_area" | "polar" => {
            let ds = &datasets[0];
            let vals: Vec<f64> = ds
                .get("data")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0).max(0.0)).collect())
                .unwrap_or_default();
            let n = vals.len().max(1);
            let vmax = nice_max(vals.iter().copied().fold(1.0f64, f64::max));
            let max_r = ((height - top_y - 22.0) * 0.45).min(width * 0.25).max(26.0);
            let cx = width * 0.31;
            let cy = top_y + (height - top_y - 10.0) * 0.5;
            let sweep = (2.0 * PI) / n as f64;

            // Concentric radial grid circles + radial spokes
            vc.set_stroke("#E2E8F0");
            vc.set_line_width(0.8);
            for ring in 1..=4 {
                let rr = max_r * (ring as f64 / 4.0);
                vc.begin_path();
                vc.arc(cx, cy, rr, 0.0, 2.0 * PI, false);
                vc.stroke();
            }
            for i in 0..n {
                let a = -PI / 2.0 + i as f64 * sweep;
                vc.begin_path();
                vc.move_to(cx, cy);
                vc.line_to(cx + max_r * a.cos(), cy + max_r * a.sin());
                vc.stroke();
            }

            // Variable-radius polar wedges
            for (i, &val) in vals.iter().enumerate() {
                let r_wedge = (max_r * (val / vmax)).clamp(2.0, max_r);
                let a0 = -PI / 2.0 + i as f64 * sweep;
                let a1 = a0 + sweep;
                let col = ds_color(ds, i, "backgroundColor");
                vc.set_fill(&col);
                vc.set_alpha(0.76);
                vc.begin_path();
                vc.move_to(cx, cy);
                vc.arc(cx, cy, r_wedge, a0, a1, false);
                vc.close_path();
                vc.fill();
                vc.set_alpha(1.0);
                vc.set_stroke("#FFFFFF");
                vc.set_line_width(1.5);
                vc.stroke();
            }

            // Radial scale labels along vertical top axis
            for ring in 1..=4 {
                let rr = max_r * (ring as f64 / 4.0);
                vc.set_fill("#64748B");
                vc.set_font("7.5px Inter");
                vc.set_text_align("center");
                vc.fill_text(&format!("{:.0}", vmax * ring as f64 / 4.0), cx, cy - rr + 3.0);
            }

            // Side legend with category names and numeric values
            let lx = cx + max_r + 28.0;
            let row_h = ((height - top_y - 24.0) / n as f64).clamp(15.0, 24.0);
            for (i, &val) in vals.iter().enumerate() {
                let ly = top_y + 16.0 + i as f64 * row_h;
                let col = ds_color(ds, i, "backgroundColor");
                vc.set_fill(&col);
                vc.begin_path();
                vc.round_rect(lx, ly - 7.0, 8.0, 8.0, 2.0);
                vc.fill();
                let name = labels.get(i).map(|s| s.as_str()).unwrap_or("Segment");
                vc.set_fill("#1E293B");
                vc.set_font("9.5px Inter");
                vc.set_text_align("left");
                vc.fill_text(&format!("{name}  ({val:.0})"), lx + 14.0, ly);
            }
        }
        "radar" => {
            let n = labels.len().max(3);
            let r = ((height - top_y - 34.0) * 0.44).min(width * 0.34).max(30.0);
            let cx = width * 0.5;
            let cy = top_y + (height - top_y) * 0.52;
            let mut vmax = 1.0f64;
            for ds in datasets {
                if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                    for x in a {
                        vmax = vmax.max(x.as_f64().unwrap_or(0.0));
                    }
                }
            }
            vmax = nice_max(vmax);
            // Concentric rings + spokes
            vc.set_stroke("#E2E8F0");
            vc.set_line_width(0.8);
            for ring in 1..=4 {
                let rr = r * (ring as f64 / 4.0);
                vc.begin_path();
                for i in 0..n {
                    let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
                    let (px, py) = (cx + rr * a.cos(), cy + rr * a.sin());
                    if i == 0 { vc.move_to(px, py); } else { vc.line_to(px, py); }
                }
                vc.close_path();
                vc.stroke();
            }
            for i in 0..n {
                let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
                vc.begin_path();
                vc.move_to(cx, cy);
                vc.line_to(cx + r * a.cos(), cy + r * a.sin());
                vc.stroke();
                if let Some(lbl) = labels.get(i) {
                    vc.set_fill("#475569");
                    vc.set_font("8.5px Inter");
                    vc.set_text_align("center");
                    vc.fill_text(lbl, cx + (r + 14.0) * a.cos(), cy + (r + 12.0) * a.sin() + 3.0);
                }
            }
            for (di, ds) in datasets.iter().enumerate() {
                let col = ds_color(ds, di, "borderColor");
                let vals: Vec<f64> = ds
                    .get("data")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
                    .unwrap_or_default();
                if vals.is_empty() { continue; }
                vc.set_fill(&col);
                vc.set_alpha(0.20);
                vc.begin_path();
                for i in 0..n {
                    let v = vals.get(i).copied().unwrap_or(0.0).clamp(0.0, vmax);
                    let rr = r * (v / vmax);
                    let a = -PI / 2.0 + (i as f64 / n as f64) * 2.0 * PI;
                    let (px, py) = (cx + rr * a.cos(), cy + rr * a.sin());
                    if i == 0 { vc.move_to(px, py); } else { vc.line_to(px, py); }
                }
                vc.close_path();
                vc.fill();
                vc.set_alpha(1.0);
                vc.set_stroke(&col);
                vc.set_line_width(1.8);
                vc.stroke();
            }
        }
        "scatter" => {
            let (pad_l, pad_r, pad_b) = (42.0, 18.0, 26.0);
            let plot_w = (width - pad_l - pad_r).max(40.0);
            let plot_h = (height - top_y - pad_b).max(40.0);
            let (mut xmax, mut ymax) = (1.0f64, 1.0f64);
            for ds in datasets {
                if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                    for pt in a {
                        xmax = xmax.max(pt.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0));
                        ymax = ymax.max(pt.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0));
                    }
                }
            }
            xmax = nice_max(xmax);
            ymax = nice_max(ymax);
            // Grid
            vc.set_stroke("#E2E8F0");
            vc.set_line_width(0.7);
            for step in 0..=4 {
                let y = top_y + plot_h * (1.0 - step as f64 / 4.0);
                vc.begin_path();
                vc.move_to(pad_l, y);
                vc.line_to(pad_l + plot_w, y);
                vc.stroke();
                vc.set_fill("#64748B");
                vc.set_font("8px Inter");
                vc.set_text_align("right");
                vc.fill_text(&format!("{:.0}", ymax * step as f64 / 4.0), pad_l - 6.0, y + 3.0);
            }
            for (di, ds) in datasets.iter().enumerate() {
                let col = ds_color(ds, di, "backgroundColor");
                vc.set_fill(&col);
                vc.set_alpha(0.85);
                if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                    for pt in a {
                        let xv = pt.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let yv = pt.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let px = pad_l + (xv / xmax).clamp(0.0, 1.0) * plot_w;
                        let py = top_y + (1.0 - (yv / ymax).clamp(0.0, 1.0)) * plot_h;
                        vc.begin_path();
                        vc.arc(px, py, 3.6, 0.0, 2.0 * PI, false);
                        vc.fill();
                    }
                }
                vc.set_alpha(1.0);
            }
        }
        "line" | "area" => {
            let (pad_l, pad_r, pad_b) = (44.0, 18.0, 26.0);
            let plot_w = (width - pad_l - pad_r).max(40.0);
            let plot_h = (height - top_y - pad_b).max(40.0);
            let mut vmax = 1.0f64;
            let mut n_pts = labels.len();
            for ds in datasets {
                if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                    n_pts = n_pts.max(a.len());
                    for x in a {
                        vmax = vmax.max(x.as_f64().unwrap_or(0.0));
                    }
                }
            }
            let n_pts = n_pts.max(2);
            vmax = nice_max(vmax);
            // Horizontal grid + Y ticks
            vc.set_stroke("#E2E8F0");
            vc.set_line_width(0.7);
            for step in 0..=4 {
                let y = top_y + plot_h * (1.0 - step as f64 / 4.0);
                vc.begin_path();
                vc.move_to(pad_l, y);
                vc.line_to(pad_l + plot_w, y);
                vc.stroke();
                vc.set_fill("#64748B");
                vc.set_font("8px Inter");
                vc.set_text_align("right");
                vc.fill_text(&format!("{:.0}", vmax * step as f64 / 4.0), pad_l - 6.0, y + 3.0);
            }
            // X labels
            for (i, lbl) in labels.iter().enumerate() {
                let x = pad_l + (i as f64 / (n_pts - 1) as f64) * plot_w;
                vc.set_fill("#64748B");
                vc.set_font("8.5px Inter");
                vc.set_text_align("center");
                vc.fill_text(lbl, x, top_y + plot_h + 15.0);
            }
            let default_tension = cfg
                .get("options")
                .and_then(|o| o.get("elements"))
                .and_then(|e| e.get("line"))
                .and_then(|l| l.get("tension"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.35);
            for (di, ds) in datasets.iter().enumerate() {
                let col = ds_color(ds, di, "borderColor");
                let fill_area = chart_type == "area"
                    || ds.get("fill").and_then(|v| v.as_bool()).unwrap_or(false);
                let tension = ds
                    .get("tension")
                    .or_else(|| ds.get("lineTension"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(default_tension)
                    .clamp(0.0, 1.0);
                let line_w = ds
                    .get("borderWidth")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(2.2)
                    .clamp(0.8, 6.0);
                let pt_r = ds
                    .get("pointRadius")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(3.2)
                    .clamp(0.0, 8.0);
                let pts: Vec<(f64, f64)> = ds
                    .get("data")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .enumerate()
                            .map(|(i, x)| {
                                let v = x.as_f64().unwrap_or(0.0).clamp(0.0, vmax);
                                (
                                    pad_l + (i as f64 / (n_pts - 1) as f64) * plot_w,
                                    top_y + (1.0 - v / vmax) * plot_h,
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if pts.len() < 2 {
                    continue;
                }
                if fill_area {
                    vc.set_fill(&col);
                    vc.set_alpha(0.14);
                    vc.begin_path();
                    vc.move_to(pts[0].0, top_y + plot_h);
                    vc.line_to(pts[0].0, pts[0].1);
                    emit_smooth_curve_segments(&mut vc, &pts, tension, top_y, top_y + plot_h);
                    vc.line_to(pts[pts.len() - 1].0, top_y + plot_h);
                    vc.close_path();
                    vc.fill();
                    vc.set_alpha(1.0);
                }
                vc.set_stroke(&col);
                vc.set_line_width(line_w);
                vc.begin_path();
                vc.move_to(pts[0].0, pts[0].1);
                emit_smooth_curve_segments(&mut vc, &pts, tension, top_y, top_y + plot_h);
                vc.stroke();
                if pt_r > 0.1 {
                    for &(px, py) in &pts {
                        vc.set_fill("#FFFFFF");
                        vc.set_stroke(&col);
                        vc.set_line_width(1.6);
                        vc.begin_path();
                        vc.arc(px, py, pt_r, 0.0, 2.0 * PI, false);
                        vc.fill();
                        vc.stroke();
                    }
                }
            }
        }
        _ => {
            // Vertical or horizontal bar chart, grouped or stacked
            let stacked = chart_is_stacked(&cfg);
            let horizontal = chart_is_horizontal(&cfg, &chart_type);
            let mut n_cats = labels.len();
            for ds in datasets {
                if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                    n_cats = n_cats.max(a.len());
                }
            }
            let n_cats = n_cats.max(1);
            let n_ds = datasets.len().max(1);
            let mut vmax = 1.0f64;
            if stacked {
                for ci in 0..n_cats {
                    let mut sum = 0.0f64;
                    for ds in datasets {
                        let v = ds
                            .get("data")
                            .and_then(|x| x.as_array())
                            .and_then(|a| a.get(ci))
                            .and_then(|x| x.as_f64())
                            .unwrap_or(0.0)
                            .max(0.0);
                        sum += v;
                    }
                    vmax = vmax.max(sum);
                }
            } else {
                for ds in datasets {
                    if let Some(a) = ds.get("data").and_then(|v| v.as_array()) {
                        for x in a {
                            vmax = vmax.max(x.as_f64().unwrap_or(0.0));
                        }
                    }
                }
            }
            vmax = nice_max(vmax);

            if horizontal {
                let max_lbl_chars = labels.iter().map(|s| s.chars().count()).max().unwrap_or(4);
                let pad_l = ((max_lbl_chars as f64) * 5.2 + 18.0).clamp(52.0, 110.0);
                let (pad_r, pad_b) = (20.0, 26.0);
                let plot_w = (width - pad_l - pad_r).max(40.0);
                let plot_h = (height - top_y - pad_b).max(40.0);

                // Vertical grid + X ticks
                vc.set_stroke("#E2E8F0");
                vc.set_line_width(0.7);
                for step in 0..=4 {
                    let x = pad_l + plot_w * (step as f64 / 4.0);
                    vc.begin_path();
                    vc.move_to(x, top_y);
                    vc.line_to(x, top_y + plot_h);
                    vc.stroke();
                    vc.set_fill("#64748B");
                    vc.set_font("8px Inter");
                    vc.set_text_align("center");
                    vc.fill_text(&format!("{:.0}", vmax * step as f64 / 4.0), x, top_y + plot_h + 14.0);
                }
                let row_h = plot_h / n_cats as f64;
                let inner_h = row_h * 0.70;
                for ci in 0..n_cats {
                    let ry = top_y + ci as f64 * row_h + (row_h - inner_h) * 0.5;
                    if let Some(lbl) = labels.get(ci) {
                        vc.set_fill("#475569");
                        vc.set_font("8.5px Inter");
                        vc.set_text_align("right");
                        vc.fill_text(lbl, pad_l - 8.0, top_y + (ci as f64 + 0.5) * row_h + 3.0);
                    }
                    if stacked {
                        let mut cum_x = pad_l;
                        for (di, ds) in datasets.iter().enumerate() {
                            let v = ds
                                .get("data")
                                .and_then(|x| x.as_array())
                                .and_then(|a| a.get(ci))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0)
                                .max(0.0);
                            let bw = ((v / vmax) * plot_w).min((pad_l + plot_w - cum_x).max(0.0));
                            if bw <= 0.2 {
                                continue;
                            }
                            let col = if n_ds == 1 {
                                ds_color(ds, ci, "backgroundColor")
                            } else {
                                ds_color(ds, di, "backgroundColor")
                            };
                            vc.set_fill(&col);
                            vc.begin_path();
                            vc.round_rect(cum_x, ry, bw, inner_h.max(4.0), if di + 1 == n_ds { 3.0 } else { 1.0 });
                            vc.fill();
                            cum_x += bw;
                        }
                    } else {
                        let bar_h = (inner_h / n_ds as f64 - 2.0).max(4.0);
                        for (di, ds) in datasets.iter().enumerate() {
                            let v = ds
                                .get("data")
                                .and_then(|x| x.as_array())
                                .and_then(|a| a.get(ci))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0)
                                .clamp(0.0, vmax);
                            let bw = (v / vmax) * plot_w;
                            let by = ry + di as f64 * (bar_h + 2.0);
                            let col = if n_ds == 1 {
                                ds_color(ds, ci, "backgroundColor")
                            } else {
                                ds_color(ds, di, "backgroundColor")
                            };
                            vc.set_fill(&col);
                            vc.begin_path();
                            vc.round_rect(pad_l, by, bw.max(1.0), bar_h, 3.0);
                            vc.fill();
                        }
                    }
                }
            } else {
                let (pad_l, pad_r, pad_b) = (44.0, 18.0, 26.0);
                let plot_w = (width - pad_l - pad_r).max(40.0);
                let plot_h = (height - top_y - pad_b).max(40.0);
                // Grid + Y ticks
                vc.set_stroke("#E2E8F0");
                vc.set_line_width(0.7);
                for step in 0..=4 {
                    let y = top_y + plot_h * (1.0 - step as f64 / 4.0);
                    vc.begin_path();
                    vc.move_to(pad_l, y);
                    vc.line_to(pad_l + plot_w, y);
                    vc.stroke();
                    vc.set_fill("#64748B");
                    vc.set_font("8px Inter");
                    vc.set_text_align("right");
                    vc.fill_text(&format!("{:.0}", vmax * step as f64 / 4.0), pad_l - 6.0, y + 3.0);
                }
                let group_w = plot_w / n_cats as f64;
                let inner_w = group_w * if stacked { 0.58 } else { 0.72 };
                let bar_w = (inner_w / n_ds as f64 - 2.0).max(4.0);
                for ci in 0..n_cats {
                    let gx = pad_l + ci as f64 * group_w + (group_w - inner_w) * 0.5;
                    if let Some(lbl) = labels.get(ci) {
                        vc.set_fill("#64748B");
                        vc.set_font("8.5px Inter");
                        vc.set_text_align("center");
                        vc.fill_text(lbl, pad_l + (ci as f64 + 0.5) * group_w, top_y + plot_h + 15.0);
                    }
                    if stacked {
                        let mut cum_y = top_y + plot_h;
                        for (di, ds) in datasets.iter().enumerate() {
                            let v = ds
                                .get("data")
                                .and_then(|x| x.as_array())
                                .and_then(|a| a.get(ci))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0)
                                .max(0.0);
                            let bh = ((v / vmax) * plot_h).min((cum_y - top_y).max(0.0));
                            if bh <= 0.2 {
                                continue;
                            }
                            let by = cum_y - bh;
                            let col = if n_ds == 1 {
                                ds_color(ds, ci, "backgroundColor")
                            } else {
                                ds_color(ds, di, "backgroundColor")
                            };
                            vc.set_fill(&col);
                            vc.begin_path();
                            vc.round_rect(gx, by, inner_w.max(6.0), bh, if di + 1 == n_ds { 3.0 } else { 1.0 });
                            vc.fill();
                            cum_y = by;
                        }
                    } else {
                        for (di, ds) in datasets.iter().enumerate() {
                            let v = ds
                                .get("data")
                                .and_then(|x| x.as_array())
                                .and_then(|a| a.get(ci))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0)
                                .clamp(0.0, vmax);
                            let bh = (v / vmax) * plot_h;
                            let bx = gx + di as f64 * (bar_w + 2.0);
                            let by = top_y + plot_h - bh;
                            let col = if n_ds == 1 {
                                ds_color(ds, ci, "backgroundColor")
                            } else {
                                ds_color(ds, di, "backgroundColor")
                            };
                            vc.set_fill(&col);
                            vc.begin_path();
                            vc.round_rect(bx, by, bar_w, bh.max(1.0), 3.0);
                            vc.fill();
                        }
                    }
                }
            }
        }
    }

    Some(vc.into_vector_svg())
}

// ═════════════════════════════════════════════════════════════════════════════
// 5. Pure-Rust 3D Shaded Mesh & Surface Vector Renderer (`:::3d` / WebGL-Lite)
// ═════════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy)]
struct Vec3(f64, f64, f64);

impl Vec3 {
    fn add(self, o: Self) -> Self {
        Vec3(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    fn sub(self, o: Self) -> Self {
        Vec3(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
    fn scale(self, s: f64) -> Self {
        Vec3(self.0 * s, self.1 * s, self.2 * s)
    }
    fn cross(self, o: Self) -> Self {
        Vec3(
            self.1 * o.2 - self.2 * o.1,
            self.2 * o.0 - self.0 * o.2,
            self.0 * o.1 - self.1 * o.0,
        )
    }
    fn dot(self, o: Self) -> f64 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn norm(self) -> Self {
        let l = (self.0 * self.0 + self.1 * self.1 + self.2 * self.2)
            .sqrt()
            .max(1e-9);
        Vec3(self.0 / l, self.1 / l, self.2 / l)
    }
}

fn rotate_3d(p: Vec3, yaw: f64, pitch: f64) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let x1 = p.0 * cy - p.2 * sy;
    let z1 = p.0 * sy + p.2 * cy;
    let (sp, cp) = pitch.sin_cos();
    let y2 = p.1 * cp - z1 * sp;
    let z2 = p.1 * sp + z1 * cp;
    Vec3(x1, y2, z2)
}

fn sample_palette_stops(stops: &[(f64, (f64, f64, f64))], t: f64) -> (f64, f64, f64) {
    let t = t.clamp(0.0, 1.0);
    if t <= stops[0].0 {
        return stops[0].1;
    }
    let last = stops.len() - 1;
    if t >= stops[last].0 {
        return stops[last].1;
    }
    for i in 0..last {
        let (t0, c0) = stops[i];
        let (t1, c1) = stops[i + 1];
        if t >= t0 && t <= t1 {
            let u = ((t - t0) / (t1 - t0).max(1e-9)).clamp(0.0, 1.0);
            return (
                c0.0 + (c1.0 - c0.0) * u,
                c0.1 + (c1.1 - c0.1) * u,
                c0.2 + (c1.2 - c0.2) * u,
            );
        }
    }
    stops[last].1
}

fn eval_palette_3d(palette: &str, t: f64) -> (f64, f64, f64) {
    match palette {
        "emerald" => sample_palette_stops(
            &[
                (0.00, (0.024, 0.290, 0.235)),
                (0.35, (0.045, 0.540, 0.495)),
                (0.70, (0.063, 0.725, 0.506)),
                (1.00, (0.655, 0.953, 0.816)),
            ],
            t,
        ),
        "inferno" => sample_palette_stops(
            &[
                (0.00, (0.085, 0.045, 0.220)),
                (0.33, (0.580, 0.145, 0.405)),
                (0.68, (0.915, 0.440, 0.120)),
                (1.00, (0.988, 0.955, 0.580)),
            ],
            t,
        ),
        "plasma" => sample_palette_stops(
            &[
                (0.00, (0.055, 0.035, 0.530)),
                (0.35, (0.510, 0.025, 0.655)),
                (0.70, (0.885, 0.365, 0.385)),
                (1.00, (0.955, 0.965, 0.165)),
            ],
            t,
        ),
        "viridis" => sample_palette_stops(
            &[
                (0.00, (0.267, 0.004, 0.329)),
                (0.35, (0.192, 0.408, 0.557)),
                (0.70, (0.208, 0.718, 0.475)),
                (1.00, (0.992, 0.906, 0.145)),
            ],
            t,
        ),
        "hypsometric" => sample_palette_stops(
            &[
                (0.00, (0.095, 0.285, 0.565)),
                (0.18, (0.145, 0.525, 0.585)),
                (0.36, (0.180, 0.580, 0.345)),
                (0.58, (0.685, 0.615, 0.305)),
                (0.78, (0.545, 0.435, 0.365)),
                (1.00, (0.945, 0.965, 0.988)),
            ],
            t,
        ),
        // "cobalt" (default): Deep Indigo -> Electric Cobalt -> Sky -> Luminous Mint
        _ => sample_palette_stops(
            &[
                (0.00, (0.118, 0.227, 0.541)),
                (0.35, (0.145, 0.388, 0.922)),
                (0.68, (0.055, 0.647, 0.914)),
                (1.00, (0.431, 0.906, 0.780)),
            ],
            t,
        ),
    }
}

/// Blinn-Phong diffuse + specular shading with exponent 24: `pow(max(N·H, 0), 24)`.
fn shade_phong_3d(
    base: (f64, f64, f64),
    normal: Vec3,
    light: Vec3,
    view: Vec3,
    two_sided: bool,
    spec_strength: f64,
) -> (f64, f64, f64) {
    let n = if two_sided && normal.dot(view) < 0.0 {
        normal.scale(-1.0)
    } else {
        normal
    };
    let ndotl = n.dot(light).max(0.0);
    let back_fill = (-n.dot(light)).max(0.0) * 0.12;
    let half_vec = light.add(view).norm();
    let spec = n.dot(half_vec).max(0.0).powf(24.0) * spec_strength;
    let diffuse = 0.24 + 0.72 * ndotl + back_fill;
    (
        (base.0 * diffuse + spec).clamp(0.0, 1.0),
        (base.1 * diffuse + spec).clamp(0.0, 1.0),
        (base.2 * diffuse + spec).clamp(0.0, 1.0),
    )
}

/// Deterministic 5-octave procedural elevation function for topographic terrain.
fn terrain_elevation(u: f64, v: f64) -> f64 {
    let mut h = 0.0;
    let mut amp = 0.46;
    let mut freq = 1.65;
    let mut x = u;
    let mut y = v;
    for oct in 0..5 {
        let phase = oct as f64 * 1.13;
        let n = (x * freq + phase).sin() * (y * freq - phase * 0.7).cos()
            + 0.45 * ((x * 0.72 - y * 0.69) * freq * 1.35 + phase).sin();
        h += amp * (0.52 * n);
        // Rotate domain slightly between octaves to eliminate axis-aligned grid artifacts
        let nx = x * 0.80 - y * 0.60;
        let ny = x * 0.60 + y * 0.80;
        x = nx;
        y = ny;
        amp *= 0.52;
        freq *= 1.92;
    }
    // Add primary alpine summit + secondary shoulder ridge + glacial basin
    let d1 = ((u - 0.18).powi(2) + (v + 0.12).powi(2)).sqrt();
    let d2 = ((u + 0.48).powi(2) + (v - 0.36).powi(2)).sqrt();
    let d3 = ((u + 0.35).powi(2) + (v + 0.42).powi(2)).sqrt();
    h += 0.72 * (-d1 * d1 * 3.2).exp() + 0.46 * (-d2 * d2 * 4.0).exp() - 0.34 * (-d3 * d3 * 4.5).exp();
    h.clamp(-0.48, 1.12)
}

enum Prim3D {
    Poly {
        pts: Vec<(f64, f64)>,
        depth: f64,
        rgb: (f64, f64, f64),
        wire_alpha: f64,
        wire_width: f64,
    },
    Line {
        a: (f64, f64),
        b: (f64, f64),
        depth: f64,
        rgb: (f64, f64, f64),
        alpha: f64,
        width: f64,
    },
    SphereDot {
        x: f64,
        y: f64,
        r: f64,
        depth: f64,
        rgb: (f64, f64, f64),
        spec: f64,
    },
}

impl Prim3D {
    fn depth(&self) -> f64 {
        match self {
            Prim3D::Poly { depth, .. }
            | Prim3D::Line { depth, .. }
            | Prim3D::SphereDot { depth, .. } => *depth,
        }
    }
}

/// Pure-Rust zero-GPU 3D Perspective Phong-Shaded Scene Vector Renderer.
/// Supports `surface`, `torus`, `icosahedron`, `helix`, `terrain`, and `sphere` scenes with
/// Blinn-Phong specular highlights, selectable color palettes, 3D bounding grid, and colorbar legend.
pub fn compile_3d_scene(width: f64, height: f64, spec: &str, frame_ms: f64) -> VectorSvg {
    let mut scene = "surface".to_string();
    let mut title = String::new();
    let mut yaw_deg = 38.0f64;
    let mut pitch_deg = 28.0f64;
    let mut grid_n = 16usize;
    let mut grid_set = false;
    let mut wireframe = true;
    let mut dark_bg = true;
    let mut palette_opt: Option<String> = None;
    let mut show_colorbar = true;
    let mut show_bounds = true;

    for line in spec.lines() {
        let t = line.trim();
        if let Some((k, v)) = t.split_once(':') {
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "scene" | "type" | "mode" => scene = v.to_ascii_lowercase(),
                "title" => title = v.to_string(),
                "yaw" | "rotate" => yaw_deg = v.parse().unwrap_or(yaw_deg),
                "pitch" | "tilt" => pitch_deg = v.parse().unwrap_or(pitch_deg),
                "grid" | "resolution" => {
                    grid_n = v.parse::<usize>().unwrap_or(16).clamp(6, 28);
                    grid_set = true;
                }
                "wireframe" => wireframe = !v.eq_ignore_ascii_case("false"),
                "bg" | "background" => dark_bg = !v.eq_ignore_ascii_case("light"),
                "palette" | "colormap" | "color" => palette_opt = Some(v.to_ascii_lowercase()),
                "colorbar" | "legend" => show_colorbar = !v.eq_ignore_ascii_case("false"),
                "axes" | "bounds" => show_bounds = !v.eq_ignore_ascii_case("false"),
                _ => {}
            }
        }
    }

    let palette = palette_opt.unwrap_or_else(|| {
        if scene == "terrain" {
            "hypsometric".to_string()
        } else {
            "cobalt".to_string()
        }
    });

    // Deterministic rotation animation via `--frame <ms>`
    let yaw = (yaw_deg + frame_ms * 0.045).to_radians();
    let pitch = pitch_deg.to_radians();

    let mut vc = VectorCanvas::new(width, height);
    vc.set_fill(if dark_bg { "#0B0E14" } else { "#F8FAFC" });
    vc.set_stroke(if dark_bg { "#1E293B" } else { "#E2E8F0" });
    vc.set_line_width(1.0);
    vc.begin_path();
    vc.round_rect(1.0, 1.0, width - 2.0, height - 2.0, 8.0);
    vc.fill();
    vc.stroke();

    if !title.is_empty() {
        vc.set_fill(if dark_bg { "#F1F5F9" } else { "#0F172A" });
        vc.set_font("bold 10.5px Inter");
        vc.set_text_align("left");
        vc.fill_text(&title, 14.0, 19.0);
    }

    let cx = if show_colorbar && width > 180.0 {
        (width - 36.0) * 0.5
    } else {
        width * 0.5
    };
    let cy = height * 0.56;
    let scale = width.min(height) * 0.48;
    let cam_dist = 4.6;
    let light = Vec3(-0.45, 0.80, -0.55).norm();
    let view = Vec3(0.0, 0.0, -1.0);

    let project = |p: Vec3| -> (f64, f64, f64) {
        let r = rotate_3d(p, yaw, pitch);
        let z = r.2 + cam_dist;
        let f = cam_dist / z.max(0.4);
        (cx + r.0 * f * scale * 0.55, cy - r.1 * f * scale * 0.55, z)
    };

    // Subtle 3D bounding floor grid & axis frame behind the geometry
    if show_bounds {
        let floor_y = match scene.as_str() {
            "surface" | "terrain" => -0.52,
            _ => -1.02,
        };
        let half = 1.24;
        let grid_col = if dark_bg {
            Rgba::new(0.24, 0.32, 0.46, 0.34)
        } else {
            Rgba::new(0.60, 0.68, 0.78, 0.50)
        };
        vc.st.stroke = grid_col;
        vc.st.stroke_grad = None;
        vc.set_line_width(0.55);
        for i in 0..=4 {
            let t = -half + (i as f64 / 4.0) * (2.0 * half);
            let a = project(Vec3(t, floor_y, -half));
            let b = project(Vec3(t, floor_y, half));
            vc.begin_path();
            vc.move_to(a.0, a.1);
            vc.line_to(b.0, b.1);
            vc.stroke();

            let c = project(Vec3(-half, floor_y, t));
            let d = project(Vec3(half, floor_y, t));
            vc.begin_path();
            vc.move_to(c.0, c.1);
            vc.line_to(d.0, d.1);
            vc.stroke();
        }
        // Subtle axis ticks at back corner (kept strictly inside card viewport)
        let origin = project(Vec3(-half, floor_y, -half));
        let ax_x = project(Vec3(half, floor_y, -half));
        let ax_y = project(Vec3(-half, floor_y + 1.05, -half));
        let ax_z = project(Vec3(-half, floor_y, half));
        vc.st.stroke = if dark_bg {
            Rgba::new(0.38, 0.48, 0.64, 0.52)
        } else {
            Rgba::new(0.45, 0.55, 0.68, 0.65)
        };
        vc.set_line_width(0.75);
        for end in [ax_x, ax_y, ax_z] {
            vc.begin_path();
            vc.move_to(origin.0, origin.1);
            vc.line_to(end.0, end.1);
            vc.stroke();
        }
        vc.set_fill(if dark_bg { "#64748B" } else { "#475569" });
        vc.set_font("7px Inter");
        vc.set_text_align("center");
        let clamp_lbl = |x: f64, y: f64| -> (f64, f64) {
            (x.clamp(16.0, (width - 74.0).max(20.0)), y.clamp(30.0, (height - 18.0).max(34.0)))
        };
        let lx = clamp_lbl(ax_x.0, ax_x.1 + 8.0);
        let ly = clamp_lbl(ax_y.0 - 6.0, ax_y.1 - 3.0);
        let lz = clamp_lbl(ax_z.0, ax_z.1 + 8.0);
        vc.fill_text("X", lx.0, lx.1);
        vc.fill_text("Y", ly.0, ly.1);
        vc.fill_text("Z", lz.0, lz.1);
    }

    let mut prims: Vec<Prim3D> = Vec::new();
    let mut face_count = 0usize;

    match scene.as_str() {
        "torus" => {
            let (nu, nv) = (26usize, 16usize);
            let (r_maj, r_min) = (0.95, 0.36);
            let pt = |iu: usize, iv: usize| -> Vec3 {
                let u = (iu as f64 / nu as f64) * 2.0 * PI;
                let v = (iv as f64 / nv as f64) * 2.0 * PI;
                Vec3(
                    (r_maj + r_min * v.cos()) * u.cos(),
                    r_min * v.sin(),
                    (r_maj + r_min * v.cos()) * u.sin(),
                )
            };
            let out_n = |iu: usize, iv: usize| -> Vec3 {
                let u = ((iu as f64 + 0.5) / nu as f64) * 2.0 * PI;
                let v = ((iv as f64 + 0.5) / nv as f64) * 2.0 * PI;
                Vec3(v.cos() * u.cos(), v.sin(), v.cos() * u.sin()).norm()
            };
            for iu in 0..nu {
                for iv in 0..nv {
                    let q = [pt(iu, iv), pt(iu + 1, iv), pt(iu + 1, iv + 1), pt(iu, iv + 1)];
                    let rn = rotate_3d(out_n(iu, iv), yaw, pitch).norm();
                    if rn.dot(view) < -0.15 {
                        continue;
                    }
                    let avg_y = (q[0].1 + q[1].1 + q[2].1 + q[3].1) * 0.25;
                    let base = eval_palette_3d(&palette, (avg_y + r_min) / (2.0 * r_min));
                    let rgb = shade_phong_3d(base, rn, light, view, false, 0.58);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.42,
                        wire_width: 0.40,
                    });
                }
            }
        }
        "icosahedron" => {
            let phi = (1.0 + 5.0f64.sqrt()) / 2.0;
            let raw_v = [
                (-1.0, phi, 0.0), (1.0, phi, 0.0), (-1.0, -phi, 0.0), (1.0, -phi, 0.0),
                (0.0, -1.0, phi), (0.0, 1.0, phi), (0.0, -1.0, -phi), (0.0, 1.0, -phi),
                (phi, 0.0, -1.0), (phi, 0.0, 1.0), (-phi, 0.0, -1.0), (-phi, 0.0, 1.0),
            ];
            let verts: Vec<Vec3> = raw_v
                .iter()
                .map(|&(x, y, z)| Vec3(x, y, z).norm().scale(1.06))
                .collect();
            let tris = [
                (0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11),
                (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
                (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
                (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1),
            ];
            for &(a, b, c) in &tris {
                let q = [verts[a], verts[b], verts[c]];
                let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                let center = rq[0].add(rq[1]).add(rq[2]).scale(1.0 / 3.0);
                let mut n = rq[1].sub(rq[0]).cross(rq[2].sub(rq[0])).norm();
                if n.dot(center) < 0.0 {
                    n = n.scale(-1.0);
                }
                let avg_y = (q[0].1 + q[1].1 + q[2].1) / 3.0;
                let base = eval_palette_3d(&palette, (avg_y + 1.06) / 2.12);
                let rgb = shade_phong_3d(base, n, light, view, false, 0.65);
                let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                let depth = (proj[0].2 + proj[1].2 + proj[2].2) / 3.0;
                face_count += 1;
                prims.push(Prim3D::Poly {
                    pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                    depth,
                    rgb,
                    wire_alpha: 0.60,
                    wire_width: 0.55,
                });
            }
        }
        "sphere" | "globe" => {
            // Phong specular-highlighted 3D globe / geodesic sphere with lat/lon graticule lines
            let n_lat = 14usize;
            let n_lon = 26usize;
            let rad = 1.06;
            let sp = |ilat: usize, ilon: usize, r: f64| -> Vec3 {
                let phi = -PI * 0.5 + (ilat as f64 / n_lat as f64) * PI;
                let theta = (ilon as f64 / n_lon as f64) * 2.0 * PI;
                Vec3(
                    r * phi.cos() * theta.cos(),
                    r * phi.sin(),
                    r * phi.cos() * theta.sin(),
                )
            };
            for ilat in 0..n_lat {
                for ilon in 0..n_lon {
                    let q = [
                        sp(ilat, ilon, rad),
                        sp(ilat, ilon + 1, rad),
                        sp(ilat + 1, ilon + 1, rad),
                        sp(ilat + 1, ilon, rad),
                    ];
                    let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                    let r_center = rq[0].add(rq[1]).add(rq[2]).add(rq[3]).scale(0.25);
                    let n = r_center.norm();
                    if n.dot(view) < -0.08 {
                        continue;
                    }
                    let lat_t = ((ilat as f64 + 0.5) / n_lat as f64).clamp(0.0, 1.0);
                    let base = eval_palette_3d(&palette, lat_t);
                    let rgb = shade_phong_3d(base, n, light, view, false, 0.78);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.22,
                        wire_width: 0.30,
                    });
                }
            }
            // Latitude & longitude graticule lines slightly outside sphere radius on front hemisphere
            let grat_r = rad + 0.012;
            let grat_rgb = if dark_bg {
                (0.85, 0.93, 1.0)
            } else {
                (0.08, 0.16, 0.30)
            };
            let eq_rgb = if dark_bg {
                (0.99, 0.85, 0.35)
            } else {
                (0.85, 0.35, 0.08)
            };
            // Parallels at -60, -30, 0 (equator), 30, 60 deg
            let segs = 48usize;
            for lat_deg in [-60i32, -30, 0, 30, 60] {
                let phi = (lat_deg as f64).to_radians();
                let is_eq = lat_deg == 0;
                for s in 0..segs {
                    let t0 = (s as f64 / segs as f64) * 2.0 * PI;
                    let t1 = ((s + 1) as f64 / segs as f64) * 2.0 * PI;
                    let p0 = Vec3(grat_r * phi.cos() * t0.cos(), grat_r * phi.sin(), grat_r * phi.cos() * t0.sin());
                    let p1 = Vec3(grat_r * phi.cos() * t1.cos(), grat_r * phi.sin(), grat_r * phi.cos() * t1.sin());
                    let r_mid = rotate_3d(p0.add(p1).scale(0.5), yaw, pitch).norm();
                    if r_mid.dot(view) < 0.02 {
                        continue;
                    }
                    let a = project(p0);
                    let b = project(p1);
                    prims.push(Prim3D::Line {
                        a: (a.0, a.1),
                        b: (b.0, b.1),
                        depth: (a.2 + b.2) * 0.5 - 0.03,
                        rgb: if is_eq { eq_rgb } else { grat_rgb },
                        alpha: if is_eq { 0.88 } else { 0.48 },
                        width: if is_eq { 1.15 } else { 0.60 },
                    });
                }
            }
            // Meridians every 30 deg
            let lat_segs = 28usize;
            for m_idx in 0..12 {
                let theta = (m_idx as f64 * 30.0).to_radians();
                let is_prime = m_idx == 0;
                for s in 0..lat_segs {
                    let phi0 = -PI * 0.5 + (s as f64 / lat_segs as f64) * PI;
                    let phi1 = -PI * 0.5 + ((s + 1) as f64 / lat_segs as f64) * PI;
                    let p0 = Vec3(grat_r * phi0.cos() * theta.cos(), grat_r * phi0.sin(), grat_r * phi0.cos() * theta.sin());
                    let p1 = Vec3(grat_r * phi1.cos() * theta.cos(), grat_r * phi1.sin(), grat_r * phi1.cos() * theta.sin());
                    let r_mid = rotate_3d(p0.add(p1).scale(0.5), yaw, pitch).norm();
                    if r_mid.dot(view) < 0.02 {
                        continue;
                    }
                    let a = project(p0);
                    let b = project(p1);
                    prims.push(Prim3D::Line {
                        a: (a.0, a.1),
                        b: (b.0, b.1),
                        depth: (a.2 + b.2) * 0.5 - 0.03,
                        rgb: if is_prime { eq_rgb } else { grat_rgb },
                        alpha: if is_prime { 0.82 } else { 0.45 },
                        width: if is_prime { 1.05 } else { 0.55 },
                    });
                }
            }
        }
        "helix" | "dna" => {
            // 3D Double-Helix: two intertwined helical ribbons + base-pair rungs + shaded spheres
            let steps = 44usize;
            let turns = 2.0;
            let rad = 0.56;
            let y_span = 2.24;
            let ribbon_half = 0.072;

            let strand_pt = |t: f64, phase: f64| -> Vec3 {
                let ang = t * turns * 2.0 * PI + phase;
                let y = (t - 0.5) * y_span;
                Vec3(rad * ang.cos(), y, rad * ang.sin())
            };

            // Two intertwined 3D helical ribbons
            for (strand_i, phase) in [0.0f64, PI].iter().enumerate() {
                for i in 0..steps {
                    let t0 = i as f64 / steps as f64;
                    let t1 = (i + 1) as f64 / steps as f64;
                    let p0 = strand_pt(t0, *phase);
                    let p1 = strand_pt(t1, *phase);
                    let off = Vec3(0.0, ribbon_half, 0.0);
                    let q = [p0.sub(off), p1.sub(off), p1.add(off), p0.add(off)];
                    let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                    let normal = rq[1].sub(rq[0]).cross(rq[2].sub(rq[0])).norm();
                    let color_t = if strand_i == 0 {
                        0.15 + 0.38 * ((t0 + t1) * 0.5)
                    } else {
                        0.58 + 0.38 * ((t0 + t1) * 0.5)
                    };
                    let base = eval_palette_3d(&palette, color_t);
                    let rgb = shade_phong_3d(base, normal, light, view, true, 0.65);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.35,
                        wire_width: 0.35,
                    });
                }
            }

            // Base-pair rungs + shaded phosphate-backbone spheres
            let n_rungs = 14usize;
            for r_idx in 0..n_rungs {
                let t = (r_idx as f64 + 0.5) / n_rungs as f64;
                let pa = strand_pt(t, 0.0);
                let pb = strand_pt(t, PI);
                let mid = pa.add(pb).scale(0.5);
                let rung_half = Vec3(0.0, 0.036, 0.0);

                // Two complementary base halves per rung
                let base_pair = if r_idx % 2 == 0 {
                    (eval_palette_3d(&palette, 0.25), eval_palette_3d(&palette, 0.88))
                } else {
                    (eval_palette_3d(&palette, 0.72), eval_palette_3d(&palette, 0.12))
                };
                for (seg_a, seg_b, col) in [(pa, mid, base_pair.0), (mid, pb, base_pair.1)] {
                    let q = [
                        seg_a.sub(rung_half),
                        seg_b.sub(rung_half),
                        seg_b.add(rung_half),
                        seg_a.add(rung_half),
                    ];
                    let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                    let normal = rq[1].sub(rq[0]).cross(rq[2].sub(rq[0])).norm();
                    let rgb = shade_phong_3d(col, normal, light, view, true, 0.45);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.30,
                        wire_width: 0.30,
                    });
                }

                // Shaded phosphate spheres on both strands
                for (node_p, col_t) in [(pa, 0.18 + 0.32 * t), (pb, 0.62 + 0.32 * t)] {
                    let (px, py, pz) = project(node_p);
                    let persp = cam_dist / pz.max(0.4);
                    let r_px = (0.072 * persp * scale * 0.55).clamp(2.4, 8.5);
                    let base = eval_palette_3d(&palette, col_t);
                    let rn = rotate_3d(node_p, yaw, pitch).norm();
                    let rgb = shade_phong_3d(base, rn, light, view, true, 0.35);
                    prims.push(Prim3D::SphereDot {
                        x: px,
                        y: py,
                        r: r_px,
                        depth: pz - 0.04,
                        rgb,
                        spec: 0.85,
                    });
                }
            }
        }
        "terrain" | "topo" => {
            // Multi-octave procedural 3D topographic elevation landscape + hypsometric shading + contour wireframe
            let n = if grid_set { grid_n } else { 20usize };
            let mut grid: Vec<Vec<Vec3>> = vec![vec![Vec3(0.0, 0.0, 0.0); n + 1]; n + 1];
            let mut h_min = f64::INFINITY;
            let mut h_max = f64::NEG_INFINITY;
            for ix in 0..=n {
                for iz in 0..=n {
                    let u = (ix as f64 / n as f64) * 2.0 - 1.0;
                    let v = (iz as f64 / n as f64) * 2.0 - 1.0;
                    let h = terrain_elevation(u, v);
                    h_min = h_min.min(h);
                    h_max = h_max.max(h);
                    grid[ix][iz] = Vec3(u * 1.45, h, v * 1.45);
                }
            }
            let h_span = (h_max - h_min).max(1e-6);
            for ix in 0..n {
                for iz in 0..n {
                    let q = [
                        grid[ix][iz],
                        grid[ix + 1][iz],
                        grid[ix + 1][iz + 1],
                        grid[ix][iz + 1],
                    ];
                    let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                    let normal = rq[1].sub(rq[0]).cross(rq[2].sub(rq[0])).norm();
                    let avg_h = (q[0].1 + q[1].1 + q[2].1 + q[3].1) * 0.25;
                    let alt_t = ((avg_h - h_min) / h_span).clamp(0.0, 1.0);
                    let base = eval_palette_3d(&palette, alt_t);
                    // Water basins and snow peaks gleam more than matte forest slopes
                    let spec_k = if alt_t < 0.16 || alt_t > 0.82 { 0.55 } else { 0.22 };
                    let rgb = shade_phong_3d(base, normal, light, view, true, spec_k);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.28,
                        wire_width: 0.32,
                    });

                    // Marching Squares iso-elevation contour lines draped across cell
                    let levels = 7usize;
                    let contour_rgb = if dark_bg {
                        (0.95, 0.98, 1.0)
                    } else {
                        (0.10, 0.15, 0.24)
                    };
                    for lv in 1..levels {
                        let iso = h_min + (lv as f64 / levels as f64) * h_span;
                        let edges = [(q[0], q[1]), (q[1], q[2]), (q[2], q[3]), (q[3], q[0])];
                        let mut hits = Vec::with_capacity(4);
                        for (ea, eb) in edges {
                            let da = ea.1 - iso;
                            let db = eb.1 - iso;
                            if (da <= 0.0 && db > 0.0) || (db <= 0.0 && da > 0.0) {
                                let frac = (-da / (db - da)).clamp(0.0, 1.0);
                                let pt = Vec3(
                                    ea.0 + (eb.0 - ea.0) * frac,
                                    iso + 0.015,
                                    ea.2 + (eb.2 - ea.2) * frac,
                                );
                                hits.push(pt);
                            }
                        }
                        if hits.len() >= 2 {
                            let pa = project(hits[0]);
                            let pb = project(hits[1]);
                            prims.push(Prim3D::Line {
                                a: (pa.0, pa.1),
                                b: (pb.0, pb.1),
                                depth: (pa.2 + pb.2) * 0.5 - 0.025,
                                rgb: contour_rgb,
                                alpha: 0.58,
                                width: 0.65,
                            });
                        }
                    }
                }
            }
        }
        _ => {
            // 3D Mathematical / Volatility / Loss Landscape Surface z = f(x, y)
            let n = grid_n;
            let eval_h = |ix: usize, iz: usize| -> Vec3 {
                let u = (ix as f64 / n as f64) * 2.0 - 1.0;
                let v = (iz as f64 / n as f64) * 2.0 - 1.0;
                let r = (u * u + v * v).sqrt() * 4.4;
                let h = if r < 1e-4 { 1.0 } else { r.sin() / r } * 0.85
                    + 0.22 * (u * 3.0).cos() * (v * 3.0).sin();
                Vec3(u * 1.45, h, v * 1.45)
            };
            for ix in 0..n {
                for iz in 0..n {
                    let q = [
                        eval_h(ix, iz),
                        eval_h(ix + 1, iz),
                        eval_h(ix + 1, iz + 1),
                        eval_h(ix, iz + 1),
                    ];
                    let rq: Vec<Vec3> = q.iter().map(|&p| rotate_3d(p, yaw, pitch)).collect();
                    let normal = rq[1].sub(rq[0]).cross(rq[2].sub(rq[0])).norm();
                    let avg_h = (q[0].1 + q[1].1 + q[2].1 + q[3].1) * 0.25;
                    let base = eval_palette_3d(&palette, (avg_h + 0.45) / 1.35);
                    let rgb = shade_phong_3d(base, normal, light, view, true, 0.55);
                    let proj: Vec<(f64, f64, f64)> = q.iter().map(|&p| project(p)).collect();
                    let depth = proj.iter().map(|p| p.2).sum::<f64>() / 4.0;
                    face_count += 1;
                    prims.push(Prim3D::Poly {
                        pts: proj.iter().map(|p| (p.0, p.1)).collect(),
                        depth,
                        rgb,
                        wire_alpha: 0.48,
                        wire_width: 0.42,
                    });
                }
            }
        }
    }

    // Painter's algorithm: sort far-to-near (largest z first)
    prims.sort_by(|a, b| {
        b.depth()
            .partial_cmp(&a.depth())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    for prim in &prims {
        match prim {
            Prim3D::Poly {
                pts,
                rgb,
                wire_alpha,
                wire_width,
                ..
            } => {
                if pts.len() < 3 {
                    continue;
                }
                vc.st.fill_grad = None;
                vc.st.fill = Rgba::new(rgb.0, rgb.1, rgb.2, 1.0);
                vc.begin_path();
                vc.move_to(pts[0].0, pts[0].1);
                for &(x, y) in &pts[1..] {
                    vc.line_to(x, y);
                }
                vc.close_path();
                vc.fill();
                if wireframe && *wire_alpha > 0.01 {
                    vc.st.stroke_grad = None;
                    vc.st.stroke = if dark_bg {
                        Rgba::new(0.06, 0.09, 0.16, *wire_alpha)
                    } else {
                        Rgba::new(1.0, 1.0, 1.0, *wire_alpha)
                    };
                    vc.set_line_width(*wire_width);
                    vc.stroke();
                }
            }
            Prim3D::Line {
                a,
                b,
                rgb,
                alpha,
                width: lw,
                ..
            } => {
                vc.st.stroke_grad = None;
                vc.st.stroke = Rgba::new(rgb.0, rgb.1, rgb.2, *alpha);
                vc.set_line_width(*lw);
                vc.begin_path();
                vc.move_to(a.0, a.1);
                vc.line_to(b.0, b.1);
                vc.stroke();
            }
            Prim3D::SphereDot {
                x,
                y,
                r,
                rgb,
                spec,
                ..
            } => {
                // Base shadow disc
                vc.st.fill_grad = None;
                vc.st.fill = Rgba::new(rgb.0 * 0.62, rgb.1 * 0.62, rgb.2 * 0.62, 1.0);
                vc.begin_path();
                vc.arc(*x, *y, *r, 0.0, 2.0 * PI, false);
                vc.fill();
                // Lit diffuse core offset toward light
                vc.st.fill = Rgba::new(rgb.0, rgb.1, rgb.2, 1.0);
                vc.begin_path();
                vc.arc(x - r * 0.14, y - r * 0.14, r * 0.78, 0.0, 2.0 * PI, false);
                vc.fill();
                // Crisp Phong specular glint
                let s = spec.clamp(0.0, 1.0);
                vc.st.fill = Rgba::new(
                    (rgb.0 + (1.0 - rgb.0) * s).clamp(0.0, 1.0),
                    (rgb.1 + (1.0 - rgb.1) * s).clamp(0.0, 1.0),
                    (rgb.2 + (1.0 - rgb.2) * s).clamp(0.0, 1.0),
                    1.0,
                );
                vc.begin_path();
                vc.arc(x - r * 0.30, y - r * 0.30, (r * 0.28).max(0.8), 0.0, 2.0 * PI, false);
                vc.fill();
            }
        }
    }

    // Crisp right-hand legend colorbar showing the active palette scale
    if show_colorbar && width > 180.0 && height > 100.0 {
        let bar_w = 8.0;
        let bar_x = width - 22.0;
        let bar_top = 34.0;
        let bar_h = (height - 62.0).clamp(42.0, 136.0);
        let segs = 20usize;
        let seg_h = bar_h / segs as f64;
        vc.st.fill_grad = None;
        for i in 0..segs {
            let t = 1.0 - (i as f64 + 0.5) / segs as f64;
            let c = eval_palette_3d(&palette, t);
            vc.st.fill = Rgba::new(c.0, c.1, c.2, 1.0);
            vc.fill_rect(bar_x, bar_top + i as f64 * seg_h, bar_w, seg_h + 0.4);
        }
        vc.set_stroke(if dark_bg { "#334155" } else { "#CBD5E1" });
        vc.set_line_width(0.65);
        vc.stroke_rect(bar_x, bar_top, bar_w, bar_h);

        vc.set_fill(if dark_bg { "#94A3B8" } else { "#475569" });
        vc.set_font("7px Inter");
        vc.set_text_align("right");
        let (hi_lbl, mid_lbl, lo_lbl) = match scene.as_str() {
            "terrain" | "topo" => ("Peak", "Mid", "Basin"),
            "sphere" | "globe" => ("+90°", "0°", "-90°"),
            _ => ("1.0", "0.5", "0.0"),
        };
        vc.fill_text(hi_lbl, bar_x - 4.0, bar_top + 6.0);
        vc.fill_text(mid_lbl, bar_x - 4.0, bar_top + bar_h * 0.5 + 2.5);
        vc.fill_text(lo_lbl, bar_x - 4.0, bar_top + bar_h);
    }

    vc.set_fill("#64748B");
    vc.set_font("8px Inter");
    vc.set_text_align("right");
    vc.fill_text(
        &format!(
            "3D Vector Engine · {} · {} faces · yaw {:.0}° · zero GPU",
            scene,
            face_count,
            yaw.to_degrees()
        ),
        width - 12.0,
        height - 9.0,
    );

    vc.into_vector_svg()
}

// ═════════════════════════════════════════════════════════════════════════════
// 6. CSS `@keyframes` Timestamp Evaluator (Resolves Animation State at `--frame <ms>`)
// ═════════════════════════════════════════════════════════════════════════════

/// Parse `@keyframes <name> { from { ... } 50% { ... } to { ... } }` blocks from CSS and
/// return resolved numeric properties (e.g. `opacity`, `translateY`, `scale`) at `progress` [0..1].
pub fn eval_keyframe_progress(css: &str, name: &str, progress: f64) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let needle = format!("@keyframes {name}");
    let low = css.to_ascii_lowercase();
    let Some(start) = low.find(&needle.to_ascii_lowercase()) else {
        return out;
    };
    let rest = &css[start..];
    let Some(open) = rest.find('{') else { return out };
    let mut depth = 0usize;
    let mut end = rest.len();
    for (i, ch) in rest[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = open + i;
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &rest[open + 1..end];
    let mut frames: Vec<(f64, HashMap<String, String>)> = Vec::new();
    let mut cur = body;
    while let Some(b_open) = cur.find('{') {
        let sel = cur[..b_open].trim().to_ascii_lowercase();
        let after = &cur[b_open + 1..];
        let Some(b_close) = after.find('}') else { break };
        let decls = &after[..b_close];
        let pct = if sel == "from" {
            0.0
        } else if sel == "to" {
            1.0
        } else {
            sel.trim_end_matches('%').parse::<f64>().unwrap_or(100.0) / 100.0
        };
        let mut props = HashMap::new();
        for d in decls.split(';') {
            if let Some((k, v)) = d.split_once(':') {
                props.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
        frames.push((pct.clamp(0.0, 1.0), props));
        cur = &after[b_close + 1..];
    }
    frames.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let p = progress.clamp(0.0, 1.0);
    // Pick nearest settled/interpolated frame
    let mut prev: Option<&(f64, HashMap<String, String>)> = None;
    let mut next: Option<&(f64, HashMap<String, String>)> = None;
    for f in &frames {
        if f.0 <= p {
            prev = Some(f);
        }
        if f.0 >= p && next.is_none() {
            next = Some(f);
        }
    }
    match (prev, next) {
        (Some(a), Some(b)) if (b.0 - a.0).abs() > 1e-6 => {
            let t = (p - a.0) / (b.0 - a.0);
            for (k, va) in &a.1 {
                if let Some(vb) = b.1.get(k) {
                    if let (Ok(na), Ok(nb)) = (va.parse::<f64>(), vb.parse::<f64>()) {
                        out.insert(k.clone(), format!("{:.3}", na + (nb - na) * t));
                        continue;
                    }
                }
                out.insert(k.clone(), if t < 0.5 { va.clone() } else { b.1.get(k).cloned().unwrap_or_else(|| va.clone()) });
            }
            for (k, vb) in &b.1 {
                out.entry(k.clone()).or_insert_with(|| vb.clone());
            }
        }
        (Some(a), _) => out = a.1.clone(),
        (_, Some(b)) => out = b.1.clone(),
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_html5_canvas_js_loops_and_math_to_pdf_vectors() {
        let script = r#"
            const ctx = document.getElementById('wave').getContext('2d');
            ctx.fillStyle = '#0B0E14';
            ctx.fillRect(0, 0, 420, 140);
            ctx.strokeStyle = '#3B82F6';
            ctx.lineWidth = 2.5;
            ctx.beginPath();
            for (let i = 0; i <= 40; i++) {
                const x = 10 + i * 10;
                const y = 70 + Math.sin(i * 0.35 + time) * 38;
                if (i === 0) { ctx.moveTo(x, y); } else { ctx.lineTo(x, y); }
            }
            ctx.stroke();
            ctx.fillStyle = '#FFFFFF';
            ctx.font = 'bold 11px Inter';
            ctx.fillText('Live Sine Wave', 14, 22);
        "#;
        let svg = eval_canvas_js(420.0, 140.0, script, 500.0);
        assert!(svg.pdf_ops.contains("m\n"));
        assert!(svg.pdf_ops.contains("l\n"));
        assert!(svg.pdf_ops.contains("S Q\n"));
        assert_eq!(svg.labels.len(), 1);
        assert_eq!(svg.labels[0].text, "Live Sine Wave");
    }

    #[test]
    fn compiles_relaxed_chartjs_config_to_vectors() {
        let cfg = r#"{
            type: 'line',
            data: {
                labels: ['Q1', 'Q2', 'Q3', 'Q4'],
                datasets: [{
                    label: 'Revenue ($K)',
                    data: [120, 240, 390, 580],
                    borderColor: '#2563EB',
                    fill: true,
                    tension: 0.4,
                }],
            },
            options: { plugins: { title: { text: 'ARR Growth' } } }
        }"#;
        let svg = compile_chartjs(440.0, 190.0, cfg).expect("chartjs compiles");
        assert!(svg.pdf_ops.contains("c\n"));
        assert!(svg.labels.iter().any(|l| l.text == "ARR Growth"));
        assert!(svg.labels.iter().any(|l| l.text == "Q4"));
    }

    #[test]
    fn compiles_3d_shaded_surface_to_painter_sorted_vectors() {
        let svg = compile_3d_scene(440.0, 200.0, "scene: surface\ntitle: Loss Landscape\nyaw: 42\n", 250.0);
        assert!(svg.pdf_ops.contains("f Q\n"));
        assert!(svg.labels.iter().any(|l| l.text == "Loss Landscape"));
    }

    #[test]
    fn evaluates_css_keyframes_at_arbitrary_timestamp() {
        let css = "@keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }";
        let mid = eval_keyframe_progress(css, "fadeIn", 0.5);
        assert_eq!(mid.get("opacity").map(|s| s.as_str()), Some("0.500"));
    }

    #[test]
    fn compiles_3d_helix_terrain_and_sphere_scenes_with_palettes_and_colorbar() {
        let helix = compile_3d_scene(
            440.0,
            220.0,
            "scene: helix\ntitle: DNA Double Helix\npalette: plasma\nyaw: 35\n",
            120.0,
        );
        assert!(helix.pdf_ops.contains("f Q\n"));
        assert!(helix.pdf_ops.contains("c\n"), "helix should emit shaded sphere arcs");
        assert!(helix.labels.iter().any(|l| l.text == "DNA Double Helix"));
        assert!(helix.labels.iter().any(|l| l.text == "1.0"), "colorbar ticks present");

        let terrain = compile_3d_scene(
            440.0,
            220.0,
            "scene: terrain\ntitle: Alpine Ridge\ngrid: 18\nyaw: 48\n",
            0.0,
        );
        assert!(terrain.pdf_ops.contains("f Q\n"));
        assert!(terrain.pdf_ops.contains("S Q\n"), "terrain should emit contour wireframe strokes");
        assert!(terrain.labels.iter().any(|l| l.text == "Alpine Ridge"));
        assert!(terrain.labels.iter().any(|l| l.text == "Peak"));
        assert!(terrain.labels.iter().any(|l| l.text == "Basin"));

        let sphere = compile_3d_scene(
            440.0,
            220.0,
            "scene: sphere\ntitle: Geodesic Globe\npalette: viridis\nyaw: 25\n",
            0.0,
        );
        assert!(sphere.pdf_ops.contains("f Q\n"));
        assert!(sphere.pdf_ops.contains("S Q\n"), "sphere should emit lat/lon graticule strokes");
        assert!(sphere.labels.iter().any(|l| l.text == "Geodesic Globe"));
        assert!(sphere.labels.iter().any(|l| l.text == "+90°"));
    }

    #[test]
    fn executes_js_functions_ternary_unary_math_and_linear_gradient() {
        let script = r#"
            function hypotLen(a, b) {
                const neg = -a;
                const s = Math.sign(neg);
                return s < 0 ? Math.hypot(a, b) : 0;
            }
            function fact(n) {
                return n <= 1 ? 1 : n * fact(n - 1);
            }
            const vals = [3, 4, 5];
            const h = hypotLen(vals[0], vals[1]);
            const f5 = fact(vals[2]);
            const tr = Math.trunc(3.92);
            const flag = !false ? 'OK' : 'BAD';

            const grad = ctx.createLinearGradient(10, 10, 210, 10);
            grad.addColorStop(0, '#2563EB');
            grad.addColorStop(0.5, '#10B981');
            grad.addColorStop(1, '#F59E0B');
            ctx.fillStyle = grad;
            ctx.fillRect(10, 10, 200, 60);

            ctx.strokeStyle = '#0F172A';
            ctx.lineWidth = 3;
            ctx.lineCap = 'square';
            ctx.lineJoin = 'bevel';
            ctx.beginPath();
            ctx.moveTo(10, 90);
            ctx.lineTo(10 + h * 10, 90);
            ctx.stroke();

            ctx.fillStyle = '#0F172A';
            ctx.font = 'bold 14px Inter';
            ctx.textAlign = 'center';
            ctx.fillText(flag + ':' + h + ':' + f5 + ':' + tr + ':' + vals.length, 120, 120);
        "#;
        let svg = eval_canvas_js(300.0, 140.0, script, 0.0);
        assert!(svg.pdf_ops.contains("W n\n"), "linear gradient clips and renders smooth bands");
        assert!(svg.pdf_ops.contains("2 J 2 j\n"), "lineCap=square (2 J) and lineJoin=bevel (2 j)");
        assert_eq!(svg.labels.len(), 1);
        let lbl = &svg.labels[0];
        assert_eq!(lbl.text, "OK:5:120:3:3");
        assert!(lbl.bold);
        assert!((lbl.size_pt - 14.0).abs() < 1e-6);
        assert_eq!(lbl.align, 1);
    }

    #[test]
    fn compiles_polar_area_smooth_line_horizontal_and_stacked_chartjs() {
        let polar_cfg = r#"{
            type: 'polarArea',
            data: {
                labels: ['Compute', 'Storage', 'Network', 'GPU'],
                datasets: [{
                    data: [82, 54, 41, 95],
                    backgroundColor: ['#2563EB', '#10B981', '#F59E0B', '#7C3AED']
                }]
            },
            options: { plugins: { title: { text: 'Cluster Footprint' } } }
        }"#;
        let polar = compile_chartjs(440.0, 200.0, polar_cfg).expect("polarArea compiles");
        assert!(polar.pdf_ops.contains("c\n"), "polarArea emits radial arcs");
        assert!(polar.labels.iter().any(|l| l.text == "Cluster Footprint"));
        assert!(polar.labels.iter().any(|l| l.text.contains("GPU")));

        let smooth_line_cfg = r#"{
            type: 'line',
            data: {
                labels: ['Jan', 'Feb', 'Mar', 'Apr', 'May'],
                datasets: [{
                    label: 'Throughput',
                    data: [10, 45, 28, 72, 95],
                    borderColor: '#10B981',
                    tension: 0.45,
                    fill: true
                }]
            }
        }"#;
        let line = compile_chartjs(440.0, 180.0, smooth_line_cfg).expect("smooth line compiles");
        assert!(line.pdf_ops.contains("c\n"), "tension > 0 emits cubic Beziers");
        assert!(line.labels.iter().any(|l| l.text == "May"));

        let hbar_cfg = r#"{
            type: 'bar',
            data: {
                labels: ['Rust', 'Go', 'C++'],
                datasets: [
                    { label: 'P50', data: [12, 24, 15], backgroundColor: '#2563EB' },
                    { label: 'P99', data: [18, 40, 22], backgroundColor: '#10B981' }
                ]
            },
            options: {
                indexAxis: 'y',
                scales: { x: { stacked: true }, y: { stacked: true } },
                plugins: { title: { text: 'Latency Stacked' } }
            }
        }"#;
        let hbar = compile_chartjs(440.0, 180.0, hbar_cfg).expect("horizontal stacked bar compiles");
        assert!(hbar.pdf_ops.contains("f Q\n"));
        assert!(hbar.labels.iter().any(|l| l.text == "Latency Stacked"));
        assert!(hbar.labels.iter().any(|l| l.text == "Rust"));

        let vstack_cfg = r#"{
            type: 'bar',
            stacked: true,
            data: {
                labels: ['Q1', 'Q2'],
                datasets: [
                    { label: 'Core', data: [40, 55], backgroundColor: '#2563EB' },
                    { label: 'Cloud', data: [35, 65], backgroundColor: '#0EA5E9' }
                ]
            }
        }"#;
        let vstack = compile_chartjs(440.0, 180.0, vstack_cfg).expect("vertical stacked bar compiles");
        assert!(vstack.pdf_ops.contains("f Q\n"));
        assert!(vstack.labels.iter().any(|l| l.text == "Q2"));

        let hbar_alias = compile_chartjs(
            420.0,
            170.0,
            r#"{ type: 'horizontalBar', data: { labels: ['A', 'B'], datasets: [{ data: [30, 70] }] } }"#,
        )
        .expect("horizontalBar alias compiles");
        assert!(hbar_alias.labels.iter().any(|l| l.text == "A"));
    }

    #[test]
    fn compiles_torus_icosahedron_palettes_and_enforces_js_step_budget() {
        for (scene, pal) in [
            ("torus", "inferno"),
            ("icosahedron", "emerald"),
            ("surface", "cobalt"),
        ] {
            let spec = format!("scene: {scene}\npalette: {pal}\ntitle: {scene}-{pal}\n");
            let svg = compile_3d_scene(400.0, 200.0, &spec, 100.0);
            assert!(svg.pdf_ops.contains("f Q\n"));
            assert!(svg.labels.iter().any(|l| l.text == format!("{scene}-{pal}")));
        }

        // Infinite loop must safely terminate via 50_000 step budget
        let svg = eval_canvas_js(
            200.0,
            100.0,
            "let x = 0; while (true) { x++; } ctx.fillRect(0, 0, 10, 10);",
            0.0,
        );
        assert_eq!(svg.vb_w, 200.0);
    }
}
