#![allow(dead_code)]
//! Emil Kowalski + Apple macOS Tahoe Liquid Glass Light-Table design tokens,
//! luminous frosted glass capsules, critically damped springs, and crisp 16pt stroke SVG icons.

use rune::{Color, El, Icon, Spring, SystemMaterial, TextStyle};
use rune_kit::{Kit, PaletteFocus, PaletteSeed, PopupBackdrop};

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: (r as f32) / 255.0,
        g: (g as f32) / 255.0,
        b: (b as f32) / 255.0,
        a,
    }
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    rgba(r, g, b, 1.0)
}

/// Luminous frosted silver-blue Light-Table Liquid Glass palette paired with Electric Cobalt Blue.
pub struct GlassPalette {
    // Architectural light-table canvas
    pub canvas_bg: Color,
    pub grid_line: Color,
    pub grid_major: Color,
    pub canvas_aura_blue: Color,
    pub canvas_aura_sky: Color,

    // Floating Liquid Glass capsules & overlays
    pub glass_surface: Color,
    pub glass_surface_strong: Color,
    pub glass_card: Color,
    pub glass_subtle: Color,
    pub glass_border: Color,
    pub glass_specular: Color,
    pub glass_shadow: Color,
    pub paper_shadow: Color,
    pub composer_glow: Color,

    // Typography ink
    pub ink: Color,
    pub ink_secondary: Color,
    pub ink_muted: Color,
    pub ink_faint: Color,

    // Electric Cobalt Blue brand accent (matches blue app icon)
    pub blue: Color,
    pub blue_hover: Color,
    pub blue_pressed: Color,
    pub blue_tint: Color,
    pub blue_border: Color,

    // Semantic tones
    pub success: Color,
    pub success_tint: Color,
    pub warn: Color,
    pub danger: Color,
    pub danger_tint: Color,
}

pub const G: GlassPalette = GlassPalette {
    canvas_bg: rgb(238, 242, 247),
    grid_line: rgba(15, 23, 42, 0.036),
    grid_major: rgba(37, 99, 235, 0.055),
    canvas_aura_blue: rgba(59, 130, 246, 0.085),
    canvas_aura_sky: rgba(56, 189, 248, 0.075),

    glass_surface: rgba(255, 255, 255, 0.78),
    glass_surface_strong: rgba(255, 255, 255, 0.90),
    glass_card: rgba(255, 255, 255, 0.96),
    glass_subtle: rgba(15, 23, 42, 0.045),
    glass_border: rgba(15, 23, 42, 0.085),
    glass_specular: rgba(255, 255, 255, 0.85),
    glass_shadow: rgba(15, 23, 42, 0.08),
    paper_shadow: rgba(15, 23, 42, 0.14),
    composer_glow: rgba(37, 99, 235, 0.14),

    ink: rgb(15, 23, 42),
    ink_secondary: rgb(51, 65, 85),
    ink_muted: rgb(100, 116, 139),
    ink_faint: rgb(148, 163, 184),

    blue: rgb(37, 99, 235),
    blue_hover: rgb(29, 78, 216),
    blue_pressed: rgb(30, 64, 175),
    blue_tint: rgba(37, 99, 235, 0.10),
    blue_border: rgba(37, 99, 235, 0.28),

    success: rgb(22, 163, 74),
    success_tint: rgba(22, 163, 74, 0.11),
    warn: rgb(217, 119, 6),
    danger: rgb(220, 38, 38),
    danger_tint: rgba(220, 38, 38, 0.10),
};

/// Midnight Obsidian Dark Glass palette (deep obsidian studio + soft cobalt halo behind crisp white paper).
pub const G_DARK: GlassPalette = GlassPalette {
    canvas_bg: rgb(7, 9, 14),
    grid_line: rgba(255, 255, 255, 0.026),
    grid_major: rgba(59, 130, 246, 0.075),
    canvas_aura_blue: rgba(37, 99, 235, 0.0),
    canvas_aura_sky: rgba(14, 165, 233, 0.0),

    glass_surface: rgba(15, 19, 28, 0.88),
    glass_surface_strong: rgba(17, 22, 32, 0.95),
    glass_card: rgba(24, 30, 44, 0.92),
    glass_subtle: rgba(255, 255, 255, 0.06),
    glass_border: rgba(255, 255, 255, 0.11),
    glass_specular: rgba(255, 255, 255, 0.18),
    glass_shadow: rgba(0, 0, 0, 0.55),
    paper_shadow: rgba(37, 99, 235, 0.34),
    composer_glow: rgba(37, 99, 235, 0.34),

    ink: rgb(241, 245, 249),
    ink_secondary: rgb(203, 213, 225),
    ink_muted: rgb(148, 163, 184),
    ink_faint: rgb(100, 116, 139),

    blue: rgb(59, 130, 246),
    blue_hover: rgb(37, 99, 235),
    blue_pressed: rgb(29, 78, 216),
    blue_tint: rgba(59, 130, 246, 0.18),
    blue_border: rgba(96, 165, 250, 0.42),

    success: rgb(52, 211, 153),
    success_tint: rgba(16, 185, 129, 0.16),
    warn: rgb(251, 191, 36),
    danger: rgb(248, 113, 113),
    danger_tint: rgba(239, 68, 68, 0.16),
};

#[inline]
pub fn palette(dark: bool) -> &'static GlassPalette {
    if dark { &G_DARK } else { &G }
}

/// Emil Kowalski critically damped spring — swift, crisp, zero rubbery bounce.
pub const SPRING_SNAPPY: Spring = Spring::new(0.20, 0.0);

/// Typography scale (Inter variable + monospace).
pub const TY_TITLE: TextStyle = TextStyle::new(13.5, 600.0);
pub const TY_HEADING: TextStyle = TextStyle::new(15.0, 650.0);
pub const TY_UI: TextStyle = TextStyle::new(12.5, 500.0);
pub const TY_UI_SEMI: TextStyle = TextStyle::new(12.5, 600.0);
#[allow(dead_code)]
pub const TY_BODY: TextStyle = TextStyle::new(12.5, 450.0);
pub const TY_SMALL: TextStyle = TextStyle::new(11.0, 500.0);
pub const TY_SMALL_SEMI: TextStyle = TextStyle::new(11.0, 600.0);
pub const TY_TINY: TextStyle = TextStyle::new(10.0, 600.0);
pub const TY_MONO: TextStyle = TextStyle::new(12.0, 450.0).mono();
pub const TY_MONO_TINY: TextStyle = TextStyle::new(10.0, 600.0).mono();

/// Build the configured `rune-kit` theme for Light Table or Obsidian Dark Glass.
pub fn studio_kit_for(dark: bool) -> Kit {
    let p = palette(dark);
    let mut k = Kit::from_palette_focus(
        PaletteSeed {
            bg: if dark { rgb(19, 24, 34) } else { rgb(255, 255, 255) },
            fg: p.ink,
            accent: p.blue,
        },
        PaletteFocus::Custom(p.blue),
    );
    k.c.border_weak = p.glass_border;
    k.c.border_base = if dark { rgba(255, 255, 255, 0.13) } else { rgba(15, 23, 42, 0.11) };
    k.c.border_strong = if dark { rgba(255, 255, 255, 0.20) } else { rgba(15, 23, 42, 0.16) };
    k.c.hover = p.glass_subtle;
    k.c.bg_base = if dark { rgba(19, 24, 34, 0.96) } else { rgba(255, 255, 255, 0.94) };
    k.c.layer_01 = if dark { rgba(26, 33, 46, 0.95) } else { rgba(248, 250, 252, 0.92) };
    k.c.layer_02 = if dark { rgba(34, 43, 60, 0.92) } else { rgba(241, 245, 249, 0.90) };
    k.metrics.popup_backdrop = Some(PopupBackdrop::frosted(22.0, 0.88));
    k
}

/// Apply frosted Liquid Glass styling to a floating capsule (Light Table or Obsidian).
pub fn glass_capsule_for(e: El, radius: f32, dark: bool) -> El {
    let p = palette(dark);
    e.radius(radius)
        .fill(p.glass_surface)
        .border(1.0, p.glass_border)
        .backdrop_blur(20.0)
        .system_material(SystemMaterial::Glass)
        .shadow(8.0, 26.0, p.glass_shadow)
}

/// Apply luminous frosted Liquid Glass styling to the floating composer bar with cobalt glow.
pub fn glass_composer_for(e: El, radius: f32, dark: bool) -> El {
    let p = palette(dark);
    e.radius(radius)
        .fill(if dark { rgba(20, 26, 38, 0.90) } else { rgba(255, 255, 255, 0.86) })
        .border(1.0, if dark { rgba(96, 165, 250, 0.26) } else { rgba(37, 99, 235, 0.16) })
        .backdrop_blur(24.0)
        .system_material(SystemMaterial::Glass)
        .shadow(12.0, 36.0, p.composer_glow)
}

pub fn glass_panel_for(e: El, radius: f32, dark: bool) -> El {
    let p = palette(dark);
    e.radius(radius)
        .fill(p.glass_surface_strong)
        .border(1.0, p.glass_border)
        .backdrop_blur(24.0)
        .system_material(SystemMaterial::Popover)
        .shadow(16.0, 44.0, if dark { rgba(0, 0, 0, 0.55) } else { rgba(15, 23, 42, 0.12) })
}

/// Crisp 16pt stroke SVG icons (SF Symbols / Lucide minimalist aesthetic).
pub static IC_SPARKLE: Icon = Icon {
    name: "rd-sparkle",
    view: 16.0,
    body: r#"<path d="M8 2L9.4 6.2L13.6 7.6L9.4 9L8 13.2L6.6 9L2.4 7.6L6.6 6.2L8 2Z" stroke="currentColor" stroke-width="1.25" stroke-linejoin="round" fill="none"/><circle cx="12.5" cy="3.5" r="0.9" fill="currentColor"/>"#,
};

pub static IC_MOON: Icon = Icon {
    name: "rd-moon",
    view: 16.0,
    body: r#"<path d="M12.6 10.1A5.2 5.2 0 0 1 5.9 3.4A5.4 5.4 0 1 0 12.6 10.1Z" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_SUN: Icon = Icon {
    name: "rd-sun",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="3" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M8 2.2V3.4M8 12.6V13.8M2.2 8H3.4M12.6 8H13.8M3.9 3.9L4.8 4.8M11.2 11.2L12.1 12.1M12.1 3.9L11.2 4.8M4.8 11.2L3.9 12.1" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
};

pub static IC_COPY: Icon = Icon {
    name: "rd-copy",
    view: 16.0,
    body: r#"<rect x="5.5" y="5.5" width="7.8" height="7.8" rx="1.6" stroke="currentColor" stroke-width="1.25" fill="none"/><path d="M10.5 5.5V3.8C10.5 3.1 9.9 2.6 9.2 2.6H3.8C3.1 2.6 2.6 3.1 2.6 3.8V9.2C2.6 9.9 3.1 10.5 3.8 10.5H5.5" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};

#[allow(dead_code)]
pub static IC_SIDEBAR: Icon = Icon {
    name: "rd-sidebar",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.8" width="11.6" height="10.4" rx="2" stroke="currentColor" stroke-width="1.35" fill="none"/><path d="M6.2 2.8V13.2" stroke="currentColor" stroke-width="1.35"/>"#,
};

pub static IC_TERMINAL: Icon = Icon {
    name: "rd-terminal",
    view: 16.0,
    body: r#"<rect x="2" y="2.8" width="12" height="10.4" rx="2.2" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M5 6.4L7.2 8.2L5 10" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M8.5 10H11" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};

pub static IC_LOCK: Icon = Icon {
    name: "rd-lock",
    view: 16.0,
    body: r#"<rect x="3.5" y="7.2" width="9" height="6.2" rx="1.6" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M5.5 7.2V5.3C5.5 3.9 6.6 2.8 8 2.8C9.4 2.8 10.5 3.9 10.5 5.3V7.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_SPREAD: Icon = Icon {
    name: "rd-spread",
    view: 16.0,
    body: r#"<rect x="1.8" y="3.2" width="3.5" height="9.6" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="6.25" y="3.2" width="3.5" height="9.6" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/><rect x="10.7" y="3.2" width="3.5" height="9.6" rx="1" stroke="currentColor" stroke-width="1.25" fill="none"/>"#,
};

pub static IC_FOCUS: Icon = Icon {
    name: "rd-focus",
    view: 16.0,
    body: r#"<rect x="3.5" y="2.2" width="9" height="11.6" rx="1.5" stroke="currentColor" stroke-width="1.3" fill="none"/><path d="M6 5.5H10M6 8H10M6 10.5H8.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
};

pub static IC_CHEVRON_DOWN: Icon = Icon {
    name: "rd-chev-d",
    view: 16.0,
    body: r#"<path d="M4.2 6.2L8 10L11.8 6.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_UNDO: Icon = Icon {
    name: "rd-undo",
    view: 16.0,
    body: r#"<path d="M5.5 5.2L2.8 7.8L5.5 10.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3.2 7.8H9.5C11.5 7.8 13 9.2 13 11C13 12 12.5 12.6 11.7 13" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_REDO: Icon = Icon {
    name: "rd-redo",
    view: 16.0,
    body: r#"<path d="M10.5 5.2L13.2 7.8L10.5 10.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12.8 7.8H6.5C4.5 7.8 3 9.2 3 11C3 12 3.5 12.6 4.3 13" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_TEMPLATES: Icon = Icon {
    name: "rd-templates",
    view: 16.0,
    body: r#"<rect x="2.3" y="2.3" width="4.8" height="4.8" rx="1.2" stroke="currentColor" stroke-width="1.3" fill="none"/><rect x="8.9" y="2.3" width="4.8" height="4.8" rx="1.2" stroke="currentColor" stroke-width="1.3" fill="none"/><rect x="2.3" y="8.9" width="4.8" height="4.8" rx="1.2" stroke="currentColor" stroke-width="1.3" fill="none"/><rect x="8.9" y="8.9" width="4.8" height="4.8" rx="1.2" stroke="currentColor" stroke-width="1.3" fill="none"/>"#,
};

pub static IC_PALETTE: Icon = Icon {
    name: "rd-palette",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="5.5" stroke="currentColor" stroke-width="1.3" fill="none"/><circle cx="6.2" cy="6.6" r="0.9" fill="currentColor"/><circle cx="9.8" cy="6.6" r="0.9" fill="currentColor"/><circle cx="8" cy="10.2" r="0.9" fill="currentColor"/>"#,
};

pub static IC_FOLDER: Icon = Icon {
    name: "rd-folder",
    view: 16.0,
    body: r#"<path d="M2.2 4.6C2.2 3.8 2.8 3.2 3.6 3.2H6.4L7.7 4.7H12.4C13.2 4.7 13.8 5.3 13.8 6.1V11.6C13.8 12.4 13.2 13 12.4 13H3.6C2.8 13 2.2 12.4 2.2 11.6V4.6Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_SEARCH: Icon = Icon {
    name: "rd-search",
    view: 16.0,
    body: r#"<circle cx="7.1" cy="7.1" r="4.1" stroke="currentColor" stroke-width="1.35" fill="none"/><path d="M10.3 10.3L13.3 13.3" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/>"#,
};

pub static IC_EXPORT: Icon = Icon {
    name: "rd-export",
    view: 16.0,
    body: r#"<path d="M8 2.8V9.8M5.2 7.2L8 10L10.8 7.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3 11.5V12.5C3 13.1 3.5 13.5 4.1 13.5H11.9C12.5 13.5 13 13.1 13 12.5V11.5" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" fill="none"/>"#,
};

pub static IC_CODE: Icon = Icon {
    name: "rd-code",
    view: 16.0,
    body: r#"<path d="M5.4 5L2.4 8L5.4 11M10.6 5L13.6 8L10.6 11M9 3.6L7 12.4" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_PLUS: Icon = Icon {
    name: "rd-plus",
    view: 16.0,
    body: r#"<path d="M8 3.2V12.8M3.2 8H12.8" stroke="currentColor" stroke-width="1.45" stroke-linecap="round"/>"#,
};

pub static IC_MINUS: Icon = Icon {
    name: "rd-minus",
    view: 16.0,
    body: r#"<path d="M3.5 8H12.5" stroke="currentColor" stroke-width="1.45" stroke-linecap="round"/>"#,
};

pub static IC_CLOSE: Icon = Icon {
    name: "rd-close",
    view: 16.0,
    body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
};

pub static IC_PLAY: Icon = Icon {
    name: "rd-play",
    view: 16.0,
    body: r#"<path d="M5.2 3.6L12.6 8L5.2 12.4V3.6Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="currentColor"/>"#,
};

pub static IC_CHEVRON_LEFT: Icon = Icon {
    name: "rd-chev-l",
    view: 16.0,
    body: r#"<path d="M9.8 3.8L5.6 8L9.8 12.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_CHEVRON_RIGHT: Icon = Icon {
    name: "rd-chev-r",
    view: 16.0,
    body: r#"<path d="M6.2 3.8L10.4 8L6.2 12.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_TRASH: Icon = Icon {
    name: "rd-trash",
    view: 16.0,
    body: r#"<path d="M3.4 4.8H12.6M6 4.8V3.4C6 3 6.3 2.7 6.7 2.7H9.3C9.7 2.7 10 3 10 3.4V4.8M4.6 4.8L5.2 12.4C5.2 13 5.7 13.4 6.3 13.4H9.7C10.3 13.4 10.8 13 10.8 12.4L11.4 4.8" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_CHECK: Icon = Icon {
    name: "rd-check",
    view: 16.0,
    body: r#"<path d="M3.4 8.3L6.6 11.4L12.8 4.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_UP: Icon = Icon {
    name: "rd-up",
    view: 16.0,
    body: r#"<path d="M4.2 9.8L8 6L11.8 9.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_DOWN: Icon = Icon {
    name: "rd-down",
    view: 16.0,
    body: r#"<path d="M4.2 6.2L8 10L11.8 6.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_SHIELD: Icon = Icon {
    name: "rd-shield",
    view: 16.0,
    body: r#"<path d="M8 2.2L12.8 4.1V7.6C12.8 10.6 10.8 12.8 8 13.8C5.2 12.8 3.2 10.6 3.2 7.6V4.1L8 2.2Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M6.1 8.1L7.5 9.5L10.3 6.5" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
