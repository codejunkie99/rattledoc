// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use crate::rt_core::model::{Document, FontId, InlineSpan, SpanRange};
use crate::rt_core::parser::util::{find_byte_from, find_double_star, find_triple_star, find_unescaped_byte};

fn is_escapable_md(b: u8) -> bool {
    b == b'*' || b == b'`' || b == b'\\' || b == b'|' || b == b'_' || b == b'[' || b == b']'
}

fn push_span(
    doc: &mut Document,
    raw: &[u8],
    start: usize,
    end: usize,
    font: FontId,
    is_code: bool,
) {
    if end <= start || end > raw.len() {
        return;
    }
    let text = doc.text.push_ascii_sanitized(&raw[start..end]);
    if text.len > 0 {
        doc.spans.push(InlineSpan {
            font,
            text,
            is_code,
        });
    }
}

/// Linear O(N) inline scanner for `***bold italic***`, `**bold**`, `*italic*`, `` `code` ``,
/// and backslash escapes (`\*`, `` \` ``, `\\`, `\|`).
/// Unmatched delimiters are emitted verbatim as literal text.
pub fn parse_inline_spans(doc: &mut Document, raw: &[u8], base_font: FontId) -> SpanRange {
    let start_span = doc.spans.len() as u32;
    let len = raw.len();
    let mut pos: usize = 0;
    let mut plain_start: usize = 0;
    let mut no_tick = false;
    let mut no_triple = false;
    let mut no_double = false;
    let mut no_single = false;

    while pos < len {
        let b = raw[pos];
        if b == b'\\' && pos + 1 < len && is_escapable_md(raw[pos + 1]) {
            push_span(doc, raw, plain_start, pos, base_font, false);
            push_span(doc, raw, pos + 1, pos + 2, base_font, false);
            pos += 2;
            plain_start = pos;
        } else if b == b'`' && !no_tick {
            let close = find_byte_from(raw, pos + 1, b'`');
            if close < len {
                if close > pos + 1 {
                    push_span(doc, raw, plain_start, pos, base_font, false);
                    push_span(doc, raw, pos + 1, close, FontId::Mono, true);
                    pos = close + 1;
                    plain_start = pos;
                } else {
                    pos += 1;
                }
            } else {
                no_tick = true;
                pos += 1;
            }
        } else if b == b'*'
            && pos + 2 < len
            && raw[pos + 1] == b'*'
            && raw[pos + 2] == b'*'
            && !no_triple
        {
            let close = find_triple_star(raw, pos + 3);
            if close < len {
                if close > pos + 3 {
                    push_span(doc, raw, plain_start, pos, base_font, false);
                    push_span(doc, raw, pos + 3, close, FontId::SansBold, false);
                    pos = close + 3;
                    plain_start = pos;
                } else {
                    pos += 1;
                }
            } else {
                no_triple = true;
                pos += 1;
            }
        } else if b == b'*' && pos + 1 < len && raw[pos + 1] == b'*' && !no_double {
            let close = find_double_star(raw, pos + 2);
            if close < len {
                if close > pos + 2 {
                    push_span(doc, raw, plain_start, pos, base_font, false);
                    push_span(doc, raw, pos + 2, close, FontId::SansBold, false);
                    pos = close + 2;
                    plain_start = pos;
                } else {
                    pos += 1;
                }
            } else {
                no_double = true;
                pos += 1;
            }
        } else if b == b'*'
            && pos + 1 < len
            && raw[pos + 1] != b' '
            && raw[pos + 1] != b'*'
            && !no_single
        {
            let close = find_unescaped_byte(raw, pos + 1, b'*');
            if close < len {
                if close > pos + 1 {
                    push_span(doc, raw, plain_start, pos, base_font, false);
                    push_span(doc, raw, pos + 1, close, FontId::SansItalic, false);
                    pos = close + 1;
                    plain_start = pos;
                } else {
                    pos += 1;
                }
            } else {
                no_single = true;
                pos += 1;
            }
        } else {
            pos += 1;
        }
    }

    push_span(doc, raw, plain_start, len, base_font, false);
    let end_span = doc.spans.len() as u32;
    SpanRange {
        start: start_span,
        len: end_span - start_span,
    }
}
