//! Slow ribbons of light. Computed at low resolution, then stretched over the screen.

use super::floating::{Floating, Look};
use super::{Place, Tick};
use crate::canvas::{Canvas, Color};
use crate::config::SaverKind;
use crate::rng::Rng;

/// Per palette, two ribbon colourings: bright edge, body, tip.
const PALETTES: [[[u32; 3]; 2]; 3] = [
    [[0x3dffa2, 0x2aa6a0, 0x5a4bd6], [0x7dffcf, 0x2c8fb8, 0x7b45c9]],
    [[0xffb35c, 0xe0573f, 0x7a2352], [0xffd48a, 0xd8486a, 0x4d2a78]],
    [[0x6fe3ff, 0x2f7fe0, 0x233a9c], [0xa5f3ea, 0x2a9cc0, 0x2b3fae]],
];
const STEPS: usize = 128;

pub struct Aurora {
    place: Place,
    text: Floating,
    rng: Rng,
    /// Internal time, so speed can change without a jump.
    pub(super) flow: f32,
    palette: usize,
    strips: [[[f32; 3]; STEPS]; 2],
    sum: Vec<[f32; 3]>,
    out: Vec<u32>,
}

pub(super) fn hash(n: i32) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9E37_79B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^= x >> 13;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

pub(super) fn noise(x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let f = f * f * (3.0 - 2.0 * f);
    hash(i as i32) * (1.0 - f) + hash(i as i32 + 1) * f
}

/// Light along a ribbon from tip (0) to just past its bright edge (1).
fn strip(p: &[u32; 3]) -> [[f32; 3]; STEPS] {
    let stops = [(0.0, p[2], 0.0), (0.4, p[2], 0.22), (0.68, p[1], 0.667), (0.88, p[0], 1.0), (0.94, p[0], 0.533), (1.0, p[0], 0.0)];
    let mut s = [[0.0; 3]; STEPS];
    for (i, px) in s.iter_mut().enumerate() {
        let u = i as f32 / (STEPS - 1) as f32;
        let n = stops.windows(2).position(|w| u <= w[1].0).unwrap_or(4);
        let (a, b) = (stops[n], stops[n + 1]);
        let f = (u - a.0) / (b.0 - a.0);
        let c = Color::hex(a.1).mix(Color::hex(b.1), f);
        let v = a.2 + (b.2 - a.2) * f;
        *px = [c.0 * v, c.1 * v, c.2 * v];
    }
    s
}

impl Aurora {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Aurora { place, text: Floating::new(place, seed ^ 5), flow: rng.range(0.0, 400.0), rng, palette: 9, strips: [[[0.0; 3]; STEPS]; 2], sum: vec![], out: vec![] }
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let (cw, ch) = c.size();
        let px = c.scale();
        let step = if self.place == Place::Full { 7.0 } else { 4.0 };
        let w = ((cw * px / step) as usize).clamp(40, 480);
        let h = ((ch * px / step) as usize).clamp(24, 300);
        if self.palette != k.cfg.palette {
            self.palette = k.cfg.palette;
            let p = &PALETTES[self.palette];
            self.strips = [strip(&p[0]), strip(&p[1])];
        }
        self.flow += k.dt * (1.25 + k.cfg.aurora_speed * 1.4);
        let t = self.flow;
        self.sum.clear();
        self.sum.resize(w * h, [0.0; 3]);
        let power = (0.12 + k.cfg.aurora_bright * 0.62) * 2.0;
        let hf = h as f32;
        for i in 0..3 {
            let n = i as f32;
            let s = &self.strips[i % 2];
            let swell = 0.4 + 0.6 * (0.5 + 0.5 * (t * 0.3 + n * 2.1).sin());
            for x in 0..w {
                let u = x as f32 / w as f32;
                let body = ((noise(u * 2.4 - t * 0.17 + n * 17.0) - 0.22) / 0.78).clamp(0.0, 1.0).powf(1.2);
                let a = body * (0.45 + 0.55 * noise(u * 26.0 + t * 0.35 + n * 9.0)) * if i == 1 { 1.0 } else { 0.7 } * swell * power;
                let a = a.min(0.85);
                if a < 0.008 {
                    continue;
                }
                let y =
                    hf * (0.74 - n * 0.16 + (t * 0.26 + n * 1.9).sin() * 0.14 + (u * (2.6 + n) + t * 0.16 + n * 2.1).sin() * 0.1 + (u * 6.7 - t * 0.11 + n * 4.0).sin() * 0.045);
                let tall = hf * (0.27 + 0.2 * noise(u * 3.0 + t * 0.08 + n * 31.0));
                let (top, len) = (y - tall, tall * 1.1);
                let from = top.ceil().max(0.0) as usize;
                let to = ((top + len).ceil().max(0.0) as usize).min(h);
                for r in from..to {
                    let q = (r as f32 - top) / len * (STEPS - 1) as f32;
                    let j = (q as usize).min(STEPS - 2);
                    let f = q - j as f32;
                    let d = &mut self.sum[r * w + x];
                    for ch in 0..3 {
                        d[ch] += (s[j][ch] * (1.0 - f) + s[j + 1][ch] * f) * a;
                    }
                }
            }
        }
        // A little noise hides the banding that dark gradients show on OLED.
        self.out.clear();
        for d in &self.sum {
            let mut v = 0xff00_0000u32;
            if d[0] + d[1] + d[2] > 0.0 {
                let n = self.rng.unit();
                for (ch, shift) in [(0, 16), (1, 8), (2, 0)] {
                    v |= (((d[ch] * 255.0 + n) as u32).min(255)) << shift;
                }
            }
            self.out.push(v);
        }
        c.image(w, h, &self.out);
        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xeef4f2), alpha: 0.74 };
            self.text.frame(c, k, &k.cfg.text[SaverKind::Aurora as usize], &look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::fake::Fake;
    use crate::config::Config;
    use crate::savers::Now;

    #[test]
    fn light_keeps_moving_and_most_pixels_stay_dark() {
        for (speed, limit) in [(0.4f32, 14.0f32), (0.05, 26.0)] {
            let cfg = Config { aurora_speed: speed, ..Default::default() };
            let now = Now::default();
            let mut a = Aurora::new(Place::Full, 3);
            let mut c = Fake::new(960.0, 540.0);
            let (mut run, mut worst, mut dark, mut all) = (vec![], 0f32, 0u64, 0u64);
            for f in 0..3000 {
                a.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.1, dt: 0.1, calm: false });
                run.resize(c.image.len(), 0f32);
                for (p, r) in c.image.iter().zip(run.iter_mut()) {
                    let m = (p >> 16 & 255).max(p >> 8 & 255).max(p & 255);
                    *r = if m > 64 { *r + 0.1 } else { 0.0 };
                    worst = worst.max(*r);
                    dark += (m < 16) as u64;
                    all += 1;
                }
            }
            assert!(worst < limit, "a pixel stayed lit for {worst:.1}s at speed {speed}");
            assert!(dark * 2 > all, "only {}% dark", dark * 100 / all);
        }
    }
}
