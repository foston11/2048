//! Частицы, всплывающие очки, тряска и функции плавности.

use macroquad::prelude::*;
use macroquad::rand::gen_range;

use super::draw::{View, HEIGHT, WIDTH};
use super::theme::with_alpha;

pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Плавность с лёгким «перелётом».
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.70158 * t * t * t + 1.70158 * t * t
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
    confetti: bool,
}

struct Floater {
    text: String,
    pos: Vec2,
    age: f32,
}

#[derive(Default)]
pub struct Effects {
    particles: Vec<Particle>,
    floaters: Vec<Floater>,
    shake: f32,
}

impl Effects {
    pub fn burst(&mut self, center: Vec2, ring: f32, color: Color, count: usize, power: f32) {
        for _ in 0..count {
            let angle = gen_range(0.0, std::f32::consts::TAU);
            let speed = gen_range(0.4, 1.0) * power;
            let life = gen_range(0.3, 0.6);
            self.particles.push(Particle {
                // Старт с краёв плитки, чтобы не закрывать цифру.
                pos: center + vec2(angle.cos(), angle.sin()) * ring,
                vel: vec2(angle.cos(), angle.sin()) * speed,
                life,
                max_life: life,
                size: gen_range(2.5, 6.0),
                color,
                confetti: false,
            });
        }
    }

    pub fn confetti(&mut self) {
        const COLORS: [Color; 5] = [PINK, GOLD, SKYBLUE, LIME, VIOLET];
        for i in 0..180 {
            let life = gen_range(2.0, 3.5);
            self.particles.push(Particle {
                pos: vec2(gen_range(0.0, WIDTH), gen_range(-HEIGHT * 0.5, 0.0)),
                vel: vec2(gen_range(-40.0, 40.0), gen_range(80.0, 260.0)),
                life,
                max_life: life,
                size: gen_range(7.0, 13.0),
                color: COLORS[i % COLORS.len()],
                confetti: true,
            });
        }
    }

    pub fn float_text(&mut self, text: String, pos: Vec2) {
        self.floaters.push(Floater { text, pos, age: 0.0 });
    }

    pub fn shake(&mut self, strength: f32) {
        self.shake = self.shake.max(strength);
    }

    pub fn offset(&self) -> Vec2 {
        if self.shake < 0.1 {
            return Vec2::ZERO;
        }
        vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * self.shake
    }

    pub fn clear(&mut self) {
        *self = Effects::default();
    }

    pub fn update(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.life -= dt;
            p.pos += p.vel * dt;
            if p.confetti {
                p.vel.x += (p.pos.y * 0.04).sin() * 60.0 * dt;
            } else {
                p.vel *= 1.0 - (4.0 * dt).min(1.0);
            }
        }
        self.particles.retain(|p| p.life > 0.0);
        for f in &mut self.floaters {
            f.age += dt;
        }
        self.floaters.retain(|f| f.age < 0.8);
        self.shake *= 1.0 - (9.0 * dt).min(1.0);
    }

    pub fn draw_particles(&self, view: View) {
        for p in &self.particles {
            let k = (p.life / p.max_life).clamp(0.0, 1.0);
            if p.confetti {
                let color = with_alpha(p.color, (k * 3.0).min(1.0));
                view.square(p.pos, p.size, p.life * 6.0, color);
            } else {
                view.circle(p.pos, p.size * k, with_alpha(p.color, k));
            }
        }
    }

    pub fn draw_floaters(&self, view: View, font: &Font, color: Color) {
        for f in &self.floaters {
            let k = f.age / 0.8;
            let pos = f.pos - vec2(0.0, 40.0 * ease_out_cubic(k));
            view.text(&f.text, pos, 26.0, font, with_alpha(color, 1.0 - k * k));
        }
    }
}
