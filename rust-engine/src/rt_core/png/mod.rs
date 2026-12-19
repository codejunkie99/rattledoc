// AUTO-GENERATED from crates/png (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


pub mod atlas;
pub mod canvas;
pub mod draw;
mod encode;

use std::vec::Vec;
use crate::rt_core::model::{DisplayList, PageScene, Rgb, clamp_u32};
use crate::rt_core::png::canvas::Canvas;

/// Returns crisp default pixel dimensions for a laid-out `PageScene`:
/// - `16x9` slides (`96000 x 54000` cpt) -> `(1280, 720)` (exact 4/3 ratio)
/// - Reports / invoices (A4/Letter) -> `(cpt * 3 + 100) / 200` (~893x1263 A4, ~918x1188 Letter),
///   clamped to `1..=2400`.
pub fn default_pixel_dims(page: &PageScene) -> (u32, u32) {
    if page.width == 96000 && page.height == 54000 {
        return (1280, 720);
    }
    let raw_w = (((page.width as u64) * 3 + 100) / 200) as u32;
    let raw_h = (((page.height as u64) * 3 + 100) / 200) as u32;
    (clamp_u32(raw_w, 1, 2400), clamp_u32(raw_h, 1, 2400))
}

/// Rasterizes page `page_idx` of `dl` into a bounds-proven RGB8 framebuffer of size
/// `(out_w, out_h)` and encodes it as a valid 24-bit RGB PNG byte vector.
pub fn render_page_png(
    dl: &DisplayList,
    page_idx: usize,
    out_w: u32,
    out_h: u32,
) -> Vec<u8> {
    if dl.pages.len() == 0 {
        let blank = Canvas::new(out_w, out_h, Rgb::WHITE);
        return encode::encode_png(&blank);
    }
    let idx = if page_idx < dl.pages.len() {
        page_idx
    } else {
        dl.pages.len() - 1
    };
    let page = &dl.pages[idx];
    let mut canvas = Canvas::new(out_w, out_h, page.bg);
    draw::render_scene(&mut canvas, page, &dl.text);
    encode::encode_png(&canvas)
}
