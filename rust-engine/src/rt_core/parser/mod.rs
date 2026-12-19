// AUTO-GENERATED from crates/parser (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


mod blocks;
mod fenced;
mod frontmatter;
mod inline;
mod util;

use crate::rt_core::model::Document;

/// Parses RattleDoc v1 (`.rdoc`) bytes into a flat arena-indexed `Document`.
/// Guaranteed total, panic-free, bounded nesting depth (`<= 2`), and valid `PageDims`.
pub fn parse_document(input: &[u8]) -> Document
{
    let mut doc = Document::new();
    let mut start: usize = 0;
    if input.len() >= 3 && input[0] == 0xEF && input[1] == 0xBB && input[2] == 0xBF {
        start = 3;
    }
    let body_start = frontmatter::parse_frontmatter(&mut doc, input, start);
    blocks::parse_body(&mut doc, input, body_start);
    doc
}
