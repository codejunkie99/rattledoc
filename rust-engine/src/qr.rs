//! Pure-Rust zero-dependency ISO/IEC 18004 QR Code encoder (Byte mode, ECC Level M, Versions 1..=10).
//! Powers `:::qr` blocks and automatic scannable UPI payment QR codes in invoices
//! with crisp vector rectangles in PDF and pixel modules in PNG/PPTX.

use std::vec::Vec;

#[derive(Clone, Debug)]
pub struct QrMatrix {
    pub version: u8,
    pub size: usize,
    /// Row-major `size * size` booleans (`true` = dark module, `false` = light module).
    pub modules: Vec<bool>,
}

impl QrMatrix {
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.size + x]
    }
}

struct VersionSpec {
    version: u8,
    data_cw: usize,
    ec_per_block: usize,
    g1_blocks: usize,
    g1_data: usize,
    g2_blocks: usize,
    g2_data: usize,
    align: &'static [usize],
}

// ISO/IEC 18004 Table 9 — ECC Level M (15% recovery), Versions 1..=20 (up to 666 bytes).
const SPECS_M: &[VersionSpec] = &[
    VersionSpec { version: 1,  data_cw: 16,  ec_per_block: 10, g1_blocks: 1,  g1_data: 16, g2_blocks: 0,  g2_data: 0,  align: &[] },
    VersionSpec { version: 2,  data_cw: 28,  ec_per_block: 16, g1_blocks: 1,  g1_data: 28, g2_blocks: 0,  g2_data: 0,  align: &[6, 18] },
    VersionSpec { version: 3,  data_cw: 44,  ec_per_block: 26, g1_blocks: 1,  g1_data: 44, g2_blocks: 0,  g2_data: 0,  align: &[6, 22] },
    VersionSpec { version: 4,  data_cw: 64,  ec_per_block: 18, g1_blocks: 2,  g1_data: 32, g2_blocks: 0,  g2_data: 0,  align: &[6, 26] },
    VersionSpec { version: 5,  data_cw: 86,  ec_per_block: 24, g1_blocks: 2,  g1_data: 43, g2_blocks: 0,  g2_data: 0,  align: &[6, 30] },
    VersionSpec { version: 6,  data_cw: 108, ec_per_block: 16, g1_blocks: 4,  g1_data: 27, g2_blocks: 0,  g2_data: 0,  align: &[6, 34] },
    VersionSpec { version: 7,  data_cw: 124, ec_per_block: 18, g1_blocks: 4,  g1_data: 31, g2_blocks: 0,  g2_data: 0,  align: &[6, 22, 38] },
    VersionSpec { version: 8,  data_cw: 154, ec_per_block: 22, g1_blocks: 2,  g1_data: 38, g2_blocks: 2,  g2_data: 39, align: &[6, 24, 42] },
    VersionSpec { version: 9,  data_cw: 182, ec_per_block: 22, g1_blocks: 3,  g1_data: 36, g2_blocks: 2,  g2_data: 37, align: &[6, 26, 46] },
    VersionSpec { version: 10, data_cw: 216, ec_per_block: 26, g1_blocks: 4,  g1_data: 43, g2_blocks: 1,  g2_data: 44, align: &[6, 28, 50] },
    VersionSpec { version: 11, data_cw: 254, ec_per_block: 30, g1_blocks: 1,  g1_data: 50, g2_blocks: 4,  g2_data: 51, align: &[6, 30, 54] },
    VersionSpec { version: 12, data_cw: 290, ec_per_block: 22, g1_blocks: 6,  g1_data: 36, g2_blocks: 2,  g2_data: 37, align: &[6, 32, 58] },
    VersionSpec { version: 13, data_cw: 334, ec_per_block: 22, g1_blocks: 8,  g1_data: 37, g2_blocks: 1,  g2_data: 38, align: &[6, 34, 62] },
    VersionSpec { version: 14, data_cw: 365, ec_per_block: 24, g1_blocks: 4,  g1_data: 40, g2_blocks: 5,  g2_data: 41, align: &[6, 26, 46, 66] },
    VersionSpec { version: 15, data_cw: 415, ec_per_block: 24, g1_blocks: 5,  g1_data: 41, g2_blocks: 5,  g2_data: 42, align: &[6, 26, 48, 70] },
    VersionSpec { version: 16, data_cw: 453, ec_per_block: 28, g1_blocks: 7,  g1_data: 45, g2_blocks: 3,  g2_data: 46, align: &[6, 26, 50, 74] },
    VersionSpec { version: 17, data_cw: 507, ec_per_block: 28, g1_blocks: 10, g1_data: 46, g2_blocks: 1,  g2_data: 47, align: &[6, 30, 54, 78] },
    VersionSpec { version: 18, data_cw: 563, ec_per_block: 26, g1_blocks: 9,  g1_data: 43, g2_blocks: 4,  g2_data: 44, align: &[6, 30, 56, 82] },
    VersionSpec { version: 19, data_cw: 627, ec_per_block: 26, g1_blocks: 3,  g1_data: 44, g2_blocks: 11, g2_data: 45, align: &[6, 30, 58, 86] },
    VersionSpec { version: 20, data_cw: 669, ec_per_block: 26, g1_blocks: 3,  g1_data: 41, g2_blocks: 13, g2_data: 42, align: &[6, 34, 62, 90] },
];

#[inline]
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D; // primitive polynomial x^8 + x^4 + x^3 + x^2 + 1 (0x11D)
        }
        b >>= 1;
    }
    res
}

fn rs_generator_poly(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for i in 0..poly.len() {
            next[i] ^= poly[i];
            next[i + 1] ^= gf_mul(poly[i], root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_remainder(data: &[u8], ec_len: usize) -> Vec<u8> {
    let gen = rs_generator_poly(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        for i in 0..ec_len - 1 {
            rem[i] = rem[i + 1] ^ gf_mul(gen[i + 1], factor);
        }
        rem[ec_len - 1] = gf_mul(gen[ec_len], factor);
    }
    rem
}

fn push_bits(buf: &mut Vec<u8>, bit_len: &mut usize, val: u32, count: usize) {
    for i in (0..count).rev() {
        let bit = ((val >> i) & 1) as u8;
        let byte_idx = *bit_len / 8;
        let bit_pos = 7 - (*bit_len % 8);
        if byte_idx >= buf.len() {
            buf.push(0);
        }
        buf[byte_idx] |= bit << bit_pos;
        *bit_len += 1;
    }
}

fn format_bits_m(mask: u8) -> u16 {
    // ECC Level M format indicator bits = 00
    let data = (mask as u16) & 0x7;
    let mut rem = data << 10;
    for i in (0..5).rev() {
        if ((rem >> (i + 10)) & 1) != 0 {
            rem ^= 0x537 << i;
        }
    }
    ((data << 10) | rem) ^ 0x5412
}

fn version_bits(version: u8) -> u32 {
    let v = version as u32;
    let mut rem = v << 12;
    for i in (0..6).rev() {
        if ((rem >> (i + 12)) & 1) != 0 {
            rem ^= 0x1F25 << i;
        }
    }
    (v << 12) | rem
}

fn set_fn_mod(modules: &mut [bool], is_fn: &mut [bool], size: usize, x: usize, y: usize, dark: bool) {
    if x < size && y < size {
        let idx = y * size + x;
        modules[idx] = dark;
        is_fn[idx] = true;
    }
}

fn draw_finder(modules: &mut [bool], is_fn: &mut [bool], size: usize, cx: isize, cy: isize) {
    for dy in -4..=4 {
        for dx in -4..=4 {
            let x = cx + dx;
            let y = cy + dy;
            if x >= 0 && y >= 0 && (x as usize) < size && (y as usize) < size {
                let d = dx.abs().max(dy.abs());
                let dark = d != 2 && d != 4;
                set_fn_mod(modules, is_fn, size, x as usize, y as usize, dark);
            }
        }
    }
}

fn draw_alignment(modules: &mut [bool], is_fn: &mut [bool], size: usize, cx: usize, cy: usize) {
    for dy in -2isize..=2 {
        for dx in -2isize..=2 {
            let x = (cx as isize + dx) as usize;
            let y = (cy as isize + dy) as usize;
            let d = dx.abs().max(dy.abs());
            set_fn_mod(modules, is_fn, size, x, y, d != 1);
        }
    }
}

fn write_format_bits(modules: &mut [bool], is_fn: &mut [bool], size: usize, mask: u8) {
    let bits = format_bits_m(mask);
    // Around top-left finder
    for i in 0..6 {
        set_fn_mod(modules, is_fn, size, 8, i, ((bits >> i) & 1) != 0);
    }
    set_fn_mod(modules, is_fn, size, 8, 7, ((bits >> 6) & 1) != 0);
    set_fn_mod(modules, is_fn, size, 8, 8, ((bits >> 7) & 1) != 0);
    set_fn_mod(modules, is_fn, size, 7, 8, ((bits >> 8) & 1) != 0);
    for i in 9..15 {
        set_fn_mod(modules, is_fn, size, 14 - i, 8, ((bits >> i) & 1) != 0);
    }
    // Bottom-left and top-right strips
    for i in 0..8 {
        set_fn_mod(modules, is_fn, size, size - 1 - i, 8, ((bits >> i) & 1) != 0);
    }
    for i in 8..15 {
        set_fn_mod(modules, is_fn, size, 8, size - 15 + i, ((bits >> i) & 1) != 0);
    }
    // Dark module (always dark)
    set_fn_mod(modules, is_fn, size, 8, size - 8, true);
}

fn write_version_bits(modules: &mut [bool], is_fn: &mut [bool], size: usize, version: u8) {
    if version < 7 {
        return;
    }
    let bits = version_bits(version);
    for i in 0..18 {
        let dark = ((bits >> i) & 1) != 0;
        let a = size - 11 + (i % 3);
        let b = i / 3;
        set_fn_mod(modules, is_fn, size, a, b, dark);
        set_fn_mod(modules, is_fn, size, b, a, dark);
    }
}

fn mask_bit(mask: u8, x: usize, y: usize) -> bool {
    match mask {
        0 => (x + y) % 2 == 0,
        1 => y % 2 == 0,
        2 => x % 3 == 0,
        3 => (x + y) % 3 == 0,
        4 => ((y / 2) + (x / 3)) % 2 == 0,
        5 => ((x * y) % 2 + (x * y) % 3) == 0,
        6 => (((x * y) % 2 + (x * y) % 3) % 2) == 0,
        _ => (((x + y) % 2 + (x * y) % 3) % 2) == 0,
    }
}

fn penalty_score(modules: &[bool], size: usize) -> u32 {
    let mut pen = 0u32;
    // Rule 1: runs of >= 5 same-color modules
    for y in 0..size {
        let mut run_color = modules[y * size];
        let mut run_len = 1u32;
        for x in 1..size {
            let c = modules[y * size + x];
            if c == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    pen += 3 + (run_len - 5);
                }
                run_color = c;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            pen += 3 + (run_len - 5);
        }
    }
    for x in 0..size {
        let mut run_color = modules[x];
        let mut run_len = 1u32;
        for y in 1..size {
            let c = modules[y * size + x];
            if c == run_color {
                run_len += 1;
            } else {
                if run_len >= 5 {
                    pen += 3 + (run_len - 5);
                }
                run_color = c;
                run_len = 1;
            }
        }
        if run_len >= 5 {
            pen += 3 + (run_len - 5);
        }
    }
    // Rule 2: 2x2 blocks of same color
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            let c = modules[y * size + x];
            if modules[y * size + x + 1] == c
                && modules[(y + 1) * size + x] == c
                && modules[(y + 1) * size + x + 1] == c
            {
                pen += 3;
            }
        }
    }
    // Rule 4: dark/light balance
    let dark = modules.iter().filter(|&&b| b).count();
    let total = size * size;
    let pct = (dark * 100) / total;
    let diff = pct.abs_diff(50) / 5;
    pen += (diff as u32) * 10;
    pen
}

/// Encodes arbitrary UTF-8 / URL / UPI payment strings into an ISO/IEC 18004 QR Code (ECC Level M).
pub fn encode_qr(text: &str) -> Option<QrMatrix> {
    let data = text.as_bytes();
    if data.is_empty() {
        return None;
    }
    // Select smallest version whose Byte-mode payload fits
    let spec = SPECS_M.iter().find(|s| {
        let header_bits = 4 + if s.version <= 9 { 8 } else { 16 };
        let needed_bytes = (header_bits + data.len() * 8 + 7) / 8;
        needed_bytes <= s.data_cw
    })?;

    // 1. Build Byte-mode bit stream + terminator + 0xEC/0x11 pad bytes
    let mut cw = Vec::with_capacity(spec.data_cw);
    let mut bit_len = 0usize;
    push_bits(&mut cw, &mut bit_len, 0b0100, 4); // Byte mode
    let cc_bits = if spec.version <= 9 { 8 } else { 16 };
    push_bits(&mut cw, &mut bit_len, data.len() as u32, cc_bits);
    for &b in data {
        push_bits(&mut cw, &mut bit_len, b as u32, 8);
    }
    let cap_bits = spec.data_cw * 8;
    let term = (cap_bits - bit_len).min(4);
    push_bits(&mut cw, &mut bit_len, 0, term);
    while bit_len % 8 != 0 {
        push_bits(&mut cw, &mut bit_len, 0, 1);
    }
    let mut pad_toggle = false;
    while cw.len() < spec.data_cw {
        cw.push(if pad_toggle { 0x11 } else { 0xEC });
        pad_toggle = !pad_toggle;
    }

    // 2. Split into RS blocks and compute EC codewords
    let total_blocks = spec.g1_blocks + spec.g2_blocks;
    let mut data_blocks: Vec<&[u8]> = Vec::with_capacity(total_blocks);
    let mut ec_blocks: Vec<Vec<u8>> = Vec::with_capacity(total_blocks);
    let mut off = 0usize;
    for _ in 0..spec.g1_blocks {
        let blk = &cw[off..off + spec.g1_data];
        data_blocks.push(blk);
        ec_blocks.push(rs_remainder(blk, spec.ec_per_block));
        off += spec.g1_data;
    }
    for _ in 0..spec.g2_blocks {
        let blk = &cw[off..off + spec.g2_data];
        data_blocks.push(blk);
        ec_blocks.push(rs_remainder(blk, spec.ec_per_block));
        off += spec.g2_data;
    }

    // 3. Interleave data codewords, then EC codewords
    let max_d = spec.g1_data.max(spec.g2_data);
    let mut interleaved = Vec::with_capacity(spec.data_cw + total_blocks * spec.ec_per_block);
    for i in 0..max_d {
        for blk in &data_blocks {
            if i < blk.len() {
                interleaved.push(blk[i]);
            }
        }
    }
    for i in 0..spec.ec_per_block {
        for blk in &ec_blocks {
            interleaved.push(blk[i]);
        }
    }

    // 4. Construct base matrix with function patterns
    let size = (spec.version as usize) * 4 + 17;
    let mut base = vec![false; size * size];
    let mut is_fn = vec![false; size * size];

    // Timing patterns
    for i in 0..size {
        set_fn_mod(&mut base, &mut is_fn, size, 6, i, i % 2 == 0);
        set_fn_mod(&mut base, &mut is_fn, size, i, 6, i % 2 == 0);
    }
    // Finder patterns + separators
    draw_finder(&mut base, &mut is_fn, size, 3, 3);
    draw_finder(&mut base, &mut is_fn, size, (size - 4) as isize, 3);
    draw_finder(&mut base, &mut is_fn, size, 3, (size - 4) as isize);

    // Alignment patterns
    for &ay in spec.align {
        for &ax in spec.align {
            let over_tl = ax <= 8 && ay <= 8;
            let over_tr = ax >= size - 9 && ay <= 8;
            let over_bl = ax <= 8 && ay >= size - 9;
            if !over_tl && !over_tr && !over_bl {
                draw_alignment(&mut base, &mut is_fn, size, ax, ay);
            }
        }
    }
    // Reserve format & version strips
    write_format_bits(&mut base, &mut is_fn, size, 0);
    write_version_bits(&mut base, &mut is_fn, size, spec.version);

    // 5. Place data bits in upward/downward 2-column zigzag skipping column 6
    let mut bit_idx = 0usize;
    let total_bits = interleaved.len() * 8;
    let mut right = (size as isize) - 1;
    let mut upward = true;
    while right >= 1 {
        if right == 6 {
            right -= 1;
        }
        for step in 0..size {
            let y = if upward { size - 1 - step } else { step };
            for dx in 0..2 {
                let x = (right - dx) as usize;
                let idx = y * size + x;
                if !is_fn[idx] {
                    let dark = if bit_idx < total_bits {
                        let byte = interleaved[bit_idx / 8];
                        let bit = (byte >> (7 - (bit_idx % 8))) & 1;
                        bit_idx += 1;
                        bit != 0
                    } else {
                        false
                    };
                    base[idx] = dark;
                }
            }
        }
        upward = !upward;
        right -= 2;
    }

    // 6. Pick mask 0..=7 with lowest penalty score
    let mut best_modules = Vec::new();
    let mut best_pen = u32::MAX;
    for mask in 0u8..8 {
        let mut cand = base.clone();
        let mut cand_fn = is_fn.clone();
        for y in 0..size {
            for x in 0..size {
                let idx = y * size + x;
                if !is_fn[idx] && mask_bit(mask, x, y) {
                    cand[idx] = !cand[idx];
                }
            }
        }
        write_format_bits(&mut cand, &mut cand_fn, size, mask);
        let pen = penalty_score(&cand, size);
        if pen < best_pen {
            best_pen = pen;
            best_modules = cand;
        }
    }

    Some(QrMatrix {
        version: spec.version,
        size,
        modules: best_modules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_upi_payment_uri() {
        let uri = "upi://pay?pa=arnavstudio@icici&pn=Arnav+Studio&am=151335.00&cu=INR&tn=INV-IND-2026-108";
        let qr = encode_qr(uri).expect("should encode UPI QR");
        assert!(qr.version >= 4 && qr.size == (qr.version as usize) * 4 + 17);
        // Top-left 7x7 finder center must be dark
        assert!(qr.get(3, 3));
        assert!(qr.get(0, 0));
        assert!(!qr.get(1, 1));
        assert!(qr.get(qr.size - 4, 3));
        assert!(qr.get(3, qr.size - 4));
    }
}
