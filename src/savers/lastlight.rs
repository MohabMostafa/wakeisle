//! Last Light: two Earths circle each other, collide, and melt into one. It cools into a new Earth,
//! and its twin is already on the way.

use std::sync::{mpsc, Arc, Mutex, Weak};

use super::floating::{Floating, Look};
use super::globe::{lava, Ball, Globe, Stage, Turn, V};
use super::scene::{Light, Motes, Pace};
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, BLACK};
use crate::config::SaverKind;
use crate::rng::Rng;

/// The story in seconds at normal speed: the fall begins, they touch, they are one, it starts and
/// stops cooling, and everything begins again.
const FALL: f32 = 13.0;
const HIT: f32 = 30.0;
const ONE: f32 = 37.0;
const COOL: f32 = 41.0;
const NEW: f32 = 54.0;
const END: f32 = 60.0;
/// Radius of an Earth as a share of the height, and how much larger the melted one is.
const R: f32 = 0.165;
const GROWN: f32 = 1.24;

/// Making a globe takes a moment and some memory, so all screens share one of each size.
static GLOBES: Mutex<Vec<(usize, Weak<Globe>)>> = Mutex::new(vec![]);

fn share(n: usize) -> Arc<Globe> {
    let mut all = GLOBES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = all.iter().find(|g| g.0 == n).and_then(|g| g.1.upgrade()) {
        return g;
    }
    let g = Arc::new(Globe::new(n, 3));
    all.retain(|g| g.1.strong_count() > 0);
    all.push((n, Arc::downgrade(&g)));
    g
}

/// Something that was thrown out. Places are shares of the height, seen from the middle of it all.
struct Bit {
    at: V,
    go: V,
    size: f32,
    turn: (f32, f32),
    spin: f32,
    pick: u32,
    age: f32,
}

pub struct LastLight {
    place: Place,
    text: Floating,
    rng: Rng,
    light: Light,
    stage: Stage,
    pace: Pace,
    globe: Option<Arc<Globe>>,
    coming: Option<mpsc::Receiver<Arc<Globe>>>,
    waited: u32,
    bits: Vec<Bit>,
    owed: f32,
    story: f32,
    flow: f32,
    /// The angle between the two, and how far each has turned.
    way: f32,
    spin: (f32, f32),
    side: Option<f32>,
    /// Slowly drifting, twinkling: place, phase and size.
    stars: Vec<(f32, f32, f32, f32)>,
}

/// How far apart they are.
fn gap(s: f32) -> f32 {
    if s < HIT {
        let near = 0.66 + 0.95 * (1.0 - smooth(s / 9.0));
        let q = ((s - FALL) / (HIT - FALL)).clamp(0.0, 1.0);
        near + (2.06 * R - near) * q.powf(2.2)
    } else {
        2.06 * R * (1.0 - ((s - HIT) / (ONE - HIT)).min(1.0)).powi(2)
    }
}

impl LastLight {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let story = match place {
            Place::Full => 3.0,
            // Small pictures start in the middle of it.
            Place::Preview => 22.0,
            Place::Thumb => 25.0,
        };
        let stars = (0..110).map(|_| (rng.unit(), rng.unit(), rng.range(0.0, 60.0), rng.range(0.5, 1.0))).collect();
        LastLight {
            place,
            text: Floating::new(place, seed ^ 5),
            flow: rng.range(0.0, 100.0),
            way: rng.range(0.0, 6.0),
            spin: (rng.range(0.0, 6.0), rng.range(0.0, 6.0)),
            rng,
            light: Light::default(),
            stage: Stage::new(),
            pace: Pace::new(),
            globe: None,
            coming: None,
            waited: 0,
            bits: vec![],
            owed: 0.0,
            story,
            side: None,
            stars,
        }
    }

    /// The globe, once it is ready. A full screen does not wait for it.
    fn globe(&mut self) -> Option<Arc<Globe>> {
        if self.globe.is_none() {
            let n = match self.place {
                Place::Full => 256,
                Place::Preview => 110,
                Place::Thumb => 60,
            };
            if self.place != Place::Full || cfg!(test) {
                self.globe = Some(share(n));
            } else if let Some(c) = &self.coming {
                // After three seconds it does wait.
                self.waited += 1;
                self.globe = if self.waited < 90 { c.try_recv().ok() } else { c.recv().ok() };
            } else {
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || tx.send(share(n)));
                self.coming = Some(rx);
            }
        }
        self.globe.clone()
    }

    /// Throws something out of the wound between them. "way" is the direction from one to the other.
    fn throw(&mut self, way: f32, hard: f32) {
        let r = &mut self.rng;
        let side = if r.unit() < 0.5 { 1.0 } else { -1.0 };
        let a = way + side * std::f32::consts::FRAC_PI_2 + r.range(-0.75, 0.75);
        let v = r.range(0.1, 0.44) * hard;
        let from = side * r.range(0.0, 0.12);
        self.bits.push(Bit {
            at: [-way.sin() * from, way.cos() * from, r.range(-0.1, 0.1)],
            go: [a.cos() * v, a.sin() * v, r.range(-0.22, 0.22) * hard],
            size: r.range(0.25, 1.0).powi(2),
            turn: (r.range(0.0, 6.0), r.range(-1.0, 1.0)),
            spin: r.range(-2.0, 2.0),
            pick: r.next(),
            age: 0.0,
        });
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::LastLight.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        let globe = self.globe();
        self.flow += dt;
        let ((w, h), t) = (c.size(), self.flow);
        let bright = 0.3 + 0.7 * o.bright;
        let before = self.story;
        if globe.is_some() {
            self.story += dt;
        }
        if self.story > END {
            self.story -= END;
            self.spin.1 = self.rng.range(0.0, 6.0);
        }
        let s = self.story;

        // They speed up as they get closer.
        let fast = if s < HIT { 0.2 + 0.55 * smooth((s - 4.0) / (HIT - 4.0)) } else { 0.12 + 0.63 * (1.0 - smooth((s - HIT) / 6.0)) };
        self.way += dt * fast;
        self.spin = (self.spin.0 + dt * 0.42, self.spin.1 + dt * 0.34);

        // All of it drifts, on the side the text is not on.
        let aim = match self.place {
            Place::Thumb => 0.5,
            _ if self.text.at(k.t).0 >= 0.5 => 0.33,
            _ => 0.67,
        };
        let side = self.side.get_or_insert(aim);
        *side += (aim - *side) * (1.0 - (-k.dt * 0.5).exp());
        let sway = if self.place == Place::Thumb { 0.3 } else { 1.0 };
        let mid = (w * *side + h * 0.2 * sway * (t * 0.55).sin(), h * (0.5 + 0.13 * sway * (t * 0.43 + 1.0).sin()));

        // One of them stays where it is until the other arrives and pulls it along.
        let (d, half) = (gap(s), 0.5 * smooth(s / 9.0));
        let (ws, wc) = self.way.sin_cos();
        let lean = 0.62;
        let to: V = [wc, ws * lean, ws * 0.7];
        let screen = f32::atan2(to[1], to[0]);
        let melted = smooth((s - HIT) / (ONE - HIT)) * (1.0 - smooth((s - COOL) / (NEW - COOL)));

        if before < HIT && s >= HIT {
            for _ in 0..Motes::count(self.place, o.amount, 190.0) {
                self.throw(screen, 1.0);
            }
        }
        if (HIT..ONE).contains(&s) {
            self.owed += dt * Motes::count(self.place, o.amount, 34.0) as f32 * (1.0 - (s - HIT) / (ONE - HIT));
            while self.owed >= 1.0 {
                self.owed -= 1.0;
                self.throw(screen, 0.75);
            }
        }
        let full = R * (1.0 + (GROWN - 1.0) * melted);
        for b in &mut self.bits {
            b.age += dt;
            let l = b.at.iter().map(|v| v * v).sum::<f32>();
            // Most of it falls back.
            let pull = 0.0105 / (l + 0.015).powf(1.5);
            for i in 0..3 {
                b.go[i] -= b.at[i] * pull * dt;
                b.at[i] += b.go[i] * dt;
            }
            b.turn.0 += b.spin * dt;
        }
        self.bits.retain(|b| {
            let l = b.at.iter().map(|v| v * v).sum::<f32>().sqrt();
            b.age < 24.0 && l < 1.7 && (b.age < 1.6 || l > full * 0.9)
        });

        // Light behind it all: the heat, and the flash when they touch.
        self.light.clear(c, self.place);
        let near = smooth((s - HIT + 5.0) / 5.0) * (1.0 - smooth((s - HIT) / 4.0));
        let heat = melted.max(near * 0.6);
        if heat > 0.0 {
            let r = h * (0.42 + 0.03 * (t * 1.7).sin());
            self.light.glow(mid.0, mid.1, r, r, Color::hex(0xff6a22), 0.42 * heat * bright);
        }
        let q = (s - HIT) / 2.4;
        if (0.0..1.0).contains(&q) {
            let r = h * (0.35 + 1.1 * q);
            self.light.glow(mid.0, mid.1, r, r, Color::hex(0xffb060), (1.0 - q).powi(2) * 0.9 * bright);
            self.light.glow(mid.0, mid.1, r * 0.55, r * 0.55, Color::hex(0xfff0c8), (1.0 - q).powi(3) * bright);
        }
        self.light.show(c, &mut self.rng);

        for (x, y, phase, size) in &self.stars {
            let a = (t * 0.7 + phase).sin() * bright * size;
            if a > 0.02 {
                let (x, y) = (((x + t * 0.0022) % 1.0) * w, y * h);
                let r = h * 0.0016 * size;
                c.round(x - r, y - r, r * 2.0, r * 2.0, r, Color::hex(0xd6e4ff), a);
            }
        }

        // A ring of shocked dust runs outwards, across the line between them.
        for (late, thick) in [(0.0, 0.012), (0.5, 0.006)] {
            let q = (s - HIT - late) / 3.4;
            if (0.0..1.0).contains(&q) {
                let (r, a) = (h * 1.15 * (1.0 - (1.0 - q).powi(2)), (1.0 - q).powi(2) * 0.8 * bright);
                let (rs, rc) = screen.sin_cos();
                let ring: Vec<_> = (0..=72)
                    .map(|i| {
                        let (y, x) = (i as f32 / 72.0 * std::f32::consts::TAU).sin_cos();
                        let (x, y) = (x * r * 0.34, y * r);
                        (mid.0 + x * rc - y * rs, mid.1 + x * rs + y * rc)
                    })
                    .collect();
                c.line(&ring, h * thick * (1.0 + 2.0 * q), Color::hex(0xffa050).mix(Color::hex(0xffe6b8), 1.0 - q), a);
            }
        }

        if let Some(g) = globe {
            if self.pace.due(k.t, if self.place == Place::Thumb { 0.07 } else { 0.0 }) {
                let began = std::time::Instant::now();
                let most = if self.place == Place::Full { 640.0 - 90.0 * self.pace.coarse as f32 } else { 400.0 };
                let e = most.min(h * c.scale()) / h;
                self.stage.clear((w * e) as usize, (h * e) as usize);
                let u = h * e;
                let at = |v: V, k: f32| (mid.0 * e + v[0] * k * u, mid.1 * e + v[1] * k * u, v[2] * k * u);
                // They stretch towards each other, crack, melt, and come back as one.
                let pull = 1.0 + 0.2 * ((s - FALL) / (HIT - FALL)).clamp(0.0, 1.0).powi(3) * (1.0 - smooth((s - HIT) / 5.0));
                let hurt = (0.42 * smooth((s - HIT + 5.0) / 5.0) + 0.58 * smooth((s - HIT) / 1.5)) * (1.0 - smooth((s - COOL) / (NEW - COOL - 2.0)));
                let rise = if s < HIT { 1.0 } else { (1.0 - smooth((s - HIT) / 5.0)).max(smooth((s - COOL - 4.0) / (NEW - COOL))) };
                let ball = |p: (f32, f32, f32), r: f32, turn: Turn, sign: f32, dim: f32| Ball {
                    x: p.0,
                    y: p.1,
                    z: p.2,
                    r: r * u,
                    turn,
                    pull: (-screen, pull),
                    hit: (super::globe::unit([to[0] * sign, -to[1] * sign, to[2] * sign + 0.25]), hurt),
                    melt: melted,
                    rise,
                    bright: bright * dim,
                };
                let zoom = |z: f32| 1.0 + 0.22 * z;
                let (a, b) = (at(to, -d * half), at(to, d * (1.0 - half)));
                self.stage.globe(&g, &ball(a, full * zoom(-d * half * to[2]), Turn::new(self.spin.0, 0.42, 0.18), 1.0, 1.0));
                if s < ONE {
                    // The other one sinks into it.
                    let r = R * (1.0 - 0.5 * smooth((s - HIT) / (ONE - HIT))) * zoom(d * (1.0 - half) * to[2]);
                    self.stage.globe(&g, &ball(b, r, Turn::new(self.spin.1, 0.35, -0.2), -1.0, smooth(s / 2.5)));
                }
                for b in &self.bits {
                    let p = at(b.at, 1.0);
                    let hot = (1.0 - b.age / 9.0).clamp(0.0, 1.0);
                    let dim = bright * smooth((24.0 - b.age) / 6.0) * smooth(b.age / 0.25);
                    match b.pick % 5 {
                        0 | 1 => self.stage.shard([p.0, p.1, p.2], u * (0.007 + 0.034 * b.size), &Turn::new(b.turn.0, b.turn.1, b.turn.0 * 0.6), b.pick, 0.25 + 0.6 * hot, dim),
                        2 => self.stage.drop(p, u * (0.004 + 0.011 * b.size), [0.23, 0.64, 0.92], 0.0, dim),
                        _ => self.stage.drop(p, u * (0.004 + 0.012 * b.size), lava(0.25 + 0.65 * hot), 1.0, dim),
                    }
                }
                self.pace.spent(began);
            }
            let size = (self.stage.w, self.stage.h);
            if size.0 > 0 {
                c.picture([0.0, 0.0, w, h], size, self.stage.pixels(), false);
            }
        } else {
            c.rect(0.0, 0.0, w, h, BLACK, 0.0);
        }

        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xfff1e2), alpha: 0.86 };
            self.text.frame(c, k, &k.cfg.text[SaverKind::LastLight as usize], &look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        crate::savers::scene::film(SaverKind::LastLight, "film-light", 0.0, 62.0);
    }

    #[test]
    fn they_meet_and_become_one() {
        assert!(gap(0.0) > 1.4);
        for i in 0..600 {
            let (a, b) = (gap(i as f32 * 0.1), gap(i as f32 * 0.1 + 0.1));
            assert!(b <= a + 1e-4 && a - b < 0.04, "they jump at {}s", i as f32 * 0.1);
        }
        assert!((gap(HIT) - 2.06 * R).abs() < 1e-3 && gap(ONE) < 1e-4);
    }
}
