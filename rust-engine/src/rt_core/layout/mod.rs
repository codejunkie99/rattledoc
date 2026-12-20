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
        let blk = doc.blocks[i];
        // Keep-with-next guard: never orphan a trailing Signature block alone on the final page.
        // If the immediately following block is a Signature and remaining page height cannot hold
        // both this closing block and the signature (~115pt), break cleanly before this block.
        if i + 1 < doc.blocks.len() && !crate::rt_core::layout::cursor::is_deck(ctx.mode) && ctx.cursor_y > ctx.content_top {
            let next_is_sig = match doc.blocks[i + 1] {
                crate::rt_core::model::Block::Signature { .. } => true,
                _ => false,
            };
            if next_is_sig {
                let keep_pair = match blk {
                    crate::rt_core::model::Block::TotalsBox { .. }
                    | crate::rt_core::model::Block::Callout { .. }
                    | crate::rt_core::model::Block::Paragraph { .. } => true,
                    _ => false,
                };
                if keep_pair && ctx.remaining_h() < 11500 {
                    ctx.break_page();
                }
            }
        }
        layout_block(&mut ctx, doc, blk);
        i += 1;
    }
    apply_chrome(&mut ctx, doc);
    ctx.dl
}
