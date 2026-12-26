//! The Moon, the planets and the Sun. The surface of each planet is worked out once.

use std::f32::consts::TAU;

use super::globe::{add, cloud, dot, fill, hash, mix, point, rgb, side, step, unit, Globe, Turn, V};
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Moon,
    Mercury,
    Venus,
    Mars,
    Jupiter,
    Saturn,
    Uranus,
    Neptune,
}

impl Kind {
    pub const ALL: [Kind; 8] = [Kind::Moon, Kind::Mercury, Kind::Venus, Kind::Mars, Kind::Jupiter, Kind::Saturn, Kind::Uranus, Kind::Neptune];
}

/// A surface on the six sides of a cube: colour, and which way the ground faces (128 is 0).
pub struct World {
    kind: Kind,
    n: usize,
    skin: Vec<[u8; 6]>,
}

/// Craters: middle, radius and depth.
fn craters(count: usize, least: f32, most: f32, rng: &mut Rng) -> Vec<(V, f32, f32)> {
    (0..count)
        .map(|_| {
            let (z, a) = (rng.range(-1.0, 1.0), rng.range(0.0, TAU));
            let r = (1.0 - z * z).sqrt();
            ([a.cos() * r, z, a.sin() * r], least + (most - least) * rng.unit().powi(5), rng.range(0.6, 1.0))
        })
        .collect()
}
/// Height at a point between them, and how fresh and bright the ground is.
fn dents(d: V, list: &[(V, f32, f32)]) -> (f32, f32) {
    let (mut high, mut pale) = (0.0, 0.0);
    for (at, r, deep) in list {
        let q = dot(*at, d);
        if q < 1.0 - 2.2 * r * r {
            continue;
        }
        let l = (2.0 * (1.0 - q)).max(0.0).sqrt() / r;
        // A flat floor, a steep wall, and a rim that runs out.
        high += deep * r * if l < 1.0 { 0.30 * step(0.45, 1.0, l) - 0.22 } else { 0.08 * (1.0 - step(1.0, 1.9, l)) };
        if *deep > 0.93 {
            pale += (1.0 - step(0.6, 2.0, l)) * 0.5;
        }
    }
    (high, pale)
}

/// Bands of cloud around a gas planet, drawn along by the wind.
fn bands(d: V, stops: &[u32], wild: f32) -> V {
    let swirl = (cloud([d[0], d[1] * 3.0, d[2]], 3.0) - 0.5) * 0.10 + (cloud([d[0], d[1] * 4.0, d[2]], 9.0) - 0.5) * 0.05 + (cloud([d[0], d[1] * 3.0, d[2]], 24.0) - 0.5) * 0.022;
    let at = ((d[1] + swirl * wild) * 0.5 + 0.5).clamp(0.0, 0.999) * (stops.len() - 1) as f32;
    let i = at as usize;
    let c = mix(rgb(stops[i]), rgb(stops[i + 1]), step(0.25, 0.75, at.fract()));
    let fine = cloud([d[0] * 0.7, (d[1] + swirl * wild) * 16.0, d[2] * 0.7], 3.0);
    c.map(|v| v * (0.86 + 0.28 * fine))
}
/// How far a point is from a storm, 1 at its edge.
fn storm(d: V, at: V, wide: f32, tall: f32) -> f32 {
    let u = unit([at[2], 0.0, -at[0]]);
    if dot(d, at) < 0.0 {
        return 9.0;
    }
    (dot(d, u) / wide).hypot((d[1] - at[1]) / tall)
}

impl World {
    pub fn new(kind: Kind, n: usize) -> World {
        let mut rng = Rng::new(kind as u64 + 77);
        let holes = match kind {
            Kind::Moon => craters(230, 0.022, 0.30, &mut rng),
            Kind::Mercury => craters(170, 0.03, 0.28, &mut rng),
            Kind::Mars => craters(80, 0.02, 0.16, &mut rng),
            _ => vec![],
        };
        let look = |d: V| -> (f32, V) {
            let c = |k: f32| cloud(d, k);
            match kind {
                Kind::Moon | Kind::Mercury => {
                    let (high, pale) = dents(d, &holes);
                    let sea = step(0.50, 0.62, c(1.9) * 0.75 + c(5.0) * 0.25) * if kind == Kind::Moon { 1.0 } else { 0.25 };
                    let ground = mix(rgb(0xdad5cc), rgb(0xa9a49d), c(9.0) * 0.6 + c(27.0) * 0.4);
                    let c1 = mix(ground, rgb(0x6e7078), sea * 0.85);
                    let c1 = if kind == Kind::Moon { c1 } else { mix(c1, rgb(0xa8876a), 0.45) };
                    (high * (1.0 - sea * 0.45) + 0.006 * c(14.0) + 0.002 * c(40.0), mix(c1, rgb(0xeeeae0), pale.min(0.8)))
                }
                Kind::Mars => {
                    let (high, _) = dents(d, &holes);
                    let dark = step(0.5, 0.66, c(2.3) * 0.7 + c(6.0) * 0.3);
                    let mut color = mix(mix(rgb(0xd9763f), rgb(0xe9a060), c(5.0)), rgb(0x7a3d28), dark * 0.8);
                    // A long canyon and a few volcanoes.
                    let rift = ((d[1] + 0.1 + 0.05 * (d[0] * 7.0).sin() + (c(9.0) - 0.5) * 0.06).abs() / 0.035).max((d[0] - 0.1).abs() / 0.62 + if d[2] < 0.0 { 9.0 } else { 0.0 });
                    let gorge = 1.0 - step(0.45, 1.0, rift);
                    color = mix(color, rgb(0x4e2318), gorge * 0.8);
                    let mut up = 0.0;
                    for v in [[-0.72, 0.32, 0.62], [-0.55, 0.05, 0.83], [-0.45, 0.2, 0.87]] {
                        let l = add(d, unit(v), -1.0);
                        let l = dot(l, l).sqrt() / 0.13;
                        up += 0.05 * (1.0 - step(0.12, 1.0, l)) - 0.02 * (1.0 - step(0.05, 0.16, l));
                    }
                    let ice = step(0.86, 0.90, d[1].abs() + (c(8.0) - 0.5) * 0.08);
                    (high + up - 0.035 * gorge + 0.016 * c(8.0) + 0.006 * c(30.0), mix(color, rgb(0xf4f1ee), ice))
                }
                Kind::Venus => {
                    let bent = [d[0] + 0.5 * c(1.6), d[1] * 2.2 + 0.7 * cloud([d[2], d[0], d[1]], 1.9), d[2]];
                    let k = cloud(bent, 2.2) * 0.65 + cloud(bent, 6.0) * 0.35;
                    (0.0, mix(rgb(0xc98c3e), rgb(0xfbeabc), step(0.25, 0.75, k)))
                }
                Kind::Jupiter => {
                    let spot = unit([0.35, -0.36, 0.86]);
                    let l = storm(d, spot, 0.26, 0.125);
                    // The clouds flow around the storm.
                    let push = 0.10 * (1.0 - step(0.8, 2.2, l)) * (d[1] - spot[1]).signum() * step(0.4, 1.0, l);
                    let p = [d[0], d[1] - push, d[2]];
                    let stops = [
                        0x6d5a50, 0x8f7664, 0xb79a80, 0xdcc6a4, 0xc79a6c, 0xf1e3c8, 0xa4623c, 0xbb7a4c, 0xf6ecd6, 0xf9f1df, 0xe9cf9f, 0xa65e38, 0xc78a58, 0xefdfc2, 0xcaa67c,
                        0xd9c3a2, 0xa88a72, 0x7d685c,
                    ];
                    let mut color = bands(p, &stops, 1.0);
                    if l < 1.25 {
                        let ring = cloud([l * 9.0 + d[0] * 5.0, 1.0, d[1] * 7.0], 1.0);
                        color = mix(color, mix(rgb(0xb8412a), rgb(0xe08a5c), ring), 1.0 - step(0.75, 1.0, l));
                        color = mix(color, rgb(0xfff2dc), (1.0 - step(0.0, 0.16, (l - 1.08).abs())) * 0.7);
                    }
                    for (i, r) in [0.045, 0.036, 0.04, 0.03, 0.034].into_iter().enumerate() {
                        let a = i as f32 * 1.15 + 2.6;
                        let l = storm(d, unit([a.sin(), -0.62, a.cos()]), r * 1.5, r);
                        color = mix(color, rgb(0xfdf6e6), (1.0 - step(0.6, 1.1, l)) * 0.85);
                    }
                    (0.0, color)
                }
                Kind::Saturn => {
                    let stops = [0x9c8a66, 0xb7a075, 0xd5bd8a, 0xe6d3a3, 0xd9bd84, 0xf1e2b8, 0xe2c78f, 0xf7ebc8, 0xf3e0b0, 0xe0c58c, 0xeedcae, 0xd3b67c, 0xc2a975, 0xa08d68];
                    (0.0, bands(d, &stops, 0.35))
                }
                Kind::Uranus => (0.0, bands(d, &[0x9fd9df, 0xa9e3e6, 0xb8ecec, 0x9edde4, 0x8fd2de, 0xc6f1ef], 0.4)),
                Kind::Neptune => {
                    let mut color = bands(d, &[0x1f3f9e, 0x2b57c4, 0x3f78e6, 0x2f62d2, 0x4b8cf0, 0x2c58c8, 0x1d3c98], 0.9);
                    let streak = step(0.66, 0.82, cloud([d[0], d[1] * 9.0, d[2]], 3.4));
                    color = mix(color, rgb(0xe8f4ff), streak * 0.65);
                    let l = storm(d, unit([0.2, -0.3, 0.9]), 0.2, 0.1);
                    (0.0, mix(color, rgb(0x142a6e), (1.0 - step(0.5, 1.1, l)) * 0.8))
                }
            }
        };
        let mut skin = vec![[0u8; 6]; n * n * 6];
        let e = 1.6 / n as f32;
        fill(&mut skin, |i| {
            let k = |v: usize| (v as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let d = point(i / (n * n), k(i % n), k(i / n % n));
            let (high, color) = look(d);
            let mut normal = d;
            if high != 0.0 {
                let u = unit(if d[1].abs() > 0.9 { [0.0, d[2], -d[1]] } else { [d[2], 0.0, -d[0]] });
                let v = [d[1] * u[2] - d[2] * u[1], d[2] * u[0] - d[0] * u[2], d[0] * u[1] - d[1] * u[0]];
                let of = |a: V| (look(unit(add(d, a, e))).0 - high) / e;
                normal = unit(add(add(d, u, -of(u) * 1.5), v, -of(v) * 1.5));
            }
            let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let (c, m) = (color.map(b), normal.map(|v| (v * 127.0 + 128.0) as u8));
            [c[0], c[1], c[2], m[0], m[1], m[2]]
        });
        World { kind, n, skin }
    }
    fn at(&self, d: V) -> (V, V) {
        let (face, u, v) = side(d);
        let n = self.n;
        let k = |x: f32| (x * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
        let (x, y) = (k(u), k(v));
        let (i, j) = (x as i32 as usize, y as i32 as usize);
        let (f, g) = (x - i as f32, y - j as f32);
        let s = &self.skin[(face * n + j) * n + i..];
        let get = |c: usize| (s[0][c] as f32 * (1.0 - f) + s[1][c] as f32 * f) * (1.0 - g) + (s[n][c] as f32 * (1.0 - f) + s[n + 1][c] as f32 * f) * g;
        ([get(0) / 255.0, get(1) / 255.0, get(2) / 255.0], unit([get(3) - 128.0, get(4) - 128.0, get(5) - 128.0]))
    }
}

/// Where the rings of Saturn begin and end.
const RINGS: (f32, f32) = (1.24, 2.32);
/// Their brightness and how much they cover, at a distance from the middle.
fn rings(l: f32) -> (f32, f32) {
    if !(RINGS.0..RINGS.1).contains(&l) {
        return (0.0, 0.0);
    }
    let groove = |k: f32, n: u32| {
        let x = l * k;
        let (i, f) = (x as i32, x.fract());
        hash(i, 1, 1, n) * (1.0 - f) + hash(i + 1, 1, 1, n) * f
    };
    let fine = groove(26.0, 5) * 0.5 + groove(70.0, 6) * 0.5;
    // The dim inner ring, the bright one, a gap, and the outer one with a thin gap of its own.
    let thick = step(1.24, 1.50, l) * 0.35 + step(1.50, 1.56, l) * 0.6;
    let gap = 1.0 - 0.94 * step(1.94, 1.96, l) * (1.0 - step(2.02, 2.04, l));
    let thin = 1.0 - 0.8 * (1.0 - step(0.0, 0.012, (l - 2.21).abs()));
    let outer = 1.0 - 0.3 * step(2.0, 2.05, l);
    (0.62 + 0.5 * fine, (thick * gap * thin * outer * (0.72 + 0.4 * fine) * (1.0 - step(2.27, 2.32, l))).clamp(0.0, 1.0))
}

/// A planet on the picture.
pub struct Orb<'a> {
    pub world: &'a World,
    pub at: (f32, f32),
    pub r: f32,
    pub turn: Turn,
    pub light: V,
    pub bright: f32,
}

impl Orb<'_> {
    pub fn row(&self, line: &mut [V], y: f32) {
        let ringed = self.world.kind == Kind::Saturn;
        let reach = self.r * if ringed { RINGS.1 } else { 1.12 } + 1.0;
        let dy = y - self.at.1;
        if dy.abs() > reach || self.at.0 + reach < 0.0 {
            return;
        }
        let half = (reach * reach - dy * dy).max(0.0).sqrt();
        let (a, b) = ((self.at.0 - half).max(0.0) as usize, ((self.at.0 + half).ceil().max(0.0) as usize).min(line.len()));
        let axis = self.turn.out([0.0, 1.0, 0.0]);
        let light = self.light;
        let haze = match self.world.kind {
            Kind::Moon | Kind::Mercury => [0.0; 3],
            Kind::Mars => [0.55, 0.30, 0.18],
            Kind::Venus => [0.75, 0.60, 0.32],
            Kind::Uranus => [0.35, 0.72, 0.80],
            Kind::Neptune => [0.20, 0.42, 0.95],
            _ => [0.45, 0.36, 0.24],
        };
        // Planets without air have a hard edge between day and night.
        let wrap = if haze[0] > 0.0 { 0.14 } else { 0.02 };
        for (x, o) in line.iter_mut().enumerate().take(b).skip(a) {
            let (px, py) = ((x as f32 + 0.5 - self.at.0) / self.r, -dy / self.r);
            let l = px.hypot(py);
            let cover = ((1.0 - l) * self.r + 0.5).clamp(0.0, 1.0);
            let front = (1.0 - l * l).max(0.0).sqrt();
            let ring = if ringed {
                let z = -(axis[0] * px + axis[1] * py) / if axis[2].abs() < 0.02 { 0.02 } else { axis[2] };
                let p = [px, py, z];
                let far = dot(p, p).sqrt();
                let (v, a) = rings(far);
                // The planet throws its shadow over them.
                let along = dot(p, light);
                let off = add(p, light, -along);
                let shade = if along < 0.0 { step(0.97, 1.03, dot(off, off).sqrt()) } else { 1.0 };
                (z, [0.94 * v, 0.84 * v, 0.66 * v].map(|c| c * (0.04 + 0.96 * shade) * self.bright), a)
            } else {
                (0.0, [0.0; 3], 0.0)
            };
            let over = |o: &mut V, c: V, a: f32| *o = mix(*o, c, a);
            if ring.2 > 0.0 && (cover <= 0.0 || ring.0 < front) && (l > 1.0 || ring.0 < 0.0) {
                over(o, ring.1, ring.2);
            }
            if cover > 0.0 {
                let n = [px, py, front];
                let (color, bump) = self.world.at(self.turn.back(n));
                let bump = self.turn.out(bump);
                let wide = dot(n, light);
                let mut day = ((dot(bump, light) + wrap) / (1.0 + wrap)).max(0.0) * step(-wrap, 0.16, wide);
                if ringed {
                    // And the rings throw theirs over the planet.
                    let s = -dot(n, axis) / if dot(light, axis).abs() < 0.03 { 0.03 } else { dot(light, axis) };
                    if s > 0.0 {
                        let q = add(n, light, s);
                        day *= 1.0 - 0.75 * rings(dot(q, q).sqrt()).1;
                    }
                }
                let edge = (1.0 - front).powi(3);
                let c: V = std::array::from_fn(|i| (color[i] * (day * [1.16, 1.10, 1.0][i] + 0.012) + haze[i] * edge * 0.75 * step(-0.2, 0.5, wide)) * self.bright);
                over(o, c, cover);
            } else if haze[0] > 0.0 && l < 1.12 {
                let k = (1.0 - (l - 1.0) / 0.12).powi(3) * 0.30 * step(-0.5, 0.6, (px * light[0] + py * light[1]) / l) * self.bright;
                *o = add(*o, haze, k);
            }
            if ring.2 > 0.0 && l <= 1.0 && ring.0 >= 0.0 {
                over(o, ring.1, ring.2);
            }
        }
    }
}

/// The Sun on the picture. Its glow is not part of it.
pub struct Sun {
    pub at: (f32, f32),
    pub r: f32,
    pub time: f32,
    pub bright: f32,
}

impl Sun {
    pub fn row(&self, line: &mut [V], y: f32, g: &Globe) {
        let dy = y - self.at.1;
        let reach = self.r + 1.0;
        if dy.abs() > reach || self.at.0 + reach < 0.0 {
            return;
        }
        let half = (reach * reach - dy * dy).sqrt();
        let (a, b) = ((self.at.0 - half).max(0.0) as usize, ((self.at.0 + half).ceil().max(0.0) as usize).min(line.len()));
        for (x, o) in line.iter_mut().enumerate().take(b).skip(a) {
            let (px, py) = ((x as f32 + 0.5 - self.at.0) / self.r, -dy / self.r);
            let l = px.hypot(py);
            let cover = ((1.0 - l) * self.r + 0.5).clamp(0.0, 1.0);
            let front = (1.0 - l * l).max(0.0).sqrt();
            // It boils: bright grains between darker seams, and a few spots.
            let t = self.time;
            let p = [px + t * 0.012, py, front + t * 0.006];
            let bend = g.dust([p[0], p[1] + t * 0.02, p[2]], 0.8) - 0.5;
            let q = [p[0] + bend * 0.35, p[1] - bend * 0.3, p[2] + t * 0.01];
            let (large, small) = (g.dust(q, 1.3), g.dust(q, 3.7));
            let seam = 1.0 - ((large - 0.5).abs() * 6.0).min(1.0);
            let spot = 1.0 - step(0.17, 0.25, g.dust(p, 0.62));
            let k = (0.50 + 0.42 * front + 0.34 * (small - 0.5) + 0.20 * seam * seam - 0.55 * spot).clamp(0.0, 1.15);
            let hot = mix(mix(rgb(0xc8380a), rgb(0xff8a1e), step(0.15, 0.62, k)), rgb(0xffefb4), step(0.55, 1.1, k));
            *o = mix(*o, hot.map(|v| v * self.bright), cover);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::paint::Paint;

    #[test]
    fn rings_have_a_gap() {
        assert!(rings(1.8).1 > 0.5 && rings(1.99).1 < 0.1 && rings(2.1).1 > 0.3);
        assert_eq!((rings(1.0).1, rings(2.5).1), (0.0, 0.0));
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn planets() {
        let t = std::time::Instant::now();
        let all = Kind::ALL.map(|k| World::new(k, 192));
        println!("made in {} ms", t.elapsed().as_millis());
        let g = Globe::new(64, 64, 3);
        let mut out = vec![[0f32; 3]; 1440 * 760];
        let light = unit([0.72, 0.25, 0.60]);
        for (i, w) in all.iter().enumerate() {
            let ringed = w.kind == Kind::Saturn;
            let turn = Turn::about([0.0, 0.0, 1.0], 0.35).after(Turn::about([1.0, 0.0, 0.0], 0.38));
            let o = Orb { world: w, at: ((i % 4) as f32 * 360.0 + 180.0, (i / 4) as f32 * 380.0 + 190.0), r: if ringed { 78.0 } else { 160.0 }, turn, light, bright: 1.0 };
            out.chunks_mut(1440).enumerate().for_each(|(y, row)| o.row(row, y as f32 + 0.5));
        }
        let s = Sun { at: (180.0, 570.0), r: 60.0, time: 4.0, bright: 1.0 };
        out.chunks_mut(1440).enumerate().for_each(|(y, row)| s.row(row, y as f32 + 0.5, &g));
        let px: Vec<u32> = out.iter().map(|c| c.iter().fold(255, |a, v| a << 8 | (v.clamp(0.0, 1.0) * 255.0) as u32)).collect();
        let mut p = Paint::new(1440, 760, 1.0);
        p.picture([0.0, 0.0, 1440.0, 760.0], (1440, 760), &px, false);
        p.save("planets");
    }
}
