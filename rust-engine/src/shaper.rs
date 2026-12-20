//! Pure-Rust zero-dependency visual text shaper for complex scripts in PDF 1.4:
//! - Arabic contextual letter joining (Isolated / Final / Initial / Medial via Presentation Forms-B)
//!   + Lam-Alef ligatures (`لا`, `لأ`, `لإ`, `لآ`) + RTL visual ordering (preserving LTR digits).
//! - Hebrew RTL visual ordering (preserving LTR digits).
//! - Devanagari short-i matra (`ि` U+093F) visual reordering before its consonant / conjunct cluster.
//! Each output `ShapedChar` carries `(render_cp, tounicode_cp)` so PDF glyph lookup uses the shaped
//! presentation form while `/ToUnicode` preserves original searchable Unicode characters.

use std::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapedChar {
    /// Codepoint to look up in the font's `cmap` (may be Arabic Presentation Form-B).
    pub render_cp: u32,
    /// Original logical Unicode codepoint for `/ToUnicode` text extraction.
    pub unicode_cp: u32,
}

#[inline]
fn is_arabic_letter(c: char) -> bool {
    let u = c as u32;
    (0x0621..=0x064A).contains(&u)
}

#[inline]
fn is_hebrew_letter(c: char) -> bool {
    let u = c as u32;
    (0x0590..=0x05FF).contains(&u)
}

#[inline]
fn is_rtl_strong(c: char) -> bool {
    is_arabic_letter(c) || is_hebrew_letter(c) || matches!(c as u32, 0x0600..=0x06FF)
}

#[inline]
fn is_devanagari_consonant(c: char) -> bool {
    let u = c as u32;
    (0x0915..=0x0939).contains(&u) || (0x0958..=0x095F).contains(&u)
}

/// Arabic Presentation Forms-B table: (isolated, final, initial, medial). `0` = form does not exist (right-joining only).
fn arabic_forms(c: char) -> Option<(u32, u32, u32, u32)> {
    let entry = match c {
        '\u{0621}' => (0xFE80, 0xFE80, 0, 0),       // HAMZA
        '\u{0622}' => (0xFE81, 0xFE82, 0, 0),       // ALEF WITH MADDA
        '\u{0623}' => (0xFE83, 0xFE84, 0, 0),       // ALEF WITH HAMZA ABOVE
        '\u{0624}' => (0xFE85, 0xFE86, 0, 0),       // WAW WITH HAMZA
        '\u{0625}' => (0xFE87, 0xFE88, 0, 0),       // ALEF WITH HAMZA BELOW
        '\u{0626}' => (0xFE89, 0xFE8A, 0xFE8B, 0xFE8C), // YEH WITH HAMZA
        '\u{0627}' => (0xFE8D, 0xFE8E, 0, 0),       // ALEF
        '\u{0628}' => (0xFE8F, 0xFE90, 0xFE91, 0xFE92), // BEH
        '\u{0629}' => (0xFE93, 0xFE94, 0, 0),       // TEH MARBUTA
        '\u{062A}' => (0xFE95, 0xFE96, 0xFE97, 0xFE98), // TEH
        '\u{062B}' => (0xFE99, 0xFE9A, 0xFE9B, 0xFE9C), // THEH
        '\u{062C}' => (0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0), // JEEM
        '\u{062D}' => (0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4), // HAH
        '\u{062E}' => (0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8), // KHAH
        '\u{062F}' => (0xFEA9, 0xFEAA, 0, 0),       // DAL
        '\u{0630}' => (0xFEAB, 0xFEAC, 0, 0),       // THAL
        '\u{0631}' => (0xFEAD, 0xFEAE, 0, 0),       // REH
        '\u{0632}' => (0xFEAF, 0xFEB0, 0, 0),       // ZAIN
        '\u{0633}' => (0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4), // SEEN
        '\u{0634}' => (0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8), // SHEEN
        '\u{0635}' => (0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC), // SAD
        '\u{0636}' => (0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0), // DAD
        '\u{0637}' => (0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4), // TAH
        '\u{0638}' => (0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8), // ZAH
        '\u{0639}' => (0xFEC9, 0xFECA, 0xFECB, 0xFECC), // AIN
        '\u{063A}' => (0xFECD, 0xFECE, 0xFECF, 0xFED0), // GHAIN
        '\u{0641}' => (0xFED1, 0xFED2, 0xFED3, 0xFED4), // FEH
        '\u{0642}' => (0xFED5, 0xFED6, 0xFED7, 0xFED8), // QAF
        '\u{0643}' => (0xFED9, 0xFEDA, 0xFEDB, 0xFEDC), // KAF
        '\u{0644}' => (0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0), // LAM
        '\u{0645}' => (0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4), // MEEM
        '\u{0646}' => (0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8), // NOON
        '\u{0647}' => (0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC), // HEH
        '\u{0648}' => (0xFEED, 0xFEEE, 0, 0),       // WAW
        '\u{0649}' => (0xFEEF, 0xFEF0, 0, 0),       // ALEF MAKSURA
        '\u{064A}' => (0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4), // YEH
        _ => return None,
    };
    Some(entry)
}

fn can_join_next(c: char) -> bool {
    arabic_forms(c).map(|(_, _, init, _)| init != 0).unwrap_or(false)
}

fn can_join_prev(c: char) -> bool {
    arabic_forms(c).map(|(_, fin, _, _)| fin != 0).unwrap_or(false) && c != '\u{0621}'
}

fn lam_alef_ligature(alef: char, joined_prev: bool) -> Option<u32> {
    match alef {
        '\u{0622}' => Some(if joined_prev { 0xFEF6 } else { 0xFEF5 }),
        '\u{0623}' => Some(if joined_prev { 0xFEF8 } else { 0xFEF7 }),
        '\u{0625}' => Some(if joined_prev { 0xFEFA } else { 0xFEF9 }),
        '\u{0627}' => Some(if joined_prev { 0xFEFC } else { 0xFEFB }),
        _ => None,
    }
}

/// Reorders Devanagari short-i matra (`ि` U+093F) visually left of its consonant cluster (`C (् C)*`).
fn shape_devanagari(chars: &[char]) -> Vec<ShapedChar> {
    let mut out: Vec<ShapedChar> = Vec::with_capacity(chars.len());
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\u{093F}' && !out.is_empty() {
            // Walk back across preceding consonant (+ optional nukta) and any halant-linked conjuncts
            let mut insert_at = out.len();
            if insert_at > 0 && out[insert_at - 1].unicode_cp == 0x093C {
                insert_at -= 1; // nukta
            }
            if insert_at > 0 && char::from_u32(out[insert_at - 1].unicode_cp).map(is_devanagari_consonant).unwrap_or(false) {
                insert_at -= 1;
                // Walk back over any `C + halant (U+094D)` prefixes forming a conjunct
                while insert_at >= 2
                    && out[insert_at - 1].unicode_cp == 0x094D
                    && char::from_u32(out[insert_at - 2].unicode_cp).map(is_devanagari_consonant).unwrap_or(false)
                {
                    insert_at -= 2;
                }
            }
            out.insert(insert_at, ShapedChar { render_cp: 0x093F, unicode_cp: 0x093F });
        } else {
            out.push(ShapedChar { render_cp: ch as u32, unicode_cp: ch as u32 });
        }
        i += 1;
    }
    out
}

/// Applies Arabic contextual joining + Lam-Alef ligatures on a logical run, then visually orders RTL runs.
fn shape_rtl_and_arabic(chars: &[char]) -> Vec<ShapedChar> {
    // 1. Contextual Arabic joining in logical order
    let mut logical: Vec<ShapedChar> = Vec::with_capacity(chars.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if let Some((iso, fin, init, med)) = arabic_forms(c) {
            let prev_joins = i > 0 && can_join_next(chars[i - 1]);
            // Check Lam-Alef ligature
            if c == '\u{0644}' && i + 1 < chars.len() {
                if let Some(lig) = lam_alef_ligature(chars[i + 1], prev_joins) {
                    logical.push(ShapedChar { render_cp: lig, unicode_cp: 0x0644 });
                    i += 2;
                    continue;
                }
            }
            let next_joins = i + 1 < chars.len() && can_join_prev(chars[i + 1]);
            let form = match (prev_joins, next_joins) {
                (true, true) if med != 0 => med,
                (true, _) if fin != 0 => fin,
                (false, true) if init != 0 => init,
                _ => iso,
            };
            logical.push(ShapedChar { render_cp: form, unicode_cp: c as u32 });
        } else {
            logical.push(ShapedChar { render_cp: c as u32, unicode_cp: c as u32 });
        }
        i += 1;
    }

    // 2. Visually reverse RTL runs (keeping embedded ASCII numbers & Latin words LTR)
    let mut out: Vec<ShapedChar> = Vec::with_capacity(logical.len());
    let mut pos = 0usize;
    while pos < logical.len() {
        let ch = char::from_u32(logical[pos].unicode_cp).unwrap_or(' ');
        if is_rtl_strong(ch) {
            let start = pos;
            let mut end = pos + 1;
            while end < logical.len() {
                let c2 = char::from_u32(logical[end].unicode_cp).unwrap_or(' ');
                if is_rtl_strong(c2) {
                    end += 1;
                } else if c2.is_ascii_digit() {
                    // Include formatted numbers (e.g. 2026, 15,250.00) inside RTL span
                    let mut look = end;
                    while look < logical.len() {
                        let ch = char::from_u32(logical[look].unicode_cp).unwrap_or(' ');
                        if ch.is_ascii_digit() {
                            look += 1;
                        } else if matches!(ch, ',' | '.' | '%')
                            && look + 1 < logical.len()
                            && char::from_u32(logical[look + 1].unicode_cp)
                                .map(|n| n.is_ascii_digit())
                                .unwrap_or(false)
                        {
                            look += 1;
                        } else {
                            break;
                        }
                    }
                    end = look;
                } else if matches!(c2, ' ' | '-' | '–' | '—' | ':' | ',' | '.' | '،' | '؛') {
                    // Include neutral separators if another RTL char or number inside RTL follows
                    let mut look = end + 1;
                    while look < logical.len()
                        && matches!(
                            char::from_u32(logical[look].unicode_cp).unwrap_or(' '),
                            ' ' | '-' | '–' | '—' | ':' | ',' | '.'
                        )
                    {
                        look += 1;
                    }
                    let next_c = logical.get(look).and_then(|s| char::from_u32(s.unicode_cp)).unwrap_or(' ');
                    if is_rtl_strong(next_c) || next_c.is_ascii_digit() {
                        end += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            // Reverse the RTL span [start..end], then re-reverse contiguous formatted number sub-runs
            let mut rev: Vec<ShapedChar> = logical[start..end].iter().copied().rev().collect();
            let mut k = 0usize;
            while k < rev.len() {
                if char::from_u32(rev[k].unicode_cp).map(|x| x.is_ascii_digit()).unwrap_or(false) {
                    let ds = k;
                    while k < rev.len() {
                        let ch = char::from_u32(rev[k].unicode_cp).unwrap_or(' ');
                        if ch.is_ascii_digit() {
                            k += 1;
                        } else if matches!(ch, ',' | '.' | '%')
                            && k + 1 < rev.len()
                            && char::from_u32(rev[k + 1].unicode_cp)
                                .map(|n| n.is_ascii_digit())
                                .unwrap_or(false)
                        {
                            k += 1;
                        } else {
                            break;
                        }
                    }
                    rev[ds..k].reverse();
                } else {
                    k += 1;
                }
            }
            out.extend_from_slice(&rev);
            pos = end;
        } else {
            out.push(logical[pos]);
            pos += 1;
        }
    }
    out
}

/// Shapes a UTF-8 text run into visually ordered `ShapedChar`s ready for PDF glyph emission.
/// Fast-path: pure ASCII / Latin / Cyrillic / Greek / CJK passes straight through in O(N) with zero overhead.
pub fn shape_text_run(s: &str) -> Vec<ShapedChar> {
    if s.is_ascii() {
        return s.bytes().map(|b| ShapedChar { render_cp: b as u32, unicode_cp: b as u32 }).collect();
    }
    let mut has_rtl = false;
    let mut has_deva = false;
    for ch in s.chars() {
        let u = ch as u32;
        if (0x0590..=0x06FF).contains(&u) {
            has_rtl = true;
        } else if u == 0x093F {
            has_deva = true;
        }
    }
    if !has_rtl && !has_deva {
        return s.chars().map(|ch| ShapedChar { render_cp: ch as u32, unicode_cp: ch as u32 }).collect();
    }
    let chars: Vec<char> = s.chars().collect();
    if has_rtl {
        shape_rtl_and_arabic(&chars)
    } else {
        shape_devanagari(&chars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorders_devanagari_short_i_matra() {
        // किताब = क (0915) + ि (093F) + त + ा + ब -> visually ि + क + त + ा + ब
        let shaped = shape_text_run("किताब");
        assert_eq!(shaped[0].render_cp, 0x093F);
        assert_eq!(shaped[1].render_cp, 0x0915);
    }

    #[test]
    fn shapes_arabic_contextual_and_rtl() {
        // مرحبا -> connected Presentation Forms-B, reversed visually for LTR PDF emission
        let shaped = shape_text_run("مرحبا");
        assert_eq!(shaped.len(), 5);
        // Logical first char م (0645) becomes visual last char (Initial form 0xFEE3)
        assert_eq!(shaped[4].render_cp, 0xFEE3);
        // Logical last char ا (0627) becomes visual first char (Final form 0xFE8E)
        assert_eq!(shaped[0].render_cp, 0xFE8E);
    }
}
