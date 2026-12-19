// AUTO-GENERATED from crates/pdf (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


pub mod format;
pub mod ops;
pub mod writer;

use std::vec::Vec;
use crate::rt_core::model::DisplayList;

/// Emits a self-contained, pure-vector PDF 1.4 document from a verified `DisplayList`.
///
/// Uses deterministic pure integer arithmetic (zero floats, zero external dependencies),
/// exact 20-byte xref table entries with strictly increasing byte offsets, and balanced
/// printable-ASCII PDF literal string escaping matching `verification/src/Pdf.antt`.
pub fn emit_pdf(dl: &DisplayList) -> Vec<u8>
{
    writer::write_pdf(dl)
}
