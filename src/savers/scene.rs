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

/// Decides when a picture that takes a lot of work is made again, and how coarse it has to be.
pub struct Pace {
    last: f64,
    cost: f32,
    pub coarse: usize,
}

impl Pace {
    pub fn new() -> Self {
        Pace { last: f64::MIN, cost: 0.0, coarse: 0 }
    }
    /// Whether "every" seconds have passed.
    pub fn due(&mut self, t: f64, every: f64) -> bool {
        let yes = t - self.last >= every || t < self.last;
        if yes {
            self.last = t;
        }
        yes
    }
    /// On a slow PC the next pictures get coarser, so that the screensaver stays smooth and light.
    pub fn spent(&mut self, began: std::time::Instant) {
        self.cost += (began.elapsed().as_secs_f32() * 1000.0 - self.cost) * 0.05;
        if self.cost > 23.0 && self.coarse < 3 {
            self.coarse += 1;
            self.cost *= 0.6;
        }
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

/// Writes a screensaver as single pictures, thirty for every second, for looking at it.
#[cfg(test)]
pub fn film(kind: crate::config::SaverKind, name: &str, from: f64, long: f64) {
    use crate::savers::{Now, Saver, Tick};
    let (cfg, now) = (crate::config::Config::default(), Now::default());
    let mut s = Saver::new(kind, Place::Full, 8);
    let (mut spent, mut most) = (0f32, 0f32);
    for f in 0..((from + long) * 30.0) as usize {
        let mut p = crate::paint::Paint::new(1280, 720, 1.0);
        let began = std::time::Instant::now();
        s.frame(&mut p, &Tick { cfg: &cfg, now: &now, t: f as f64 / 30.0, dt: 1.0 / 30.0, calm: false });
        let ms = began.elapsed().as_secs_f32() * 1000.0;
        (spent, most) = (spent + ms, most.max(ms));
        if f as f64 / 30.0 >= from {
            p.save(&format!("{name}-{:04}", f - (from * 30.0) as usize));
        }
    }
    println!("{kind:?}: {:.1} ms for a frame, at most {most:.1}", spent / ((from + long) * 30.0) as f32);
}

#[cfg(test)]
mod tests {
    use crate::canvas::fake::Fake;
    use crate::config::{Config, SaverKind, SCENE};
    use crate::savers::{Now, Place, Saver, Tick};

    #[test]
    fn no_scene_holds_a_light_still() {
        for kind in SaverKind::ALL.into_iter().skip(SCENE) {
            holds_no_light(kind);
        }
    }

    /// The same for one scene, while working on it: SCENE=LastLight cargo test one_scene -- --ignored
    #[test]
    #[ignore = "part of the test above"]
    fn one_scene_holds_no_light_still() {
        let name = std::env::var("SCENE").unwrap_or_default();
        SaverKind::ALL.into_iter().skip(SCENE).filter(|k| format!("{k:?}") == name).for_each(holds_no_light);
    }

    fn holds_no_light(kind: SaverKind) {
        let now = Now::default();
        for (speed, limit) in [(0.5f32, 14.0f32), (0.05, 30.0)] {
            let mut cfg = Config::default();
            cfg.scenes[kind.scene().unwrap()].speed = speed;
            cfg.scenes[kind.scene().unwrap()].bright = 1.0;
            let mut s = Saver::new(kind, Place::Full, 5);
            // These two fill the screen, so they have to stay dim as a whole instead. In Block World the sun
            // shines for a while, so there it is measured over all lands how long anything bright stays, and
            // whether all points get about the same light.
            let whole = matches!(kind, SaverKind::PixelTown | SaverKind::BlockWorld);
            let sunny = kind == SaverKind::BlockWorld;
            let (glare, most, frames) = if sunny { (0.55, 0.34, 4000) } else { (0.3, 0.25, 2400) };
            let mut wear: Vec<f32> = vec![];
            let (w, h) = if whole { (480.0, 270.0) } else { (960.0, 540.0) };
            let (mut run, mut worst, mut dark, mut all, mut sum) = (vec![], (0f32, 0usize), 0u64, 0u64, 0f64);
            for f in 0..frames {
                let mut c = Fake::new(w, h);
                s.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.1, dt: 0.1, calm: false });
                run.resize(c.grid.len(), 0f32);
                wear.resize(c.grid.len(), 0.0);
                wear.iter_mut().zip(&c.grid).for_each(|(w, p)| *w += p);
                for (i, (p, r)) in c.grid.iter().zip(run.iter_mut()).enumerate() {
                    *r = if *p > glare { *r + 0.1 } else { 0.0 };
                    if *r > worst.0 {
                        worst = (*r, i);
                    }
                    dark += (*p < 0.1) as u64;
                    sum += *p as f64;
                    all += 1;
                }
            }
            let (nx, i) = (w as usize / 12, worst.1);
            let top = wear.iter().copied().fold(0.0, f32::max) * wear.len() as f32 / wear.iter().sum::<f32>();
            assert!(worst.0 < limit, "{kind:?} kept a point lit for {:.1}s at speed {speed}, {} x {}", worst.0, i % nx, i / nx);
            println!("{kind:?} at {speed}: {:.1}s, {}% dark, {:.2} bright, the most worn point {:.2}", worst.0, dark * 100 / all, sum / all as f64, top);
            assert!(!whole || top < 1.5, "{kind:?} wears one point {top:.2} times as much as the others");
            assert!(whole || dark * 2 > all, "{kind:?} is only {}% dark", dark * 100 / all);
            assert!(sum / (all as f64) < most, "{kind:?} has a brightness of {:.2}", sum / all as f64);
        }
    }

    #[test]
    #[ignore = "measures how much work the largest scenes are"]
    fn speed() {
        let (cfg, now) = (Config::default(), Now::default());
        for kind in [SaverKind::LastLight, SaverKind::PixelTown, SaverKind::BlockWorld] {
            for (place, w, h) in [(Place::Full, 1920.0, 1080.0), (Place::Full, 3840.0, 2160.0), (Place::Preview, 344.0, 158.0), (Place::Thumb, 108.0, 66.0)] {
                let mut s = Saver::new(kind, place, 5);
                let (mut all, mut most) = (0f32, 0f32);
                for f in 0..1000 {
                    let mut c = Fake::new(w, h);
                    let began = std::time::Instant::now();
                    s.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 / 30.0, dt: 1.0 / 30.0, calm: false });
                    let ms = began.elapsed().as_secs_f32() * 1000.0;
                    if f > 0 {
                        (all, most) = (all + ms, most.max(ms));
                    }
                }
                println!("{kind:?} {place:?} {w}x{h}: {:.1} ms, at most {most:.1}", all / 999.0);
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
