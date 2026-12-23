//! Цвета игры: светлая тема.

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
    pub fn new() -> Self {
        Theme {
            bg_top: hex(0xFBF8F1),
            bg_bottom: hex(0xF0E9DD),
            board: hex(0xBBADA0),
            cell: hex(0xCDC1B4),
            panel: hex(0xBBADA0),
            text: hex(0x5F554C),
            text_soft: hex(0x948879),
            accent: hex(0xE8835A),
        }
    }

    /// (фон плитки, цвет цифр)
    pub fn tile(&self, value: u32) -> (Color, Color) {
        const COLORS: [u32; 12] = [
            0xEEE4DA, 0xEDE0C8, 0xF2B179, 0xF59563, 0xF67C5F, 0xF65E3B, 0xEDCF72, 0xEDCC61,
            0xEDC850, 0xEDC53F, 0xEDC22E, 0x3C3A32,
        ];
        let level = value.max(2).trailing_zeros() as usize - 1;
        let bg = hex(COLORS[level.min(COLORS.len() - 1)]);
        let fg = if value <= 4 { hex(0x776E65) } else { hex(0xFFFFFF) };
        (bg, fg)
    }
}
