//! A cartoon Earth: chunky land with sandy cliffs and a green top, trees and little houses that
//! stick out, and a glossy sea made of tiles. Everything is worked out once as a relief on the six
//! sides of a cube, and then drawn as a real turning ball with light, shadow and depth.

use crate::canvas::Color;
use crate::rng::Rng;

pub type V = [f32; 3];

pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn add(a: V, b: V, k: f32) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
pub fn unit(a: V) -> V {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn mix(a: V, b: V, t: f32) -> V {
    add([a[0] * (1.0 - t), a[1] * (1.0 - t), a[2] * (1.0 - t)], b, t)
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    super::smooth((x - a) / (b - a))
}
fn rgb(v: u32) -> V {
    let c = Color::hex(v);
    [c.0, c.1, c.2]
}

/// A rotation, as three rows.
#[derive(Clone, Copy)]
pub struct Turn(pub [V; 3]);
impl Turn {
    /// Spun around its own axis, then tipped towards the viewer, then leaned sideways.
    pub fn new(spin: f32, tip: f32, lean: f32) -> Turn {
        let ((a, b), (c, d), (e, f)) = (spin.sin_cos(), tip.sin_cos(), lean.sin_cos());
        let row = |v: V| {
            // Spin around y, tip around x, lean around z.
            let v = [v[0] * b + v[2] * a, v[1], v[2] * b - v[0] * a];
            let v = [v[0], v[1] * d - v[2] * c, v[1] * c + v[2] * d];
            [v[0] * f - v[1] * e, v[0] * e + v[1] * f, v[2]]
        };
        let (x, y, z) = (row([1.0, 0.0, 0.0]), row([0.0, 1.0, 0.0]), row([0.0, 0.0, 1.0]));
        Turn([[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]])
    }
    /// From the globe to the screen.
    pub fn out(&self, v: V) -> V {
        self.0.map(|r| dot(r, v))
    }
    /// From the screen to the globe.
    pub fn back(&self, v: V) -> V {
        let m = &self.0;
        std::array::from_fn(|i| m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2])
    }
}

/// Coast lines in degrees east and north, simplified until they look carved.
const LAND: [&[(i16, i16)]; 7] = [
    &[
        (-168, 66),
        (-156, 71),
        (-125, 70),
        (-95, 73),
        (-80, 73),
        (-62, 60),
        (-56, 52),
        (-66, 44),
        (-75, 37),
        (-81, 31),
        (-80, 25),
        (-85, 30),
        (-97, 28),
        (-97, 20),
        (-88, 20),
        (-83, 10),
        (-78, 8),
        (-86, 11),
        (-105, 19),
        (-114, 30),
        (-124, 40),
        (-125, 49),
        (-136, 59),
        (-152, 59),
        (-166, 55),
    ],
    &[(-79, 9), (-72, 12), (-60, 9), (-50, 1), (-35, -6), (-39, -18), (-48, -27), (-57, -37), (-65, -44), (-68, -55), (-75, -50), (-73, -32), (-71, -18), (-81, -5)],
    &[(-17, 15), (-16, 27), (-6, 35), (10, 37), (20, 32), (33, 31), (43, 12), (51, 12), (40, -5), (40, -17), (33, -28), (20, -35), (14, -22), (9, -1), (8, 5), (-8, 5)],
    &[
        (-9, 37),
        (-9, 44),
        (-1, 47),
        (8, 54),
        (6, 61),
        (14, 67),
        (26, 71),
        (45, 68),
        (70, 73),
        (105, 77),
        (140, 73),
        (179, 69),
        (176, 63),
        (163, 58),
        (157, 51),
        (158, 61),
        (142, 59),
        (136, 54),
        (140, 47),
        (129, 41),
        (127, 35),
        (120, 39),
        (121, 29),
        (110, 20),
        (107, 10),
        (100, 13),
        (103, 2),
        (98, 9),
        (94, 17),
        (88, 22),
        (80, 14),
        (77, 8),
        (72, 20),
        (62, 25),
        (57, 26),
        (58, 18),
        (45, 13),
        (35, 29),
        (36, 36),
        (27, 37),
        (22, 37),
        (18, 42),
        (13, 45),
        (17, 39),
        (9, 44),
        (2, 42),
        (-2, 37),
    ],
    &[(114, -22), (122, -17), (131, -12), (137, -15), (142, -11), (146, -19), (153, -27), (150, -37), (140, -38), (131, -32), (116, -35)],
    &[(-44, 60), (-22, 70), (-20, 81), (-50, 82), (-68, 77), (-54, 68)],
    // Seas cut out of the land again: the Black Sea and Caspian as one, and Hudson Bay.
    &[(-93, 58), (-85, 65), (-78, 60), (-81, 53)],
];
/// Islands: middle and size.
const ISLES: [(i16, i16, i16); 9] = [(47, -19, 6), (139, 37, 5), (-3, 54, 5), (114, 0, 7), (173, -41, 6), (-18, 65, 4), (141, -5, 7), (-78, 21, 4), (102, -2, 5)];

/// Distance to the coast in degrees. Positive on land.
fn coast(lon: f32, lat: f32) -> f32 {
    let thin = lat.to_radians().cos().max(0.12);
    let wrap = |d: f32| (d + 540.0).rem_euclid(360.0) - 180.0;
    let mut best = -90f32;
    for (n, shape) in LAND.iter().enumerate() {
        let (mut near, mut odd) = (f32::MAX, false);
        // Measured from the point itself, so that nothing breaks at the date line.
        let at = |i: usize| {
            let p = shape[i % shape.len()];
            (p.0 as f32, p.1 as f32 - lat)
        };
        let first = wrap(at(0).0 - lon);
        let mut a = (first, at(0).1);
        for i in 1..=shape.len() {
            let q = at(i);
            let b = (a.0 + wrap(q.0 - at(i - 1).0), q.1);
            if (a.1 > 0.0) != (b.1 > 0.0) && 0.0 < (b.0 - a.0) * (0.0 - a.1) / (b.1 - a.1) + a.0 {
                odd = !odd;
            }
            let (ax, bx) = (a.0 * thin, b.0 * thin);
            let (dx, dy) = (bx - ax, b.1 - a.1);
            let u = (-(ax * dx + a.1 * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            near = near.min((ax + dx * u).hypot(a.1 + dy * u));
            a = b;
        }
        let d = if odd { near } else { -near };
        best = if n + 1 == LAND.len() { best.min(-d) } else { best.max(d + 1.0) };
    }
    for (x, y, r) in ISLES {
        best = best.max(r as f32 - (wrap(x as f32 - lon) * thin).hypot(y as f32 - lat));
    }
    // Land around the south pole.
    best.max(-66.0 - lat + 3.0 * (lon.to_radians() * 3.0).sin())
}

fn hash(x: i32, y: i32, z: i32, n: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ n.wrapping_mul(0x9e37_79b9);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    ((h ^ h >> 15) >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth noise from 0 to 1 at a point.
pub fn cloud(p: V, k: f32) -> f32 {
    let p = p.map(|v| v * k + 64.0);
    let (c, f) = (p.map(|v| v.floor()), p.map(|v| super::smooth(v - v.floor())));
    let at = |i: i32, j: i32, l: i32| hash(c[0] as i32 + i, c[1] as i32 + j, c[2] as i32 + l, 7);
    let line = |j, l| at(0, j, l) * (1.0 - f[0]) + at(1, j, l) * f[0];
    let side = |l| line(0, l) * (1.0 - f[1]) + line(1, l) * f[1];
    side(0) * (1.0 - f[2]) + side(1) * f[2]
}

/// The nearest of many scattered points: which one, how far, and how far from its border.
fn cell(p: V, k: f32) -> (f32, V, f32) {
    let p = p.map(|v| v * k + 64.0);
    let c = p.map(|v| v.floor() as i32);
    let (mut a, mut b, mut who, mut off) = (9f32, 9f32, 0.0, [0.0; 3]);
    for i in 0..27 {
        let q = [c[0] + i % 3 - 1, c[1] + i / 3 % 3 - 1, c[2] + i / 9 - 1];
        let d: V = std::array::from_fn(|n| q[n] as f32 + hash(q[0], q[1], q[2], n as u32) - p[n]);
        let l = dot(d, d).sqrt();
        if l < a {
            (b, a, who, off) = (a, l, hash(q[0], q[1], q[2], 9), d);
        } else if l < b {
            b = l;
        }
    }
    (who, off, b - a)
}

#[derive(Clone, Copy, Default)]
struct Spot {
    high: f32,
    color: V,
    normal: V,
    /// How much light reaches a corner, how much it shines, and how near a crack in the crust is.
    open: f32,
    gloss: f32,
    crack: f32,
}

pub struct Globe {
    n: usize,
    map: Vec<Spot>,
}

/// The highest anything sticks out.
const TALL: f32 = 0.15;

impl Globe {
    /// n is the number of points along one side of the cube.
    pub fn new(n: usize, seed: u64) -> Globe {
        let mut rng = Rng::new(seed);
        let mut any = || {
            let (z, a) = (rng.range(-0.93, 0.98), rng.range(0.0, std::f32::consts::TAU));
            let r = (1.0 - z * z).sqrt();
            ([a.cos() * r, z, a.sin() * r], rng.unit(), rng.unit())
        };
        // Trees and houses stand on the green parts.
        let (mut trees, mut homes) = (vec![], vec![]);
        for _ in 0..4000 {
            let (d, a, b) = any();
            let (lon, lat) = place(d);
            if !(-60.0..76.0).contains(&lat) || green(d, lon, lat, coast(lon, lat)) < 1.5 {
                continue;
            }
            let clear = |list: &[(V, f32, f32)], far: f32| list.iter().all(|t| dot(t.0, d) < far.cos());
            if homes.len() < 11 && clear(&homes, 0.42) && clear(&trees, 0.12) {
                homes.push((d, a, b));
            } else if trees.len() < 95 && clear(&trees, 0.1) && clear(&homes, 0.13) {
                trees.push((d, a, b));
            }
        }
        let mut map = vec![Spot::default(); n * n * 6];
        std::thread::scope(|s| {
            for (face, part) in map.chunks_mut(n * n).enumerate() {
                let (trees, homes) = (&trees, &homes);
                s.spawn(move || {
                    for (i, o) in part.iter_mut().enumerate() {
                        *o = carve(point(face, i % n, i / n, n), trees, homes);
                    }
                });
            }
        });
        let mut g = Globe { n, map };
        let e = 1.6 / n as f32;
        let mut more = vec![([0.0; 3], 0.0); n * n * 6];
        std::thread::scope(|s| {
            for (face, part) in more.chunks_mut(n * n).enumerate() {
                let g = &g;
                s.spawn(move || {
                    for (i, o) in part.iter_mut().enumerate() {
                        let d = point(face, i % n, i / n, n);
                        let u = unit(cross(if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, d));
                        let v = cross(d, u);
                        let h = |x: f32, y: f32| g.at(add(add(d, u, x), v, y)).high;
                        let (gx, gy) = ((h(e, 0.0) - h(-e, 0.0)) / (2.0 * e), (h(0.0, e) - h(0.0, -e)) / (2.0 * e));
                        // Corners next to something high get less light.
                        let me = g.map[face * n * n + i].high;
                        let mut shut = 0.0;
                        for k in 0..12 {
                            let (s, c) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                            let r = if k % 2 == 0 { 0.022 } else { 0.05 };
                            shut += ((h(c * r, s * r) - me) / r).clamp(0.0, 1.0);
                        }
                        *o = (unit(add(add(d, u, -gx.clamp(-2.4, 2.4)), v, -gy.clamp(-2.4, 2.4))), 1.0 - 0.75 * (shut / 7.0).min(1.0));
                    }
                });
            }
        });
        for (s, m) in g.map.iter_mut().zip(more) {
            (s.normal, s.open) = m;
        }
        g
    }

    fn at(&self, d: V) -> &Spot {
        let a = d.map(f32::abs);
        let (face, u, v, w) = if a[0] >= a[1] && a[0] >= a[2] {
            (if d[0] > 0.0 { 0 } else { 1 }, d[1], d[2], a[0])
        } else if a[1] >= a[2] {
            (if d[1] > 0.0 { 2 } else { 3 }, d[0], d[2], a[1])
        } else {
            (if d[2] > 0.0 { 4 } else { 5 }, d[0], d[1], a[2])
        };
        let n = self.n as f32;
        let k = |x: f32| (((x / w) * 0.5 + 0.5) * n).clamp(0.0, n - 1.0) as usize;
        &self.map[(face * self.n + k(v)) * self.n + k(u)]
    }
}

fn point(face: usize, x: usize, y: usize, n: usize) -> V {
    let k = |i: usize| (i as f32 + 0.5) / n as f32 * 2.0 - 1.0;
    let (u, v, s) = (k(x), k(y), if face.is_multiple_of(2) { 1.0 } else { -1.0 });
    unit(match face / 2 {
        0 => [s, u, v],
        1 => [u, s, v],
        _ => [u, v, s],
    })
}
fn place(d: V) -> (f32, f32) {
    (d[0].atan2(d[2]).to_degrees(), d[1].clamp(-1.0, 1.0).asin().to_degrees())
}

/// How far inside the green a point is, in degrees. The south sides stay bare, as if carved.
fn green(d: V, lon: f32, lat: f32, land: f32) -> f32 {
    let rag = (cloud(d, 26.0) - 0.5) * 3.4 + (cloud(d, 60.0) - 0.5) * 1.6;
    let bare = 3.0 + 9.0 * cloud(d, 3.1);
    let south = coast(lon, lat - bare);
    // The great deserts.
    let dry = |x: f32, y: f32, rx: f32, ry: f32| (((lon - x) / rx).hypot((lat - y) / ry) - 1.0) * rx.min(ry);
    (land - 2.3).min(south + 0.6).min(dry(14.0, 22.0, 25.0, 8.0)).min(dry(46.0, 23.0, 9.0, 8.0)).min(dry(128.0, -25.0, 9.0, 6.0)) + rag
}

fn carve(d: V, trees: &[(V, f32, f32)], homes: &[(V, f32, f32)]) -> Spot {
    let (lon, lat) = place(d);
    let wobble = (cloud(d, 15.0) - 0.5) * 3.0;
    let land = coast(lon, lat) + wobble;
    let mut o = Spot { crack: cell(d, 3.4).2.min(cell(d, 7.0).2 * 1.5), ..Spot::default() };
    let snow = step(66.0, 71.0, lat.abs() + wobble);
    if land < 0.0 {
        // The sea is made of glossy tiles with a groove between them.
        let near = |v: f32, by: f32| ((v / by + 0.5).rem_euclid(1.0) - 0.5).abs() * by;
        let thin = lat.to_radians().cos();
        let warp = (cloud(d, 5.0) - 0.5) * 5.0;
        let g = near(lat + warp, 20.0).min(if lat.abs() < 72.0 { near(lon + warp * 0.6, 24.0) * thin } else { 9.0 });
        let groove = 1.0 - step(0.25, 1.1, g);
        let tile = hash(((lon + warp * 0.6) / 24.0).round() as i32, ((lat + warp) / 20.0).round() as i32, 3, 1);
        o.high = -0.007 * groove + 0.004 * cell(d, 6.0).0;
        o.color = mix(mix(rgb(0x2f97e0), rgb(0x2684d2), tile), rgb(0x174f96), groove * 0.75);
        o.gloss = 1.0;
        // Shallow water around the land, with a hard edge like a sticker.
        let foam = land + 2.6 + (cloud(d, 11.0) - 0.42) * 6.0;
        if foam > 0.0 {
            o.high = 0.006;
            o.color = mix(rgb(0x6cc0f2), rgb(0xb4e2fa), step(1.6, 2.4, foam) * 0.7);
        }
        return o;
    }
    // Sand, cut into flat faces.
    let (who, off, _) = cell(d, 5.2);
    let (who2, off2, _) = cell(d, 11.0);
    let tilt = |w: f32, o: V| dot(o, unit([w - 0.5, hash((w * 999.0) as i32, 1, 1, 2) - 0.5, hash((w * 999.0) as i32, 2, 2, 3) - 0.5]));
    let face = tilt(who, off) * 0.030 + tilt(who2, off2) * 0.007;
    o.high = step(-0.3, 2.0, land) * 0.052 + face * step(0.0, 3.0, land);
    o.color = mix(rgb(0xe3b064), rgb(0xf2cd88), who);
    o.gloss = 0.12;
    let top = green(d, lon, lat, land);
    if top > 0.0 {
        let leaf = cell(d, 17.0);
        let round = step(0.0, 1.5, top);
        o.high = o.high * (1.0 - 0.6 * round) + 0.6 * 0.055 * round + 0.020 * round + 0.006 * leaf.0 * round;
        o.color = mix(mix(rgb(0x7cbf2d), rgb(0x9bd03a), leaf.0), rgb(0xc4d93f), step(0.55, 0.8, cloud(d, 4.6)) * 0.65);
        o.color = mix(rgb(0x4f9a22), o.color, 0.35 + 0.65 * round);
    }
    if snow > 0.0 {
        o.color = mix(o.color, rgb(0xf4f8ff), snow);
        o.high += 0.012 * snow;
        o.gloss = 0.3;
    }
    for (t, a, b) in trees {
        if dot(*t, d) < 0.99 {
            continue;
        }
        let u = unit(cross([0.0, 1.0, 0.0], *t));
        let v = cross(*t, u);
        let (x, y) = (dot(d, u), dot(d, v));
        // Three round tops grown together.
        for i in 0..3 {
            let (s, c) = (a * 6.3 + i as f32 * 2.1).sin_cos();
            let r = (0.036 + 0.02 * b) * [1.0, 0.8, 0.68][i];
            let q = r * r - (x - c * 0.024).powi(2) - (y - s * 0.024).powi(2);
            if q > 0.0 {
                let h = 0.058 + q.sqrt() * 1.35;
                if h > o.high {
                    o.high = h;
                    o.color = mix(rgb(0x2f8f22), rgb(0x5cc434), (q.sqrt() / r).powi(2));
                    o.gloss = 0.22;
                }
            }
        }
    }
    for (t, a, b) in homes {
        if dot(*t, d) < 0.99 {
            continue;
        }
        let u0 = unit(cross([0.0, 1.0, 0.0], *t));
        let v0 = cross(*t, u0);
        let (s, c) = ((a - 0.5) * 1.2).sin_cos();
        let (x0, y0) = (dot(d, u0), dot(d, v0));
        let (x, y) = (x0 * c + y0 * s, y0 * c - x0 * s);
        let k = 0.85 + 0.4 * b;
        // A long house, a lower one in front, and a flat roof that hangs over a little.
        for (cx, cy, hx, hy, h) in [(0.0, 0.012, 0.05, 0.022, 0.125), (0.018, -0.022, 0.026, 0.02, 0.1), (-0.034, -0.014, 0.018, 0.016, 0.092)] {
            let (px, py) = ((x / k - cx).abs(), (y / k - cy).abs());
            if px < hx && py < hy && h > o.high {
                o.high = h;
                o.color = mix(rgb(0xe9c07a), rgb(0xf8dfa8), 1.0 - (px / hx).max(py / hy).powi(6));
                o.gloss = 0.15;
            }
        }
    }
    o
}

/// One globe to draw.
#[derive(Clone, Copy)]
pub struct Ball {
    /// Middle and radius in pixels of the stage. z decides what is in front.
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub r: f32,
    pub turn: Turn,
    /// Pulled longer along a direction on the screen: angle and factor.
    pub pull: (f32, f32),
    /// Where it was hit, as a direction on the screen, and how hard, from 0 to 1.
    pub hit: (V, f32),
    /// How molten it is, from 0 to 1, and how far its land has risen.
    pub melt: f32,
    pub rise: f32,
    pub bright: f32,
}

/// Some rows of a stage: the first one, their colours and their depth.
type Band<'a> = (usize, &'a mut [[f32; 4]], &'a mut [f32]);

/// A picture with depth, where the parts of a scene can hide and cut each other.
pub struct Stage {
    pub w: usize,
    pub h: usize,
    /// Premultiplied colour and alpha.
    pub px: Vec<[f32; 4]>,
    pub deep: Vec<f32>,
    pub light: V,
    out: Vec<u32>,
}

/// The colour of molten rock, from dark crust to white heat.
pub fn lava(k: f32) -> V {
    let stops = [(0.0, 0x2a0a0c), (0.3, 0x8c1a10), (0.55, 0xf05a14), (0.8, 0xffb52e), (1.0, 0xfff2b8)];
    let n = stops.windows(2).position(|w| k <= w[1].0).unwrap_or(3);
    mix(rgb(stops[n].1), rgb(stops[n + 1].1), ((k - stops[n].0) / (stops[n + 1].0 - stops[n].0)).clamp(0.0, 1.0))
}

impl Stage {
    pub fn new() -> Stage {
        Stage { w: 0, h: 0, px: vec![], deep: vec![], light: unit([-0.5, 0.62, 0.62]), out: vec![] }
    }
    pub fn clear(&mut self, w: usize, h: usize) {
        (self.w, self.h) = (w, h);
        self.px.clear();
        self.px.resize(w * h, [0.0; 4]);
        self.deep.clear();
        self.deep.resize(w * h, f32::MIN);
    }

    /// Runs a drawing over the rows from y0 to y1, on a few threads when there is much to do.
    fn rows(&mut self, y0: f32, y1: f32, many: bool, f: impl Fn(usize, &mut [[f32; 4]], &mut [f32]) + Sync) {
        let (a, b) = (y0.max(0.0) as usize, (y1.max(0.0).ceil() as usize).min(self.h));
        if a >= b {
            return;
        }
        let w = self.w;
        let parts = if many { 4 } else { 1 };
        let (px, deep) = (&mut self.px[a * w..b * w], &mut self.deep[a * w..b * w]);
        // Every thread takes every fourth band, as the middle of a ball is the most work.
        let band = ((b - a) / 16).max(1);
        let mut jobs: Vec<Vec<Band>> = (0..parts).map(|_| vec![]).collect();
        for (i, (p, d)) in px.chunks_mut(band * w).zip(deep.chunks_mut(band * w)).enumerate() {
            jobs[i % parts].push((a + i * band, p, d));
        }
        let run = |job: Vec<Band>| {
            for (y, p, d) in job {
                for (i, (p, d)) in p.chunks_mut(w).zip(d.chunks_mut(w)).enumerate() {
                    f(y + i, p, d);
                }
            }
        };
        if parts == 1 {
            jobs.into_iter().for_each(run);
        } else {
            std::thread::scope(|s| {
                for job in jobs {
                    s.spawn(|| run(job));
                }
            });
        }
    }

    pub fn globe(&mut self, g: &Globe, b: &Ball) {
        let light = self.light;
        let top = 1.0 + TALL * b.rise.max(0.2);
        let long = b.pull.1.max(1.0);
        let (ps, pc) = b.pull.0.sin_cos();
        let reach = b.r * top * long;
        let (x0, x1) = ((b.x - reach).max(0.0) as usize, ((b.x + reach).max(0.0).ceil() as usize).min(self.w));
        let home = b.turn.back(light);
        let thin = b.pull.1.max(0.2).powf(-0.5);
        self.rows(b.y - reach, b.y + reach, b.r > 40.0, |row, px, deep| {
            for x in x0..x1 {
                // Into the space of a round ball. y points up there.
                let (sx, sy) = ((x as f32 + 0.5 - b.x) / b.r, (b.y - row as f32 - 0.5) / b.r);
                let (along, side) = ((sx * pc + sy * ps) / b.pull.1, (sy * pc - sx * ps) / thin);
                let (px_, py_) = (along * pc - side * ps, along * ps + side * pc);
                let rr = px_ * px_ + py_ * py_;
                if rr >= top * top {
                    continue;
                }
                let mut z = (top * top - rr).sqrt();
                let floor = if rr < 0.96 { (0.96f32 - rr).sqrt() } else { -(top * top - rr).sqrt() };
                let mut hit = None;
                let mut miss = 9f32;
                for _ in 0..70 {
                    let p = [px_, py_, z];
                    let l = dot(p, p).sqrt();
                    let s = g.at(b.turn.back(p));
                    let gap = l - 1.0 - s.high * b.rise;
                    if gap <= 0.0008 {
                        hit = Some((p, s));
                        break;
                    }
                    miss = miss.min(gap);
                    z -= (gap * 0.55).max(0.0035);
                    if z < floor {
                        if rr < 0.96 {
                            hit = Some((p, s));
                        }
                        break;
                    }
                }
                let soft = (1.0 - miss * b.r).clamp(0.0, 1.0);
                let (p, s, cover) = match hit {
                    Some((p, s)) => (p, s, 1.0),
                    // Smooths the outline.
                    None if soft > 0.0 && rr < top * top => (unit([px_, py_, 0.0]), g.at(b.turn.back([px_, py_, 0.0])), soft),
                    None => continue,
                };
                let far = b.z + p[2] * b.r;
                if far < deep[x] {
                    continue;
                }
                let d = unit(p);
                let bump = b.rise * (1.0 - b.melt * 0.7);
                let n = unit(mix(d, b.turn.out(s.normal), bump.clamp(0.0, 1.0)));
                let face = dot(n, light);
                // A short walk towards the light finds the shadows of trees, houses and cliffs.
                let mut sun = 1.0f32;
                if cover == 1.0 && face > 0.0 && b.rise > 0.3 {
                    let q0 = b.turn.back(p);
                    for i in 1..=7 {
                        let q = add(q0, home, i as f32 * 0.02);
                        let over = dot(q, q).sqrt() - 1.0;
                        if over > TALL {
                            break;
                        }
                        sun = sun.min(1.0 - ((g.at(q).high - over) * 60.0).clamp(0.0, 0.62));
                    }
                }
                let day = step(-0.22, 0.95, face) * sun;
                let sky = 0.5 + 0.5 * n[1];
                let mut c: V = std::array::from_fn(|i| s.color[i] * (day * [1.12, 1.06, 0.94][i] + (0.16 + 0.16 * sky) * s.open * [0.62, 0.78, 1.12][i]) * (0.45 + 0.55 * s.open));
                let half = unit([light[0], light[1], light[2] + 1.0]);
                let shine = dot(n, half).max(0.0);
                let gleam = s.gloss * sun * (0.55 * shine.powi(46) + 0.16 * shine.powi(9)) * step(0.0, 0.3, face);
                // A thin light around the edge separates it from the dark.
                let rim = (1.0 - d[2].max(0.0)).powi(3) * (0.12 + 0.3 * step(-0.5, 0.6, face));
                c = std::array::from_fn(|i| c[i] + gleam * [0.92, 0.98, 1.0][i] + rim * [0.3, 0.6, 1.0][i]);
                // Cracks run out from where it was hit, and heat eats the rest.
                let q = b.turn.back(d);
                let near = 1.0 - (1.0 - dot(d, b.hit.0)) * 0.5;
                let hurt = (b.hit.1 * 1.5 - (1.0 - near) * 1.7).clamp(0.0, 1.0);
                if hurt > 0.0 || b.melt > 0.0 {
                    let wide = 0.02 + 0.24 * hurt * hurt;
                    let glow = (1.0 - s.crack / wide).clamp(0.0, 1.0) * hurt.min(1.0);
                    let boil = cloud(q, 6.0) * 0.6 + cloud(q, 15.0) * 0.4;
                    let hot = step(1.0 - b.melt * 1.25, 1.18 - b.melt * 1.25, boil * 0.75 + 0.25 * (1.0 - (s.high * 12.0).clamp(0.0, 1.0)));
                    let k = glow.max(hot * b.melt.min(0.5) * 2.0);
                    // Dark plates of cooling crust drift on it, with white heat between them.
                    let seam = (1.0 - s.crack * 2.6).clamp(0.0, 1.0).powi(2);
                    let deep = (boil * 1.7 - 0.55).clamp(0.0, 1.0);
                    let heat = lava((0.16 + 0.42 * deep + 0.62 * seam * (0.5 + 0.7 * boil)).max(glow * (0.45 + 0.5 * boil)).min(1.0));
                    let burnt = mix(c, [c[0] * 0.45, c[1] * 0.3, c[2] * 0.26], hurt * 0.75);
                    c = mix(burnt, heat.map(|v| v * (0.72 + 0.4 * day)), k);
                }
                let a = cover;
                let o = px[x];
                px[x] = [0, 1, 2, 3].map(|i| if i == 3 { a + o[3] * (1.0 - a) } else { (c[i] * b.bright).clamp(0.0, 1.0) * a + o[i] * (1.0 - a) });
                if cover == 1.0 {
                    deep[x] = far;
                }
            }
        });
    }

    /// A round, shaded ball: a puff of cloud, a drop of water, or a blob of lava that glows by itself.
    pub fn drop(&mut self, (x, y, z): (f32, f32, f32), r: f32, color: V, glow: f32, bright: f32) {
        let light = self.light;
        let (x0, x1) = ((x - r - 1.0).max(0.0) as usize, ((x + r + 2.0).max(0.0) as usize).min(self.w));
        self.rows(y - r - 1.0, y + r + 1.0, false, |row, px, deep| {
            for i in x0..x1 {
                let (dx, dy) = ((i as f32 + 0.5 - x) / r, (y - row as f32 - 0.5) / r);
                let l = dx.hypot(dy);
                let a = ((1.0 - l) * r + 0.5).clamp(0.0, 1.0);
                let dz = (1.0 - l * l).max(0.0).sqrt();
                if a <= 0.0 || z + dz * r < deep[i] {
                    continue;
                }
                let n = [dx, dy, dz];
                let day = step(-0.35, 1.0, dot(n, light));
                let shine = dot(n, unit([light[0], light[1], light[2] + 1.0])).max(0.0).powi(30) * 0.5;
                let c: V = std::array::from_fn(|k| (color[k] * ((0.34 + 0.72 * day) * (1.0 - glow) + glow * (0.75 + 0.35 * dz)) + shine * (1.0 - glow * 0.6)) * bright);
                let o = px[i];
                px[i] = [0, 1, 2, 3].map(|k| if k == 3 { a + o[3] * (1.0 - a) } else { c[k].clamp(0.0, 1.0) * a + o[k] * (1.0 - a) });
                if a > 0.6 {
                    deep[i] = z + dz * r;
                }
            }
        });
    }

    /// A flat triangle with depth. Points are x, y and z on the stage.
    pub fn facet(&mut self, p: [V; 3], c: V) {
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 0.01 {
            return;
        }
        let of = |i: usize| (p[0][i].min(p[1][i]).min(p[2][i]), p[0][i].max(p[1][i]).max(p[2][i]));
        let ((ax, bx), (ay, by)) = (of(0), of(1));
        let (x0, x1) = (ax.max(0.0) as usize, ((bx + 1.0).max(0.0) as usize).min(self.w));
        self.rows(ay, by + 1.0, false, |row, px, deep| {
            for x in x0..x1 {
                let q = (x as f32 + 0.5, row as f32 + 0.5);
                let e = |a: V, b: V| ((b[0] - a[0]) * (q.1 - a[1]) - (q.0 - a[0]) * (b[1] - a[1])) / area;
                let (u, v, w) = (e(p[1], p[2]), e(p[2], p[0]), e(p[0], p[1]));
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let z = u * p[0][2] + v * p[1][2] + w * p[2][2];
                if z >= deep[x] {
                    deep[x] = z;
                    px[x] = [c[0], c[1], c[2], 1.0];
                }
            }
        });
    }

    /// A broken-off piece of the crust: green on top, sand at the sides, glowing rock underneath.
    pub fn shard(&mut self, at: V, size: f32, turn: &Turn, pick: u32, heat: f32, bright: f32) {
        let n = 5 + (pick % 3) as usize;
        let ring = |r: f32, y: f32, k: i32| -> Vec<V> {
            (0..n)
                .map(|i| {
                    let a = (i as f32 + 0.5 * hash(pick as i32, i as i32, k, 1)) / n as f32 * std::f32::consts::TAU;
                    let r = r * (0.7 + 0.5 * hash(pick as i32, i as i32, k, 2));
                    [a.cos() * r, y + 0.12 * hash(pick as i32, i as i32, k, 3), a.sin() * r]
                })
                .collect()
        };
        let (top, low, tip) = (ring(1.0, 0.34, 0), ring(0.86, 0.02, 0), [0.1, -0.75, 0.05]);
        let light = self.light;
        let mut tri = |a: V, b: V, c: V, color: V, glow: f32| {
            let [a, b, c] = [a, b, c].map(|v| turn.out(v));
            let mut normal = unit(cross(add(b, a, -1.0), add(c, a, -1.0)));
            let mid = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
            if dot(normal, mid) < 0.0 {
                normal = normal.map(|v| -v);
            }
            if normal[2] < 0.0 {
                return;
            }
            let day = 0.3 + 0.85 * step(-0.3, 1.0, dot(normal, light));
            let color = color.map(|v| (v * (day * (1.0 - glow) + glow) * bright).clamp(0.0, 1.0));
            self.facet([a, b, c].map(|p| [at[0] + p[0] * size, at[1] - p[1] * size, at[2] + p[2] * size]), color);
        };
        let (grass, sand) = (mix(rgb(0x86c832), rgb(0x3a1408), heat * 0.8), mix(rgb(0xdca85e), rgb(0x5a2210), heat * 0.8));
        let sea = pick.is_multiple_of(4);
        for i in 0..n {
            let j = (i + 1) % n;
            tri([0.0, 0.46, 0.0], top[i], top[j], if sea { mix(rgb(0x2f97e0), grass, heat) } else { grass }, 0.0);
            for t in [[top[i], top[j], low[j]], [top[i], low[j], low[i]]] {
                tri(t[0], t[1], t[2], if sea { mix(rgb(0x1c5fae), sand, heat) } else { sand }, 0.0);
            }
            tri(low[i], low[j], tip, lava(0.62 + 0.3 * hash(pick as i32, i as i32, 5, 4)), 0.9);
        }
    }

    /// The picture, ready for the canvas.
    pub fn pixels(&mut self) -> &[u32] {
        self.out.clear();
        self.out
            .extend(self.px.iter().map(|p| if p[3] <= 0.0 { 0 } else { [(3, 24), (0, 16), (1, 8), (2, 0)].iter().fold(0, |o, (i, s)| o | ((p[*i] * 255.0 + 0.5) as u32) << s) }));
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::paint::Paint;

    #[test]
    fn continents_are_where_they_belong() {
        for (lon, lat, land) in [
            (-100.0, 45.0, true),
            (-55.0, -10.0, true),
            (20.0, 0.0, true),
            (100.0, 55.0, true),
            (134.0, -25.0, true),
            (-40.0, 30.0, false),
            (-150.0, 0.0, false),
            (80.0, -20.0, false),
            (168.0, 66.0, true),
            (-85.0, 60.0, false),
            (0.0, -85.0, true),
        ] {
            assert_eq!(coast(lon, lat) > 0.0, land, "{lon} {lat}");
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        let t = std::time::Instant::now();
        let g = Globe::new(320, 3);
        println!("made in {:?} ms", t.elapsed().as_millis());
        let mut s = Stage::new();
        s.clear(1600, 800);
        let ball =
            Ball { x: 400.0, y: 400.0, z: 0.0, r: 320.0, turn: Turn::new(-0.35, 0.42, 0.18), pull: (0.0, 1.0), hit: ([0.0, 0.0, 1.0], 0.0), melt: 0.0, rise: 1.0, bright: 1.0 };
        let t = std::time::Instant::now();
        s.globe(&g, &ball);
        println!("one globe of 640 pixels in {:?} ms", t.elapsed().as_millis());
        s.globe(&g, &Ball { x: 1200.0, turn: Turn::new(1.5, 0.35, -0.2), ..ball });
        let mut p = Paint::new(1600, 800, 1.0);
        p.picture([0.0, 0.0, 1600.0, 800.0], (1600, 800), s.pixels(), false);
        p.save("globe");

        // The moment of the collision, over the light that the scene puts behind it.
        let mut rng = Rng::new(12);
        s.clear(1600, 900);
        let (a, b) = ((640.0, 470.0), (985.0, 400.0));
        let to = f32::atan2(b.1 - a.1, b.0 - a.0);
        let dir = [to.cos(), -to.sin(), 0.25];
        s.globe(&g, &Ball { x: a.0, y: a.1, z: 0.0, r: 215.0, turn: Turn::new(-0.3, 0.42, 0.18), pull: (-to, 0.93), hit: (unit(dir), 0.8), ..ball });
        s.globe(&g, &Ball { x: b.0, y: b.1, z: 6.0, r: 205.0, turn: Turn::new(1.6, 0.35, -0.2), pull: (-to, 0.93), hit: (unit([-dir[0], -dir[1], 0.25]), 0.8), ..ball });
        let mid = (812.0, 436.0);
        for i in 0..150 {
            let (k, side) = (rng.unit(), if i % 2 == 0 { 1.0 } else { -1.0 });
            let ang = to + std::f32::consts::FRAC_PI_2 * side + rng.range(-0.55, 0.55);
            let far = 60.0 + 390.0 * k * k.sqrt();
            let at = [mid.0 + ang.cos() * far, mid.1 + ang.sin() * far, rng.range(-80.0, 220.0)];
            match i % 5 {
                0 | 1 => s.shard(
                    at,
                    rng.range(9.0, 34.0) * (1.1 - 0.4 * k),
                    &Turn::new(rng.range(0.0, 6.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)),
                    rng.next(),
                    0.5 * (1.0 - k),
                    1.0,
                ),
                2 => s.drop((at[0], at[1], at[2]), rng.range(3.0, 12.0), rgb(0x3aa3ea), 0.0, 1.0),
                _ => s.drop((at[0], at[1], at[2]), rng.range(2.0, 11.0) * (1.2 - 0.6 * k), lava(rng.range(0.55, 0.95)), 1.0, 1.0),
            }
        }
        let mut p = Paint::new(1600, 900, 1.0);
        let mut l = crate::savers::scene::Light::default();
        l.clear(&p, crate::savers::Place::Full);
        l.glow(812.0, 436.0, 760.0, 620.0, Color::hex(0xff7a2a), 0.55);
        l.glow(812.0, 436.0, 300.0, 420.0, Color::hex(0xffe0a0), 0.8);
        l.show(&mut p, &mut rng);
        for _ in 0..160 {
            let r = rng.range(0.6, 1.6);
            p.round(rng.range(0.0, 1600.0), rng.range(0.0, 900.0), r, r, r / 2.0, Color::hex(0xcfe0ff), rng.range(0.2, 0.8));
        }
        p.picture([0.0, 0.0, 1600.0, 900.0], (1600, 900), s.pixels(), false);
        p.save("collision");
    }
}
