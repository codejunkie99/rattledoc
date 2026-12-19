// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::png::canvas::Canvas;

/// Reflected IEEE 802.3 CRC-32 (0xEDB88320) 256-entry lookup table.
/// Concrete non-generic lookup with 1 table read per byte and zero inner calls.
const CRC32_TABLE: [u32; 256] = [
    0x00000000, 0x77073096, 0xEE0E612C, 0x990951BA,
    0x076DC419, 0x706AF48F, 0xE963A535, 0x9E6495A3,
    0x0EDB8832, 0x79DCB8A4, 0xE0D5E91E, 0x97D2D988,
    0x09B64C2B, 0x7EB17CBD, 0xE7B82D07, 0x90BF1D91,
    0x1DB71064, 0x6AB020F2, 0xF3B97148, 0x84BE41DE,
    0x1ADAD47D, 0x6DDDE4EB, 0xF4D4B551, 0x83D385C7,
    0x136C9856, 0x646BA8C0, 0xFD62F97A, 0x8A65C9EC,
    0x14015C4F, 0x63066CD9, 0xFA0F3D63, 0x8D080DF5,
    0x3B6E20C8, 0x4C69105E, 0xD56041E4, 0xA2677172,
    0x3C03E4D1, 0x4B04D447, 0xD20D85FD, 0xA50AB56B,
    0x35B5A8FA, 0x42B2986C, 0xDBBBC9D6, 0xACBCF940,
    0x32D86CE3, 0x45DF5C75, 0xDCD60DCF, 0xABD13D59,
    0x26D930AC, 0x51DE003A, 0xC8D75180, 0xBFD06116,
    0x21B4F4B5, 0x56B3C423, 0xCFBA9599, 0xB8BDA50F,
    0x2802B89E, 0x5F058808, 0xC60CD9B2, 0xB10BE924,
    0x2F6F7C87, 0x58684C11, 0xC1611DAB, 0xB6662D3D,
    0x76DC4190, 0x01DB7106, 0x98D220BC, 0xEFD5102A,
    0x71B18589, 0x06B6B51F, 0x9FBFE4A5, 0xE8B8D433,
    0x7807C9A2, 0x0F00F934, 0x9609A88E, 0xE10E9818,
    0x7F6A0DBB, 0x086D3D2D, 0x91646C97, 0xE6635C01,
    0x6B6B51F4, 0x1C6C6162, 0x856530D8, 0xF262004E,
    0x6C0695ED, 0x1B01A57B, 0x8208F4C1, 0xF50FC457,
    0x65B0D9C6, 0x12B7E950, 0x8BBEB8EA, 0xFCB9887C,
    0x62DD1DDF, 0x15DA2D49, 0x8CD37CF3, 0xFBD44C65,
    0x4DB26158, 0x3AB551CE, 0xA3BC0074, 0xD4BB30E2,
    0x4ADFA541, 0x3DD895D7, 0xA4D1C46D, 0xD3D6F4FB,
    0x4369E96A, 0x346ED9FC, 0xAD678846, 0xDA60B8D0,
    0x44042D73, 0x33031DE5, 0xAA0A4C5F, 0xDD0D7CC9,
    0x5005713C, 0x270241AA, 0xBE0B1010, 0xC90C2086,
    0x5768B525, 0x206F85B3, 0xB966D409, 0xCE61E49F,
    0x5EDEF90E, 0x29D9C998, 0xB0D09822, 0xC7D7A8B4,
    0x59B33D17, 0x2EB40D81, 0xB7BD5C3B, 0xC0BA6CAD,
    0xEDB88320, 0x9ABFB3B6, 0x03B6E20C, 0x74B1D29A,
    0xEAD54739, 0x9DD277AF, 0x04DB2615, 0x73DC1683,
    0xE3630B12, 0x94643B84, 0x0D6D6A3E, 0x7A6A5AA8,
    0xE40ECF0B, 0x9309FF9D, 0x0A00AE27, 0x7D079EB1,
    0xF00F9344, 0x8708A3D2, 0x1E01F268, 0x6906C2FE,
    0xF762575D, 0x806567CB, 0x196C3671, 0x6E6B06E7,
    0xFED41B76, 0x89D32BE0, 0x10DA7A5A, 0x67DD4ACC,
    0xF9B9DF6F, 0x8EBEEFF9, 0x17B7BE43, 0x60B08ED5,
    0xD6D6A3E8, 0xA1D1937E, 0x38D8C2C4, 0x4FDFF252,
    0xD1BB67F1, 0xA6BC5767, 0x3FB506DD, 0x48B2364B,
    0xD80D2BDA, 0xAF0A1B4C, 0x36034AF6, 0x41047A60,
    0xDF60EFC3, 0xA867DF55, 0x316E8EEF, 0x4669BE79,
    0xCB61B38C, 0xBC66831A, 0x256FD2A0, 0x5268E236,
    0xCC0C7795, 0xBB0B4703, 0x220216B9, 0x5505262F,
    0xC5BA3BBE, 0xB2BD0B28, 0x2BB45A92, 0x5CB36A04,
    0xC2D7FFA7, 0xB5D0CF31, 0x2CD99E8B, 0x5BDEAE1D,
    0x9B64C2B0, 0xEC63F226, 0x756AA39C, 0x026D930A,
    0x9C0906A9, 0xEB0E363F, 0x72076785, 0x05005713,
    0x95BF4A82, 0xE2B87A14, 0x7BB12BAE, 0x0CB61B38,
    0x92D28E9B, 0xE5D5BE0D, 0x7CDCEFB7, 0x0BDBDF21,
    0x86D3D2D4, 0xF1D4E242, 0x68DDB3F8, 0x1FDA836E,
    0x81BE16CD, 0xF6B9265B, 0x6FB077E1, 0x18B74777,
    0x88085AE6, 0xFF0F6A70, 0x66063BCA, 0x11010B5C,
    0x8F659EFF, 0xF862AE69, 0x616BFFD3, 0x166CCF45,
    0xA00AE278, 0xD70DD2EE, 0x4E048354, 0x3903B3C2,
    0xA7672661, 0xD06016F7, 0x4969474D, 0x3E6E77DB,
    0xAED16A4A, 0xD9D65ADC, 0x40DF0B66, 0x37D83BF0,
    0xA9BCAE53, 0xDEBB9EC5, 0x47B2CF7F, 0x30B5FFE9,
    0xBDBDF21C, 0xCABAC28A, 0x53B39330, 0x24B4A3A6,
    0xBAD03605, 0xCDD70693, 0x54DE5729, 0x23D967BF,
    0xB3667A2E, 0xC4614AB8, 0x5D681B02, 0x2A6F2B94,
    0xB40BBE37, 0xC30C8EA1, 0x5A05DF1B, 0x2D02EF8D,
];

/// Inlined single-pass IEEE CRC-32 over a byte slice (zero per-byte function calls).
fn crc32_slice(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    let len = bytes.len();
    let mut i: usize = 0;
    while i < len {
        let idx: usize = ((crc ^ (bytes[i] as u32)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32_TABLE[idx];
        i += 1;
    }
    crc ^ 0xFFFFFFFF
}

/// Row-wise RFC 1950 Adler-32 computed directly over `c.pixels` (with virtual leading
/// filter byte `0x00` per row), eliminating the intermediate scanline copy buffer.
/// Modulo 65521 deferred up to 2048 bytes (< 5552 safe NMAX).
fn adler32_scanlines(pixels: &[u8], w: usize, h: usize) -> u32 {
    let stride = w * 3;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    let mut y: usize = 0;
    while y < h {
        // Virtual filter byte 0x00: s1 += 0; s2 += s1
        s2 += s1;
        let row_start = y * stride;
        let row_end = row_start + stride;
        let mut i = row_start;
        while i < row_end {
            let mut end = i + 2048;
            if end > row_end {
                end = row_end;
            }
            while i < end {
                s1 += pixels[i] as u32;
                s2 += s1;
                i += 1;
            }
            s1 %= 65521;
            s2 %= 65521;
        }
        s2 %= 65521;
        y += 1;
    }
    (s2 << 16) | s1
}

fn push_be32(out: &mut Vec<u8>, v: u32) {
    let b: [u8; 4] = [
        ((v >> 24) & 0xFF) as u8,
        ((v >> 16) & 0xFF) as u8,
        ((v >> 8) & 0xFF) as u8,
        (v & 0xFF) as u8,
    ];
    out.extend_from_slice(&b);
}

/// Writes PNG signature (8 B) + IHDR chunk (25 B) directly into `out`.
fn write_sig_and_ihdr(out: &mut Vec<u8>, w: u32, h: u32) {
    let sig: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    out.extend_from_slice(&sig);

    let ihdr_body: [u8; 17] = [
        b'I', b'H', b'D', b'R',
        ((w >> 24) & 0xFF) as u8,
        ((w >> 16) & 0xFF) as u8,
        ((w >> 8) & 0xFF) as u8,
        (w & 0xFF) as u8,
        ((h >> 24) & 0xFF) as u8,
        ((h >> 16) & 0xFF) as u8,
        ((h >> 8) & 0xFF) as u8,
        (h & 0xFF) as u8,
        8, // bit_depth = 8
        2, // color_type = 2 (RGB)
        0, // compression = 0
        0, // filter = 0
        0, // interlace = 0
    ];
    push_be32(out, 13);
    out.extend_from_slice(&ihdr_body);
    push_be32(out, crc32_slice(&ihdr_body));
}

/// Streams RFC 1951 stored blocks (`len <= 65535`, `len + nlen == 65535`) directly from
/// `pixels` rows into `out` via bulk `extend_from_bytes` (zero intermediate buffers!).
fn stream_idat_blocks(out: &mut Vec<u8>, pixels: &[u8], stride: usize, raw_len: usize) {
    let mut row: usize = 0;
    let mut col: usize = 0; // 0 = filter byte 0x00, 1..=stride = row pixel bytes
    let mut rem_total: usize = raw_len;
    while rem_total > 0 {
        let blk = if rem_total > 65535 { 65535 } else { rem_total };
        let is_last: u8 = if blk == rem_total { 1 } else { 0 };
        let clen: u16 = blk as u16;
        let nlen: u16 = 65535 - clen;
        let hdr: [u8; 5] = [
            is_last,
            (clen & 0xFF) as u8,
            ((clen >> 8) & 0xFF) as u8,
            (nlen & 0xFF) as u8,
            ((nlen >> 8) & 0xFF) as u8,
        ];
        out.extend_from_slice(&hdr);
        let mut blk_left = blk;
        while blk_left > 0 {
            if col == 0 {
                out.push(0);
                col = 1;
                blk_left -= 1;
            } else {
                let row_rem = stride + 1 - col;
                let take = if blk_left < row_rem { blk_left } else { row_rem };
                let p_start = row * stride + (col - 1);
                out.extend_from_slice(&pixels[p_start..p_start + take]);
                col += take;
                blk_left -= take;
                if col == stride + 1 {
                    col = 0;
                    row += 1;
                }
            }
        }
        rem_total -= blk;
    }
}

/// Single-allocation, zero-intermediate-buffer verified 24-bit RGB PNG encoder.
pub fn encode_png(c: &Canvas) -> Vec<u8> {
    let w = c.w as usize;
    let h = c.h as usize;
    let stride = w * 3;
    let raw_len = h * (1 + stride);
    let num_blocks = if raw_len == 0 { 1 } else { (raw_len + 65534) / 65535 };
    let idat_len = 2 + raw_len + num_blocks * 5 + 4;
    let total_len = 8 + 25 + 12 + idat_len + 12;

    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    write_sig_and_ihdr(&mut out, c.w, c.h);

    // IDAT chunk header + RFC 1950 zlib header (CMF=0x78, FLG=0x01; (120*256+1)%31 == 0)
    push_be32(&mut out, idat_len as u32);
    let idat_tag_pos = out.len();
    let idat_head: [u8; 6] = [b'I', b'D', b'A', b'T', 0x78, 0x01];
    out.extend_from_slice(&idat_head);

    let pix = c.pixels.as_slice();
    stream_idat_blocks(&mut out, pix, stride, raw_len);
    push_be32(&mut out, adler32_scanlines(pix, w, h));

    let idat_crc = crc32_slice(&out.as_slice()[idat_tag_pos..out.len()]);
    push_be32(&mut out, idat_crc);

    // Exact 12-byte IEND chunk
    let iend: [u8; 12] = [0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82];
    out.extend_from_slice(&iend);
    out
}
