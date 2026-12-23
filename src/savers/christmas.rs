//! Christmas: a tree of coloured lights turning in the snow. It never stands still, and moves to
//! the other side whenever the text does.

use super::floating::{Floating, Look, DARK, SHOW};
use super::scene::{disc, put, unit, Light, Motes};
use super::seasons::snow;
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, WHITE};
use crate::config::SaverKind;
use crate::rng::Rng;

const BULBS: [u32; 5] = [0xff4b4b, 0xffc94d, 0x4de08a, 0x5ab4ff, 0xff8ad8];

pub struct Christmas {
    place: Place,
    text: Floating,
    rng: Rng,
    light: Light,
    motes: Motes,
    flow: f32,
    began: Option<f64>,
}

impl Christmas {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Christmas { place, text: Floating::new(place, seed ^ 5), flow: rng.range(0.0, 100.0), rng, light: Light::default(), motes: Motes::new(), began: None }
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::Christmas.scene().unwrap_or(0)];
        let dt = k.dt * (0.35 + o.speed * 1.3);
        self.flow += dt;
        let ((w, h), u, t) = (c.size(), unit(c, self.place), self.flow);
        let bright = 0.35 + 0.65 * o.bright;

        // Follows the text's own rhythm, on the opposite side, always sliding a little.
        let began = *self.began.get_or_insert(k.t);
        let (x, y, fade) = if self.place == Place::Thumb {
            (w * (0.5 + 0.06 * (t * 0.4).sin()), h * 0.94, 1.0)
        } else {
            let (side, shown) = self.text.at(k.t);
            let age = ((k.t - began) % (SHOW + DARK)) as f32;
            let slide = (age / SHOW as f32 - 0.5) * 0.09;
            (w * if side >= 0.5 { 0.17 + slide } else { 0.83 - slide }, h * (0.88 - slide * 0.6), shown)
        };
        let tall = h * if self.place == Place::Thumb { 0.8 } else { 0.7 };
        let wide = tall * 0.31;

        self.light.clear(c, self.place);
        self.light.glow(x, y - tall * 0.42, tall * 0.62, tall * 0.7, Color::hex(0xc9702a), 0.17 * bright * fade * (0.85 + 0.15 * (t * 0.9).sin()));
        for i in 0..4 {
            let n = i as f32;
            self.light.glow(
                w * (0.5 + 0.6 * (t * (0.05 + n * 0.012) + n * 2.0).sin()),
                h * 1.02,
                w * 0.33,
                h * 0.26,
                Color::hex(0x2a4f8f),
                0.26 * bright * (0.6 + 0.4 * (t * 0.2 + n * 2.3).sin()),
            );
        }
        self.light.glow(x, y - tall, tall * 0.17, tall * 0.17, Color::hex(0xffd766), 0.4 * fade * bright * (0.8 + 0.2 * (t * 1.7).sin()));
        self.light.show(c, &mut self.rng);

        let n = Motes::count(self.place, o.amount, 220.0);
        self.motes.fall(&mut self.rng, n, dt, t, 0.025 * (t * 0.13).sin(), 0.075, 0.025);
        // Snow falls behind the tree and in front of it.
        let far = self.motes.all.len() / 2;
        snow(c, &self.motes.all[..far], u, 0.75 * bright, false);
        if fade > 0.0 {
            self.tree(c, (x, y), tall, wide, u, fade, bright);
        }
        snow(c, &self.motes.all[far..], u, bright, false);

        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xfff1dc), alpha: 0.84 };
            let before = self.text.at(k.t).0;
            self.text.frame(c, k, &k.cfg.text[SaverKind::Christmas as usize], &look);
            if self.text.at(k.t).0 != before {
                self.began = Some(k.t);
            }
        }
    }

    fn tree(&self, c: &mut dyn Canvas, (x, y): (f32, f32), tall: f32, wide: f32, u: f32, fade: f32, bright: f32) {
        let t = self.flow;
        let top = y - tall;
        // Dark boughs that sway, so the lights have something to hang on.
        c.fill(&[(x - wide * 0.09, y - tall * 0.08), (x + wide * 0.09, y - tall * 0.08), (x + wide * 0.11, y), (x - wide * 0.11, y)], Color::hex(0x2b1a10), fade);
        for i in (0..5).rev() {
            let n = i as f32;
            let (from, to) = (top + tall * (0.02 + n * 0.15), top + tall * (0.32 + n * 0.152));
            let half = wide * (0.34 + n * 0.165);
            let sway = (t * 0.8 - n * 0.5).sin() * wide * 0.02;
            let mut p = vec![(x + sway * 0.5, from)];
            for j in 0..=10 {
                let q = 1.0 - j as f32 / 5.0;
                p.push((x + sway + half * q, to - if j % 2 == 1 { tall * 0.028 } else { 0.0 } + tall * 0.02 * (1.0 - q * q)));
            }
            c.fill(&p, Color::hex(0x0b3320).mix(Color::hex(0x14492c), n / 5.0), fade);
        }
        // Lights wind around the tree. Those at the back are hidden by it.
        let n = if self.place == Place::Full { 96 } else { 46 };
        for i in 0..n {
            let q = (i as f32 + 0.5) / n as f32;
            let a = q.sqrt() * 44.0 + t * 0.55;
            let near = a.sin();
            if near < -0.15 {
                continue;
            }
            let (bx, by) = (x + a.cos() * wide * (0.06 + 0.9 * q), top + tall * (0.07 + 0.83 * q) + near * tall * 0.022);
            let blink = 0.35 + 0.65 * (t * (1.1 + (i % 7) as f32 * 0.17) + i as f32 * 2.1).sin().max(0.0);
            let a = fade * bright * blink * smooth((near + 0.15) * 2.5);
            let tint = Color::hex(BULBS[i % 5]);
            let r = if self.place == Place::Full { u * 0.36 } else { u * 0.3 };
            disc(c, bx, by, r * 3.0, tint, 0.13 * a);
            disc(c, bx, by, r * 1.8, tint, 0.24 * a);
            disc(c, bx, by, r, tint.mix(WHITE, 0.3), a);
        }
        // The star turns, and its rays breathe.
        let star: Vec<(f32, f32)> = (0..10)
            .map(|i| {
                let (a, r) = (i as f32 * std::f32::consts::PI / 5.0, if i % 2 == 0 { 1.0 } else { 0.42 });
                (a.sin() * r, -a.cos() * r)
            })
            .collect();
        let (gold, s) = (Color::hex(0xffd766), tall * 0.05);
        let turn = (t * 0.7).cos();
        c.fill(&put(&star, x, top, s, turn.signum() * (0.3 + 0.7 * turn.abs()), 0.12 * (t * 0.9).sin()), gold, fade * bright);
    }
}
