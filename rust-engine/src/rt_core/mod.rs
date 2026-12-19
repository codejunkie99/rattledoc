//! 1:1 Native Rust twin mechanically transpiled from our verified Anthropic Rattle crates.
#![allow(dead_code, unused_imports, unused_variables, unused_mut)]

pub mod shims {
    #[inline]
    pub fn fill_bytes(dst: &mut [u8], val: u8) {
        dst.fill(val);
    }

    #[inline]
    pub fn copy_run(buf: &mut [u8], src_start: usize, dst_start: usize, len: usize) {
        if len == 0 {
            return;
        }
        buf.copy_within(src_start..src_start + len, dst_start);
    }
}

pub mod model;
pub mod metrics;
pub mod parser;
pub mod layout;
pub mod pdf;
pub mod png;
