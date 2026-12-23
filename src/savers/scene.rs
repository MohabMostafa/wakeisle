//! Shared by the scenes: a soft light layer, and things that fall or drift.

use super::Place;
use crate::canvas::{Canvas, Color};
use crate::rng::Rng;

/// Light computed at low resolution, then stretched over the screen.
#[derive(Default)]
pub struct Light {
    pub w: usize,
    pub h: usize,
    /// Cells per unit.
    pub k: (f32, f32),
    pub sum: Vec<[f32; 3]>,
    out: Vec<u32>,
}

impl Light {
    pub fn clear(&mut self, c: &dyn Canvas, place: Place) {
        let ((cw, ch), px) = (c.size(), c.scale());
        let step = if place == Place::Full { 8.0 } else { 3.0 };
        self.w = ((cw * px / step) as usize).clamp(36, 320);
        self.h = ((ch * px / step) as usize).clamp(22, 200);
        self.k = (self.w as f32 / cw, self.h as f32 / ch);
        self.sum.clear();
        self.sum.resize(self.w * self.h, [0.0; 3]);
    }
    pub fn add(&mut self, i: usize, c: Color, a: f32) {
        let d = &mut self.sum[i];
        d[0] += c.0 * a;
        d[1] += c.1 * a;
        d[2] += c.2 * a;
    }
    /// A soft oval glow.
    pub fn glow(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: Color, a: f32) {
        let (kx, ky) = self.k;
        let span = |m: f32, r: f32, k: f32, n: usize| (((m - r) * k).max(0.0) as usize, (((m + r) * k).ceil().max(0.0) as usize).min(n));
        let ((x0, x1), (y0, y1)) = (span(x, rx, kx, self.w), span(y, ry, ky, self.h));
        for gy in y0..y1 {
            let dy = ((gy as f32 + 0.5) / ky - y) / ry;
            for gx in x0..x1 {
                let dx = ((gx as f32 + 0.5) / kx - x) / rx;
                let q = 1.0 - dx * dx - dy * dy;
                if q > 0.0 {
                    self.add(gy * self.w + gx, c, a * q * q);
                }
            }
        }
    }
    pub fn show(&mut self, c: &mut dyn Canvas, rng: &mut Rng) {
        // A little noise hides the banding that dark gradients show on OLED.
        self.out.clear();
        for d in &self.sum {
            let mut v = 0xff00_0000u32;
            if d[0] + d[1] + d[2] > 0.0 {
                let n = rng.unit();
                for (ch, shift) in [(0, 16), (1, 8), (2, 0)] {
                    v |= ((d[ch] * 255.0 + n) as u32).min(255) << shift;
                }
            }
            self.out.push(v);
        }
        c.image(self.w, self.h, &self.out);
    }
}

/// One falling thing. Positions are shares of the width and height.
pub struct Mote {
    pub x: f32,
    pub y: f32,
    /// 0 is far away, 1 is close.
    pub z: f32,
    pub turn: f32,
    pub spin: f32,
    pub phase: f32,
    /// Picks its shape and colour.
    pub pick: u32,
}

pub struct Motes {
    pub all: Vec<Mote>,
}

impl Motes {
    pub fn new() -> Self {
        Motes { all: vec![] }
    }
    /// How many to show in a place, from few (0) to many (1).
    pub fn count(place: Place, amount: f32, most: f32) -> usize {
        let n = most * (0.12 + 0.88 * amount);
        (n * match place {
            Place::Full => 1.0,
            Place::Preview => 0.45,
            Place::Thumb => 0.3,
        }) as usize
    }
    /// Lets everything fall for dt seconds. wind and sink are in screens per second.
    pub fn fall(&mut self, rng: &mut Rng, n: usize, dt: f32, t: f32, wind: f32, sink: f32, sway: f32) {
        self.all.truncate(n);
        while self.all.len() < n {
            let y = rng.range(-0.1, 1.1);
            self.all.push(Self::make(rng, y));
        }
        for m in &mut self.all {
            let near = 0.35 + 0.65 * m.z;
            m.x += (wind + (t * 1.1 + m.phase).sin() * sway) * near * dt;
            m.y += sink * near * (0.8 + 0.2 * (t * 1.7 + m.phase * 2.0).sin()) * dt;
            m.turn += m.spin * dt;
            if m.y > 1.12 {
                *m = Self::make(rng, -0.1);
            }
            if m.x > 1.1 {
                m.x -= 1.2;
            } else if m.x < -0.1 {
                m.x += 1.2;
            }
        }
    }
    fn make(rng: &mut Rng, y: f32) -> Mote {
        let z = rng.unit();
        Mote {
            x: rng.range(-0.1, 1.1),
            y,
            z: z * z,
            turn: rng.range(0.0, std::f32::consts::TAU),
            spin: rng.range(-1.4, 1.4),
            phase: rng.range(0.0, std::f32::consts::TAU),
            pick: rng.next(),
        }
    }
}

/// The size things are measured in: about a hundredth of the screen, larger in small pictures.
pub fn unit(c: &dyn Canvas, place: Place) -> f32 {
    let (w, h) = c.size();
    (w * h).sqrt() / 120.0
        * match place {
            Place::Full => 1.0,
            Place::Preview => 1.5,
            Place::Thumb => 2.2,
        }
}

/// Places a shape: scaled, narrowed as if it were tilting, turned, then moved.
pub fn put(shape: &[(f32, f32)], x: f32, y: f32, size: f32, tilt: f32, turn: f32) -> Vec<(f32, f32)> {
    let (s, c) = turn.sin_cos();
    shape
        .iter()
        .map(|p| {
            let (px, py) = (p.0 * tilt * size, p.1 * size);
            (x + px * c - py * s, y + px * s + py * c)
        })
        .collect()
}

/// Completes a shape given as its right half, from top to bottom.
pub fn mirror(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    half.iter().copied().chain(half.iter().rev().filter(|p| p.0 != 0.0).map(|p| (-p.0, p.1))).collect()
}

pub fn disc(c: &mut dyn Canvas, x: f32, y: f32, r: f32, color: Color, a: f32) {
    c.round(x - r, y - r, r * 2.0, r * 2.0, r, color, a);
}

#[cfg(test)]
mod tests {
    use crate::canvas::fake::Fake;
    use crate::config::{Config, SaverKind, SCENE};
    use crate::savers::{Now, Place, Saver, Tick};

    #[test]
    fn no_scene_holds_a_light_still() {
        let now = Now::default();
        for kind in SaverKind::ALL.into_iter().skip(SCENE) {
            for (speed, limit) in [(0.5f32, 14.0f32), (0.05, 30.0)] {
                let mut cfg = Config::default();
                cfg.scenes[kind.scene().unwrap()].speed = speed;
                cfg.scenes[kind.scene().unwrap()].bright = 1.0;
                let mut s = Saver::new(kind, Place::Full, 5);
                let (mut run, mut worst, mut dark, mut all) = (vec![], 0f32, 0u64, 0u64);
                for f in 0..2400 {
                    let mut c = Fake::new(960.0, 540.0);
                    s.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.1, dt: 0.1, calm: false });
                    run.resize(c.grid.len(), 0f32);
                    for (p, r) in c.grid.iter().zip(run.iter_mut()) {
                        *r = if *p > 0.3 { *r + 0.1 } else { 0.0 };
                        worst = worst.max(*r);
                        dark += (*p < 0.1) as u64;
                        all += 1;
                    }
                }
                assert!(worst < limit, "{kind:?} kept a point lit for {worst:.1}s at speed {speed}");
                assert!(dark * 2 > all, "{kind:?} is only {}% dark", dark * 100 / all);
            }
        }
    }

    #[test]
    fn every_scene_draws_at_every_size() {
        let now = Now::default();
        for kind in SaverKind::ALL {
            for (place, w, h) in [(Place::Thumb, 108.0, 66.0), (Place::Preview, 344.0, 158.0), (Place::Full, 3840.0, 1080.0), (Place::Full, 720.0, 1280.0)] {
                for v in [0.05, 1.0] {
                    let mut cfg = Config::default();
                    cfg.scenes = cfg.scenes.map(|_| crate::config::SceneOpts { speed: v, amount: v, bright: v });
                    let mut s = Saver::new(kind, place, 9);
                    let mut lit = false;
                    for f in 0..60 {
                        let mut c = Fake::new(w, h);
                        s.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.5, dt: 0.05, calm: false });
                        assert_eq!(c.depth, 0);
                        lit |= !c.texts.is_empty() || c.grid.iter().any(|g| *g > 0.1);
                    }
                    assert!(lit || kind == SaverKind::Matrix, "{kind:?} drew nothing at {w}x{h}");
                }
            }
        }
    }
}
