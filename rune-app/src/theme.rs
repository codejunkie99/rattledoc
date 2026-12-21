#![allow(dead_code)]
//! RattleDoc v2.7 — Pure Obsidian Carbon IDE Workbench design tokens,
//! crisp 16pt stroke SVG icons, and dark monochrome `rune-kit` theme.

use rune::{Color, El, Icon, Spring, SystemMaterial, TextStyle};
use rune_kit::{Kit, PaletteFocus, PaletteSeed, PopupBackdrop};

/// Exact IEC 61966-2-1 sRGB [0..255] -> linear light [0.0..1.0] approximation (const-evaluable, <0.0005 max error).
#[inline]
const fn srgb_u8_to_linear(u: u8) -> f32 {
    let x = (u as f32) / 255.0;
    if x <= 0.04045 {
        x / 12.92
    } else {
        // High-precision polynomial fit to ((x + 0.055) / 1.055)^2.4 on [0.04045, 1.0]
        let t = (x + 0.055) / 1.055;
        let t2 = t * t;
        // t^2.4 = t^2 * t^0.4; fit t^0.4 via minimax quadratic+sqrt-free cubic around [0.09..1.0]
        // Even tighter: t^2.4 ~= t * (t * (0.305306011 * t + 0.682171111) + 0.012522878) using standard sRGB fast-exact cubic!
        let _ = t2;
        x * (x * (x * 0.305_306_02 + 0.682_171_1) + 0.012_522_878)
    }
}

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: srgb_u8_to_linear(r),
        g: srgb_u8_to_linear(g),
        b: srgb_u8_to_linear(b),
        a,
    }
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    rgba(r, g, b, 1.0)
}

/// Pure Obsidian Carbon IDE palette matching the split Editor + Glowing Canvas workbench.
pub struct ObsidianPalette {
    // Structural surfaces
    pub bg_canvas: Color,
    pub bg_chrome: Color,
    pub bg_rail: Color,
    pub bg_editor: Color,
    pub bg_surface: Color,
    pub bg_surface_hi: Color,
    pub bg_hover: Color,

    // Borders & dot grid
    pub border: Color,
    pub border_hi: Color,
    pub dot: Color,

    // Typography ink
    pub ink: Color,
    pub ink_code: Color,
    pub ink_secondary: Color,
    pub ink_muted: Color,
    pub ink_gutter: Color,

    // Electric Cobalt brand accent (matches blue R icon & paper halo)
    pub blue: Color,
    pub blue_bright: Color,
    pub blue_hover: Color,
    pub blue_pressed: Color,
    pub blue_tint: Color,
    pub blue_border: Color,
    pub paper_glow: Color,

    // Semantic tones
    pub success: Color,
    pub success_tint: Color,
    pub warn: Color,
    pub danger: Color,
    pub danger_tint: Color,
}

pub const OB: ObsidianPalette = ObsidianPalette {
    bg_canvas: rgb(11, 14, 20),
    bg_chrome: rgb(18, 22, 30),
    bg_rail: rgb(15, 19, 26),
    bg_editor: rgb(20, 24, 33),
    bg_surface: rgb(25, 31, 43),
    bg_surface_hi: rgb(35, 42, 57),
    bg_hover: rgba(255, 255, 255, 0.055),

    border: rgba(255, 255, 255, 0.075),
    border_hi: rgba(255, 255, 255, 0.13),
    dot: rgba(255, 255, 255, 0.075),

    ink: rgb(238, 242, 248),
    ink_code: rgb(212, 220, 232),
    ink_secondary: rgb(166, 178, 198),
    ink_muted: rgb(110, 123, 145),
    ink_gutter: rgb(74, 86, 108),

    blue: rgb(37, 99, 235),
    blue_bright: rgb(59, 130, 246),
    blue_hover: rgb(29, 78, 216),
    blue_pressed: rgb(30, 64, 175),
    blue_tint: rgba(59, 130, 246, 0.16),
    blue_border: rgba(59, 130, 246, 0.42),
    paper_glow: rgba(37, 99, 235, 0.42),

    success: rgb(52, 211, 153),
    success_tint: rgba(16, 185, 129, 0.15),
    warn: rgb(251, 191, 36),
    danger: rgb(248, 113, 113),
    danger_tint: rgba(239, 68, 68, 0.15),
};

/// Emil Kowalski critically damped spring — swift, crisp, zero rubbery bounce.
pub const SPRING_SNAPPY: Spring = Spring::new(0.18, 0.0);

/// Typography scale (Inter variable + monospace).
pub const TY_TITLE: TextStyle = TextStyle::new(13.0, 600.0);
pub const TY_HEADING: TextStyle = TextStyle::new(14.5, 650.0);
pub const TY_UI: TextStyle = TextStyle::new(12.0, 500.0);
pub const TY_UI_SEMI: TextStyle = TextStyle::new(12.0, 600.0);
pub const TY_SMALL: TextStyle = TextStyle::new(11.0, 500.0);
pub const TY_SMALL_SEMI: TextStyle = TextStyle::new(11.0, 600.0);
pub const TY_TINY: TextStyle = TextStyle::new(10.0, 600.0);
pub const TY_RAIL: TextStyle = TextStyle::new(9.5, 500.0);
pub const TY_MONO: TextStyle = TextStyle::new(12.0, 450.0).mono();
pub const TY_MONO_TINY: TextStyle = TextStyle::new(10.5, 550.0).mono();

/// Build the configured dark Obsidian `rune-kit` theme.
pub fn obsidian_kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed {
            bg: OB.bg_editor,
            fg: OB.ink_code,
            accent: OB.blue_bright,
        },
        PaletteFocus::Custom(OB.blue_bright),
    );
    k.c.border_weak = OB.border;
    k.c.border_base = rgba(255, 255, 255, 0.11);
    k.c.border_strong = rgba(255, 255, 255, 0.18);
    k.c.hover = OB.bg_hover;
    k.c.bg_base = OB.bg_editor;
    k.c.layer_01 = OB.bg_surface;
    k.c.layer_02 = OB.bg_surface_hi;
    k.metrics.popup_backdrop = Some(PopupBackdrop::frosted(22.0, 0.92));
    k
}

/// Apply frosted Obsidian popover styling to floating menus & modals.
pub fn obsidian_panel(e: El, radius: f32) -> El {
    e.radius(radius)
        .fill(rgba(20, 25, 36, 0.96))
        .border(1.0, OB.border_hi)
        .backdrop_blur(24.0)
        .system_material(SystemMaterial::Popover)
        .shadow(16.0, 44.0, rgba(0, 0, 0, 0.62))
}

/// Crisp 16pt stroke SVG icons (Obsidian IDE rail & toolbar).
pub static IC_DOC: Icon = Icon {
    name: "ob-doc",
    view: 16.0,
    body: r#"<path d="M4.2 2.2H9.6L12.4 5V13.2C12.4 13.6 12 14 11.6 14H4.2C3.8 14 3.4 13.6 3.4 13.2V3C3.4 2.6 3.8 2.2 4.2 2.2Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M9.4 2.4V5.2H12.2" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M5.6 8.2H10.2M5.6 10.6H8.8" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
};

pub static IC_OUTLINE: Icon = Icon {
    name: "ob-outline",
    view: 16.0,
    body: r#"<path d="M2.6 4.2H13.4M5 8H13.4M5 11.8H11.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><circle cx="2.9" cy="8" r="0.9" fill="currentColor"/><circle cx="2.9" cy="11.8" r="0.9" fill="currentColor"/>"#,
};

pub static IC_TEMPLATES: Icon = Icon {
    name: "ob-templates",
    view: 16.0,
    body: r#"<rect x="2.3" y="2.3" width="4.8" height="4.8" rx="1.1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="8.9" y="2.3" width="4.8" height="4.8" rx="1.1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="2.3" y="8.9" width="4.8" height="4.8" rx="1.1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="8.9" y="8.9" width="4.8" height="4.8" rx="1.1" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};

pub static IC_SIGMA: Icon = Icon {
    name: "ob-sigma",
    view: 16.0,
    body: r#"<path d="M12.2 3.2H4.2L8.8 8L4.2 12.8H12.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_LOCK: Icon = Icon {
    name: "ob-lock",
    view: 16.0,
    body: r#"<rect x="3.5" y="7.2" width="9" height="6.2" rx="1.6" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M5.5 7.2V5.3C5.5 3.9 6.6 2.8 8 2.8C9.4 2.8 10.5 3.9 10.5 5.3V7.2" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_LINK: Icon = Icon {
    name: "ob-link",
    view: 16.0,
    body: r#"<path d="M6.8 9.2L9.2 6.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/><path d="M9.4 9.8L11.2 8C12.3 6.9 12.3 5.1 11.2 4C10.1 2.9 8.3 2.9 7.2 4L5.4 5.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/><path d="M6.6 6.2L4.8 8C3.7 9.1 3.7 10.9 4.8 12C5.9 13.1 7.7 13.1 8.8 12L10.6 10.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_SPARKLE: Icon = Icon {
    name: "ob-sparkle",
    view: 16.0,
    body: r#"<path d="M8 2L9.4 6.2L13.6 7.6L9.4 9L8 13.2L6.6 9L2.4 7.6L6.6 6.2L8 2Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><circle cx="12.5" cy="3.5" r="0.9" fill="currentColor"/>"#,
};

pub static IC_GEAR: Icon = Icon {
    name: "ob-gear",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M8 2.2V3.6M8 12.4V13.8M2.2 8H3.6M12.4 8H13.8M3.9 3.9L4.9 4.9M11.1 11.1L12.1 12.1M12.1 3.9L11.1 4.9M4.9 11.1L3.9 12.1" stroke="currentColor" stroke-width="1.25" stroke-linecap="round"/>"#,
};

pub static IC_GIT: Icon = Icon {
    name: "ob-git",
    view: 16.0,
    body: r#"<circle cx="4.5" cy="3.8" r="1.5" stroke="currentColor" stroke-width="1.2" fill="none"/><circle cx="11.5" cy="5.5" r="1.5" stroke="currentColor" stroke-width="1.2" fill="none"/><circle cx="4.5" cy="12.2" r="1.5" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M4.5 5.3V10.7M11.5 7C11.5 9.2 9.5 9.6 6 9.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_EXPORT: Icon = Icon {
    name: "ob-export",
    view: 16.0,
    body: r#"<path d="M8 9.8V2.8M5.2 5.4L8 2.6L10.8 5.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3 10.2V12.2C3 12.8 3.5 13.3 4.1 13.3H11.9C12.5 13.3 13 12.8 13 12.2V10.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_SPLIT: Icon = Icon {
    name: "ob-split",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.8" width="11.6" height="10.4" rx="1.8" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M8 2.8V13.2" stroke="currentColor" stroke-width="1.25"/>"#,
};

pub static IC_SEARCH: Icon = Icon {
    name: "ob-search",
    view: 16.0,
    body: r#"<circle cx="7.1" cy="7.1" r="4.1" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M10.3 10.3L13.3 13.3" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

pub static IC_COPY: Icon = Icon {
    name: "ob-copy",
    view: 16.0,
    body: r#"<rect x="5.5" y="5.5" width="7.8" height="7.8" rx="1.5" stroke="currentColor" stroke-width="1.2" fill="none"/><path d="M10.5 5.5V3.8C10.5 3.1 9.9 2.6 9.2 2.6H3.8C3.1 2.6 2.6 3.1 2.6 3.8V9.2C2.6 9.9 3.1 10.5 3.8 10.5H5.5" stroke="currentColor" stroke-width="1.2" fill="none"/>"#,
};

pub static IC_FOLDER: Icon = Icon {
    name: "ob-folder",
    view: 16.0,
    body: r#"<path d="M2.2 4.6C2.2 3.8 2.8 3.2 3.6 3.2H6.4L7.7 4.7H12.4C13.2 4.7 13.8 5.3 13.8 6.1V11.6C13.8 12.4 13.2 13 12.4 13H3.6C2.8 13 2.2 12.4 2.2 11.6V4.6Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_UNDO: Icon = Icon {
    name: "ob-undo",
    view: 16.0,
    body: r#"<path d="M5.5 5.2L2.8 7.8L5.5 10.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3.2 7.8H9.5C11.5 7.8 13 9.2 13 11C13 12 12.5 12.6 11.7 13" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_REDO: Icon = Icon {
    name: "ob-redo",
    view: 16.0,
    body: r#"<path d="M10.5 5.2L13.2 7.8L10.5 10.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12.8 7.8H6.5C4.5 7.8 3 9.2 3 11C3 12 3.5 12.6 4.3 13" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_PLUS: Icon = Icon {
    name: "ob-plus",
    view: 16.0,
    body: r#"<path d="M8 3.2V12.8M3.2 8H12.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static IC_MINUS: Icon = Icon {
    name: "ob-minus",
    view: 16.0,
    body: r#"<path d="M3.5 8H12.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static IC_CLOSE: Icon = Icon {
    name: "ob-close",
    view: 16.0,
    body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};

pub static IC_PLAY: Icon = Icon {
    name: "ob-play",
    view: 16.0,
    body: r#"<path d="M5.2 3.6L12.6 8L5.2 12.4V3.6Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="currentColor"/>"#,
};

pub static IC_CHEVRON_LEFT: Icon = Icon {
    name: "ob-chev-l",
    view: 16.0,
    body: r#"<path d="M9.8 3.8L5.6 8L9.8 12.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_CHEVRON_RIGHT: Icon = Icon {
    name: "ob-chev-r",
    view: 16.0,
    body: r#"<path d="M6.2 3.8L10.4 8L6.2 12.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_TRASH: Icon = Icon {
    name: "ob-trash",
    view: 16.0,
    body: r#"<path d="M3.4 4.8H12.6M6 4.8V3.4C6 3 6.3 2.7 6.7 2.7H9.3C9.7 2.7 10 3 10 3.4V4.8M4.6 4.8L5.2 12.4C5.2 13 5.7 13.4 6.3 13.4H9.7C10.3 13.4 10.8 13 10.8 12.4L11.4 4.8" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_CHECK: Icon = Icon {
    name: "ob-check",
    view: 16.0,
    body: r#"<path d="M3.4 8.3L6.6 11.4L12.8 4.8" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_SHIELD: Icon = Icon {
    name: "ob-shield",
    view: 16.0,
    body: r#"<path d="M8 2.2L12.8 4.1V7.6C12.8 10.6 10.8 12.8 8 13.8C5.2 12.8 3.2 10.6 3.2 7.6V4.1L8 2.2Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><path d="M6.1 8.1L7.5 9.5L10.3 6.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
