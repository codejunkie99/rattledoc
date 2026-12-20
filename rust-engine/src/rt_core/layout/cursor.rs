// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{
    DisplayList, DisplayOp, DocMode, FontId, PageScene, Rect, Rgb, TextSlice, Theme, clamp_radius,
    clamp_rect, clamp_u32,
};

pub const MAX_PAGES: usize = 256;

pub fn min_u32(a: u32, b: u32) -> u32 {
    if a < b { a } else { b }
}

pub fn max_u32(a: u32, b: u32) -> u32 {
    if a > b { a } else { b }
}

pub fn sub_sat_u32(a: u32, b: u32) -> u32 {
    if a > b { a - b } else { 0 }
}

pub fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

pub fn is_deck(mode: DocMode) -> bool {
    match mode {
        DocMode::Deck => true,
        _ => false,
    }
}

pub fn is_invoice(mode: DocMode) -> bool {
    match mode {
        DocMode::Invoice => true,
        _ => false,
    }
}

pub fn rgb_luma(c: Rgb) -> u32 {
    (c.r as u32) * 299 + (c.g as u32) * 587 + (c.b as u32) * 114
}

pub fn contrast_on(bg: Rgb) -> Rgb {
    if rgb_luma(bg) >= 145000 {
        Rgb::new(0x0F, 0x17, 0x2A)
    } else {
        Rgb::WHITE
    }
}

pub fn cover_bg_for(theme: Theme) -> Rgb {
    if rgb_luma(theme.primary) >= 145000 {
        Rgb::new(0x0F, 0x17, 0x2A)
    } else {
        theme.primary
    }
}

pub fn muted_on_dark() -> Rgb {
    Rgb::new(0xCB, 0xD5, 0xE1)
}

pub fn subtitle_on_dark() -> Rgb {
    Rgb::new(0xE2, 0xE8, 0xF0)
}

pub fn pct_of(val: u32, pct: u32) -> u32 {
    (((val as u64) * (pct as u64) + 50) / 100) as u32
}

pub fn body_line_h(base_fs: u32) -> u32 {
    pct_of(base_fs, 145)
}

pub fn code_font_size(base_fs: u32) -> u32 {
    let sz = pct_of(base_fs, 88);
    clamp_u32(sz, 650, 14400)
}

pub fn push_u32_ascii(out: &mut Vec<u8>, mut n: u32) {
    if n == 0 {
        out.push(b'0');
        return;
    }
    let mut digits = [0u8; 10];
    let mut len: usize = 0;
    while n > 0 {
        digits[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    while len > 0 {
        len -= 1;
        out.push(digits[len]);
    }
}

pub fn push_bytes_vec(out: &mut Vec<u8>, data: &[u8]) {
    let mut i: usize = 0;
    while i < data.len() {
        out.push(data[i]);
        i += 1;
    }
}

#[derive(Clone, Copy)]
pub struct PageFlags {
    pub skip_header: bool,
    pub skip_footer: bool,
    pub is_cover_slide: bool,
}

impl PageFlags {
    pub fn normal() -> PageFlags {
        PageFlags {
            skip_header: false,
            skip_footer: false,
            is_cover_slide: false,
        }
    }
}


pub struct LayoutCtx {
    pub dl: DisplayList,
    pub flags: Vec<PageFlags>,
    pub cur_page: usize,
    pub mode: DocMode,
    pub theme: Theme,
    pub page_w: u32,
    pub page_h: u32,
    pub margin: u32,
    pub base_fs: u32,
    pub content_x: u32,
    pub content_w: u32,
    pub content_top: u32,
    pub content_bottom: u32,
    pub region_x: u32,
    pub region_w: u32,
    pub cursor_y: u32,
    pub in_column: bool,
    pub has_header: bool,
    pub has_footer: bool,
}

impl LayoutCtx {
    pub fn new(doc: &crate::rt_core::model::Document) -> LayoutCtx {
        let meta = doc.meta;
        let dims = meta.dims;
        let page_w = dims.width;
        let page_h = dims.height;
        let margin = dims.margin;
        let content_x = margin;
        let content_w = dims.content_width();
        let has_header = !is_deck(meta.mode) && !meta.header.is_empty();
        let has_footer = !meta.footer.is_empty();

        let mut header_h: u32 = if has_header { 2000 } else { 0 };
        let mut footer_h: u32 = if has_footer {
            if is_deck(meta.mode) { 2000 } else { 2200 }
        } else {
            0
        };
        let raw_ch = dims.content_height();
        if header_h + footer_h + 4000 > raw_ch {
            header_h = 0;
            footer_h = 0;
        }
        let content_top = margin + header_h;
        let content_bottom = page_h - margin - footer_h;

        let mut ctx = LayoutCtx {
            dl: DisplayList::new(),
            flags: Vec::new(),
            cur_page: 0,
            mode: meta.mode,
            theme: meta.theme,
            page_w,
            page_h,
            margin,
            base_fs: dims.font_size,
            content_x,
            content_w,
            content_top,
            content_bottom,
            region_x: content_x,
            region_w: content_w,
            cursor_y: content_top,
            in_column: false,
            has_header,
            has_footer,
        };
        ctx.push_fresh_page();
        ctx
    }

    pub fn push_fresh_page(&mut self) {
        if self.dl.pages.len() >= MAX_PAGES {
            self.cur_page = self.dl.pages.len() - 1;
            self.cursor_y = self.content_top;
            return;
        }
        self.dl
            .pages
            .push(PageScene::new(self.page_w, self.page_h, self.theme.bg));
        self.flags.push(PageFlags::normal());
        self.cur_page = self.dl.pages.len() - 1;
        self.cursor_y = self.content_top;
    }

    pub fn break_page(&mut self) {
        if self.in_column {
            if is_deck(self.mode) {
                return;
            }
            let next_p = self.cur_page + 1;
            if next_p < self.dl.pages.len() {
                self.cur_page = next_p;
                self.cursor_y = self.content_top;
            } else {
                self.push_fresh_page();
            }
            return;
        }
        self.push_fresh_page();
    }

    pub fn ensure_space(&mut self, needed_h: u32) {
        if is_deck(self.mode) {
            return;
        }
        if self.cursor_y > self.content_top && self.cursor_y + needed_h > self.content_bottom {
            self.break_page();
        }
    }

    pub fn advance_y(&mut self, delta: u32) {
        let next = self.cursor_y + delta;
        self.cursor_y = min_u32(next, self.content_bottom);
    }

    pub fn remaining_h(&self) -> u32 {
        sub_sat_u32(self.content_bottom, self.cursor_y)
    }

    pub fn emit_op_on(&mut self, page_idx: usize, op: DisplayOp) {
        if page_idx < self.dl.pages.len() {
            self.dl.pages[page_idx].ops.push(op);
        }
    }

    pub fn emit_fill_rect_on(
        &mut self,
        page_idx: usize,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        color: Rgb,
        alpha: u8,
    ) {
        let r = clamp_rect(self.page_w, self.page_h, Rect::new(x, y, w, h));
        if r.w == 0 || r.h == 0 {
            return;
        }
        self.emit_op_on(
            page_idx,
            DisplayOp::FillRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                color,
                alpha,
            },
        );
    }

    pub fn emit_fill_rect(&mut self, x: u32, y: u32, w: u32, h: u32, color: Rgb, alpha: u8) {
        let p = self.cur_page;
        self.emit_fill_rect_on(p, x, y, w, h, color, alpha);
    }

    pub fn emit_stroke_rect(&mut self, x: u32, y: u32, w: u32, h: u32, stroke_w: u32, color: Rgb) {
        let r = clamp_rect(self.page_w, self.page_h, Rect::new(x, y, w, h));
        if r.w == 0 || r.h == 0 || stroke_w == 0 {
            return;
        }
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::StrokeRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                stroke_w,
                color,
            },
        );
    }

    pub fn emit_fill_rounded(
        &mut self,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        radius: u32,
        color: Rgb,
        alpha: u8,
    ) {
        let r = clamp_rect(self.page_w, self.page_h, Rect::new(x, y, w, h));
        if r.w == 0 || r.h == 0 {
            return;
        }
        let rad = clamp_radius(radius, r.w, r.h);
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::FillRoundedRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                radius: rad,
                color,
                alpha,
            },
        );
    }

    pub fn emit_stroke_rounded(
        &mut self,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        radius: u32,
        stroke_w: u32,
        color: Rgb,
    ) {
        let r = clamp_rect(self.page_w, self.page_h, Rect::new(x, y, w, h));
        if r.w == 0 || r.h == 0 || stroke_w == 0 {
            return;
        }
        let rad = clamp_radius(radius, r.w, r.h);
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::StrokeRoundedRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                radius: rad,
                stroke_w,
                color,
            },
        );
    }

    pub fn emit_line_on(
        &mut self,
        page_idx: usize,
        x1: u32,
        y1: u32,
        x2: u32,
        y2: u32,
        stroke_w: u32,
        color: Rgb,
    ) {
        if stroke_w == 0 {
            return;
        }
        self.emit_op_on(
            page_idx,
            DisplayOp::Line {
                x1: min_u32(x1, self.page_w),
                y1: min_u32(y1, self.page_h),
                x2: min_u32(x2, self.page_w),
                y2: min_u32(y2, self.page_h),
                stroke_w,
                color,
            },
        );
    }

    pub fn emit_line(&mut self, x1: u32, y1: u32, x2: u32, y2: u32, stroke_w: u32, color: Rgb) {
        let p = self.cur_page;
        self.emit_line_on(p, x1, y1, x2, y2, stroke_w, color);
    }

    pub fn emit_circle(&mut self, cx: u32, cy: u32, r: u32, color: Rgb) {
        let ccx = min_u32(cx, self.page_w);
        let ccy = min_u32(cy, self.page_h);
        let max_rx = min_u32(ccx, self.page_w - ccx);
        let max_ry = min_u32(ccy, self.page_h - ccy);
        let cr = min_u32(r, min_u32(max_rx, max_ry));
        if cr == 0 {
            return;
        }
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::FillCircle {
                cx: ccx,
                cy: ccy,
                r: cr,
                color,
            },
        );
    }

    pub fn emit_sector(
        &mut self,
        cx: u32,
        cy: u32,
        r: u32,
        start_mdeg: u32,
        sweep_mdeg: u32,
        color: Rgb,
    ) {
        let ccx = min_u32(cx, self.page_w);
        let ccy = min_u32(cy, self.page_h);
        let max_rx = min_u32(ccx, self.page_w - ccx);
        let max_ry = min_u32(ccy, self.page_h - ccy);
        let cr = min_u32(r, min_u32(max_rx, max_ry));
        if cr == 0 || sweep_mdeg == 0 {
            return;
        }
        let clamped_sweep = min_u32(sweep_mdeg, 360000);
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::FillSector {
                cx: ccx,
                cy: ccy,
                r: cr,
                start_mdeg: start_mdeg % 360000,
                sweep_mdeg: clamped_sweep,
                color,
            },
        );
    }

    pub fn emit_text_on(
        &mut self,
        page_idx: usize,
        x: u32,
        baseline_y: u32,
        font: FontId,
        font_size_cpt: u32,
        color: Rgb,
        bytes: &[u8],
    ) {
        if bytes.is_empty() {
            return;
        }
        let slice = self.dl.text.push_ascii_sanitized(bytes);
        if slice.is_empty() {
            return;
        }
        let fs = clamp_u32(font_size_cpt, 400, 14400);
        self.emit_op_on(
            page_idx,
            DisplayOp::DrawText {
                x: min_u32(x, self.page_w),
                baseline_y: min_u32(baseline_y, self.page_h),
                font,
                font_size_cpt: fs,
                color,
                text: slice,
            },
        );
    }

    pub fn emit_text(
        &mut self,
        x: u32,
        baseline_y: u32,
        font: FontId,
        font_size_cpt: u32,
        color: Rgb,
        bytes: &[u8],
    ) {
        let p = self.cur_page;
        self.emit_text_on(p, x, baseline_y, font, font_size_cpt, color, bytes);
    }

    pub fn emit_doc_slice(
        &mut self,
        doc: &crate::rt_core::model::Document,
        x: u32,
        baseline_y: u32,
        font: FontId,
        font_size_cpt: u32,
        color: Rgb,
        ts: TextSlice,
    ) {
        let bytes = doc.text.slice(ts);
        self.emit_text(x, baseline_y, font, font_size_cpt, color, bytes);
    }

    pub fn emit_media_box(&mut self, x: u32, y: u32, w: u32, h: u32, slot_id: u32) {
        let r = clamp_rect(self.page_w, self.page_h, Rect::new(x, y, w, h));
        if r.w == 0 || r.h == 0 {
            return;
        }
        let p = self.cur_page;
        self.emit_op_on(
            p,
            DisplayOp::MediaBox {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                slot_id,
            },
        );
    }
}
