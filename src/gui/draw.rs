//! Рисование в «дизайнерских» координатах, масштабируемых под размер окна.

use macroquad::prelude::*;

use super::theme::with_alpha;

pub const WIDTH: f32 = 560.0;
pub const HEIGHT: f32 = 760.0;

#[derive(Clone, Copy)]
pub struct View {
    scale: f32,
    origin: Vec2,
}

impl View {
    pub fn fit() -> Self {
        let scale = (screen_width() / WIDTH).min(screen_height() / HEIGHT).max(0.1);
        let origin = vec2(
            (screen_width() - WIDTH * scale) / 2.0,
            (screen_height() - HEIGHT * scale) / 2.0,
        );
        View { scale, origin }
    }

    pub fn shifted(mut self, by: Vec2) -> Self {
        self.origin += by * self.scale;
        self
    }

    pub fn to_screen(self, p: Vec2) -> Vec2 {
        self.origin + p * self.scale
    }

    pub fn mouse(self) -> Vec2 {
        (Vec2::from(mouse_position()) - self.origin) / self.scale
    }

    /// Скруглённый прямоугольник веером треугольников — без наложений,
    /// поэтому полупрозрачность выглядит ровно.
    pub fn rrect(self, r: Rect, radius: f32, color: Color) {
        if r.w <= 0.0 || r.h <= 0.0 || color.a <= 0.0 {
            return;
        }
        const STEPS: usize = 8;
        let radius = radius.min(r.w / 2.0).min(r.h / 2.0);
        let corners = [
            (vec2(r.x + r.w - radius, r.y + radius), -0.25),
            (vec2(r.x + r.w - radius, r.y + r.h - radius), 0.0),
            (vec2(r.x + radius, r.y + r.h - radius), 0.25),
            (vec2(r.x + radius, r.y + radius), 0.5),
        ];
        let center = self.to_screen(vec2(r.x + r.w / 2.0, r.y + r.h / 2.0));
        let points: Vec<Vec2> = corners
            .iter()
            .flat_map(|&(c, start)| {
                (0..=STEPS).map(move |i| {
                    let a = (start + 0.25 * i as f32 / STEPS as f32) * std::f32::consts::TAU;
                    c + vec2(a.cos(), a.sin()) * radius
                })
            })
            .map(|p| self.to_screen(p))
            .collect();
        for (i, &p) in points.iter().enumerate() {
            draw_triangle(center, p, points[(i + 1) % points.len()], color);
        }
    }

    pub fn circle(self, p: Vec2, radius: f32, color: Color) {
        let p = self.to_screen(p);
        draw_circle(p.x, p.y, radius * self.scale, color);
    }

    pub fn square(self, center: Vec2, side: f32, rotation: f32, color: Color) {
        let p = self.to_screen(center);
        draw_rectangle_ex(
            p.x,
            p.y,
            side * self.scale,
            side * self.scale * 0.6,
            DrawRectangleParams {
                offset: vec2(0.5, 0.5),
                rotation,
                color,
            },
        );
    }

    fn glyphs(self, size: f32) -> (u16, f32) {
        let px = (size * self.scale).max(1.0);
        // Крупные ступени размеров, чтобы не переполнять кэш глифов.
        let base = ((px / 8.0).ceil() * 8.0).min(192.0);
        (base as u16, px / base)
    }

    pub fn text_width(self, text: &str, size: f32, font: &Font) -> f32 {
        let (font_size, font_scale) = self.glyphs(size);
        measure_text(text, Some(font), font_size, font_scale).width / self.scale
    }

    /// Текст, центрированный в точке `center`.
    pub fn text(self, text: &str, center: Vec2, size: f32, font: &Font, color: Color) {
        let (font_size, font_scale) = self.glyphs(size);
        if font_scale <= 0.0 || color.a <= 0.0 {
            return;
        }
        let width = measure_text(text, Some(font), font_size, font_scale).width;
        // Высота заглавной буквы — чтобы базовая линия не прыгала.
        let cap = measure_text("H", Some(font), font_size, font_scale).offset_y;
        let p = self.to_screen(center);
        draw_text_ex(
            text,
            p.x - width / 2.0,
            p.y + cap / 2.0,
            TextParams {
                font: Some(font),
                font_size,
                font_scale,
                color,
                ..Default::default()
            },
        );
    }

    /// Плитка с тенью, бликом и свечением для крупных значений.
    pub fn tile(self, r: Rect, value: u32, colors: (Color, Color), font: &Font, alpha: f32) {
        let (bg, fg) = colors;
        let radius = r.w * 0.12;
        if value >= 128 {
            let pulse = 0.8 + 0.2 * (get_time() as f32 * 2.5).sin();
            for i in 1..=4 {
                let g = i as f32 * r.w * 0.025;
                let glow = Rect::new(r.x - g, r.y - g, r.w + g * 2.0, r.h + g * 2.0);
                self.rrect(glow, radius + g, with_alpha(bg, 0.07 * pulse * alpha));
            }
        }
        let shadow = Rect::new(r.x, r.y + r.h * 0.045, r.w, r.h);
        self.rrect(shadow, radius, Color::new(0.0, 0.0, 0.0, 0.22 * alpha));
        self.rrect(r, radius, with_alpha(bg, alpha));
        let shine = Rect::new(r.x + r.w * 0.08, r.y + r.h * 0.06, r.w * 0.84, r.h * 0.28);
        self.rrect(shine, radius * 0.8, Color::new(1.0, 1.0, 1.0, 0.09 * alpha));

        let label = value.to_string();
        let mut size = r.w * 0.46;
        let width = self.text_width(&label, size, font);
        if width > r.w * 0.82 {
            size *= r.w * 0.82 / width;
        }
        let center = vec2(r.x + r.w / 2.0, r.y + r.h / 2.0);
        self.text(&label, center, size, font, with_alpha(fg, alpha));
    }
}
