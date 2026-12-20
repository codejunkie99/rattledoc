// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{
    Align, Block, CalloutKind, ChartBar, ChartKind, Document, FontId, KpiItem, KpiTone,
    ProgressItem, Rgb, SignatureParty, SpanRange, TextSlice, TimelineItem, TotalRow,
};
use crate::rt_core::parser::inline::parse_inline_spans;
use crate::rt_core::parser::util::{
    ByteRange, append_bytes, eq_bytes, eq_ci, find_byte_from, find_pipe_outside_code,
    is_fence_line, next_line, parse_hex_rgb, parse_u32_strict, split_key_val, split_pipes_4,
    starts_with, starts_with_ci, trim_bounds, trim_slice,
};

pub fn emit_block(doc: &mut Document, to_col: bool, b: Block) {
    if to_col {
        doc.col_blocks.push(b);
    } else {
        doc.blocks.push(b);
    }
}

pub fn parse_cover(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let mut badge = TextSlice::EMPTY;
    let mut title = TextSlice::EMPTY;
    let mut subtitle = TextSlice::EMPTY;
    let mut meta = TextSlice::EMPTY;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        let kv = split_key_val(t);
        if kv.found {
            let k = &t[kv.k_start..kv.k_end];
            let v = &t[kv.v_start..kv.v_end];
            if eq_ci(k, b"badge") {
                badge = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"title") {
                title = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"subtitle") {
                subtitle = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"meta") {
                meta = doc.text.push_ascii_sanitized(v);
            }
        }
        cur = ls.next;
    }

    emit_block(
        doc,
        to_col,
        Block::Cover {
            badge,
            title,
            subtitle,
            meta,
        },
    );
    cur
}

fn parse_kpi_tone(s: &[u8]) -> KpiTone {
    if eq_ci(s, b"up") {
        KpiTone::Up
    } else if eq_ci(s, b"down") {
        KpiTone::Down
    } else {
        KpiTone::Neutral
    }
}

pub fn parse_kpi(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let items_start = doc.kpi_items.len() as u32;
    let mut count: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 && count < 4 {
            let p = split_pipes_4(t);
            if p.count >= 2 {
                let r0 = p.parts[0];
                let r1 = p.parts[1];
                let label = doc.text.push_ascii_sanitized(&t[r0.start..r0.end]);
                let value = doc.text.push_ascii_sanitized(&t[r1.start..r1.end]);
                let delta = if p.count >= 3 {
                    let r2 = p.parts[2];
                    doc.text.push_ascii_sanitized(&t[r2.start..r2.end])
                } else {
                    TextSlice::EMPTY
                };
                let tone = if p.count >= 4 {
                    let r3 = p.parts[3];
                    parse_kpi_tone(&t[r3.start..r3.end])
                } else {
                    KpiTone::Neutral
                };
                doc.kpi_items.push(KpiItem {
                    label,
                    value,
                    delta,
                    tone,
                });
                count += 1;
            }
        }
        cur = ls.next;
    }

    if count > 0 {
        emit_block(
            doc,
            to_col,
            Block::KpiRow {
                start: items_start,
                len: count,
            },
        );
    }
    cur
}

fn parse_align_tok(tok: &[u8]) -> Align {
    let t = trim_slice(tok);
    if eq_ci(t, b"c") || eq_ci(t, b"center") {
        Align::Center
    } else if eq_ci(t, b"r") || eq_ci(t, b"right") {
        Align::Right
    } else {
        Align::Left
    }
}

fn parse_align_list(val: &[u8], out: &mut Vec<Align>) {
    let mut cur: usize = 0;
    let len = val.len();
    while cur <= len && out.len() < 32 {
        let comma = find_byte_from(val, cur, b',');
        out.push(parse_align_tok(&val[cur..comma]));
        if comma >= len {
            break;
        }
        cur = comma + 1;
    }
}

pub fn is_md_sep_row(line: &[u8]) -> bool {
    let mut has_dash = false;
    let mut i: usize = 0;
    while i < line.len() {
        let b = line[i];
        if b == b'-' {
            has_dash = true;
        } else if b != b'|' && b != b':' && b != b' ' && b != b'\t' {
            return false;
        }
        i += 1;
    }
    has_dash
}

fn strip_outer_pipes(t: &[u8]) -> &[u8] {
    if t.len() >= 2 && t[0] == b'|' && t[t.len() - 1] == b'|' {
        &t[1..t.len() - 1]
    } else if t.len() >= 1 && t[0] == b'|' {
        &t[1..t.len()]
    } else {
        t
    }
}

fn collect_pipe_cells(line: &[u8], out: &mut Vec<ByteRange>) {
    let mut cur: usize = 0;
    let len = line.len();
    while out.len() < 32 {
        let pipe = find_pipe_outside_code(line, cur);
        let tr = trim_bounds(&line[cur..pipe]);
        out.push(ByteRange {
            start: cur + tr.start,
            end: cur + tr.end,
        });
        if pipe >= len {
            break;
        }
        cur = pipe + 1;
    }
}

fn parse_md_sep_aligns(sep_line: &[u8], out: &mut Vec<Align>) {
    let inner = strip_outer_pipes(sep_line);
    let mut cells: Vec<ByteRange> = Vec::new();
    collect_pipe_cells(inner, &mut cells);
    let mut i: usize = 0;
    while i < cells.len() && out.len() < 32 {
        let r = cells[i];
        let seg = &inner[r.start..r.end];
        let left_c = seg.len() > 0 && seg[0] == b':';
        let right_c = seg.len() > 0 && seg[seg.len() - 1] == b':';
        if left_c && right_c {
            out.push(Align::Center);
        } else if right_c {
            out.push(Align::Right);
        } else {
            out.push(Align::Left);
        }
        i += 1;
    }
}

fn push_table_row(
    doc: &mut Document,
    line: &[u8],
    cells: &[ByteRange],
    cols: usize,
    is_header: bool,
) {
    let base_font = if is_header {
        FontId::SansBold
    } else {
        FontId::Sans
    };
    let mut c: usize = 0;
    while c < cols {
        if c < cells.len() {
            let r = cells[c];
            let sr = parse_inline_spans(doc, &line[r.start..r.end], base_font);
            doc.table_cells.push(sr);
        } else {
            doc.table_cells.push(SpanRange::EMPTY);
        }
        c += 1;
    }
}

pub fn parse_table(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let cells_start = doc.table_cells.len() as u32;
    let mut raw_aligns: Vec<Align> = Vec::new();
    let mut cells_buf: Vec<ByteRange> = Vec::new();
    let mut cols: u32 = 0;
    let mut rows: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() == 0 {
            cur = ls.next;
            continue;
        }
        if rows == 0 && starts_with_ci(t, b"align:") {
            raw_aligns.truncate(0);
            parse_align_list(&t[6..t.len()], &mut raw_aligns);
            cur = ls.next;
            continue;
        }
        if is_md_sep_row(t) && raw_aligns.len() == 0 {
            parse_md_sep_aligns(t, &mut raw_aligns);
            cur = ls.next;
            continue;
        }
        if find_pipe_outside_code(t, 0) < t.len() && !is_md_sep_row(t) {
            let inner = strip_outer_pipes(t);
            cells_buf.truncate(0);
            collect_pipe_cells(inner, &mut cells_buf);
            if cells_buf.len() > 0 {
                if cols == 0 {
                    cols = cells_buf.len() as u32;
                }
                push_table_row(doc, inner, cells_buf.as_slice(), cols as usize, rows == 0);
                rows += 1;
            }
        }
        cur = ls.next;
    }

    if cols > 0 && rows > 0 {
        let aligns_start = doc.table_aligns.len() as u32;
        let mut i: usize = 0;
        while i < cols as usize {
            let al = if i < raw_aligns.len() {
                raw_aligns[i]
            } else {
                Align::Left
            };
            doc.table_aligns.push(al);
            i += 1;
        }
        emit_block(
            doc,
            to_col,
            Block::Table {
                cols,
                rows,
                cells_start,
                aligns_start,
                aligns_len: cols,
            },
        );
    }
    cur
}

/// Parses a standard GitHub-Flavored Markdown table (`| A | B |\n|---|---|\n| 1 | 2 |`).
pub fn parse_gfm_table(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let cells_start = doc.table_cells.len() as u32;
    let mut raw_aligns: Vec<Align> = Vec::new();
    let mut cells_buf: Vec<ByteRange> = Vec::new();
    let mut cols: u32 = 0;
    let mut rows: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if t.len() == 0 || is_fence_line(t) || find_pipe_outside_code(t, 0) >= t.len() {
            break;
        }
        if is_md_sep_row(t) {
            if raw_aligns.len() == 0 {
                parse_md_sep_aligns(t, &mut raw_aligns);
            }
            cur = ls.next;
            continue;
        }
        let inner = strip_outer_pipes(t);
        cells_buf.truncate(0);
        collect_pipe_cells(inner, &mut cells_buf);
        if cells_buf.len() == 0 {
            break;
        }
        if cols == 0 {
            cols = cells_buf.len() as u32;
        }
        push_table_row(doc, inner, cells_buf.as_slice(), cols as usize, rows == 0);
        rows += 1;
        cur = ls.next;
    }

    if cols > 0 && rows > 0 {
        let aligns_start = doc.table_aligns.len() as u32;
        let mut i: usize = 0;
        while i < cols as usize {
            let al = if i < raw_aligns.len() {
                raw_aligns[i]
            } else {
                Align::Left
            };
            doc.table_aligns.push(al);
            i += 1;
        }
        emit_block(
            doc,
            to_col,
            Block::Table {
                cols,
                rows,
                cells_start,
                aligns_start,
                aligns_len: cols,
            },
        );
    }
    cur
}

/// Parses consecutive Markdown blockquote lines (`> ...`) into a styled `CalloutKind::Quote`.
pub fn parse_blockquote(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let mut body: Vec<u8> = Vec::new();
    let mut cur = start;
    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if starts_with(t, b"> ") {
            let rest = trim_slice(&t[2..t.len()]);
            if rest.len() > 0 {
                if body.len() > 0 {
                    body.push(b' ');
                }
                append_bytes(&mut body, rest);
            }
            cur = ls.next;
        } else if eq_bytes(t, b">") {
            cur = ls.next;
        } else {
            break;
        }
    }
    let sr = parse_inline_spans(doc, body.as_slice(), FontId::SansItalic);
    if sr.len > 0 {
        emit_block(
            doc,
            to_col,
            Block::Callout {
                kind: CalloutKind::Quote,
                title: TextSlice::EMPTY,
                spans_start: sr.start,
                spans_len: sr.len,
            },
        );
    }
    cur
}

pub fn parse_callout_kind(arg: &[u8]) -> CalloutKind {
    let t = trim_slice(arg);
    if eq_ci(t, b"warn") || eq_ci(t, b"warning") {
        CalloutKind::Warn
    } else if eq_ci(t, b"success") {
        CalloutKind::Success
    } else if eq_ci(t, b"quote") {
        CalloutKind::Quote
    } else {
        CalloutKind::Info
    }
}

pub fn parse_callout(
    doc: &mut Document,
    input: &[u8],
    start: usize,
    kind: CalloutKind,
    to_col: bool,
) -> usize {
    let mut title = TextSlice::EMPTY;
    let mut has_title = false;
    let mut body: Vec<u8> = Vec::new();
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            if !has_title && body.len() == 0 && starts_with_ci(t, b"title:") {
                title = doc.text.push_ascii_sanitized(trim_slice(&t[6..t.len()]));
                has_title = true;
            } else {
                if body.len() > 0 {
                    body.push(b' ');
                }
                append_bytes(&mut body, t);
            }
        }
        cur = ls.next;
    }

    let sr = parse_inline_spans(doc, body.as_slice(), FontId::Sans);
    emit_block(
        doc,
        to_col,
        Block::Callout {
            kind,
            title,
            spans_start: sr.start,
            spans_len: sr.len,
        },
    );
    cur
}

pub fn parse_code_block(
    doc: &mut Document,
    input: &[u8],
    start: usize,
    lang_raw: &[u8],
    to_col: bool,
) -> usize {
    let lang = doc.text.push_ascii_sanitized(trim_slice(lang_raw));
    let lines_start = doc.code_lines.len() as u32;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let raw_line = &input[ls.start..ls.end];
        if eq_bytes(trim_slice(raw_line), b"```") {
            cur = ls.next;
            break;
        }
        let slice = doc.text.push_ascii_sanitized(raw_line);
        doc.code_lines.push(slice);
        cur = ls.next;
    }

    let lines_len = (doc.code_lines.len() as u32) - lines_start;
    emit_block(
        doc,
        to_col,
        Block::CodeBlock {
            lang,
            lines_start,
            lines_len,
        },
    );
    cur
}

fn push_chart_bar(doc: &mut Document, t: &[u8]) -> u32 {
    let p = split_pipes_4(t);
    if p.count < 2 {
        return 0;
    }
    let r0 = p.parts[0];
    let r1 = p.parts[1];
    let label = doc.text.push_ascii_sanitized(&t[r0.start..r0.end]);
    let parsed = parse_u32_strict(&t[r1.start..r1.end], 2000000000);
    let value = if parsed.valid && !parsed.is_neg {
        parsed.val
    } else {
        0
    };
    let mut has_color = false;
    let mut color = Rgb::BLACK;
    if p.count >= 3 {
        let r2 = p.parts[2];
        let rgb = parse_hex_rgb(&t[r2.start..r2.end]);
        if rgb.valid {
            has_color = true;
            color = rgb.color;
        }
    }
    doc.chart_bars.push(ChartBar {
        label,
        value,
        has_color,
        color,
    });
    value
}

pub fn parse_chart(
    doc: &mut Document,
    input: &[u8],
    start: usize,
    kind: ChartKind,
    to_col: bool,
) -> usize {
    let bars_start = doc.chart_bars.len() as u32;
    let mut title = TextSlice::EMPTY;
    let mut unit = TextSlice::EMPTY;
    let mut explicit_max: u32 = 0;
    let mut observed_max: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            if starts_with_ci(t, b"title:") {
                title = doc.text.push_ascii_sanitized(trim_slice(&t[6..t.len()]));
            } else if starts_with_ci(t, b"unit:") {
                unit = doc.text.push_ascii_sanitized(trim_slice(&t[5..t.len()]));
            } else if starts_with_ci(t, b"max:") {
                let p = parse_u32_strict(trim_slice(&t[4..t.len()]), 2000000000);
                if p.valid && !p.is_neg {
                    explicit_max = p.val;
                }
            } else if find_byte_from(t, 0, b'|') < t.len() {
                let v = push_chart_bar(doc, t);
                if v > observed_max {
                    observed_max = v;
                }
            }
        }
        cur = ls.next;
    }

    let bars_len = (doc.chart_bars.len() as u32) - bars_start;
    if bars_len > 0 {
        let mut max_val = if explicit_max > observed_max {
            explicit_max
        } else {
            observed_max
        };
        if max_val == 0 {
            max_val = 1;
        }
        emit_block(
            doc,
            to_col,
            Block::Chart {
                kind,
                title,
                unit,
                max_val,
                bars_start,
                bars_len,
            },
        );
    }
    cur
}

fn push_addr_lines(doc: &mut Document, val: &[u8]) -> SpanRange {
    let start = doc.addr_lines.len() as u32;
    let mut cur: usize = 0;
    let len = val.len();
    while cur <= len {
        let semi = find_byte_from(val, cur, b';');
        let seg = trim_slice(&val[cur..semi]);
        if seg.len() > 0 {
            let s = doc.text.push_ascii_sanitized(seg);
            doc.addr_lines.push(s);
        }
        if semi >= len {
            break;
        }
        cur = semi + 1;
    }
    SpanRange {
        start,
        len: (doc.addr_lines.len() as u32) - start,
    }
}

pub fn parse_invoice(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let mut number = TextSlice::EMPTY;
    let mut issued = TextSlice::EMPTY;
    let mut due = TextSlice::EMPTY;
    let mut currency = TextSlice::EMPTY;
    let mut from_range = SpanRange::EMPTY;
    let mut to_range = SpanRange::EMPTY;
    let mut terms = TextSlice::EMPTY;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        let kv = split_key_val(t);
        if kv.found {
            let k = &t[kv.k_start..kv.k_end];
            let v = &t[kv.v_start..kv.v_end];
            if eq_ci(k, b"number") {
                number = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"issued") {
                issued = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"due") {
                due = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"currency") {
                currency = doc.text.push_ascii_sanitized(v);
            } else if eq_ci(k, b"from") {
                from_range = push_addr_lines(doc, v);
            } else if eq_ci(k, b"to") {
                to_range = push_addr_lines(doc, v);
            } else if eq_ci(k, b"terms") {
                terms = doc.text.push_ascii_sanitized(v);
            }
        }
        cur = ls.next;
    }

    if currency.is_empty() {
        currency = doc.text.push_ascii_sanitized(b"$");
    }
    emit_block(
        doc,
        to_col,
        Block::InvoiceHeader {
            number,
            issued,
            due,
            currency,
            from_start: from_range.start,
            from_len: from_range.len,
            to_start: to_range.start,
            to_len: to_range.len,
            terms,
        },
    );
    cur
}

pub fn parse_totals(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let rows_start = doc.total_rows.len() as u32;
    let mut has_prev = false;
    let mut prev = TotalRow {
        label: TextSlice::EMPTY,
        amount: TextSlice::EMPTY,
        is_grand: false,
    };
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            let p = split_pipes_4(t);
            if p.count >= 2 {
                if has_prev {
                    doc.total_rows.push(prev);
                }
                let r0 = p.parts[0];
                let r1 = p.parts[1];
                prev = TotalRow {
                    label: doc.text.push_ascii_sanitized(&t[r0.start..r0.end]),
                    amount: doc.text.push_ascii_sanitized(&t[r1.start..r1.end]),
                    is_grand: false,
                };
                has_prev = true;
            }
        }
        cur = ls.next;
    }

    if has_prev {
        doc.total_rows.push(TotalRow {
            label: prev.label,
            amount: prev.amount,
            is_grand: true,
        });
    }
    let rows_len = (doc.total_rows.len() as u32) - rows_start;
    if rows_len > 0 {
        emit_block(
            doc,
            to_col,
            Block::TotalsBox {
                rows_start,
                rows_len,
            },
        );
    }
    cur
}

pub fn parse_progress(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let items_start = doc.progress_items.len() as u32;
    let mut title = TextSlice::EMPTY;
    let mut count: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            let p = split_pipes_4(t);
            if p.count >= 2 && count < 10 {
                let r0 = p.parts[0];
                let r1 = p.parts[1];
                let label = doc.text.push_ascii_sanitized(&t[r0.start..r0.end]);
                let vp = parse_u32_strict(&t[r1.start..r1.end], 1000000);
                let value = if vp.valid && !vp.is_neg { vp.val } else { 0 };
                let mut max_val: u32 = 100;
                if p.count >= 3 {
                    let r2 = p.parts[2];
                    let mp = parse_u32_strict(&t[r2.start..r2.end], 1000000);
                    if mp.valid && !mp.is_neg && mp.val > 0 {
                        max_val = mp.val;
                    }
                }
                let mut right_label = TextSlice::EMPTY;
                let mut has_color = false;
                let mut color = Rgb::BLACK;
                if p.count >= 4 {
                    let r3 = p.parts[3];
                    let s3 = &t[r3.start..r3.end];
                    let hex = parse_hex_rgb(s3);
                    if hex.valid {
                        has_color = true;
                        color = hex.color;
                    } else {
                        right_label = doc.text.push_ascii_sanitized(s3);
                    }
                }
                doc.progress_items.push(ProgressItem {
                    label,
                    value,
                    max_val,
                    right_label,
                    has_color,
                    color,
                });
                count += 1;
            } else {
                let kv = split_key_val(t);
                if kv.found {
                    let k = &t[kv.k_start..kv.k_end];
                    let v = &t[kv.v_start..kv.v_end];
                    if eq_ci(k, b"title") {
                        title = doc.text.push_ascii_sanitized(v);
                    }
                }
            }
        }
        cur = ls.next;
    }

    let items_len = (doc.progress_items.len() as u32) - items_start;
    if items_len > 0 {
        emit_block(
            doc,
            to_col,
            Block::Progress {
                title,
                items_start,
                items_len,
            },
        );
    }
    cur
}

pub fn parse_timeline(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let items_start = doc.timeline_items.len() as u32;
    let mut title = TextSlice::EMPTY;
    let mut count: u32 = 0;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            let p = split_pipes_4(t);
            if p.count >= 2 && count < 12 {
                let r0 = p.parts[0];
                let r1 = p.parts[1];
                let date = doc.text.push_ascii_sanitized(&t[r0.start..r0.end]);
                let item_title = doc.text.push_ascii_sanitized(&t[r1.start..r1.end]);
                let detail = if p.count >= 3 {
                    let r2 = p.parts[2];
                    doc.text.push_ascii_sanitized(&t[r2.start..r2.end])
                } else {
                    TextSlice::EMPTY
                };
                doc.timeline_items.push(TimelineItem {
                    date,
                    title: item_title,
                    detail,
                });
                count += 1;
            } else {
                let kv = split_key_val(t);
                if kv.found {
                    let k = &t[kv.k_start..kv.k_end];
                    let v = &t[kv.v_start..kv.v_end];
                    if eq_ci(k, b"title") {
                        title = doc.text.push_ascii_sanitized(v);
                    }
                }
            }
        }
        cur = ls.next;
    }

    let items_len = (doc.timeline_items.len() as u32) - items_start;
    if items_len > 0 {
        emit_block(
            doc,
            to_col,
            Block::Timeline {
                title,
                items_start,
                items_len,
            },
        );
    }
    cur
}

pub fn parse_signature(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let empty_party = SignatureParty {
        name: TextSlice::EMPTY,
        role: TextSlice::EMPTY,
        date: TextSlice::EMPTY,
    };
    let mut left = empty_party;
    let mut right = empty_party;
    let mut has_left = false;
    let mut has_right = false;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        if t.len() > 0 {
            let p = split_pipes_4(t);
            let r0 = p.parts[0];
            let party = SignatureParty {
                name: doc.text.push_ascii_sanitized(&t[r0.start..r0.end]),
                role: if p.count >= 2 {
                    let r1 = p.parts[1];
                    doc.text.push_ascii_sanitized(&t[r1.start..r1.end])
                } else {
                    TextSlice::EMPTY
                },
                date: if p.count >= 3 {
                    let r2 = p.parts[2];
                    doc.text.push_ascii_sanitized(&t[r2.start..r2.end])
                } else {
                    TextSlice::EMPTY
                },
            };
            if !has_left {
                left = party;
                has_left = true;
            } else if !has_right {
                right = party;
                has_right = true;
            }
        }
        cur = ls.next;
    }

    if has_left {
        emit_block(
            doc,
            to_col,
            Block::Signature {
                left,
                right,
                has_right,
            },
        );
    }
    cur
}

pub fn parse_media_slot(doc: &mut Document, input: &[u8], start: usize, to_col: bool) -> usize {
    let mut slot_id: u32 = 0;
    let mut width_cpt: u32 = 24000;
    let mut height_cpt: u32 = 14000;
    let mut align = Align::Center;
    let mut caption = TextSlice::EMPTY;
    let mut cur = start;

    while cur < input.len() {
        let ls = next_line(input, cur);
        let t = trim_slice(&input[ls.start..ls.end]);
        if eq_bytes(t, b":::") {
            cur = ls.next;
            break;
        }
        if is_fence_line(t) {
            break;
        }
        let kv = split_key_val(t);
        if kv.found {
            let k = &t[kv.k_start..kv.k_end];
            let v = &t[kv.v_start..kv.v_end];
            if eq_ci(k, b"id") {
                let p = parse_u32_strict(v, 100000);
                if p.valid && !p.is_neg {
                    slot_id = p.val;
                }
            } else if eq_ci(k, b"width") {
                let p = parse_u32_strict(v, 2000);
                if p.valid && !p.is_neg && p.val >= 20 {
                    width_cpt = p.val * 100;
                }
            } else if eq_ci(k, b"height") {
                let p = parse_u32_strict(v, 2000);
                if p.valid && !p.is_neg && p.val >= 20 {
                    height_cpt = p.val * 100;
                }
            } else if eq_ci(k, b"align") {
                if eq_ci(v, b"left") {
                    align = Align::Left;
                } else if eq_ci(v, b"right") {
                    align = Align::Right;
                } else {
                    align = Align::Center;
                }
            } else if eq_ci(k, b"caption") {
                caption = doc.text.push_ascii_sanitized(v);
            }
        }
        cur = ls.next;
    }

    emit_block(
        doc,
        to_col,
        Block::MediaSlot {
            slot_id,
            width_cpt,
            height_cpt,
            align,
            caption,
        },
    );
    cur
}
