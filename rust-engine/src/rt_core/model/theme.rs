// AUTO-GENERATED from Rattle .rt source by tools/rattle_to_rust.py

#[derive(Clone, Copy)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const WHITE: Rgb = Rgb { r: 255, g: 255, b: 255 };
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    pub fn new(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    pub fn is_white(self) -> bool {
        self.r == 255 && self.g == 255 && self.b == 255
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Rgb,
    pub surface: Rgb,
    pub primary: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub border: Rgb,
    pub info: Rgb,
    pub info_tint: Rgb,
    pub success: Rgb,
    pub success_tint: Rgb,
    pub warn: Rgb,
    pub warn_tint: Rgb,
    pub danger: Rgb,
    pub danger_tint: Rgb,
}

impl Theme {
    pub fn slate() -> Theme {
        Theme {
            bg: Rgb { r: 0xFF, g: 0xFF, b: 0xFF },
            surface: Rgb { r: 0xF4, g: 0xF6, b: 0xF9 },
            primary: Rgb { r: 0x0F, g: 0x17, b: 0x2A },
            accent: Rgb { r: 0x25, g: 0x63, b: 0xEB },
            text: Rgb { r: 0x1E, g: 0x29, b: 0x3B },
            muted: Rgb { r: 0x64, g: 0x74, b: 0x8B },
            border: Rgb { r: 0xCB, g: 0xD5, b: 0xE1 },
            info: Rgb { r: 0x25, g: 0x63, b: 0xEB },
            info_tint: Rgb { r: 0xEF, g: 0xF6, b: 0xFF },
            success: Rgb { r: 0x16, g: 0xA3, b: 0x4A },
            success_tint: Rgb { r: 0xF0, g: 0xFD, b: 0xF4 },
            warn: Rgb { r: 0xD9, g: 0x77, b: 0x06 },
            warn_tint: Rgb { r: 0xFF, g: 0xFB, b: 0xEB },
            danger: Rgb { r: 0xDC, g: 0x26, b: 0x26 },
            danger_tint: Rgb { r: 0xFE, g: 0xF2, b: 0xF2 },
        }
    }

    pub fn ocean() -> Theme {
        let mut t = Theme::slate();
        t.bg = Rgb { r: 0xFF, g: 0xFF, b: 0xFF };
        t.surface = Rgb { r: 0xF0, g: 0xF9, b: 0xFF };
        t.primary = Rgb { r: 0x0C, g: 0x4A, b: 0x6E };
        t.accent = Rgb { r: 0x02, g: 0x84, b: 0xC7 };
        t.text = Rgb { r: 0x1E, g: 0x29, b: 0x3B };
        t.muted = Rgb { r: 0x64, g: 0x74, b: 0x8B };
        t.border = Rgb { r: 0xBA, g: 0xE6, b: 0xFD };
        t
    }

    pub fn forest() -> Theme {
        let mut t = Theme::slate();
        t.bg = Rgb { r: 0xFF, g: 0xFF, b: 0xFF };
        t.surface = Rgb { r: 0xF0, g: 0xFD, b: 0xF4 };
        t.primary = Rgb { r: 0x14, g: 0x53, b: 0x2D };
        t.accent = Rgb { r: 0x16, g: 0xA3, b: 0x4A };
        t.text = Rgb { r: 0x1F, g: 0x29, b: 0x37 };
        t.muted = Rgb { r: 0x6B, g: 0x72, b: 0x80 };
        t.border = Rgb { r: 0xBB, g: 0xF7, b: 0xD0 };
        t
    }

    pub fn warm() -> Theme {
        let mut t = Theme::slate();
        t.bg = Rgb { r: 0xFF, g: 0xFD, b: 0xF9 };
        t.surface = Rgb { r: 0xFE, g: 0xF3, b: 0xC7 };
        t.primary = Rgb { r: 0x7C, g: 0x2D, b: 0x12 };
        t.accent = Rgb { r: 0xD9, g: 0x77, b: 0x06 };
        t.text = Rgb { r: 0x29, g: 0x25, b: 0x24 };
        t.muted = Rgb { r: 0x78, g: 0x71, b: 0x6C };
        t.border = Rgb { r: 0xFD, g: 0xE6, b: 0x8A };
        t
    }

    pub fn dark() -> Theme {
        Theme {
            bg: Rgb { r: 0x0F, g: 0x17, b: 0x2A },
            surface: Rgb { r: 0x1E, g: 0x29, b: 0x3B },
            primary: Rgb { r: 0xF8, g: 0xFA, b: 0xFC },
            accent: Rgb { r: 0x38, g: 0xBD, b: 0xF8 },
            text: Rgb { r: 0xE2, g: 0xE8, b: 0xF0 },
            muted: Rgb { r: 0x94, g: 0xA3, b: 0xB8 },
            border: Rgb { r: 0x33, g: 0x41, b: 0x55 },
            info: Rgb { r: 0x38, g: 0xBD, b: 0xF8 },
            info_tint: Rgb { r: 0x1E, g: 0x29, b: 0x3B },
            success: Rgb { r: 0x22, g: 0xC5, b: 0x5E },
            success_tint: Rgb { r: 0x14, g: 0x33, b: 0x26 },
            warn: Rgb { r: 0xF5, g: 0x9E, b: 0x0B },
            warn_tint: Rgb { r: 0x33, g: 0x26, b: 0x14 },
            danger: Rgb { r: 0xEF, g: 0x44, b: 0x44 },
            danger_tint: Rgb { r: 0x3B, g: 0x1A, b: 0x1E },
        }
    }

    pub fn by_id(id: u8) -> Theme {
        match id {
            1 => Theme::ocean(),
            2 => Theme::forest(),
            3 => Theme::warm(),
            4 => Theme::dark(),
            _ => Theme::slate(),
        }
    }
}
