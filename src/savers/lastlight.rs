//! The end of a world, on repeat. A black sun drags the wreckage of a planet into itself until
//! nothing is left, collapses, and after a moment of dark is born again somewhere else.

use super::aurora::noise;
use super::floating::{Floating, Look};
use super::scene::{disc, put, unit, Light, Motes};
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, BLACK, WHITE};
use crate::config::SaverKind;
use crate::rng::{far_from, Rng};

/// When each part of the story ends, in seconds at normal speed.
const BIRTH: f32 = 5.0;
const FALL: f32 = 46.0;
const COLLAPSE: f32 = 50.0;
const END: f32 = 56.0;
/// The ring of wreckage is seen from slightly above.
const LEAN: f32 = 0.34;
const TURN: f32 = -0.32;

struct Shard {
    /// Distance from the sun in sun widths, and angle around it.
    r: f32,
    at: f32,
    push: f32,
    size: f32,
    turn: f32,
    spin: f32,
    ember: bool,
    shape: Vec<(f32, f32)>,
}

pub struct LastLight {
    place: Place,
    text: Floating,
    rng: Rng,
    light: Light,
    shards: Vec<Shard>,
    story: f32,
    flow: f32,
    home: (f32, f32),
    /// Where it is heading across the screen, to leave the text readable.
    side: Option<f32>,
}

impl LastLight {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        // Small pictures start in the middle of the story.
        let story = if place == Place::Full { 0.0 } else { BIRTH + 8.0 };
        LastLight { place, text: Floating::new(place, seed ^ 5), flow: rng.range(0.0, 200.0), rng, light: Light::default(), shards: vec![], story, home: (0.5, 0.45), side: None }
    }

    fn shard(rng: &mut Rng, anywhere: bool) -> Shard {
        let n = 5 + rng.next() as usize % 3;
        let shape = (0..n)
            .map(|i| {
                let (a, r) = ((i as f32 + rng.range(-0.3, 0.3)) / n as f32 * std::f32::consts::TAU, rng.range(0.55, 1.0));
                (a.cos() * r, a.sin() * r * 0.8)
            })
            .collect();
        Shard {
            r: if anywhere { rng.range(1.5, 5.6) } else { rng.range(4.6, 6.2) },
            at: rng.range(0.0, std::f32::consts::TAU),
            push: 0.0,
            size: rng.range(0.25, 1.0).powi(2),
            turn: rng.range(0.0, std::f32::consts::TAU),
            spin: rng.range(-1.2, 1.2),
            ember: rng.unit() < 0.62,
            shape,
        }
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::LastLight.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        self.flow += dt;
        self.story += dt;
        if self.story > END {
            self.story = 0.0;
            self.home = far_from(&mut self.rng, self.home);
            for s in &mut self.shards {
                s.r = self.rng.range(0.2, 1.0);
                s.push = self.rng.range(1.2, 4.2);
            }
        }
        let ((w, h), u, t, story) = (c.size(), unit(c, self.place), self.flow, self.story);
        let bright = 0.35 + 0.65 * o.bright;
        // It grows while it feeds, then falls into itself.
        let grown = smooth(story / BIRTH) * (0.82 + 0.3 * (story / FALL).min(1.0));
        let left = 1.0 - smooth((story - FALL) / (COLLAPSE - FALL));
        let full = h * 0.15;
        let r = full * grown * left;
        // It drifts to the side the text is not on.
        let aim = match self.place {
            Place::Thumb => 0.5,
            _ if self.text.at(k.t).0 >= 0.5 => 0.23,
            _ => 0.77,
        };
        let side = self.side.get_or_insert(aim);
        *side += (aim - *side) * (1.0 - (-k.dt * 0.6).exp());
        let x = w * (*side + 0.06 * (self.home.0 - 0.5) + 0.03 * (t * 0.17).sin());
        let y = h * (0.36 + 0.26 * self.home.1 + 0.07 * (t * 0.23 + 1.0).sin());

        self.light.clear(c, self.place);
        if r > full * 0.02 {
            self.corona(x, y, r, bright * (0.75 + 0.25 * (t * 1.9).sin() * noise(t * 0.7)));
        }
        // The flash that ends one world and starts the next.
        for (at, long, color, power) in [(0.0, 2.2, 0xffe2c8, 0.9), (COLLAPSE - 0.4, 1.3, 0xc9b4ff, 0.75)] {
            let q = (story - at) / long;
            if (0.0..1.0).contains(&q) {
                self.light.glow(x, y, h * (0.15 + 0.7 * q), h * (0.15 + 0.7 * q), Color::hex(color), power * (1.0 - q).powi(2) * bright);
            }
        }
        self.light.show(c, &mut self.rng);

        let n = Motes::count(self.place, o.amount, 170.0);
        self.shards.truncate(n);
        while self.shards.len() < n {
            self.shards.push(Self::shard(&mut self.rng, true));
        }
        let hungry = story > BIRTH * 0.6 && story < COLLAPSE;
        for s in &mut self.shards {
            s.push *= (-dt * 0.8).exp();
            let pull = if story > FALL && hungry { 2.6 } else { 0.055 + 0.12 / s.r.max(0.6) };
            s.r += (s.push - if hungry { pull } else { 0.0 }) * dt;
            s.at += dt * 0.85 / s.r.max(0.5).powf(1.4);
            s.turn += s.spin * dt;
            if hungry && s.r < 0.95 {
                // Swallowed. During the collapse nothing new arrives.
                *s = Self::shard(&mut self.rng, false);
                if story > FALL {
                    s.r += 3.0;
                }
            }
        }
        self.wreck(c, (x, y), full, u, bright, true);
        if r > 0.5 {
            disc(c, x, y, r * 0.99, BLACK, 1.0);
            self.rim(c, x, y, r, bright);
        }
        self.wreck(c, (x, y), full, u, bright, false);

        // A broken ring of light races outward.
        for (at, long) in [(0.0, 3.4), (0.35, 4.2)] {
            let q = (story - at) / long;
            if (0.0..1.0).contains(&q) {
                let far = w * 0.75 * (1.0 - (1.0 - q).powi(2));
                for i in 0..36 {
                    let a = i as f32 / 36.0 * std::f32::consts::TAU;
                    let glow = noise(i as f32 * 0.9 + at * 90.0) * (1.0 - q).powi(2);
                    let arc: Vec<_> = (0..5).map(|j| a + j as f32 * 0.035).map(|a| (x + a.cos() * far, y + a.sin() * far)).collect();
                    c.line(&arc, u * (0.5 - 0.3 * q), Color::hex(0xffc9a3), glow * bright);
                }
            }
        }
        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xffe0cf), alpha: 0.84 };
            self.text.frame(c, k, &k.cfg.text[SaverKind::LastLight as usize], &look);
        }
    }

    /// Fire streaming off the edge: white hot, then red, then violet.
    fn corona(&mut self, x: f32, y: f32, r: f32, power: f32) {
        let (kx, ky) = self.light.k;
        let (t, reach) = (self.flow, r * 3.4);
        let (hot, red, far) = (Color::hex(0xffe6c9), Color::hex(0xff4a2a), Color::hex(0x5a1a7a));
        let x0 = ((x - reach) * kx).max(0.0) as usize;
        let x1 = (((x + reach) * kx).max(0.0) as usize).min(self.light.w);
        let y0 = ((y - reach) * ky).max(0.0) as usize;
        let y1 = (((y + reach) * ky).max(0.0) as usize).min(self.light.h);
        for gy in y0..y1 {
            for gx in x0..x1 {
                let (dx, dy) = ((gx as f32 + 0.5) / kx - x, (gy as f32 + 0.5) / ky - y);
                let len = dx.hypot(dy).max(0.001);
                let d = len / r - 1.0;
                if !(-0.12..2.4).contains(&d) {
                    continue;
                }
                let (cx, cy) = (dx / len, dy / len);
                // Tongues of fire: noise around the circle that streams outward and twists.
                let (s, q) = (d * 0.55 - t * 0.12).sin_cos();
                let (ax, ay) = (cx * q - cy * s, cx * s + cy * q);
                let flame = noise(ax * 3.1 + 20.0 + t * 0.21) * 0.6 + noise(ay * 5.3 + 60.0 - t * 0.33) * 0.5 + noise((ax - ay) * 7.0 + d * 2.2 - t * 1.5) * 0.35;
                let d = d.max(0.0);
                let a = ((-d * (4.6 - 2.9 * flame.min(1.2))).exp() * flame * (1.0 - d / 2.4)).max(0.0) * power;
                let color = if d < 0.22 { hot.mix(red, d / 0.22) } else { red.mix(far, ((d - 0.22) / 1.1).min(1.0)) };
                self.light.add(gy * self.light.w + gx, color, a * 0.95);
            }
        }
    }

    /// A thin edge whose bright parts run around it.
    fn rim(&self, c: &mut dyn Canvas, x: f32, y: f32, r: f32, bright: f32) {
        let steps = if self.place == Place::Thumb { 24 } else { 72 };
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let glow = (noise(a.cos() * 2.4 + 30.0 + self.flow * 0.5) * noise(a.sin() * 2.4 + 70.0 - self.flow * 0.4) * 2.6 - 0.25).clamp(0.0, 1.0);
            if glow > 0.02 {
                let b = a + std::f32::consts::TAU / steps as f32 * 1.1;
                c.line(&[(x + a.cos() * r, y + a.sin() * r), (x + b.cos() * r, y + b.sin() * r)], r * (0.012 + 0.03 * glow), Color::hex(0xfff0dd), glow * bright);
            }
        }
    }

    fn wreck(&self, c: &mut dyn Canvas, (x, y): (f32, f32), full: f32, u: f32, bright: f32, behind: bool) {
        let (ts, tc) = TURN.sin_cos();
        let spot = |r: f32, a: f32| {
            let (px, py) = (a.cos() * r * full, a.sin() * r * full * LEAN);
            (x + px * tc - py * ts, y + px * ts + py * tc)
        };
        for s in &self.shards {
            if (s.at.sin() < 0.0) != behind {
                continue;
            }
            let (px, py) = spot(s.r, s.at);
            let near = 0.72 + 0.28 * s.at.sin();
            // Closer to the fire is hotter. Far away things fade in from the dark.
            let heat = (1.0 - (s.r - 1.0) / 3.0).clamp(0.0, 1.0);
            let a = bright * near * (1.0 - smooth((s.r - 4.8) / 1.6));
            if a < 0.01 {
                continue;
            }
            if s.ember {
                let color = Color::hex(0x9a3a6a).mix(Color::hex(0xffa060), heat);
                let tail = 0.05 + 0.16 * heat;
                c.line(&[spot(s.r + tail * 0.15, s.at - tail), (px, py)], u * (0.12 + 0.2 * s.size), color, a * 0.8);
                continue;
            }
            let size = u * (0.5 + 2.1 * s.size) * near;
            let body = put(&s.shape, px, py, size, 1.0, s.turn);
            c.fill(&body, Color::hex(0x1d1420).mix(Color::hex(0x7a2a1c), heat), a.min(1.0));
            // Only the sides that face the sun catch its light.
            let (sx, sy) = (x - px, y - py);
            let far = sx.hypot(sy).max(0.001);
            for i in 0..body.len() {
                let (p, q) = (body[i], body[(i + 1) % body.len()]);
                let (mx, my) = ((p.0 + q.0) / 2.0 - px, (p.1 + q.1) / 2.0 - py);
                let facing = (mx * sx + my * sy) / (far * mx.hypot(my).max(0.001));
                if facing > 0.1 {
                    c.line(&[p, q], (size * 0.11).max(0.4), Color::hex(0xff7a4a).mix(WHITE, 0.45 * heat), a * facing);
                }
            }
        }
    }
}
