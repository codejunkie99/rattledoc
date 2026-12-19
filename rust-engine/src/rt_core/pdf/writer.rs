// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

use std::vec::Vec;
use crate::rt_core::model::{A4_HEIGHT_CPT, A4_WIDTH_CPT, DisplayList, Rgb};

use crate::rt_core::pdf::format::{push_cpt, push_usize};
use crate::rt_core::pdf::ops::{build_blank_page_stream, build_page_stream};

/// Emits the exact 15-byte PDF 1.4 header + binary comment (`Pdf.antt::PDF_HEADER_LEN`).
fn write_header(out: &mut Vec<u8>)
{
    let hdr: [u8; 15] = [
        b'%', b'P', b'D', b'F', b'-', b'1', b'.', b'4', b'\n',
        0x25, 0xE2, 0xE3, 0xCF, 0xD3, 0x0A,
    ];
    out.extend_from_slice(hdr.as_slice());
}

/// Records the current byte offset and emits `<id> 0 obj\n`.
fn begin_obj(out: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize)
{
    offsets.push(out.len());
    push_usize(out, id);
    out.extend_from_slice(b" 0 obj\n");
}

/// Terminates an indirect object with `\nendobj\n`.
fn end_obj(out: &mut Vec<u8>)
{
    out.extend_from_slice(b"\nendobj\n");
}

/// Emits Object 1: Document Catalog.
fn write_catalog(out: &mut Vec<u8>, offsets: &mut Vec<usize>)
{
    begin_obj(out, offsets, 1);
    out.extend_from_slice(b"<< /Type /Catalog /Pages 2 0 R >>");
    end_obj(out);
}

/// Emits Object 2: Pages Tree referencing page objects `7, 9, ..., 7 + 2*(N-1)`.
fn write_pages_tree(out: &mut Vec<u8>, offsets: &mut Vec<usize>, num_pages: usize)
{
    begin_obj(out, offsets, 2);
    out.extend_from_slice(b"<< /Type /Pages /Kids [ ");
    let mut i: usize = 0;
    while i < num_pages {
        push_usize(out, 7 + 2 * i);
        out.extend_from_slice(b" 0 R ");
        i += 1;
    }
    out.extend_from_slice(b"] /Count ");
    push_usize(out, num_pages);
    out.extend_from_slice(b" >>");
    end_obj(out);
}

fn write_font_obj(out: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize, base_font: &[u8])
{
    begin_obj(out, offsets, id);
    out.extend_from_slice(b"<< /Type /Font /Subtype /Type1 /BaseFont /");
    out.extend_from_slice(base_font);
    out.extend_from_slice(b" /Encoding /WinAnsiEncoding >>");
    end_obj(out);
}

/// Emits Objects 3..=6: Standard 14 Type1 font resources `/F1`..`/F4`.
fn write_standard_fonts(out: &mut Vec<u8>, offsets: &mut Vec<usize>)
{
    write_font_obj(out, offsets, 3, b"Helvetica");
    write_font_obj(out, offsets, 4, b"Helvetica-Bold");
    write_font_obj(out, offsets, 5, b"Helvetica-Oblique");
    write_font_obj(out, offsets, 6, b"Courier");
}

/// Emits a Page dictionary object (`7 + 2*i`) referencing its content stream (`8 + 2*i`).
fn write_page_obj(
    out: &mut Vec<u8>,
    offsets: &mut Vec<usize>,
    page_id: usize,
    stream_id: usize,
    width: u32,
    height: u32,
)
{
    begin_obj(out, offsets, page_id);
    out.extend_from_slice(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ");
    push_cpt(out, width);
    out.push(b' ');
    push_cpt(out, height);
    out.extend_from_slice(
        b"] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> /Contents ",
    );
    push_usize(out, stream_id);
    out.extend_from_slice(b" 0 R >>");
    end_obj(out);
}

/// Emits a Page Content Stream object (`8 + 2*i`) with exact `/Length`.
fn write_stream_obj(out: &mut Vec<u8>, offsets: &mut Vec<usize>, stream_id: usize, stream: &[u8])
{
    begin_obj(out, offsets, stream_id);
    out.extend_from_slice(b"<< /Length ");
    push_usize(out, stream.len());
    out.extend_from_slice(b" >>\nstream\n");
    out.extend_from_slice(stream);
    out.extend_from_slice(b"\nendstream");
    end_obj(out);
}

/// Emits one exact 20-byte in-use xref table entry (`Pdf.antt::xref_entry_exact_20_bytes`).
fn write_xref_entry(out: &mut Vec<u8>, offset: u64)
{
    let mut n = if offset <= 9999999999u64 { offset } else { 9999999999u64 };
    let mut buf: [u8; 20] = [
        b'0', b'0', b'0', b'0', b'0', b'0', b'0', b'0', b'0', b'0',
        b' ', b'0', b'0', b'0', b'0', b'0', b' ', b'n', b' ', b'\n',
    ];
    let mut i: usize = 10;
    while i > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    out.extend_from_slice(buf.as_slice());
}

/// Emits the complete PDF 1.4 cross-reference table, trailer dictionary, `startxref`, and `%%EOF`.
fn write_xref_and_trailer(out: &mut Vec<u8>, offsets: &[usize])
{
    let xref_offset = out.len();
    let total_size = offsets.len() + 1;

    out.extend_from_slice(b"xref\n0 ");
    push_usize(out, total_size);
    out.extend_from_slice(b"\n0000000000 65535 f \n");

    let mut i: usize = 0;
    while i < offsets.len() {
        write_xref_entry(out, offsets[i] as u64);
        i += 1;
    }

    out.extend_from_slice(b"trailer\n<< /Size ");
    push_usize(out, total_size);
    out.extend_from_slice(b" /Root 1 0 R >>\nstartxref\n");
    push_usize(out, xref_offset);
    out.extend_from_slice(b"\n%%EOF\n");
}

/// Emits a complete PDF 1.4 byte buffer for `dl` (falling back to 1 empty A4 page if `dl.pages` is empty).
pub fn write_pdf(dl: &DisplayList) -> Vec<u8>
{
    let num_pages = if dl.pages.len() > 0 { dl.pages.len() } else { 1 };
    let capped_pages = if num_pages < 10000 { num_pages } else { 10000 };
    let mut out = Vec::with_capacity(capped_pages * 4096 + 2048);
    let mut offsets: Vec<usize> = Vec::with_capacity(6 + 2 * capped_pages);

    write_header(&mut out);
    write_catalog(&mut out, &mut offsets);
    write_pages_tree(&mut out, &mut offsets, num_pages);
    write_standard_fonts(&mut out, &mut offsets);

    if dl.pages.len() == 0 {
        let stream = build_blank_page_stream(A4_WIDTH_CPT, A4_HEIGHT_CPT, Rgb::WHITE);
        write_page_obj(&mut out, &mut offsets, 7, 8, A4_WIDTH_CPT, A4_HEIGHT_CPT);
        write_stream_obj(&mut out, &mut offsets, 8, &stream);
    } else {
        let mut i: usize = 0;
        while i < dl.pages.len() {
            let page = &dl.pages[i];
            let pw = if page.width > 0 { page.width } else { A4_WIDTH_CPT };
            let ph = if page.height > 0 { page.height } else { A4_HEIGHT_CPT };
            let page_id = 7 + 2 * i;
            let stream_id = 8 + 2 * i;
            let stream = build_page_stream(page, &dl.text);
            write_page_obj(&mut out, &mut offsets, page_id, stream_id, pw, ph);
            write_stream_obj(&mut out, &mut offsets, stream_id, &stream);
            i += 1;
        }
    }

    write_xref_and_trailer(&mut out, &offsets);
    out
}
