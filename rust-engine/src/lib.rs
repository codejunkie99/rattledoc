//! RattleDoc core library — formally verified PDF 1.4, Retina PNG/RGBA slide deck & report layout engine.
//! Zero external dependencies; shared by the CLI/REST binary (`rattledoc`) and the native GPU Rune desktop app (`RattleDoc`).

pub mod deflate;
pub mod hd_render;
pub mod json;
pub mod media;
pub mod rt_core;
pub mod server;
pub mod templates;
pub mod zip;
