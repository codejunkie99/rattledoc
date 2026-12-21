//! RattleDoc core library — formally verified PDF 1.4, Retina PNG/RGBA slide deck, OOXML PPTX,
//! structured invoice, REST API, and stdio MCP server engine.
//! Zero external dependencies; shared by the CLI/API/MCP binary (`rattledoc`) and the native GPU Rune desktop app (`RattleDoc`).

pub mod canvas_2d;
pub mod deflate;
pub mod doc_features;
pub mod hd_render;
pub mod html_css;
pub mod img_embed;
pub mod invoice;
pub mod json;
pub mod markdown;
pub mod math_render;
pub mod mcp;
pub mod media;
pub mod pdf_crypto;
pub mod pdf_merge;
pub mod pdfa_facturx;
pub mod pptx;
pub mod qr;
pub mod rt_core;
pub mod server;
pub mod shaper;
pub mod svg_embed;
pub mod syntax;
pub mod template_engine;
pub mod templates;
pub mod ttf_pdf;
pub mod ttf_subset;
pub mod zip;
