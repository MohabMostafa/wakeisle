//! Four scenes, one for each season.
//! Spring: petals and butterflies. Summer: a sun crossing the sea, then fireflies.
//! Fall: leaves on the wind. Winter: snow and ice crystals.

use super::aurora::noise;
use super::floating::{Floating, Look};
use super::scene::{disc, mirror, put, unit, Light, Mote, Motes};
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, WHITE};
use crate::config::{SaverKind, SceneOpts};
use crate::rng::Rng;

const PETALS: [u32; 4] = [0xffc4d9, 0xff9dc0, 0xffe3ec, 0xf7b0e0];
const WINGS: [u32; 3] = [0xffd166, 0x9ad8ff, 0xc9a2ff];
const LEAVES: [u32; 6] = [0xe8622a, 0xc93a1e, 0xf2a03d, 0xffc857, 0xa8431f, 0xd97b29];
/// Seconds the summer sun is up, and the night that follows, at normal speed.
const DAY: f32 = 62.0;
const NIGHT: f32 = 26.0;

pub struct Season {
    kind: SaverKind,
    place: Place,
    text: Floating,
    rng: Rng,
    light: Light,
    motes: Motes,
    /// Internal time, so speed can change without a jump.
    flow: f32,
    shapes: Vec<Vec<(f32, f32)>>,
}

impl Season {
    pub fn new(kind: SaverKind, place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let shapes = match kind {
            SaverKind::Spring => vec![
                // A petal with a notch, then the upper and lower wing of a butterfly.
                mirror(&[(0.0, -0.76), (0.2, -1.0), (0.48, -0.78), (0.62, -0.3), (0.55, 0.2), (0.3, 0.7), (0.0, 1.0)]),
                vec![(0.0, 0.0), (0.25, -0.65), (0.7, -1.0), (1.05, -0.92), (1.08, -0.5), (0.8, -0.05), (0.35, 0.12)],
                vec![(0.0, 0.05), (0.45, 0.12), (0.8, 0.3), (0.78, 0.65), (0.5, 0.85), (0.2, 0.6)],
            ],
            SaverKind::Fall => vec![
                mirror(&[(0.0, -1.0), (0.13, -0.62), (0.31, -0.72), (0.27, -0.34), (0.74, -0.52), (0.64, -0.3), (0.92, -0.1), (0.46, 0.14), (0.5, 0.33), (0.06, 0.26)]),
                mirror(&[(0.0, -1.0), (0.24, -0.66), (0.42, -0.2), (0.4, 0.2), (0.22, 0.55), (0.0, 0.75)]),
                mirror(&[(0.0, -0.62), (0.08, -0.84), (0.42, -0.84), (0.76, -0.58), (0.94, -0.2), (0.5, 0.12), (0.12, 0.4), (0.0, 0.5)]),
            ],
            _ => vec![],
        };
        // Summer opens in the morning, and small pictures always show the sun.
        let flow = if kind == SaverKind::Summer {
            if place == Place::Full {
                DAY * 0.12
            } else {
                DAY * 0.3
            }
        } else {
            rng.range(0.0, 300.0)
        };
        Season { kind, place, text: Floating::new(place, seed ^ 5), rng, light: Light::default(), motes: Motes::new(), flow, shapes }
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[self.kind.scene().unwrap_or(0)];
        let dt = k.dt * (0.35 + o.speed * 1.3);
        self.flow += dt;
        self.light.clear(c, self.place);
        let color = match self.kind {
            SaverKind::Spring => self.spring(c, &o, dt),
            SaverKind::Summer => self.summer(c, &o, dt),
            SaverKind::Fall => self.fall(c, &o, dt),
            _ => self.winter(c, &o, dt),
        };
        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(color), alpha: 0.82 };
            self.text.frame(c, k, &k.cfg.text[self.kind as usize], &look);
        }
    }

    /// Wind that turns and gusts, from about -1 to 1.
    fn wind(&self) -> f32 {
        noise(self.flow * 0.11) * 2.0 - 1.0 + (noise(self.flow * 0.5 + 90.0) - 0.5) * 0.5
    }

    /// Low mist of two colours that rolls along the bottom.
    fn mist(&mut self, c: &mut dyn Canvas, colors: [u32; 2], a: f32) {
        let ((w, h), t) = (c.size(), self.flow);
        for i in 0..5 {
            let n = i as f32;
            let x = w * (0.5 + 0.62 * (t * (0.05 + n * 0.011) + n * 2.4).sin());
            let y = h * (0.98 + 0.12 * (t * 0.13 + n * 1.7).sin());
            let swell = 0.55 + 0.45 * (t * 0.21 + n * 2.9).sin();
            self.light.glow(x, y, w * 0.34, h * 0.42, Color::hex(colors[i % 2]), a * swell);
        }
        self.light.show(c, &mut self.rng);
    }

    fn spring(&mut self, c: &mut dyn Canvas, o: &SceneOpts, dt: f32) -> u32 {
        self.mist(c, [0x2f7d4a, 0x8a3d68], 0.24 * o.bright);
        let ((w, h), u, t) = (c.size(), unit(c, self.place), self.flow);
        let n = Motes::count(self.place, o.amount, 130.0);
        let wind = self.wind();
        self.motes.fall(&mut self.rng, n, dt, t, 0.05 + wind * 0.07, 0.075, 0.035);
        let a = 0.3 + 0.7 * o.bright;
        for m in &self.motes.all {
            let (x, y, s) = (m.x * w, m.y * h, u * (0.55 + 1.15 * m.z));
            let tint = Color::hex(PETALS[m.pick as usize % 4]);
            let fade = a * (0.3 + 0.7 * m.z);
            if m.pick >> 8 & 15 == 0 {
                // A whole blossom.
                for i in 0..5 {
                    let r = m.turn * 0.6 + i as f32 * std::f32::consts::TAU / 5.0;
                    c.fill(&put(&self.shapes[0], x + r.sin() * s * 0.8, y - r.cos() * s * 0.8, s * 0.82, 1.0, r), tint, fade * 0.9);
                }
                disc(c, x, y, s * 0.3, Color::hex(0xffd873), fade);
            } else {
                let tilt = (t * 1.6 + m.phase).cos();
                c.fill(&put(&self.shapes[0], x, y, s, 0.25 + 0.75 * tilt.abs(), m.turn), tint.mix(WHITE, 0.2 * tilt.max(0.0)), fade);
            }
        }
        let flies = if self.place == Place::Thumb { 1 } else { 3 };
        for i in 0..flies {
            let n = i as f32 * 37.0;
            let x = w * (noise(t * 0.09 + n) * 1.3 - 0.15 + 0.02 * (t * 2.3 + n).sin());
            let y = h * (0.1 + 0.8 * noise(t * 0.12 + n + 500.0) + 0.02 * (t * 3.7 + n).sin());
            let turn = ((t * 0.5 + n).sin()) * 0.5;
            let flap = 0.18 + 0.82 * (t * 7.0 + n).sin().abs();
            let tint = Color::hex(WINGS[i % 3]);
            for side in [-1.0, 1.0] {
                c.fill(&put(&self.shapes[1], x, y, u * 1.7, side * flap, turn), tint, a);
                c.fill(&put(&self.shapes[2], x, y, u * 1.7, side * flap, turn), tint.mix(Color::hex(0xff7eb6), 0.35), a * 0.9);
            }
            c.line(&put(&[(0.0, -0.4), (0.0, 0.6)], x, y, u * 1.7, 1.0, turn), u * 0.26, Color::hex(0x4a3440), a);
        }
        0xfff0f5
    }

    fn summer(&mut self, c: &mut dyn Canvas, o: &SceneOpts, dt: f32) -> u32 {
        let ((w, h), u) = (c.size(), unit(c, self.place));
        let t = self.flow;
        let clock = t.rem_euclid(DAY + NIGHT);
        // Small pictures never reach the night.
        let q = if self.place == Place::Full { clock / DAY } else { 0.5 + 0.38 * (t * 0.09 - 1.9).sin() };
        let (sea, r) = (h * 0.7, h * 0.085);
        let x = w * (-0.06 + 1.12 * q);
        let y = sea + r - (h * 0.52 + r) * (q.clamp(0.0, 1.0) * std::f32::consts::PI).sin();
        let up = ((sea + r - y) / (r * 3.0)).clamp(0.0, 1.0) * (q < 1.0) as u8 as f32;
        // Gold when high, coral near the water.
        let high = ((sea - y) / (h * 0.4)).clamp(0.0, 1.0);
        let sun = Color::hex(0xff6a4d).mix(Color::hex(0xffd36b), high);
        let a = (0.35 + 0.65 * o.bright) * up;
        if up > 0.0 {
            self.light.glow(x, y, h * 0.62, h * 0.5, sun.mix(Color::hex(0xc2305c), 0.45), 0.3 * a);
            self.light.glow(x, y, r * 2.6, r * 2.6, sun, 0.5 * a);
        }
        // The sea is lit from below by slow swells, day and night.
        for i in 0..4 {
            let n = i as f32;
            let sx = w * (0.5 + 0.6 * (t * (0.06 + n * 0.013) + n * 1.9).sin());
            self.light.glow(sx, h * 1.02, w * 0.36, h * 0.27, Color::hex(0x0f6e8c), 0.3 * (0.3 + 0.7 * o.bright) * (0.6 + 0.4 * (t * 0.23 + n * 2.2).sin()));
        }
        self.light.show(c, &mut self.rng);
        if up > 0.0 {
            c.push(0.0, 0.0, w, sea, 0.0);
            disc(c, x, y, r, sun.mix(WHITE, 0.12), a);
            c.pop();
        }
        // Glitter under the sun, and foam lines elsewhere, in rows that roll closer.
        let rows = if self.place == Place::Thumb { 7 } else { 16 };
        for i in 0..rows {
            let f = (i as f32 / rows as f32 + t * 0.012).fract();
            let y = sea + (h - sea) * f * f + u * 0.2;
            let near = 0.3 + 0.7 * f;
            let edge = smooth((f * 8.0).min((1.0 - f) * 6.0));
            for j in 0..5 {
                let n = (i * 5 + j) as f32;
                let spark = (t * (1.3 + noise(n * 3.3)) + n * 2.7).sin();
                if up > 0.0 && spark > -0.3 {
                    let len = r * (0.25 + 0.6 * noise(n + t * 0.5)) * (0.7 + f);
                    let gx = x + (noise(n * 7.7 + t * 0.2) - 0.5) * r * (1.6 + 3.4 * f);
                    c.round(gx - len / 2.0, y, len, u * 0.32 * near, u * 0.16 * near, sun.mix(WHITE, 0.25), a * edge * (0.25 + 0.5 * spark.max(0.0)));
                }
                let fx = w * ((noise(n * 1.9) + t * 0.006 * (1.0 + j as f32 * 0.4)).fract() * 1.2 - 0.1);
                let len = w * 0.05 * near * (0.5 + noise(n * 5.1));
                c.round(fx, y, len, u * 0.16 * near, u * 0.08 * near, Color::hex(0x7fd8e8), 0.3 * edge * (0.5 + 0.5 * spark) * (0.3 + 0.7 * o.bright));
            }
        }
        if up > 0.3 {
            for i in 0..Motes::count(self.place, o.amount, 9.0) {
                let n = i as f32;
                let (gx, gy) = (w * ((t * (0.012 + n * 0.0011) + noise(n * 11.0)).fract() * 1.2 - 0.1), h * (0.16 + 0.3 * noise(n * 5.0 + t * 0.04)));
                let (s, lift) = (u * (0.8 + 0.5 * noise(n * 3.0)), (t * 4.2 + n * 2.0).sin() * 0.5);
                let wing = put(&[(-1.3, -0.15 - lift * 0.6), (-0.6, -0.45 - lift * 0.4), (0.0, 0.0), (0.6, -0.45 - lift * 0.4), (1.3, -0.15 - lift * 0.6)], gx, gy, s, 1.0, 0.0);
                c.line(&wing, u * 0.16, Color::hex(0xffe9cf), 0.6 * a);
            }
        }
        let night = if self.place == Place::Full { smooth(((clock - DAY * 0.94) / 6.0).min((DAY + NIGHT - clock) / 4.0)) } else { 0.0 };
        if night > 0.0 {
            let n = Motes::count(self.place, o.amount, 70.0);
            let wind = self.wind();
            self.motes.fall(&mut self.rng, n, dt, t, wind * 0.02, -0.004, 0.03);
            for m in &mut self.motes.all {
                m.y = m.y.rem_euclid(1.0);
                let pulse = (t * (0.9 + m.z) + m.phase * 3.0).sin().max(0.0).powi(2);
                let (x, y) = (m.x * w, h * (0.3 + 0.62 * m.y) + (t * 0.8 + m.phase).sin() * u * 1.5);
                let b = night * pulse * (0.35 + 0.65 * o.bright);
                for i in 1..=4 {
                    disc(c, x, y, u * (0.7 + m.z) * i as f32 * 0.3, Color::hex(0xd8ff6b), 0.055 * b);
                }
                disc(c, x, y, u * (0.17 + 0.16 * m.z), Color::hex(0xf4ffb0), b);
            }
        }
        0xfff3df
    }

    fn fall(&mut self, c: &mut dyn Canvas, o: &SceneOpts, dt: f32) -> u32 {
        self.mist(c, [0x8a3a12, 0x5a1f2e], 0.24 * o.bright);
        let ((w, h), u, t) = (c.size(), unit(c, self.place), self.flow);
        let n = Motes::count(self.place, o.amount, 95.0);
        let wind = self.wind();
        self.motes.fall(&mut self.rng, n, dt, t, wind * 0.13, 0.095, 0.07);
        for m in &self.motes.all {
            let (x, y, s) = (m.x * w, m.y * h, u * (0.9 + 2.0 * m.z));
            let tilt = (t * 1.2 + m.phase).cos();
            let tilt = tilt.signum() * (0.22 + 0.78 * tilt.abs());
            // Leaves rock as they fall instead of only spinning.
            let turn = m.turn * 0.5 + (t * 1.1 + m.phase).sin() * 0.7;
            let tint = Color::hex(LEAVES[(m.pick >> 4) as usize % 6]);
            let a = (0.3 + 0.7 * o.bright) * (0.3 + 0.7 * m.z);
            c.fill(&put(&self.shapes[m.pick as usize % 3], x, y, s, tilt, turn), if tilt < 0.0 { tint.mix(Color(0.0, 0.0, 0.0), 0.25) } else { tint }, a);
            c.line(&put(&[(0.0, -0.6), (0.0, 0.2), (0.08, 1.05)], x, y, s, tilt, turn), s * 0.07, tint.mix(Color::hex(0x3a1408), 0.55), a);
        }
        0xffead2
    }

    fn winter(&mut self, c: &mut dyn Canvas, o: &SceneOpts, dt: f32) -> u32 {
        self.mist(c, [0x2c5f9e, 0x3f4f9a], 0.19 * o.bright);
        let n = Motes::count(self.place, o.amount, 260.0);
        let wind = self.wind();
        self.motes.fall(&mut self.rng, n, dt, self.flow, wind * 0.07, 0.085, 0.03);
        let u = unit(c, self.place);
        snow(c, &self.motes.all, u, 0.3 + 0.7 * o.bright, true);
        0xeaf4ff
    }
}

/// Snowflakes. The closest ones are crystals with six arms.
pub fn snow(c: &mut dyn Canvas, all: &[Mote], u: f32, a: f32, crystals: bool) {
    let (w, h) = c.size();
    for m in all {
        let (x, y) = (m.x * w, m.y * h);
        let a = a * (0.22 + 0.78 * m.z);
        if !crystals || m.z < 0.45 {
            disc(c, x, y, u * (0.14 + 0.3 * m.z), Color::hex(0xdcebff), a);
            continue;
        }
        let s = u * (0.5 + 1.5 * m.z);
        let ink = Color::hex(0xd6ebff);
        for i in 0..3 {
            let r = m.turn * 0.45 + i as f32 * std::f32::consts::FRAC_PI_3;
            c.line(&put(&[(0.0, -1.0), (0.0, 1.0)], x, y, s, 1.0, r), s * 0.09, ink, a);
            for end in [0.0, std::f32::consts::PI] {
                let at = 0.42 + 0.2 * (m.pick >> 6 & 1) as f32;
                c.line(&put(&[(-0.27, -at - 0.25), (0.0, -at), (0.27, -at - 0.25)], x, y, s, 1.0, r + end), s * 0.08, ink, a);
            }
        }
    }
}
