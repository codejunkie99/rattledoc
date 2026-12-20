// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Align, Document, FontId, InlineSpan, Rgb, TextSlice, clamp_u32};
use crate::rt_core::layout::cursor::{LayoutCtx, code_font_size, max_u32, min_u32, min_usize, sub_sat_u32};

pub const CODE_PAD_X: u32 = 160;
pub const CODE_PAD_Y: u32 = 80;
pub const CODE_OUTER_GAP: u32 = 55;

#[derive(Clone, Copy)]
pub struct RunChunk {
    pub font: FontId,
    pub text: TextSlice,
    pub is_code: bool,
    pub x_offset: u32,
    pub width_cpt: u32,
}

#[derive(Clone, Copy)]
pub struct WrappedLine {
    pub runs_start: u32,
    pub runs_len: u32,
    pub width_cpt: u32,
}


pub struct WrappedText {
    pub runs: Vec<RunChunk>,
    pub lines: Vec<WrappedLine>,
}

impl WrappedText {
    pub fn new() -> WrappedText {
        WrappedText {
            runs: Vec::new(),
            lines: Vec::new(),
        }
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

#[derive(Clone, Copy)]
struct ClusterAtom {
    font: FontId,
    text: TextSlice,
    is_code: bool,
    width_cpt: u32,
    span_fs: u32,
}


struct WrapBuilder {
    runs: Vec<RunChunk>,
    lines: Vec<WrappedLine>,
    cluster: Vec<ClusterAtom>,
    cluster_w: u32,
    cur_start: u32,
    cur_w: u32,
    pending_space: bool,
    max_w: u32,
    font_size: u32,
    space_w: u32,
}

impl WrapBuilder {
    fn new(max_w: u32, font_size: u32) -> WrapBuilder {
        let eff_max = max_u32(max_w, 1);
        let fs = clamp_u32(font_size, 400, 14400);
        let sw = crate::rt_core::metrics::char_width_cpt(FontId::Sans, b' ', fs);
        WrapBuilder {
            runs: Vec::new(),
            lines: Vec::new(),
            cluster: Vec::new(),
            cluster_w: 0,
            cur_start: 0,
            cur_w: 0,
            pending_space: false,
            max_w: eff_max,
            font_size: fs,
            space_w: sw,
        }
    }

    fn flush_line(&mut self) {
        let total = self.runs.len() as u32;
        if total > self.cur_start {
            self.lines.push(WrappedLine {
                runs_start: self.cur_start,
                runs_len: total - self.cur_start,
                width_cpt: self.cur_w,
            });
            self.cur_start = total;
            self.cur_w = 0;
        }
        self.pending_space = false;
    }

    fn push_fitting_token(
        &mut self,
        doc: &Document,
        font: FontId,
        is_code: bool,
        slice: TextSlice,
        tok_w: u32,
    ) {
        let has_runs = (self.runs.len() as u32) > self.cur_start;
        let sw = if has_runs && self.pending_space { self.space_w } else { 0 };
        if has_runs && self.cur_w + sw + tok_w > self.max_w {
            self.flush_line();
        }
        let still_has = (self.runs.len() as u32) > self.cur_start;
        let gap = if still_has && self.pending_space { self.space_w } else { 0 };

        if still_has && !is_code {
            let last_idx = self.runs.len() - 1;
            let last = self.runs[last_idx];
            if !last.is_code && last.font.as_u8() == font.as_u8() {
                let last_end = last.text.start + last.text.len;
                let can_merge_adj = !self.pending_space && last_end == slice.start;
                let can_merge_sp = self.pending_space
                    && last_end + 1 == slice.start
                    && (last_end as usize) < doc.text.bytes.len()
                    && doc.text.bytes[last_end as usize] == b' ';
                if can_merge_adj || can_merge_sp {
                    let merged = TextSlice::new(last.text.start, slice.start + slice.len - last.text.start);
                    let merged_w = last.width_cpt + gap + tok_w;
                    self.runs[last_idx].text = merged;
                    self.runs[last_idx].width_cpt = merged_w;
                    self.cur_w = last.x_offset + merged_w;
                    self.pending_space = false;
                    return;
                }
            }
        }

        let x_off = self.cur_w + gap;
        self.runs.push(RunChunk {
            font,
            text: slice,
            is_code,
            x_offset: x_off,
            width_cpt: tok_w,
        });
        self.cur_w = x_off + tok_w;
        self.pending_space = false;
    }

    fn push_hard_wrapped(
        &mut self,
        doc: &Document,
        font: FontId,
        is_code: bool,
        slice: TextSlice,
        span_fs: u32,
    ) {
        let bytes = doc.text.slice(slice);
        let pad = if is_code { 2 * (CODE_PAD_X + CODE_OUTER_GAP) } else { 0 };
        let inner_max = max_u32(sub_sat_u32(self.max_w, pad), 1);
        let mut sub_pos: usize = 0;
        while sub_pos < bytes.len() {
            let raw_end = crate::rt_core::metrics::next_wrap_end(font, bytes, sub_pos, inner_max, span_fs);
            let mut next_end = min_usize(raw_end, bytes.len());
            if next_end <= sub_pos {
                next_end = sub_pos + 1;
            }
            let sub_slice = TextSlice::new(slice.start + sub_pos as u32, (next_end - sub_pos) as u32);
            let sub_w = crate::rt_core::metrics::measure_text_cpt(font, doc.text.slice(sub_slice), span_fs) + pad;
            self.push_fitting_token(doc, font, is_code, sub_slice, sub_w);
            if next_end < bytes.len() {
                self.flush_line();
            }
            sub_pos = next_end;
        }
    }

    fn commit_cluster(&mut self, doc: &Document) {
        if self.cluster.is_empty() {
            return;
        }
        let has_runs = (self.runs.len() as u32) > self.cur_start;
        let sw = if has_runs && self.pending_space { self.space_w } else { 0 };
        if has_runs && self.cur_w + sw + self.cluster_w > self.max_w {
            self.flush_line();
        }
        let mut i: usize = 0;
        while i < self.cluster.len() {
            let atom = self.cluster[i];
            if atom.width_cpt <= self.max_w {
                self.push_fitting_token(doc, atom.font, atom.is_code, atom.text, atom.width_cpt);
            } else {
                if (self.runs.len() as u32) > self.cur_start {
                    self.flush_line();
                }
                self.push_hard_wrapped(doc, atom.font, atom.is_code, atom.text, atom.span_fs);
            }
            i += 1;
        }
        self.cluster.truncate(0);
        self.cluster_w = 0;
    }

    fn push_cluster_atom(&mut self, atom: ClusterAtom) {
        self.cluster.push(atom);
        self.cluster_w += atom.width_cpt;
    }

    fn add_span(&mut self, doc: &Document, sp: InlineSpan, force_font: bool, forced: FontId) {
        let bytes = doc.text.slice(sp.text);
        if bytes.is_empty() {
            return;
        }
        let font = if sp.is_code {
            FontId::Mono
        } else if force_font {
            forced
        } else {
            sp.font
        };
        let span_fs = if sp.is_code {
            code_font_size(self.font_size)
        } else {
            self.font_size
        };
        let pad = if sp.is_code { 2 * (CODE_PAD_X + CODE_OUTER_GAP) } else { 0 };

        // Keep short inline code spans intact as a single pill glued to adjacent punctuation.
        if sp.is_code {
            let full_w = crate::rt_core::metrics::measure_text_cpt(font, bytes, span_fs) + pad;
            if full_w <= self.max_w {
                self.push_cluster_atom(ClusterAtom {
                    font,
                    text: sp.text,
                    is_code: true,
                    width_cpt: full_w,
                    span_fs,
                });
                return;
            }
        }

        let mut pos: usize = 0;
        while pos < bytes.len() {
            let b = bytes[pos];
            if b == b' ' {
                self.commit_cluster(doc);
                while pos < bytes.len() && bytes[pos] == b' ' {
                    pos += 1;
                }
                if (self.runs.len() as u32) > self.cur_start {
                    self.pending_space = true;
                }
            } else if !sp.is_code && ((b >= 0xE3 && b <= 0xE9) || b == 0xEF) && pos + 3 <= bytes.len() {
                self.commit_cluster(doc);
                let cjk_slice = TextSlice::new(sp.text.start + pos as u32, 3);
                let cjk_w = crate::rt_core::metrics::measure_text_cpt(font, doc.text.slice(cjk_slice), span_fs);
                self.push_cluster_atom(ClusterAtom {
                    font,
                    text: cjk_slice,
                    is_code: false,
                    width_cpt: cjk_w,
                    span_fs,
                });
                self.commit_cluster(doc);
                pos += 3;
            } else {
                let word_start = pos;
                while pos < bytes.len() && bytes[pos] != b' ' {
                    let cur_b = bytes[pos];
                    if !sp.is_code
                        && pos > word_start
                        && ((cur_b >= 0xE3 && cur_b <= 0xE9) || cur_b == 0xEF)
                        && pos + 3 <= bytes.len()
                    {
                        break;
                    }
                    pos += 1;
                }
                let word_slice = TextSlice::new(sp.text.start + word_start as u32, (pos - word_start) as u32);
                let word_w = crate::rt_core::metrics::measure_text_cpt(font, doc.text.slice(word_slice), span_fs) + pad;
                self.push_cluster_atom(ClusterAtom {
                    font,
                    text: word_slice,
                    is_code: sp.is_code,
                    width_cpt: word_w,
                    span_fs,
                });
            }
        }
    }

    fn finish(mut self, doc: &Document) -> WrappedText {
        self.commit_cluster(doc);
        self.flush_line();
        WrappedText {
            runs: self.runs,
            lines: self.lines,
        }
    }
}

pub fn wrap_spans(
    doc: &Document,
    spans_start: u32,
    spans_len: u32,
    max_w: u32,
    font_size: u32,
    force_font: bool,
    forced_font: FontId,
) -> WrappedText {
    let mut wb = WrapBuilder::new(max_w, font_size);
    let total = doc.spans.len();
    let st = min_usize(spans_start as usize, total);
    let end = min_usize(st + spans_len as usize, total);
    let mut i = st;
    while i < end {
        wb.add_span(doc, doc.spans[i], force_font, forced_font);
        i += 1;
    }
    wb.finish(doc)
}

pub fn wrap_spans_skip4(
    doc: &Document,
    spans_start: u32,
    spans_len: u32,
    max_w: u32,
    font_size: u32,
    force_font: bool,
    forced_font: FontId,
) -> WrappedText {
    let mut wb = WrapBuilder::new(max_w, font_size);
    let total = doc.spans.len();
    let st = min_usize(spans_start as usize, total);
    let end = min_usize(st + spans_len as usize, total);
    let mut i = st;
    while i < end {
        let mut sp = doc.spans[i];
        if i == st && sp.text.len >= 4 {
            sp.text.start += 4;
            sp.text.len -= 4;
        }
        wb.add_span(doc, sp, force_font, forced_font);
        i += 1;
    }
    wb.finish(doc)
}

pub fn wrap_plain_slice(
    doc: &Document,
    ts: TextSlice,
    font: FontId,
    max_w: u32,
    font_size: u32,
) -> WrappedText {
    let mut out = WrappedText::new();
    let bytes = doc.text.slice(ts);
    if bytes.is_empty() {
        return out;
    }
    let eff_max = max_u32(max_w, 1);
    let fs = clamp_u32(font_size, 400, 14400);
    let mut pos: usize = 0;
    while pos < bytes.len() {
        let mut next = crate::rt_core::metrics::next_wrap_end(font, bytes, pos, eff_max, fs);
        if next <= pos {
            next = pos + 1;
        }
        let mut trim_end = next;
        while trim_end > pos && bytes[trim_end - 1] == b' ' {
            trim_end -= 1;
        }
        if trim_end > pos {
            let sub = TextSlice::new(ts.start + pos as u32, (trim_end - pos) as u32);
            let w = crate::rt_core::metrics::measure_text_cpt(font, doc.text.slice(sub), fs);
            let run_idx = out.runs.len() as u32;
            out.runs.push(RunChunk {
                font,
                text: sub,
                is_code: false,
                x_offset: 0,
                width_cpt: w,
            });
            out.lines.push(WrappedLine {
                runs_start: run_idx,
                runs_len: 1,
                width_cpt: w,
            });
        }
        pos = next;
        while pos < bytes.len() && bytes[pos] == b' ' {
            pos += 1;
        }
    }
    out
}

/// Wraps a single verbatim code line without collapsing leading indentation spaces.
pub fn wrap_code_line(
    doc: &Document,
    ts: TextSlice,
    max_w: u32,
    font_size: u32,
) -> Vec<TextSlice> {
    let mut out = Vec::new();
    let bytes = doc.text.slice(ts);
    if bytes.is_empty() {
        out.push(TextSlice::EMPTY);
        return out;
    }
    let eff_max = max_u32(max_w, 1);
    let fs = clamp_u32(font_size, 400, 14400);
    let mut pos: usize = 0;
    while pos < bytes.len() {
        let mut next = crate::rt_core::metrics::next_wrap_end(FontId::Mono, bytes, pos, eff_max, fs);
        if next <= pos {
            next = pos + 1;
        }
        out.push(TextSlice::new(ts.start + pos as u32, (next - pos) as u32));
        pos = next;
    }
    out
}

pub fn aligned_x(box_x: u32, box_w: u32, line_w: u32, align: Align) -> u32 {
    match align {
        Align::Left => box_x,
        Align::Center => box_x + sub_sat_u32(box_w, line_w) / 2,
        Align::Right => box_x + sub_sat_u32(box_w, line_w),
    }
}

pub fn draw_wrapped_line(
    ctx: &mut LayoutCtx,
    doc: &Document,
    wt: &WrappedText,
    line_idx: usize,
    box_x: u32,
    box_w: u32,
    line_top_y: u32,
    line_h: u32,
    font_size: u32,
    color: Rgb,
    align: Align,
) {
    if line_idx >= wt.lines.len() {
        return;
    }
    let line = wt.lines[line_idx];
    let start_x = aligned_x(box_x, box_w, line.width_cpt, align);
    let fs = clamp_u32(font_size, 400, 14400);
    let eff_lh = max_u32(line_h, fs);
    let base_off = crate::rt_core::metrics::baseline_offset_cpt(FontId::Sans, fs, eff_lh);
    let baseline_y = line_top_y + base_off;
    let code_fs = code_font_size(fs);

    let r_start = line.runs_start as usize;
    let r_end = min_usize(r_start + line.runs_len as usize, wt.runs.len());
    let mut i = r_start;
    while i < r_end {
        let run = wt.runs[i];
        let rx = start_x + run.x_offset;
        if run.is_code {
            let pill_x = rx + CODE_OUTER_GAP;
            let pill_w = sub_sat_u32(run.width_cpt, 2 * CODE_OUTER_GAP);
            let pill_h = min_u32(eff_lh, fs + 2 * CODE_PAD_Y);
            let pill_y = line_top_y + sub_sat_u32(eff_lh, pill_h) / 2;
            ctx.emit_fill_rounded(pill_x, pill_y, pill_w, pill_h, 180, ctx.theme.surface, 255);
            ctx.emit_stroke_rounded(pill_x, pill_y, pill_w, pill_h, 180, 40, ctx.theme.border);
            ctx.emit_doc_slice(
                doc,
                pill_x + CODE_PAD_X,
                baseline_y,
                FontId::Mono,
                code_fs,
                ctx.theme.accent,
                run.text,
            );
        } else {
            ctx.emit_doc_slice(doc, rx, baseline_y, run.font, fs, color, run.text);
        }
        i += 1;
    }
}

pub fn draw_wrapped_text(
    ctx: &mut LayoutCtx,
    doc: &Document,
    wt: &WrappedText,
    box_x: u32,
    box_w: u32,
    start_y: u32,
    line_h: u32,
    font_size: u32,
    color: Rgb,
    align: Align,
) -> u32 {
    let mut y = start_y;
    let mut i: usize = 0;
    while i < wt.lines.len() {
        if y + line_h > ctx.page_h {
            break;
        }
        draw_wrapped_line(ctx, doc, wt, i, box_x, box_w, y, line_h, font_size, color, align);
        y += line_h;
        i += 1;
    }
    y
}
