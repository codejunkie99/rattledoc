//! Emil Kowalski + macOS Tahoe Liquid Glass design tokens, frosted glass surfaces,
//! critically damped springs, and crisp 16pt stroke SVG icons for RattleDoc Studio.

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

/// Core Liquid Glass light palette — airy, transparent, minimalist, high-contrast Inter ink,
/// paired with RattleDoc Electric Blue matching our blue app icon.
pub struct GlassPalette {
    // Canvas & ambient studio backdrop
    pub canvas_bg: Color,
    pub canvas_aura_blue: Color,
    pub canvas_aura_sky: Color,

    // Floating Liquid Glass capsules & inspector
    pub glass_surface: Color,
    pub glass_surface_strong: Color,
    pub glass_card: Color,
    pub glass_subtle: Color,
    pub glass_border: Color,
    pub glass_shadow: Color,
    pub paper_shadow: Color,

    // Typography ink
    pub ink: Color,
    pub ink_secondary: Color,
    pub ink_muted: Color,
    pub ink_faint: Color,

    // Electric Blue brand accent (matches blue app icon)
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
    canvas_bg: rgb(243, 246, 251),
    canvas_aura_blue: rgba(59, 130, 246, 0.08),
    canvas_aura_sky: rgba(56, 189, 248, 0.07),

    glass_surface: rgba(255, 255, 255, 0.80),
    glass_surface_strong: rgba(255, 255, 255, 0.90),
    glass_card: rgba(255, 255, 255, 0.94),
    glass_subtle: rgba(15, 23, 42, 0.042),
    glass_border: rgba(15, 23, 42, 0.085),
    glass_shadow: rgba(15, 23, 42, 0.075),
    paper_shadow: rgba(15, 23, 42, 0.12),

    ink: rgb(15, 23, 42),
    ink_secondary: rgb(51, 65, 85),
    ink_muted: rgb(100, 116, 139),
    ink_faint: rgb(148, 163, 184),

    blue: rgb(37, 99, 235),
    blue_hover: rgb(29, 78, 216),
    blue_pressed: rgb(30, 64, 175),
    blue_tint: rgba(37, 99, 235, 0.10),
    blue_border: rgba(37, 99, 235, 0.24),

    success: rgb(22, 163, 74),
    success_tint: rgba(22, 163, 74, 0.11),
    warn: rgb(217, 119, 6),
    danger: rgb(220, 38, 38),
    danger_tint: rgba(220, 38, 38, 0.10),
};

/// Emil Kowalski critically damped spring — swift, crisp, zero rubbery bounce.
pub const SPRING_SNAPPY: Spring = Spring::new(0.20, 0.0);

/// Typography scale (Inter variable / embedded Inter in Rune).
pub const TY_TITLE: TextStyle = TextStyle::new(13.5, 600.0);
pub const TY_HEADING: TextStyle = TextStyle::new(14.5, 600.0);
pub const TY_UI: TextStyle = TextStyle::new(12.5, 500.0);
pub const TY_UI_SEMI: TextStyle = TextStyle::new(12.5, 600.0);
pub const TY_BODY: TextStyle = TextStyle::new(12.5, 450.0);
pub const TY_SMALL: TextStyle = TextStyle::new(11.0, 500.0);
pub const TY_SMALL_SEMI: TextStyle = TextStyle::new(11.0, 600.0);
pub const TY_TINY: TextStyle = TextStyle::new(10.0, 600.0);
pub const TY_MONO: TextStyle = TextStyle::new(12.0, 450.0).mono();

/// Build the configured `rune-kit` theme with frosted Liquid Glass popovers & crisp light tokens.
pub fn studio_kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed {
            bg: rgb(255, 255, 255),
            fg: G.ink,
            accent: G.blue,
        },
        PaletteFocus::Custom(G.blue),
    );
    k.c.border_weak = G.glass_border;
    k.c.border_base = rgba(15, 23, 42, 0.11);
    k.c.border_strong = rgba(15, 23, 42, 0.16);
    k.c.hover = rgba(15, 23, 42, 0.048);
    k.c.bg_base = rgba(255, 255, 255, 0.94);
    k.c.layer_01 = rgba(248, 250, 252, 0.92);
    k.c.layer_02 = rgba(241, 245, 249, 0.90);
    k.metrics.popup_backdrop = Some(PopupBackdrop::frosted(22.0, 0.88));
    k
}

/// Apply frosted macOS Tahoe Liquid Glass styling to a floating capsule or panel.
/// Uses native `SystemMaterial::Glass` on macOS AND in-window `backdrop_blur` everywhere
/// so both native macOS windows and headless Linux snapshots look luminous and crisp.
pub fn glass_capsule(e: El, radius: f32) -> El {
    e.radius(radius)
        .fill(G.glass_surface)
        .border(1.0, G.glass_border)
        .backdrop_blur(18.0)
        .system_material(SystemMaterial::Glass)
        .shadow(6.0, 22.0, G.glass_shadow)
}

pub fn glass_panel(e: El, radius: f32) -> El {
    e.radius(radius)
        .fill(G.glass_surface_strong)
        .border(1.0, G.glass_border)
        .backdrop_blur(22.0)
        .system_material(SystemMaterial::Popover)
        .shadow(12.0, 32.0, rgba(15, 23, 42, 0.10))
}

/// Crisp 16pt stroke SVG icons (Lucide / SF Symbols minimalist aesthetic).
pub static IC_SIDEBAR: Icon = Icon {
    name: "rd-sidebar",
    view: 16.0,
    body: r#"<rect x="2.2" y="2.8" width="11.6" height="10.4" rx="2" stroke="currentColor" stroke-width="1.35" fill="none"/><path d="M6.2 2.8V13.2" stroke="currentColor" stroke-width="1.35"/>"#,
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
    body: r#"<path d="M8 12V4M4.8 7L8 3.8L11.2 7" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_DOWN: Icon = Icon {
    name: "rd-down",
    view: 16.0,
    body: r#"<path d="M8 4V12M4.8 9L8 12.2L11.2 9" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static IC_SHIELD: Icon = Icon {
    name: "rd-shield",
    view: 16.0,
    body: r#"<path d="M8 2.4L12.8 4.4V7.8C12.8 10.7 10.8 12.7 8 13.6C5.2 12.7 3.2 10.7 3.2 7.8V4.4L8 2.4Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><path d="M6.1 8L7.4 9.3L10.1 6.5" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
