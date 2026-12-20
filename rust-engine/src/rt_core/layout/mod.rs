// AUTO-GENERATED from crates/layout (.rt) by tools/rattle_to_rust.py
#![allow(dead_code, unused_imports, unused_variables, unused_mut, clippy::all)]


mod blocks;
mod cards;
mod chart;
mod chrome;
mod cursor;
mod invoice;
mod rich;
mod table;
mod text;

use crate::rt_core::model::{DisplayList, Document};
use crate::rt_core::layout::blocks::layout_block;
use crate::rt_core::layout::chrome::apply_chrome;
use crate::rt_core::layout::cursor::LayoutCtx;

pub use crate::rt_core::layout::chart::scale_bar;
pub use crate::rt_core::layout::table::compute_col_widths;

/// Lays out a parsed RattleDoc `Document` into a backend-agnostic `DisplayList`
/// using pure unsigned integer centipoint geometry (`1 pt = 100 cpt`).
/// Always emits at least 1 page and clamps every primitive strictly within page bounds.
pub fn layout_document(doc: &Document) -> DisplayList
{
    let mut ctx = LayoutCtx::new(doc);
    let mut i: usize = 0;
    while i < doc.blocks.len() {
        layout_block(&mut ctx, doc, doc.blocks[i]);
        i += 1;
    }
    apply_chrome(&mut ctx, doc);
    ctx.dl
}
