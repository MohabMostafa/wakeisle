//! A picture made of light: stars, glowing haze and solid balls, with the light of bright things
//! spreading around them as it does in a camera.

use super::globe::{add, dot, share_out, threads, unit, Globe, Stage, Turn, BAND, V};
use super::smooth;
use super::worlds::{Orb, Sun};

/// Something large and soft, worked out at half the resolution.
pub enum Haze<'a> {
    /// A round glow: middle, radius, colour, and how much it gathers in the middle.
    Glow((f32, f32), f32, V, i32),
    Any([f32; 4], Box<dyn Fn(f32, f32) -> V + Sync + 'a>),
}

/// Something solid. What comes later lies in front.
pub enum Solid<'a> {
    Orb(Orb<'a>),
    Sun(Sun),
}

#[derive(Default)]
pub struct Film {
    pub w: usize,
    pub h: usize,
    light: Vec<V>,
    /// The same light at a quarter of the resolution, which gets blurred.
    soft: Vec<V>,
    haze: Vec<V>,
    spare: Vec<V>,
    /// Balls that hide the light behind them.
    pub balls: Vec<(f32, f32, f32)>,
    rows: Vec<u32>,
    pub out: Vec<u32>,
    count: u32,
}

const SOFT: usize = 4;

/// Where a point between the points of a coarse picture lies: the first of them, and how far past it.
fn between(x: f32, n: usize) -> (usize, f32) {
    let x = x.clamp(0.0, n as f32 - 1.001);
    (x as usize, x - x as i32 as f32)
}

impl Film {
    pub fn clear(&mut self, w: usize, h: usize) {
        (self.w, self.h) = (w, h);
        let fill = |list: &mut Vec<V>, n: usize| {
            list.clear();
            list.resize(n, [0.0; 3]);
        };
        fill(&mut self.light, w * h);
        fill(&mut self.soft, w.div_ceil(SOFT) * h.div_ceil(SOFT));
        self.balls.clear();
    }

    /// A star or a lamp. A radius below one pixel is fine.
    pub fn star(&mut self, x: f32, y: f32, r: f32, c: V, a: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        if !(x > -8.0 && y > -8.0 && x < w + 8.0 && y < h + 8.0) || a < 0.004 || self.balls.iter().any(|b| (x - b.0).hypot(y - b.1) < b.2) {
            return;
        }
        let reach = (r * 1.9).max(1.25);
        let k = 1.0 / (reach * reach);
        let (x0, x1) = ((x - reach).max(0.0) as usize, ((x + reach + 1.0).max(0.0) as usize).min(self.w));
        let (y0, y1) = ((y - reach).max(0.0) as usize, ((y + reach + 1.0).max(0.0) as usize).min(self.h));
        for j in y0..y1 {
            let dy = j as f32 + 0.5 - y;
            for i in x0..x1 {
                let dx = i as f32 + 0.5 - x;
                let q = 1.0 - (dx * dx + dy * dy) * k;
                if q > 0.0 {
                    let p = &mut self.light[j * self.w + i];
                    *p = add(*p, c, a * q * q);
                }
            }
        }
        // What shines around it.
        let n = self.w.div_ceil(SOFT);
        let ((i, f), (j, g)) = (between(x / SOFT as f32 - 0.5, n), between(y / SOFT as f32 - 0.5, self.h.div_ceil(SOFT)));
        let much = a * reach * reach * 0.075;
        for (at, k) in [(0, (1.0 - f) * (1.0 - g)), (1, f * (1.0 - g)), (n, (1.0 - f) * g), (n + 1, f * g)] {
            if let Some(p) = self.soft.get_mut(j * n + i + at) {
                *p = add(*p, c, much * k);
            }
        }
    }

    /// Rays around a very bright star.
    pub fn rays(&mut self, x: f32, y: f32, long: f32, c: V, a: f32) {
        for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
            let n = long as i32;
            for i in -n..=n {
                let k = 1.0 - i.abs() as f32 / (n as f32 + 1.0);
                let (px, py) = (x + dx * i as f32, y + dy * i as f32);
                if px >= 1.0 && py >= 1.0 && px < self.w as f32 - 2.0 && py < self.h as f32 - 2.0 {
                    let ((ix, f), (iy, g)) = (between(px - 0.5, self.w), between(py - 0.5, self.h));
                    for (at, m) in [(0, (1.0 - f) * (1.0 - g)), (1, f * (1.0 - g)), (self.w, (1.0 - f) * g), (self.w + 1, f * g)] {
                        let p = &mut self.light[iy * self.w + ix + at];
                        *p = add(*p, c, a * m * k * k * k);
                    }
                }
            }
        }
    }

    /// Lets the light spread.
    fn spread(&mut self) {
        let (w, h) = (self.w.div_ceil(SOFT), self.h.div_ceil(SOFT));
        self.spare.clear();
        self.spare.resize(w * h, [0.0; 3]);
        // A few sliding sums in both directions come close to a round blur.
        let r = (self.h as f32 / 240.0).round().clamp(1.0, 4.0) as usize;
        let k = 1.0 / (2 * r + 1) as f32;
        for _ in 0..2 {
            // Every round also swaps rows and columns.
            for (from, to, n, m) in [(true, false, w, h), (false, true, h, w)] {
                let (src, dst) = if from { (&self.soft, &mut self.spare) } else { (&self.spare, &mut self.soft) };
                debug_assert!(from != to);
                for j in 0..m {
                    let row = &src[j * n..(j + 1) * n];
                    let mut sum = row[..r.min(n)].iter().fold([0.0; 3], |s, v| add(s, *v, 1.0));
                    for i in 0..n {
                        if i + r < n {
                            sum = add(sum, row[i + r], 1.0);
                        }
                        dst[i * m + j] = sum.map(|v| v.max(0.0) * k);
                        if i >= r {
                            sum = add(sum, row[i - r], -1.0);
                        }
                    }
                }
            }
        }
    }

    /// Puts everything together. earth lies behind the other solid things.
    pub fn finish(&mut self, haze: &[Haze], earth: Option<&Stage>, solids: &[Solid], g: &Globe) {
        self.spread();
        let (w, h) = (self.w, self.h);
        let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
        let many = threads(w * h);
        let misty = !haze.is_empty();
        if misty {
            self.haze.resize(hw * hh, [0.0; 3]);
            let parts = std::sync::Mutex::new(self.haze.chunks_mut(hw * 4).enumerate());
            let work = || loop {
                let Some((n, part)) = parts.lock().unwrap_or_else(|e| e.into_inner()).next() else { return };
                part.fill([0.0; 3]);
                for (j, row) in part.chunks_mut(hw).enumerate() {
                    let y = ((n * 4 + j) as f32 + 0.5) * 2.0;
                    for m in haze {
                        let [x0, y0, x1, y1] = match m {
                            Haze::Glow(p, r, ..) => [p.0 - r, p.1 - r, p.0 + r, p.1 + r],
                            Haze::Any(b, _) => *b,
                        };
                        if y < y0 || y > y1 || x1 <= 0.0 {
                            continue;
                        }
                        let (a, b) = ((x0 * 0.5).max(0.0) as usize, ((x1 * 0.5).ceil() as usize).min(hw));
                        for (i, o) in row.iter_mut().enumerate().take(b).skip(a) {
                            let x = (i as f32 + 0.5) * 2.0;
                            match m {
                                Haze::Glow(p, r, c, sharp) => {
                                    let q = 1.0 - ((x - p.0) * (x - p.0) + (y - p.1) * (y - p.1)) / (r * r);
                                    if q > 0.0 {
                                        *o = add(*o, *c, q.powi(*sharp));
                                    }
                                }
                                Haze::Any(_, f) => *o = add(*o, f(x, y), 1.0),
                            }
                        }
                    }
                }
            };
            std::thread::scope(|s| {
                (1..many).for_each(|_| {
                    s.spawn(work);
                });
                work();
            });
        }
        self.count = self.count.wrapping_add(1);
        self.rows.resize(w * h, 0);
        let (light, soft, haze, count) = (&self.light, &self.soft, &self.haze, self.count);
        let sw = w.div_ceil(SOFT);
        let used = earth.map_or([0; 4], |e| e.used);
        share_out(many, self.rows.chunks_mut(BAND * w), |job| {
            let mut line = vec![[0f32; 3]; w];
            while let Some((n, out)) = job() {
                for (i, row) in out.chunks_mut(w).enumerate() {
                    let y = n * BAND + i;
                    // The solid things.
                    line.fill([0.0; 3]);
                    if let Some(e) = earth.filter(|_| (used[2]..used[3]).contains(&y)) {
                        for x in used[0]..used[1] {
                            let p = e.out[y * w + x];
                            line[x] = [(p >> 16 & 255) as f32 / 255.0, (p >> 8 & 255) as f32 / 255.0, (p & 255) as f32 / 255.0];
                        }
                    }
                    for s in solids {
                        match s {
                            Solid::Orb(o) => o.row(&mut line, y as f32 + 0.5),
                            Solid::Sun(o) => o.row(&mut line, y as f32 + 0.5, g),
                        }
                    }
                    // The light in front of them. A little noise hides the steps in dark gradients.
                    let mut noise = (y as u32).wrapping_mul(0x9e37_79b9) ^ count.wrapping_mul(0x85eb_ca6b) | 1;
                    let ((sj, sg), (hj, hg)) = (between((y as f32 + 0.5) / SOFT as f32 - 0.5, h.div_ceil(SOFT)), between((y as f32 + 0.5) / 2.0 - 0.5, hh));
                    let glows = soft[sj * sw..((sj + 2) * sw).min(soft.len())].iter().any(|v| v[0] + v[1] + v[2] > 0.001);
                    let sample = |list: &[V], n: usize, (i, f): (usize, f32), (j, g): (usize, f32)| -> V {
                        let (a, b) = (&list[j * n + i..], &list[((j + 1) * n + i).min(list.len() - 2)..]);
                        std::array::from_fn(|k| (a[0][k] * (1.0 - f) + a[1][k] * f) * (1.0 - g) + (b[0][k] * (1.0 - f) + b[1][k] * f) * g)
                    };
                    for (x, (o, c)) in row.iter_mut().zip(&line).enumerate() {
                        let mut l = light[y * w + x];
                        if glows {
                            l = add(l, sample(soft, sw, between((x as f32 + 0.5) / SOFT as f32 - 0.5, sw), (sj, sg)), 1.0);
                        }
                        if misty {
                            l = add(l, sample(haze, hw, between((x as f32 + 0.5) / 2.0 - 0.5, hw), (hj, hg)), 1.0);
                        }
                        if l[0] + l[1] + l[2] < 0.002 {
                            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as i32 as u32;
                            *o = 0xff00_0000 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]);
                            continue;
                        }
                        noise ^= noise << 13;
                        noise ^= noise >> 17;
                        noise ^= noise << 5;
                        let rough = (noise >> 8) as f32 / (1u32 << 24) as f32;
                        let b = |i: usize| {
                            // Bright light gets white in the end, as on a photo.
                            let v = l[i] / (1.0 + 0.55 * l[i]);
                            ((1.0 - (1.0 - c[i].min(1.0)) * (1.0 - v.min(1.0))) * 255.0 + rough) as i32 as u32
                        };
                        *o = 0xff00_0000 | b(0).min(255) << 16 | b(1).min(255) << 8 | b(2).min(255);
                    }
                }
            }
        });
        std::mem::swap(&mut self.rows, &mut self.out);
    }
}

/// The camera: it looks at a point from some distance. Things are turned with it already.
#[derive(Clone, Copy)]
pub struct Eye {
    /// The middle of the picture, in pixels.
    pub mid: (f32, f32),
    /// Height of the picture in pixels. It shows as much at the point as the eye is far away.
    pub u: f32,
    pub far: f32,
}

impl Eye {
    /// Where a point is on the picture, and how large a length of 1 is there. None behind the eye.
    pub fn see(&self, p: V) -> Option<(f32, f32, f32)> {
        let deep = self.far - p[2];
        if deep < self.far * 0.004 {
            return None;
        }
        let k = self.u / deep;
        Some((self.mid.0 + p[0] * k, self.mid.1 - p[1] * k, k))
    }
    /// The direction in which a pixel looks.
    pub fn ray(&self, x: f32, y: f32) -> V {
        [(x - self.mid.0) / self.u, (self.mid.1 - y) / self.u, -1.0]
    }
}

/// Turns the plane x, z towards the viewer: 0 shows it from the side, a quarter turn from above.
pub fn tip(up: f32, spin: f32) -> Turn {
    Turn::about([1.0, 0.0, 0.0], up).after(Turn::about([0.0, 1.0, 0.0], spin))
}

/// How near a ray comes to a point, as a share of a length.
pub fn miss(ray: V, from: V, to: V, size: f32) -> f32 {
    let (d, m) = (unit(ray), add(to, from, -1.0));
    let along = dot(d, m);
    (dot(m, m) - along * along).max(0.0).sqrt() / size
}

/// Up from 0 to 1 between two moments, and down again between two others.
pub fn during(x: f32, [a, b, c, d]: [f32; 4]) -> f32 {
    smooth((x - a) / (b - a)) * (1.0 - smooth((x - c) / (d - c)))
}
