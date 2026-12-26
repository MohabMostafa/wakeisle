//! The large things: spiral galaxies, clouds of glowing gas, and the web that all galaxies form.

use std::f32::consts::TAU;

use super::film::{miss, Eye, Haze};
use super::globe::{add, cell, cloud, dot, fill, mix, rgb, step, unit, Turn, V};
use crate::rng::Rng;

/// A spiral galaxy seen from above, in several sizes: light, and dust that swallows it.
pub struct Spiral {
    sizes: Vec<(usize, Vec<[u8; 4]>)>,
    /// Single stars in it: place, colour and brightness.
    pub stars: Vec<(V, V, f32)>,
}

/// The light and the dust at a point, where the edge is 1 away from the middle.
fn whirl(x: f32, y: f32) -> (V, f32) {
    let r = x.hypot(y).max(0.004);
    if r >= 1.0 {
        return ([0.0; 3], 0.0);
    }
    let n = |k: f32, s: f32| cloud([x, y, s], k);
    let warp = (n(3.2, 1.0) - 0.5) * 1.1 + (n(8.0, 2.0) - 0.5) * 0.55;
    // The arms wind up evenly from the ends of the bar.
    let wind = y.atan2(x) - (r / 0.2).ln() / 0.29;
    let arm = |many: f32, shift: f32| 0.5 + 0.5 * (many * wind + warp * 1.5 + shift).cos();
    let begin = step(0.12, 0.27, r);
    let (main, side) = (arm(2.0, 0.0).powf(2.6), arm(4.0, 1.1).powf(3.0));
    let (big, mid, fine) = (n(11.0, 3.0), n(30.0, 4.0), n(85.0, 5.0));
    let clump = (big * 0.45 + mid * 0.35 + fine * 0.2 - 0.18).max(0.0) * 1.7;
    let disc = (-r * 2.7).exp() * (1.0 - step(0.70, 0.99, r + (big - 0.5) * 0.16));
    let old = mix(rgb(0xffd9a4), rgb(0xb9b6d6), step(0.05, 0.5, r));
    let mut c = old.map(|v| v * disc * (0.20 + 0.16 * clump));
    let young = mix(rgb(0xcfd6ff), rgb(0x6f9dff), step(0.15, 0.6, r));
    let much = disc * begin * (main * 1.75 + side * 0.60) * clump;
    c = add(c, young, much);
    // Pink clouds where stars are born, strung along the arms.
    let (who, off, _) = cell([x, y, 0.5], 27.0);
    if who > 0.52 {
        let k = (1.0 - dot(off, off).sqrt() * (2.6 - 1.2 * who)).max(0.0).powi(2);
        c = add(c, rgb(0xff5f8c), k * begin * main * disc * 2.6);
    }
    // The bar and the bulge.
    let (s, k) = 0.55f32.sin_cos();
    let (bx, by) = ((x * k + y * s) / 0.235, (y * k - x * s) / 0.095);
    c = add(c, rgb(0xffc983), (-(bx * bx + by * by)).exp() * 0.62);
    c = add(c, rgb(0xffe6bd), (-r * r / 0.0062).exp() * 1.1);
    // Dark lanes on the inner side of the arms, frayed into threads.
    let fold = |k: f32, s: f32| 1.0 - (n(k, s) * 2.0 - 1.0).abs();
    let lane = arm(2.0, 1.0).powf(4.0) + arm(4.0, 2.1).powf(6.0) * 0.45;
    let thread = fold(13.0, 7.0) * 0.55 + fold(38.0, 8.0) * 0.45;
    let dust = (lane * step(0.52, 0.86, thread) * 1.25 + step(0.80, 0.97, thread) * 0.35) * step(0.06, 0.16, r) * (1.0 - step(0.55, 0.92, r));
    (c, dust.clamp(0.0, 0.92))
}

impl Spiral {
    pub fn new(n: usize, stars: usize) -> Spiral {
        let mut first = vec![[0u8; 4]; n * n];
        // Dark parts are kept more exactly.
        let pack = |v: f32| ((v / 2.0).clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8;
        fill(&mut first, |i| {
            let k = |v: usize| (v as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let (c, dust) = whirl(k(i % n), k(i / n));
            [pack(c[0]), pack(c[1]), pack(c[2]), (dust * 255.0) as u8]
        });
        let mut sizes = vec![(n, first)];
        while sizes[sizes.len() - 1].0 > 8 {
            let (m, big) = &sizes[sizes.len() - 1];
            let half = m / 2;
            let small = (0..half * half)
                .map(|i| {
                    let at = i / half * 2 * m + i % half * 2;
                    let four = [big[at], big[at + 1], big[at + m], big[at + m + 1]];
                    std::array::from_fn(|c| {
                        if c == 3 {
                            (four.iter().map(|p| p[3] as u32).sum::<u32>() / 4) as u8
                        } else {
                            // Light has to be added up as light.
                            (four.iter().map(|p| (p[c] as f32).powi(2)).sum::<f32>() / 4.0).sqrt() as u8
                        }
                    })
                })
                .collect();
            sizes.push((half, small));
        }
        let mut rng = Rng::new(19);
        let mut list = vec![];
        while list.len() < stars {
            let (x, y) = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
            let (c, dust) = whirl(x, y);
            let much = c[0].max(c[1]).max(c[2]);
            // Less crowded in the middle, which is bright enough.
            if much * (1.0 - dust) * (0.35 + x.hypot(y)) > rng.unit() * 0.42 {
                let high = (rng.unit() + rng.unit() + rng.unit() - 1.5) * 0.028;
                let tone = mix(c.map(|v| v / much), [1.0; 3], rng.range(0.1, 0.6));
                list.push(([x, high, y], tone, 0.10 + 0.9 * rng.unit().powi(6)));
            }
        }
        Spiral { sizes, stars: list }
    }
    /// texel is how many points of the largest size one pixel covers.
    fn at(&self, x: f32, y: f32, texel: f32) -> ([f32; 4], f32) {
        if !(x.abs() < 0.995 && y.abs() < 0.995) {
            return ([0.0; 4], 0.0);
        }
        let level = texel.max(1.0).log2();
        let (i, f) = ((level as usize).min(self.sizes.len() - 1), level.fract());
        let get = |i: usize| -> [f32; 4] {
            let (n, list) = &self.sizes[i.min(self.sizes.len() - 1)];
            let k = |v: f32| ((v * 0.5 + 0.5) * *n as f32 - 0.5).clamp(0.0, *n as f32 - 1.001);
            let (u, v) = (k(x), k(y));
            let (a, b) = (u as usize, v as usize);
            let (f, g) = (u - a as f32, v - b as f32);
            let s = &list[b * n + a..];
            std::array::from_fn(|c| (s[0][c] as f32 * (1.0 - f) + s[1][c] as f32 * f) * (1.0 - g) + (s[*n][c] as f32 * (1.0 - f) + s[n + 1][c] as f32 * f) * g)
        };
        let a = get(i);
        // From close by one size is enough.
        let b = if texel <= 1.0 { a } else { get(i + 1) };
        let v: [f32; 4] = std::array::from_fn(|c| (a[c] * (1.0 - f) + b[c] * f) / 255.0);
        ([v[0] * v[0] * 2.0, v[1] * v[1] * 2.0, v[2] * v[2] * 2.0, v[3]], 1.0)
    }
}

/// A galaxy somewhere in space.
pub struct Disc<'a> {
    pub shape: &'a Spiral,
    pub at: V,
    pub size: f32,
    pub turn: Turn,
    pub tint: V,
    /// How many layers it is made of. More of them make it look thick from close by.
    pub layers: usize,
}

impl<'a> Disc<'a> {
    pub fn haze(self, eye: Eye) -> Option<Haze<'a>> {
        let deep = eye.far - self.at[2];
        let near = deep - self.size;
        // From inside, it covers everything.
        let mut span = [0.0, 0.0, 1e6, 1e6];
        if near > self.size * 0.3 {
            let (x, y, _) = eye.see(self.at)?;
            // What is nearer to the eye than the middle also lies further out.
            let side = self.at[0].hypot(self.at[1]);
            let r = self.size * eye.u / near + side * eye.u * (1.0 / near - 1.0 / deep);
            span = [x - r, y - r, x + r, y + r];
        } else if deep < -self.size {
            return None;
        }
        let from = self.turn.back([-self.at[0] / self.size, -self.at[1] / self.size, deep / self.size]);
        let rows = [self.turn.back([1.0, 0.0, 0.0]), self.turn.back([0.0, 1.0, 0.0]), self.turn.back([0.0, 0.0, 1.0])];
        let texel = 2.0 / eye.u * self.shape.sizes[0].0 as f32 * 0.5;
        Some(Haze::Any(
            span,
            Box::new(move |x, y| {
                let r = eye.ray(x, y);
                let ray = add(add(rows[0].map(|v| v * r[0]), rows[1], r[1]), rows[2], r[2]);
                let flat = if ray[1].abs() < 0.03 { 0.03f32.copysign(ray[1]) } else { ray[1] };
                let steep = flat.abs() / dot(ray, ray).sqrt();
                let mut c = [0.0; 3];
                for i in 0..self.layers {
                    // From the far side to the near one, so that dust hides what is behind it.
                    let k = if self.layers == 1 { 0.0 } else { i as f32 / (self.layers - 1) as f32 * 2.0 - 1.0 };
                    let t = (k * 0.013 * flat.signum() - from[1]) / flat;
                    if t <= 0.0 {
                        continue;
                    }
                    let (l, any) = self.shape.at(from[0] + ray[0] * t, from[2] + ray[2] * t, texel * t / steep.max(0.25));
                    if any > 0.0 {
                        let much = if self.layers == 1 { 1.0 } else { [0.10, 0.22, 0.36, 0.22, 0.10][i * 4 / (self.layers - 1)] * 5.0 / self.layers as f32 };
                        let glow = much / steep.max(0.42);
                        c = c.map(|v| v * (1.0 - l[3] * (much * 2.2).min(1.0)));
                        c = add(c, [l[0], l[1], l[2]], glow);
                    }
                }
                // The bulge is round.
                let q = miss(ray, from, [0.0; 3], 0.085);
                if dot(ray, from) < 0.0 {
                    c = add(c, [1.0, 0.80, 0.52], 0.55 / (1.0 + q * q).powi(2) * step(7.0, 3.0, q));
                }
                std::array::from_fn(|i| c[i] * self.tint[i])
            }),
        ))
    }
}

/// A cloud of glowing gas: two kinds of light, and dark dust.
pub struct Mist {
    n: usize,
    px: Vec<[u8; 4]>,
}

impl Mist {
    pub fn new(n: usize) -> Mist {
        let mut px = vec![[0u8; 4]; n * n];
        fill(&mut px, |i| {
            let k = |v: usize| (v as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let (x, y) = (k(i % n), k(i / n));
            let c = |x: f32, y: f32, k: f32, s: f32| cloud([x, y, s], k);
            // Noise that bends noise looks like smoke.
            let (a, b) = (c(x, y, 2.3, 1.0) - 0.5, c(x, y, 2.3, 9.0) - 0.5);
            let (u, v) = (x + a * 0.9, y + b * 0.9);
            let (a2, b2) = (c(u, v, 5.0, 3.0) - 0.5, c(u, v, 5.0, 6.0) - 0.5);
            let (u, v) = (u + a2 * 0.35, v + b2 * 0.35);
            let smoke = c(u, v, 3.0, 2.0) * 0.48 + c(u, v, 7.0, 4.0) * 0.27 + c(u, v, 17.0, 5.0) * 0.15 + c(u, v, 40.0, 7.0) * 0.10;
            let thread = 1.0 - (c(u, v, 6.0, 11.0) * 2.0 - 1.0).abs();
            let round = (1.0 - (x + a * 0.5).hypot(y + b * 0.5)).max(0.0) * step(1.0, 0.72, x.abs().max(y.abs()));
            let edge = step(0.0, 0.5, round);
            let one = step(0.40, 0.80, smoke) * edge + step(0.82, 1.0, thread) * edge * 0.35;
            let two = step(0.42, 0.74, c(u, v, 2.4, 13.0) * 0.6 + smoke * 0.4) * step(0.1, 0.75, round);
            let dark = step(0.50, 0.68, c(u, v, 4.4, 17.0) * 0.6 + c(u, v, 12.0, 18.0) * 0.4) * edge;
            [one, two, dark, step(0.45, 0.95, round)].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
        });
        Mist { n, px }
    }
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        if !(x.abs() < 0.99 && y.abs() < 0.99) {
            return [0.0; 4];
        }
        let n = self.n;
        let k = |v: f32| ((v * 0.5 + 0.5) * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
        let (u, v) = (k(x), k(y));
        let (a, b) = (u as usize, v as usize);
        let (f, g) = (u - a as f32, v - b as f32);
        let s = &self.px[b * n + a..];
        std::array::from_fn(|c| ((s[0][c] as f32 * (1.0 - f) + s[1][c] as f32 * f) * (1.0 - g) + (s[n][c] as f32 * (1.0 - f) + s[n + 1][c] as f32 * f) * g) / 255.0)
    }
    /// Several layers behind each other give it depth when the eye moves past.
    pub fn haze(&self, eye: Eye, at: V, size: f32, angle: f32, tints: [V; 3], much: f32) -> Option<Haze<'_>> {
        let mut layers = vec![];
        let mut span = [1e6f32, 1e6, -1e6, -1e6];
        for i in 0..3 {
            let k = i as f32 - 1.0;
            let Some((x, y, scale)) = eye.see(add(at, [0.10, 0.06, 0.42], size * k)) else { continue };
            let r = scale * size * (1.0 - 0.08 * k);
            // What is right in front of the eye fades away.
            let near = step(4.2, 1.7, r / eye.u);
            if near > 0.0 {
                span = [span[0].min(x - r), span[1].min(y - r), span[2].max(x + r), span[3].max(y + r)];
                let (s, c) = (angle + i as f32 * 1.9).sin_cos();
                layers.push((x, y, c / r, s / r, near * much * 0.54));
            }
        }
        (!layers.is_empty()).then(|| {
            Haze::Any(
                span,
                Box::new(move |x, y| {
                    let mut o = [0.0; 3];
                    for (mx, my, c, s, much) in &layers {
                        let (dx, dy) = (x - mx, y - my);
                        let v = self.at(dx * c + dy * s, dy * c - dx * s);
                        o = o.map(|c| c * (1.0 - 0.62 * v[2] * (much * 2.4).min(1.0)));
                        let lit = 1.0 - 0.55 * v[2];
                        o = add(o, tints[0], v[0] * lit * much);
                        o = add(o, tints[1], v[1] * lit * much * 0.8);
                        o = add(o, tints[2], v[3] * v[3] * lit * much * 0.7);
                    }
                    o
                }),
            )
        })
    }
}

/// The largest thing there is: threads of galaxies between dense knots, with nothing in between.
pub struct Web {
    /// Place in a ball of radius 1, how dense it is there, and a random number.
    pub points: Vec<(V, f32, f32)>,
}

impl Web {
    pub fn new(count: usize) -> Web {
        let mut rng = Rng::new(41);
        let any = |r: &mut Rng| loop {
            let p = [r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0)];
            if dot(p, p) < 1.0 {
                return p;
            }
        };
        // One knot is in the middle, where the journey comes from.
        let mut knots: Vec<V> = vec![[0.0; 3]];
        for _ in 0..40_000 {
            let p = any(&mut rng);
            if knots.len() < 330 && knots.iter().all(|k| dot(add(p, *k, -1.0), add(p, *k, -1.0)) > 0.135 * 0.135) {
                knots.push(p);
            }
        }
        let mut threads: Vec<(usize, usize, f32)> = vec![];
        for (i, a) in knots.iter().enumerate() {
            let mut near: Vec<(f32, usize)> = knots.iter().enumerate().filter(|k| k.0 != i).map(|(j, b)| (dot(add(*a, *b, -1.0), add(*a, *b, -1.0)).sqrt(), j)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (far, j) in near.iter().take(3 + i % 2) {
                if *far < 0.36 && !threads.iter().any(|t| (t.0, t.1) == (*j, i)) {
                    threads.push((i, *j, *far));
                }
            }
        }
        let weight: Vec<f32> = knots.iter().map(|_| 0.25 + 1.6 * rng.unit().powi(3)).collect();
        let bell = |r: &mut Rng| r.unit() + r.unit() + r.unit() - 1.5;
        let mut points = Vec::with_capacity(count);
        let all: f32 = threads.iter().map(|t| t.2).sum();
        while points.len() < count {
            let kind = rng.unit();
            if kind < 0.68 {
                // Along a thread, which is bent and gets thinner in the middle.
                let mut pick = rng.unit() * all;
                let (a, b, far) = threads
                    .iter()
                    .copied()
                    .find(|t| {
                        pick -= t.2;
                        pick <= 0.0
                    })
                    .unwrap_or(threads[0]);
                let q = rng.unit();
                let end = (q - 0.5).abs() * 2.0;
                let bow = (q * std::f32::consts::PI).sin() * far * 0.16;
                let turn = (a * 7 + b * 3) as f32;
                let side = unit([turn.sin(), (turn * 1.7).cos(), (turn * 0.6).sin()]);
                let wave = (q * TAU * 1.5 + turn).sin() * far * 0.035;
                let wide = 0.006 + 0.016 * end * end;
                let p: V = std::array::from_fn(|i| knots[a][i] + (knots[b][i] - knots[a][i]) * q + side[i] * bow + side[(i + 1) % 3] * wave + bell(&mut rng) * wide);
                points.push((p, 0.16 + 0.42 * end * end, rng.unit()));
            } else if kind < 0.95 {
                let i = (rng.unit() * knots.len() as f32) as usize;
                if rng.unit() < weight[i] * 0.6 {
                    let far = 0.046 * weight[i].sqrt() * rng.unit().powi(2);
                    let d = unit([bell(&mut rng), bell(&mut rng), bell(&mut rng)]);
                    points.push((add(knots[i], d, far), 1.0 - 0.5 * (far / 0.05).min(1.0), rng.unit()));
                }
            } else {
                points.push((any(&mut rng), 0.0, rng.unit()));
            }
        }
        points.retain(|p| dot(p.0, p.0) < 1.0);
        Web { points }
    }
}

/// The colour of the web, from thin threads to dense knots.
pub fn web_tone(dense: f32) -> V {
    let stops = [0x3a4fd0, 0x7a5cf0, 0xd070e0, 0xffa070, 0xffe2b0];
    let k = dense.clamp(0.0, 0.999) * 4.0;
    mix(rgb(stops[k as usize]), rgb(stops[k as usize + 1]), k.fract())
}
