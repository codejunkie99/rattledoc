// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{Block, ChartKind, ColSpec, Document, FontId};
use crate::rt_core::parser::fenced::{
    emit_block, is_md_sep_row, parse_blockquote, parse_callout, parse_callout_kind, parse_chart,
    parse_code_block, parse_cover, parse_gfm_table, parse_invoice, parse_kpi, parse_media_slot,
    parse_progress, parse_signature, parse_table, parse_timeline, parse_totals,
};
use crate::rt_core::parser::inline::parse_inline_spans;
use crate::rt_core::parser::util::{
    LineStep, append_bytes, clamp_col_count, eq_bytes, eq_ci, find_pipe_outside_code,
    is_block_start, next_line, numbered_item_offset, parse_u32_strict, starts_with, starts_with_ci,
    trim_slice,
};

fn parse_heading(doc: &mut Document, t: &[u8], to_col: bool) {
    let mut level: u8 = 1;
    let mut skip: usize = 2;
    if starts_with(t, b"#### ") {
        level = 3;
        skip = 5;
    } else if starts_with(t, b"### ") {
        level = 3;
        skip = 4;
    } else if starts_with(t, b"## ") {
        level = 2;
        skip = 3;
    }
    let text = trim_slice(&t[skip..t.len()]);
    let sr = parse_inline_spans(doc, text, FontId::SansBold);
    emit_block(
        doc,
        to_col,
        Block::Heading {
            level,
            spans_start: sr.start,
            spans_len: sr.len,
        },
    );
}

fn parse_bullet_list(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let items_start = doc.list_items.len() as u32;
    let mut cur = start;
    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if starts_with(t, b"- ") || starts_with(t, b"* ") {
            let item_raw = trim_slice(&t[2..t.len()]);
            let sr = parse_inline_spans(doc, item_raw, FontId::Sans);
            doc.list_items.push(sr);
            cur = ls.next;
        } else {
            break;
        }
    }
    let items_len = (doc.list_items.len() as u32) - items_start;
    if items_len > 0 {
        emit_block(
            doc,
            to_col,
            Block::BulletList {
                items_start,
                items_len,
            },
        );
    }
    cur
}

fn parse_numbered_list(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let items_start = doc.list_items.len() as u32;
    let mut cur = start;
    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        let off = numbered_item_offset(t);
        if off > 0 {
            let item_raw = trim_slice(&t[off..t.len()]);
            let sr = parse_inline_spans(doc, item_raw, FontId::Sans);
            doc.list_items.push(sr);
            cur = ls.next;
        } else {
            break;
        }
    }
    let items_len = (doc.list_items.len() as u32) - items_start;
    if items_len > 0 {
        emit_block(
            doc,
            to_col,
            Block::NumberedList {
                items_start,
                items_len,
            },
        );
    }
    cur
}

fn parse_paragraph(doc: &mut Document, input: &[u8], first: LineStep, to_col: bool) -> usize {
    let mut buf: Vec<u8> = Vec::new();
    let t0 = trim_slice(&input[first.start..first.end]);
    append_bytes(&mut buf, t0);
    let mut cur = first.next;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if is_block_start(t) {
            break;
        }
        if buf.len() > 0 {
            buf.push(b' ');
        }
        append_bytes(&mut buf, t);
        cur = ls.next;
    }

    let sr = parse_inline_spans(doc, buf.as_slice(), FontId::Sans);
    if sr.len > 0 {
        emit_block(
            doc,
            to_col,
            Block::Paragraph {
                spans_start: sr.start,
                spans_len: sr.len,
            },
        );
    }
    cur
}

fn parse_fenced_directive(
    doc: &mut Document,
    input: &[u8],
    ls: LineStep,
    t: &[u8],
    to_col: bool,
) -> usize {
    if eq_bytes(t, b":::") || eq_ci(t, b":::col") || starts_with_ci(t, b":::col ") {
        return ls.next;
    }
    if eq_ci(t, b":::cover") || starts_with_ci(t, b":::cover ") {
        return parse_cover(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::kpi") || starts_with_ci(t, b":::kpi ") {
        return parse_kpi(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::table") || starts_with_ci(t, b":::table ") {
        return parse_table(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::callout") || starts_with_ci(t, b":::callout ") {
        let arg = if t.len() > 10 {
            &t[10..t.len()]
        } else {
            &t[0..0]
        };
        let kind = parse_callout_kind(arg);
        return parse_callout(doc, input, ls.next, kind, to_col);
    }
    if eq_ci(t, b":::chart") || starts_with_ci(t, b":::chart ") {
        let arg = if t.len() > 8 {
            trim_slice(&t[8..t.len()])
        } else {
            &t[0..0]
        };
        let kind = if eq_ci(arg, b"hbar") {
            ChartKind::HBar
        } else if eq_ci(arg, b"line") {
            ChartKind::Line
        } else if eq_ci(arg, b"pie") || eq_ci(arg, b"donut") {
            ChartKind::Pie
        } else {
            ChartKind::Bar
        };
        return parse_chart(doc, input, ls.next, kind, to_col);
    }
    if eq_ci(t, b":::invoice") || starts_with_ci(t, b":::invoice ") {
        return parse_invoice(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::totals") || starts_with_ci(t, b":::totals ") {
        return parse_totals(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::progress") || starts_with_ci(t, b":::progress ") {
        return parse_progress(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::timeline") || starts_with_ci(t, b":::timeline ") {
        return parse_timeline(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::signature") || starts_with_ci(t, b":::signature ") {
        return parse_signature(doc, input, ls.next, to_col);
    }
    if eq_ci(t, b":::media") || starts_with_ci(t, b":::media ") {
        return parse_media_slot(doc, input, ls.next, to_col);
    }
    parse_paragraph(doc, input, ls, to_col)
}

fn parse_leaf_block(doc: &mut Document, input: &[u8], pos: usize, to_col: bool) -> usize
{
    let ls = next_line(input, pos);
    let t = trim_slice(&input[ls.start..ls.end]);
    if t.len() == 0 {
        return ls.next;
    }
    if eq_bytes(t, b"===") {
        if !to_col {
            doc.blocks.push(Block::PageBreak);
        }
        return ls.next;
    }
    if eq_bytes(t, b"---") {
        emit_block(doc, to_col, Block::Divider);
        return ls.next;
    }
    if starts_with(t, b"# ")
        || starts_with(t, b"## ")
        || starts_with(t, b"### ")
        || starts_with(t, b"#### ")
    {
        parse_heading(doc, t, to_col);
        return ls.next;
    }
    if starts_with(t, b"- ") || starts_with(t, b"* ") {
        return parse_bullet_list(doc, input, pos, to_col);
    }
    if numbered_item_offset(t) > 0 {
        return parse_numbered_list(doc, input, pos, to_col);
    }
    if starts_with(t, b"> ") || eq_bytes(t, b">") {
        return parse_blockquote(doc, input, pos, to_col);
    }
    if find_pipe_outside_code(t, 0) < t.len() && ls.next < input.len() {
        let ls2 = next_line(input, ls.next);
        let t2 = trim_slice(&input[ls2.start..ls2.end]);
        if is_md_sep_row(t2) {
            return parse_gfm_table(doc, input, pos, to_col);
        }
    }
    if starts_with(t, b"```") {
        return parse_code_block(doc, input, ls.next, &t[3..t.len()], to_col);
    }
    if starts_with(t, b":::") {
        return parse_fenced_directive(doc, input, ls, t, to_col);
    }
    parse_paragraph(doc, input, ls, to_col)
}

/// Parses `:::columns N` (depth 1 -> leaf blocks at depth <= 2; nested `:::columns` flattened safely).
fn parse_columns(doc: &mut Document, input: &[u8], start: usize, num_cols: u32) -> usize
{
    let empty_spec = ColSpec {
        blocks_start: 0,
        blocks_len: 0,
    };
    let mut specs = [empty_spec, empty_spec, empty_spec];
    let mut cur_col: usize = 0;
    let mut cur_start = doc.col_blocks.len() as u32;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if eq_ci(t, b":::col") || starts_with_ci(t, b":::col ") {
            if cur_col + 1 < num_cols as usize {
                specs[cur_col] = ColSpec {
                    blocks_start: cur_start,
                    blocks_len: (doc.col_blocks.len() as u32) - cur_start,
                };
                cur_col += 1;
                cur_start = doc.col_blocks.len() as u32;
            }
            cur = ls.next;
            continue;
        }
        if eq_ci(t, b":::columns") || starts_with_ci(t, b":::columns ") {
            cur = ls.next;
            continue;
        }
        cur = parse_leaf_block(doc, input, cur, true);
    }

    specs[cur_col] = ColSpec {
        blocks_start: cur_start,
        blocks_len: (doc.col_blocks.len() as u32) - cur_start,
    };
    let tail_start = doc.col_blocks.len() as u32;
    let mut j = cur_col + 1;
    while j < num_cols as usize {
        specs[j] = ColSpec {
            blocks_start: tail_start,
            blocks_len: 0,
        };
        j += 1;
    }

    let cols_start = doc.col_specs.len() as u32;
    let mut k: usize = 0;
    while k < num_cols as usize {
        doc.col_specs.push(specs[k]);
        k += 1;
    }
    doc.blocks.push(Block::Columns {
        cols_start,
        cols_len: num_cols,
    });
    cur
}

pub fn parse_body(doc: &mut Document, input: &[u8], start_pos: usize) {
    let mut pos = start_pos;
    while pos < input.len() {
        let ls = next_line(input, pos);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_ci(t, b":::columns") || starts_with_ci(t, b":::columns ") {
            let arg = if t.len() > 10 {
                &t[10..t.len()]
            } else {
                &t[0..0]
            };
            let p = parse_u32_strict(arg, 100);
            let n = if p.valid && !p.is_neg {
                clamp_col_count(p.val)
            } else {
                2
            };
            pos = parse_columns(doc, input, ls.next, n);
        } else {
            pos = parse_leaf_block(doc, input, pos, false);
        }
    }
}
