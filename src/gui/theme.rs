//! Цвета светлой и тёмной тем.

use macroquad::prelude::Color;

pub struct Theme {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub board: Color,
    pub cell: Color,
    pub panel: Color,
    pub text: Color,
    pub text_soft: Color,
    pub accent: Color,
    dark: bool,
}

fn hex(v: u32) -> Color {
    Color::from_hex(v)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Theme {
                bg_top: hex(0x1B1E2E),
                bg_bottom: hex(0x10121C),
                board: hex(0x262A40),
                cell: hex(0x30354F),
                panel: hex(0x2C3048),
                text: hex(0xF4F5FB),
                text_soft: hex(0x9298B8),
                accent: hex(0x6C7BFF),
                dark,
            }
        } else {
            Theme {
                bg_top: hex(0xFBF8F1),
                bg_bottom: hex(0xF0E9DD),
                board: hex(0xBBADA0),
                cell: hex(0xCDC1B4),
                panel: hex(0xBBADA0),
                text: hex(0x5F554C),
                text_soft: hex(0x948879),
                accent: hex(0xE8835A),
                dark,
            }
        }
    }

    /// (фон плитки, цвет цифр)
    pub fn tile(&self, value: u32) -> (Color, Color) {
        let level = value.max(2).trailing_zeros() as usize - 1;
        const DARK: [u32; 12] = [
            0x46507A, 0x54639C, 0x3A7BD5, 0x2A95D0, 0x1FA9A4, 0x27AE72, 0x7CAF3F, 0xD9A51E,
            0xEC8626, 0xE9555B, 0xDB3F95, 0x9455E0,
        ];
        const LIGHT: [u32; 12] = [
            0xEEE4DA, 0xEDE0C8, 0xF2B179, 0xF59563, 0xF67C5F, 0xF65E3B, 0xEDCF72, 0xEDCC61,
            0xEDC850, 0xEDC53F, 0xEDC22E, 0x3C3A32,
        ];
        let table = if self.dark { &DARK } else { &LIGHT };
        let bg = hex(table[level.min(table.len() - 1)]);
        let fg = if !self.dark && value <= 4 {
            hex(0x776E65)
        } else {
            hex(0xFFFFFF)
        };
        (bg, fg)
    }
}
