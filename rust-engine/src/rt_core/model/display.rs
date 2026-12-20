// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::theme::Rgb;
use crate::rt_core::model::{FontId, TextArena, TextSlice};

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn new(x: u32, y: u32, w: u32, h: u32) -> Rect {
        Rect { x, y, w, h }
    }
}

pub fn clamp_u32(val: u32, lo: u32, hi: u32) -> u32
{
    if val < lo {
        lo
    } else if val > hi {
        hi
    } else {
        val
    }
}

/// Clamps a rectangle to `[0, page_w] x [0, page_h]`, guaranteeing `x + w <= page_w` and `y + h <= page_h`.
pub fn clamp_rect(page_w: u32, page_h: u32, r: Rect) -> Rect
{
    let x = if r.x < page_w { r.x } else { page_w };
    let y = if r.y < page_h { r.y } else { page_h };
    let max_w = page_w - x;
    let max_h = page_h - y;
    let w = if r.w < max_w { r.w } else { max_w };
    let h = if r.h < max_h { r.h } else { max_h };
    Rect { x, y, w, h }
}

/// Clamps corner radius so `2 * result <= min(w, h)`.
pub fn clamp_radius(radius: u32, w: u32, h: u32) -> u32
{
    let half_w = w / 2;
    let half_h = h / 2;
    let limit = if half_w < half_h { half_w } else { half_h };
    if radius < limit { radius } else { limit }
}

/// Exact integer cubic Bezier handle offset for a rounded corner (`k <= r`).
pub fn bezier_k(r: u32) -> u32
{
    (((r as u64) * 5523 + 5000) / 10000) as u32
}

/// Shared backend-agnostic drawing primitive (coordinates in top-down centipoints).
#[derive(Clone, Copy)]
pub enum DisplayOp {
    FillRect {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        color: Rgb,
        alpha: u8,
    },
    StrokeRect {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        stroke_w: u32,
        color: Rgb,
    },
    FillRoundedRect {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        radius: u32,
        color: Rgb,
        alpha: u8,
    },
    StrokeRoundedRect {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        radius: u32,
        stroke_w: u32,
        color: Rgb,
    },
    Line {
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
        stroke_w: u32,
        color: Rgb,
    },
    FillCircle {
        cx: u32,
        cy: u32,
        r: u32,
        color: Rgb,
    },
    FillSector {
        cx: u32,
        cy: u32,
        r: u32,
        start_mdeg: u32,
        sweep_mdeg: u32,
        color: Rgb,
    },
    DrawText {
        x: u32,
        baseline_y: u32,
        font: FontId,
        font_size_cpt: u32,
        color: Rgb,
        text: TextSlice,
    },
    MediaBox {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        slot_id: u32,
    },
}


pub struct PageScene {
    pub width: u32,
    pub height: u32,
    pub bg: Rgb,
    pub ops: Vec<DisplayOp>,
}

impl PageScene {
    pub fn new(width: u32, height: u32, bg: Rgb) -> PageScene {
        PageScene {
            width,
            height,
            bg,
            ops: Vec::new(),
        }
    }
}


pub struct DisplayList {
    pub pages: Vec<PageScene>,
    pub text: TextArena,
}

impl DisplayList {
    pub fn new() -> DisplayList {
        DisplayList {
            pages: Vec::new(),
            text: TextArena::new(),
        }
    }
}
