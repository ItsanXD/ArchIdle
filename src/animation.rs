//! Floating-particle simulation and Cairo rendering.

use crate::config::{parse_color, Animation, Rgb};
use gtk4::cairo;
use std::f64::consts::TAU;

struct Particle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    color: Rgb,
}

pub struct ParticleSystem {
    particles: Vec<Particle>,
    width: f64,
    height: f64,
    link_distance: f64,
    size: f64,
    background: Rgb,
    cfg: Animation,
    seed: u64,
}

impl ParticleSystem {
    pub fn new(cfg: &Animation, seed: u64) -> Self {
        Self {
            particles: Vec::new(),
            width: 0.0,
            height: 0.0,
            link_distance: cfg.link_distance,
            size: cfg.particle_size,
            background: parse_color(&cfg.background_color).unwrap_or_default(),
            cfg: cfg.clone(),
            seed: seed | 1,
        }
    }

    /// Small xorshift generator returning a value in [0, 1).
    fn random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }

    fn resize(&mut self, width: f64, height: f64) {
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        let colors: Vec<Rgb> = self
            .cfg
            .particle_colors
            .iter()
            .filter_map(|c| parse_color(c).ok())
            .collect();
        self.particles = (0..self.cfg.particle_count)
            .map(|i| {
                let angle = self.random() * TAU;
                let speed = self.cfg.speed * (0.5 + self.random());
                Particle {
                    x: self.random() * width,
                    y: self.random() * height,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    color: colors.get(i % colors.len().max(1)).copied().unwrap_or((1.0, 1.0, 1.0)),
                }
            })
            .collect();
    }

    /// Advances by `dt` seconds, wrapping at the screen edges.
    pub fn step(&mut self, dt: f64) {
        if self.width <= 0.0 || self.height <= 0.0 {
            return;
        }
        for p in &mut self.particles {
            p.x = (p.x + p.vx * dt).rem_euclid(self.width);
            p.y = (p.y + p.vy * dt).rem_euclid(self.height);
        }
    }

    pub fn draw(&mut self, cr: &cairo::Context, width: i32, height: i32) -> Result<(), cairo::Error> {
        self.resize(f64::from(width), f64::from(height));
        let (r, g, b) = self.background;
        cr.set_source_rgb(r, g, b);
        cr.paint()?;

        let max = self.link_distance;
        cr.set_line_width(1.0);
        if max > 0.0 {
            for (i, a) in self.particles.iter().enumerate() {
                for b in &self.particles[i + 1..] {
                    let (dx, dy) = (a.x - b.x, a.y - b.y);
                    let d2 = dx * dx + dy * dy;
                    if d2 < max * max {
                        let (r, g, bl) = a.color;
                        cr.set_source_rgba(r, g, bl, 0.25 * (1.0 - d2.sqrt() / max));
                        cr.move_to(a.x, a.y);
                        cr.line_to(b.x, b.y);
                        cr.stroke()?;
                    }
                }
            }
        }
        for p in &self.particles {
            let (r, g, b) = p.color;
            cr.set_source_rgba(r, g, b, 0.9);
            cr.arc(p.x, p.y, self.size, 0.0, TAU);
            cr.fill()?;
        }
        Ok(())
    }
}
