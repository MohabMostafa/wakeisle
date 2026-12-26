//! A cartoon Earth: carved land with sandy cliffs, green tops, trees and mountains, a glossy sea,
//! drifting clouds, a thin shell of air, and towns that light up at night. It is worked out once as a
//! relief on the six sides of a cube, and then drawn as a solid ball with light and shadow. The ball
//! can also be broken: every piece keeps its part of the surface and shows the rock and the heat
//! inside.

use std::f32::consts::TAU;

use super::smooth;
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
pub fn mix(a: V, b: V, t: f32) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}
fn rgb(v: u32) -> V {
    let c = Color::hex(v);
    [c.0, c.1, c.2]
}

/// A rotation, as a quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn(pub [f32; 4]);

impl Turn {
    /// Around an axis by an angle.
    pub fn about(axis: V, angle: f32) -> Turn {
        let (s, c) = (angle / 2.0).sin_cos();
        let a = unit(axis);
        Turn([c, a[0] * s, a[1] * s, a[2] * s])
    }
    /// First the other one, then this one.
    pub fn after(self, o: Turn) -> Turn {
        let ([a, b, c, d], [e, f, g, h]) = (self.0, o.0);
        Turn([a * e - b * f - c * g - d * h, a * f + b * e + c * h - d * g, a * g - b * h + c * e + d * f, a * h + b * g - c * f + d * e])
    }
    /// Part of the way to another one, on the shorter side.
    pub fn toward(self, o: Turn, t: f32) -> Turn {
        let same: f32 = (0..4).map(|i| self.0[i] * o.0[i]).sum();
        let s = if same < 0.0 { -1.0 } else { 1.0 };
        let q: [f32; 4] = std::array::from_fn(|i| self.0[i] * (1.0 - t) + o.0[i] * s * t);
        let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        Turn(q.map(|v| v / l))
    }
    fn rows(self) -> [V; 3] {
        let [w, x, y, z] = self.0;
        [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
            [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
            [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
        ]
    }
    /// From the globe to the screen.
    pub fn out(self, v: V) -> V {
        self.rows().map(|r| dot(r, v))
    }
    /// From the screen to the globe.
    pub fn back(self, v: V) -> V {
        let m = self.rows();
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

/// Mountains: middle, width and height.
const PEAKS: [(i16, i16, i16, i16); 26] = [
    (-122, 52, 9, 80),
    (-114, 45, 10, 90),
    (-107, 38, 9, 80),
    (-103, 25, 7, 62),
    (-150, 63, 8, 85),
    (-77, 0, 7, 78),
    (-75, -11, 8, 92),
    (-68, -21, 9, 98),
    (-70, -33, 8, 90),
    (-72, -45, 6, 70),
    (8, 46, 6, 74),
    (14, 63, 6, 58),
    (44, 42, 6, 72),
    (60, 58, 7, 56),
    (74, 37, 9, 92),
    (83, 31, 10, 108),
    (93, 30, 9, 96),
    (100, 38, 9, 84),
    (92, 49, 8, 76),
    (112, 57, 8, 62),
    (37, -3, 6, 84),
    (39, 9, 7, 70),
    (28, -29, 6, 60),
    (-4, 32, 6, 64),
    (147, -34, 6, 56),
    (-38, 72, 12, 72),
];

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

/// The highest anything sticks out.
pub const TALL: f32 = 0.125;
/// Points along the side of a block that knows its highest point.
const BLOCK: usize = 8;

/// What a point of the surface looks like: colour, how much it shines, its direction (128 is 0), how
/// much light reaches it, and how bright a town is there at night. All of it is blended at once.
type Skin = [u8; 12];
const GLOSS: usize = 3;
const NORMAL: usize = 4;
const OPEN: usize = 7;
const LAMP: usize = 8;

/// One piece of a broken globe: the flat cuts around it, its middle and how far it reaches.
pub struct Piece {
    pub cuts: Vec<(V, f32)>,
    pub mid: V,
    pub reach: f32,
}

pub struct Globe {
    n: usize,
    high: Vec<f32>,
    skin: Vec<Skin>,
    crest: Vec<f32>,
    puffs: Vec<u8>,
    grain: Vec<u8>,
    seeds: Vec<V>,
    pub pieces: Vec<Piece>,
}

/// Side of the small block of noise that repeats.
const GRAIN: usize = 32;

fn point(face: usize, u: f32, v: f32) -> V {
    let s = if face.is_multiple_of(2) { 1.0 } else { -1.0 };
    unit(match face / 2 {
        0 => [s, u, v],
        1 => [u, s, v],
        _ => [u, v, s],
    })
}
fn place(d: V) -> (f32, f32) {
    (d[0].atan2(d[2]).to_degrees(), d[1].clamp(-1.0, 1.0).asin().to_degrees())
}
/// Which side of the cube a direction meets, and where, from 0 to 1.
fn side(d: V) -> (usize, f32, f32) {
    let a = d.map(f32::abs);
    let (face, u, v, w) = if a[0] >= a[1] && a[0] >= a[2] {
        (if d[0] > 0.0 { 0 } else { 1 }, d[1], d[2], a[0])
    } else if a[1] >= a[2] {
        (if d[1] > 0.0 { 2 } else { 3 }, d[0], d[2], a[1])
    } else {
        (if d[2] > 0.0 { 4 } else { 5 }, d[0], d[1], a[2])
    };
    let k = 0.5 / w;
    (face, u * k + 0.5, v * k + 0.5)
}

/// Fills a list on a few threads.
fn fill<T: Send>(list: &mut [T], f: impl Fn(usize) -> T + Sync) {
    let part = list.len().div_ceil(6).max(1);
    std::thread::scope(|s| {
        for (n, p) in list.chunks_mut(part).enumerate() {
            let f = &f;
            s.spawn(move || p.iter_mut().enumerate().for_each(|(i, o)| *o = f(n * part + i)));
        }
    });
}

/// Distance to the coast at every degree, as working it out takes long.
struct Coast(Vec<f32>);
impl Coast {
    fn new() -> Coast {
        let mut all = vec![0.0; 360 * 181];
        fill(&mut all, |i| coast((i % 360) as f32 - 180.0, (i / 360) as f32 - 90.0));
        Coast(all)
    }
    fn at(&self, lon: f32, lat: f32) -> f32 {
        let (x, y) = ((lon + 540.0).rem_euclid(360.0), (lat + 90.0).clamp(0.0, 179.99));
        let (i, j, f, g) = (x as usize % 360, y as usize, x.fract(), y.fract());
        let get = |i: usize, j: usize| self.0[j * 360 + i % 360];
        (get(i, j) * (1.0 - f) + get(i + 1, j) * f) * (1.0 - g) + (get(i, j + 1) * (1.0 - f) + get(i + 1, j + 1) * f) * g
    }
}

/// Something that stands on the land: where, and two numbers that make it different.
type Spot = (V, f32, f32);

impl Globe {
    /// n is the number of points along one side of the cube.
    pub fn new(n: usize, seed: u64) -> Globe {
        let n = n.div_ceil(BLOCK) * BLOCK;
        let mut rng = Rng::new(seed);
        let sea = Coast::new();
        let mut any = || {
            let (z, a) = (rng.range(-0.93, 0.98), rng.range(0.0, TAU));
            let r = (1.0 - z * z).sqrt();
            ([a.cos() * r, z, a.sin() * r], rng.unit(), rng.unit())
        };
        let peaks: Vec<(V, f32, f32)> = PEAKS.iter().map(|p| (toward(p.0 as f32, p.1 as f32), (p.2 as f32).to_radians(), p.3 as f32 / 1000.0)).collect();
        // Woods, houses and towns stand on the green parts, away from the mountains.
        let (mut trees, mut homes, mut towns): (Vec<Spot>, Vec<Spot>, Vec<Spot>) = (vec![], vec![], vec![]);
        for _ in 0..9000 {
            let (d, a, b) = any();
            let (lon, lat) = place(d);
            let clear = |list: &[Spot], far: f32| list.iter().all(|t| dot(t.0, d) < far.cos());
            let land = sea.at(lon, lat);
            if land > 1.0 && lat.abs() < 62.0 && towns.len() < 34 && clear(&towns, 0.16) {
                towns.push((d, a, b));
            }
            if !(-58.0..70.0).contains(&lat) || green(d, lon, lat, land, &sea) < 1.7 || peaks.iter().any(|p| dot(p.0, d) > (p.1 * 0.75).cos()) {
                continue;
            }
            // Trees grow in groups, with open land between them.
            let wood = cloud(d, 4.2) > 0.5;
            if homes.len() < 9 && !wood && clear(&homes, 0.5) && clear(&trees, 0.1) {
                homes.push((d, a, b));
            } else if trees.len() < 130 && (wood || a > 0.93) && clear(&trees, 0.062) && clear(&homes, 0.1) {
                trees.push((d, a, b));
            }
        }
        let at = |i: usize| {
            let (x, y) = (i % n, i / n % n);
            point(i / (n * n), (x as f32 + 0.5) / n as f32 * 2.0 - 1.0, (y as f32 + 0.5) / n as f32 * 2.0 - 1.0)
        };
        let mut raw = vec![(0f32, Skin::default()); n * n * 6];
        fill(&mut raw, |i| carve(at(i), &sea, &peaks, &trees, &homes, &towns));
        let (high, skin): (Vec<f32>, Vec<Skin>) = raw.into_iter().unzip();
        let mut g = Globe { n, high, skin, crest: vec![], puffs: vec![], grain: vec![], seeds: vec![], pieces: vec![] };

        // The highest point around every block, so that rays can skip the space above it.
        let blocks = n / BLOCK;
        let mut crest = vec![0.0; blocks * blocks * 6];
        fill(&mut crest, |i| {
            let (x, y) = ((i % blocks * BLOCK) as i32, (i / blocks % blocks * BLOCK) as i32);
            let mut top = -1f32;
            for b in -(BLOCK as i32)..2 * BLOCK as i32 {
                for a in -(BLOCK as i32)..2 * BLOCK as i32 {
                    let k = |v: i32| (v as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    top = top.max(g.near(point(i / (blocks * blocks), k(x + a), k(y + b))));
                }
            }
            top
        });
        g.crest = crest;

        let e = 1.5 / n as f32;
        let mut more = vec![([0.0; 3], 0.0); n * n * 6];
        fill(&mut more, |i| {
            let d = at(i);
            let u = unit(cross(if d[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, d));
            let v = cross(d, u);
            let h = |x: f32, y: f32| g.tall(unit(add(add(d, u, x), v, y)));
            let (gx, gy) = ((h(e, 0.0) - h(-e, 0.0)) / (2.0 * e), (h(0.0, e) - h(0.0, -e)) / (2.0 * e));
            // Corners next to something high get less light.
            let me = h(0.0, 0.0);
            let shut: f32 = (0..16)
                .map(|k| {
                    let (s, c) = (k as f32 * TAU / 16.0).sin_cos();
                    let r = [0.016, 0.04, 0.028, 0.065][k % 4];
                    ((h(c * r, s * r) - me) / r).clamp(0.0, 1.0)
                })
                .sum();
            (unit(add(add(d, u, -gx.clamp(-2.2, 2.2)), v, -gy.clamp(-2.2, 2.2))), 1.0 - 0.8 * (shut / 9.0).min(1.0))
        });
        for (s, (normal, open)) in g.skin.iter_mut().zip(more) {
            s[NORMAL..OPEN].copy_from_slice(&normal.map(|v| (v * 127.0 + 128.0) as u8));
            s[OPEN] = (open * 255.0) as u8;
        }

        // Clouds: long flocks that follow the latitude, with round edges.
        let m = n / 2;
        let mut puffs = vec![0u8; m * m * 6];
        fill(&mut puffs, |i| {
            let d = point(i / (m * m), ((i % m) as f32 + 0.5) / m as f32 * 2.0 - 1.0, ((i / m % m) as f32 + 0.5) / m as f32 * 2.0 - 1.0);
            let warp = [d[0] + 0.25 * cloud(d, 3.0), d[1] * 1.9 + 0.2 * cloud([d[2], d[0], d[1]], 4.0), d[2]];
            let v = cloud(warp, 2.6) * 0.62 + cloud(warp, 6.0) * 0.26 + cloud(d, 14.0) * 0.12 + cloud(d, 30.0) * 0.05;
            (step(0.59, 0.74, v).powf(0.8) * 255.0) as u8
        });
        g.puffs = puffs;
        // Smooth noise that repeats on all sides.
        let mut grain = vec![0u8; GRAIN * GRAIN * GRAIN];
        fill(&mut grain, |i| {
            let p = [i % GRAIN, i / GRAIN % GRAIN, i / GRAIN / GRAIN];
            let layer = |cells: usize, n: u32| {
                let k = GRAIN / cells;
                let f = p.map(|v| smooth((v % k) as f32 / k as f32));
                let at = |x: usize, y: usize, z: usize| hash(((p[0] / k + x) % cells) as i32, ((p[1] / k + y) % cells) as i32, ((p[2] / k + z) % cells) as i32, n);
                let line = |y, z| at(0, y, z) * (1.0 - f[0]) + at(1, y, z) * f[0];
                let flat = |z| line(0, z) * (1.0 - f[1]) + line(1, z) * f[1];
                flat(0) * (1.0 - f[2]) + flat(1) * f[2]
            };
            ((layer(4, 31) * 0.55 + layer(8, 32) * 0.3 + layer(16, 33) * 0.15) * 255.0) as u8
        });
        g.grain = grain;
        g.shatter(if n >= 200 { 34 } else { 16 }, &mut rng);
        g
    }

    /// Works out the pieces: every one is all that is nearer to its seed than to the others.
    fn shatter(&mut self, count: usize, rng: &mut Rng) {
        let mut seeds: Vec<V> = vec![];
        while seeds.len() < count {
            let d = unit([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]);
            // Some deep inside, and the others under the surface with uneven gaps.
            let deep = seeds.len() < count / 7;
            let r = if deep { rng.range(0.15, 0.4) } else { rng.range(0.74, 0.96) };
            let gap = if deep { 0.3 } else { rng.range(0.28, 0.62) };
            let s = d.map(|v| v * r);
            if seeds.iter().all(|o| dot(add(s, *o, -1.0), add(s, *o, -1.0)).sqrt() > gap) {
                seeds.push(s);
            }
        }
        // Only neighbours cut each other. Many points show who is next to whom.
        let mut next = vec![vec![false; count]; count];
        let mut sums = vec![([0.0; 3], 0f32, vec![]); count];
        for _ in 0..60_000 {
            let p = [0; 3].map(|_| rng.range(-1.13, 1.13));
            if dot(p, p) > 1.13 * 1.13 {
                continue;
            }
            let (a, b) = nearest(&seeds, p);
            next[a][b] = true;
            next[b][a] = true;
            if dot(p, p) < 1.08 {
                let s = &mut sums[a];
                s.0 = add(s.0, p, 1.0);
                s.1 += 1.0;
                s.2.push(p);
            }
        }
        self.pieces = (0..count)
            .map(|i| {
                let cuts = (0..count)
                    .filter(|j| next[i][*j])
                    .map(|j| {
                        let to = add(seeds[j], seeds[i], -1.0);
                        let l = dot(to, to).sqrt();
                        (to.map(|v| v / l), (dot(seeds[j], seeds[j]) - dot(seeds[i], seeds[i])) / (2.0 * l))
                    })
                    .collect();
                let mid = sums[i].0.map(|v| v / sums[i].1.max(1.0));
                let reach = sums[i].2.iter().map(|p| dot(add(*p, mid, -1.0), add(*p, mid, -1.0))).fold(0.0, f32::max).sqrt() + 0.09;
                Piece { cuts, mid, reach }
            })
            .collect();
        self.seeds = seeds;
    }

    fn near(&self, d: V) -> f32 {
        let (face, u, v) = side(d);
        let k = |x: f32| ((x * self.n as f32) as usize).min(self.n - 1);
        self.high[(face * self.n + k(v)) * self.n + k(u)]
    }
    /// The four points around a place on one side: the first of them, and how far past it.
    fn four(n: usize, (face, u, v): (usize, f32, f32)) -> (usize, f32, f32) {
        let k = |x: f32| (x * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
        let (x, y) = (k(u), k(v));
        let (i, j) = (x as i32, y as i32);
        ((face * n + j as usize) * n + i as usize, x - i as f32, y - j as f32)
    }
    fn tall(&self, d: V) -> f32 {
        self.rise(side(d))
    }
    fn rise(&self, s: (usize, f32, f32)) -> f32 {
        let (i, f, g) = Self::four(self.n, s);
        let h = &self.high[i..];
        (h[0] * (1.0 - f) + h[1] * f) * (1.0 - g) + (h[self.n] * (1.0 - f) + h[self.n + 1] * f) * g
    }
    fn puff(&self, d: V) -> f32 {
        let m = self.n / 2;
        let (i, f, g) = Self::four(m, side(d));
        let h = |k: usize| self.puffs[i + k] as f32;
        ((h(0) * (1.0 - f) + h(1) * f) * (1.0 - g) + (h(m) * (1.0 - f) + h(m + 1) * f) * g) / 255.0
    }
    /// Noise from 0 to 1.
    fn dust(&self, p: V, k: f32) -> f32 {
        // Whole numbers, as rounding a float is a slow call on older processors.
        let p = p.map(|v| (v * k + 64.0) * GRAIN as f32);
        let whole = p.map(|v| v as i32);
        let (i, f): ([usize; 3], V) = (whole.map(|v| v as usize % GRAIN), std::array::from_fn(|i| p[i] - whole[i] as f32));
        let at = |x: usize, y: usize, z: usize| self.grain[(((i[2] + z) % GRAIN) * GRAIN + (i[1] + y) % GRAIN) * GRAIN + (i[0] + x) % GRAIN] as f32;
        let line = |y, z| at(0, y, z) * (1.0 - f[0]) + at(1, y, z) * f[0];
        let flat = |z| line(0, z) * (1.0 - f[1]) + line(1, z) * f[1];
        (flat(0) * (1.0 - f[2]) + flat(1) * f[2]) / 255.0
    }

    /// Follows a ray down to the surface. o is where it passes the middle, z points at the viewer.
    /// Gives where it hits, or how near it came.
    fn march(&self, o: V, z: V, from: f32, end: f32) -> Result<f32, f32> {
        let rr = dot(o, o);
        let blocks = self.n / BLOCK;
        let (mut t, mut last, mut miss) = (from, (from, 1f32), 9f32);
        for _ in 0..90 {
            let l = (rr + t * t).sqrt();
            let over = l - 1.0;
            let s = side(add(o, z, t));
            let k = |x: f32| ((x * blocks as f32) as i32 as usize).min(blocks - 1);
            let crest = self.crest[(s.0 * blocks + k(s.2)) * blocks + k(s.1)];
            // The sea is so flat that the ray can go straight down to it.
            if crest < 0.012 && over < 0.03 {
                let goal = (1.0 + self.rise(s)).powi(2) - rr;
                if goal > 0.01 {
                    return Ok(goal.sqrt().min(t).max(end));
                }
            }
            let go = if over > crest + 0.002 {
                miss = miss.min(over - crest);
                let goal = (1.0 + crest).powi(2) - rr;
                last = (t, over - crest);
                (t - goal.max(0.0).sqrt()).abs().clamp(0.004, 0.06)
            } else {
                let gap = over - self.rise(s);
                if gap <= 0.0004 {
                    // A little back to where it really crossed.
                    return Ok(t + (last.0 - t) * (-gap / (last.1 - gap).max(1e-5)).clamp(0.0, 1.0));
                }
                miss = miss.min(gap);
                last = (t, gap);
                (gap * (0.55 + 0.35 * (t / l).max(0.0))).max(if rr > 0.9 { 0.0050 } else { 0.0022 })
            };
            t -= go;
            if t < end {
                return if rr < 0.97 { Ok(end) } else { Err(miss) };
            }
        }
        if rr < 0.97 {
            Ok(t)
        } else {
            Err(miss)
        }
    }
}

fn toward(lon: f32, lat: f32) -> V {
    let ((a, b), (c, d)) = (lon.to_radians().sin_cos(), lat.to_radians().sin_cos());
    [a * d, c, b * d]
}
/// The nearest and the second nearest seed.
fn nearest(seeds: &[V], p: V) -> (usize, usize) {
    let (mut a, mut b) = ((0, f32::MAX), (0, f32::MAX));
    for (i, s) in seeds.iter().enumerate() {
        let d = add(p, *s, -1.0);
        let l = dot(d, d);
        if l < a.1 {
            (b, a) = (a, (i, l));
        } else if l < b.1 {
            b = (i, l);
        }
    }
    (a.0, b.0)
}

/// How far inside the green a point is, in degrees. The south sides stay bare, as if carved.
fn green(d: V, lon: f32, lat: f32, land: f32, sea: &Coast) -> f32 {
    let rag = (cloud(d, 24.0) - 0.5) * 3.0 + (cloud(d, 55.0) - 0.5) * 1.3;
    let bare = 3.0 + 8.0 * cloud(d, 3.1);
    let south = sea.at(lon, lat - bare);
    // The great deserts.
    let dry = |x: f32, y: f32, rx: f32, ry: f32| (((lon - x) / rx).hypot((lat - y) / ry) - 1.0) * rx.min(ry);
    (land - 2.1).min(south + 0.6).min(dry(14.0, 22.0, 27.0, 8.0)).min(dry(46.0, 23.0, 9.0, 8.0)).min(dry(128.0, -25.0, 10.0, 7.0)) + rag
}

fn carve(d: V, sea: &Coast, peaks: &[Spot], trees: &[Spot], homes: &[Spot], towns: &[Spot]) -> (f32, Skin) {
    let (lon, lat) = place(d);
    let wobble = (cloud(d, 13.0) - 0.5) * 3.4 + (cloud(d, 34.0) - 0.5) * 1.2;
    let land = sea.at(lon, lat) + wobble;
    let pack = |high: f32, color: V, gloss: f32, lamp: f32| {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let c = color.map(b);
        (high, [c[0], c[1], c[2], b(gloss), 0, 0, 0, 0, b(lamp), 0, 0, 0])
    };
    let snow = step(64.0, 70.0, lat.abs() + wobble);
    if land < 0.0 {
        // Deep blue far out, turquoise shallows, and a pale line of surf along the coast.
        let deep = step(1.5, 17.0, -land + (cloud(d, 5.0) - 0.5) * 5.0);
        let mut c = mix(mix(rgb(0x2fb0dc), rgb(0x1b78c8), step(0.0, 0.45, deep)), rgb(0x0f4796), step(0.35, 1.0, deep));
        // Large flat waves, and a hint of the seams between the parts of a toy globe.
        let mut high = 0.006 * cloud(d, 9.0) + 0.002 * cloud(d, 27.0);
        let near = |v: f32, by: f32| ((v / by + 0.5).rem_euclid(1.0) - 0.5).abs() * by;
        let seam = near(lat, 30.0).min(if lat.abs() < 75.0 { near(lon, 30.0) * lat.to_radians().cos() } else { 9.0 });
        let groove = 1.0 - step(0.0, 0.9, seam);
        high -= 0.0016 * groove;
        c = mix(c, c.map(|v| v * 0.8), groove * 0.5);
        let surf = -land + (cloud(d, 17.0) - 0.5) * 2.6;
        let foam = (1.0 - step(0.5, 0.95, surf)).max((1.0 - step(0.0, 0.3, (surf - 1.9).abs())) * 0.55 * step(0.42, 0.6, cloud(d, 9.0)));
        c = mix(c, rgb(0xd6f1fa), foam * 0.85);
        return pack(high + 0.003 * foam, mix(c, rgb(0xe8f4ff), snow * 0.75), 1.0 - 0.6 * foam - 0.3 * snow, 0.0);
    }
    // Sand, cut into flat faces.
    let (who, off, _) = cell(d, 5.4);
    let (who2, off2, _) = cell(d, 12.0);
    let tilt = |w: f32, o: V| dot(o, unit([w - 0.5, hash((w * 999.0) as i32, 1, 1, 2) - 0.5, hash((w * 999.0) as i32, 2, 2, 3) - 0.5]));
    let face = tilt(who, off) * 0.013 + tilt(who2, off2) * 0.004;
    let mut high = step(-0.4, 1.5, land) * 0.043 + face * step(0.0, 3.0, land);
    let mut c = mix(mix(rgb(0xd79a50), rgb(0xf0c67e), who * 0.7 + who2 * 0.3), rgb(0xa8662f), 1.0 - step(0.2, 2.4, land));
    let mut gloss = 0.08;
    let top = green(d, lon, lat, land, sea);
    if top > 0.0 {
        let leaf = cell(d, 15.0);
        let round = step(0.0, 1.3, top);
        high += (0.050 + 0.004 * leaf.0 - high * 0.75) * round;
        // Meadows, darker woods, and dry yellow land.
        let lush = cloud(d, 4.2);
        let mut g = mix(rgb(0x68b432), rgb(0x86c63c), leaf.0);
        g = mix(g, rgb(0x3f8f34), step(0.5, 0.66, lush) * 0.75);
        g = mix(g, rgb(0xc9cc4e), step(0.56, 0.74, cloud(d, 5.7)) * 0.6);
        c = mix(rgb(0x3c7a24), g, 0.25 + 0.75 * step(0.1, 1.0, top));
    }
    for (p, wide, tall) in peaks {
        let q = dot(*p, d);
        if q < 0.9 {
            continue;
        }
        // Ridges and valleys run through it, and snow lies on the highest parts.
        let r = (1.0 - q * q).max(0.0).sqrt() / wide;
        let fold = |k: f32| 1.0 - (cloud(d, k) * 2.0 - 1.0).abs();
        let ridge = fold(15.0) * 0.65 + fold(31.0) * 0.35;
        let k = 1.0 - r * (0.8 + 0.45 * cloud(d, 11.0));
        if k > 0.0 && land > 0.3 {
            let h = 0.03 + tall * k.powf(0.9) * (0.34 + 0.72 * ridge * ridge);
            if h > high {
                let rock = mix(rgb(0x6d5444), rgb(0xb08e68), ridge * 0.7 + who2 * 0.3);
                let cap = step(0.0, 0.012, h - 0.086 + (cloud(d, 26.0) - 0.5) * 0.02);
                c = mix(c, mix(rock, rgb(0xf6faff), cap), step(0.0, 0.010, h - high));
                high = h;
                gloss = 0.05 + 0.2 * cap;
            }
        }
    }
    if snow > 0.0 {
        c = mix(c, rgb(0xeef5ff), snow);
        high += 0.010 * snow;
        gloss = 0.25;
    }
    for (t, a, b) in trees {
        if dot(*t, d) < 0.994 {
            continue;
        }
        let u = unit(cross([0.0, 1.0, 0.0], *t));
        let v = cross(*t, u);
        let (x, y) = (dot(d, u), dot(d, v));
        // A round top with one or two smaller ones grown together with it.
        for i in 0..2 + (*b > 0.5) as usize {
            let (s, k) = (a * 6.3 + i as f32 * 2.3).sin_cos();
            let r = (0.026 + 0.014 * b) * [1.0, 0.78, 0.66][i];
            let away = if i == 0 { 0.0 } else { 0.026 };
            let q = r * r - (x - k * away).powi(2) - (y - s * away).powi(2);
            if q > 0.0 {
                let h = 0.046 + q.sqrt() * 1.25;
                if h > high {
                    high = h;
                    c = mix(rgb(0x256f24), mix(rgb(0x4eb03a), rgb(0x7cc447), *a), (q.sqrt() / r).powf(1.5));
                    gloss = 0.12;
                }
            }
        }
    }
    for (t, a, b) in homes {
        if dot(*t, d) < 0.995 {
            continue;
        }
        let u0 = unit(cross([0.0, 1.0, 0.0], *t));
        let v0 = cross(*t, u0);
        let (s, k) = ((a - 0.5) * 1.2).sin_cos();
        let (x0, y0) = (dot(d, u0), dot(d, v0));
        let (x, y) = (x0 * k + y0 * s, y0 * k - x0 * s);
        let k = 0.8 + 0.3 * b;
        // A long house and a lower one in front, with flat roofs.
        for (cx, cy, hx, hy, h) in [(0.0, 0.012, 0.045, 0.021, 0.094), (0.016, -0.021, 0.025, 0.018, 0.078)] {
            let (px, py) = ((x / k - cx).abs(), (y / k - cy).abs());
            if px < hx && py < hy && h > high {
                high = h;
                c = mix(rgb(0xc99a5c), rgb(0xf4dba6), 1.0 - (px / hx).max(py / hy).powi(6));
                gloss = 0.1;
            }
        }
    }
    // Lights that come on at night, thick in the middle of a town and thin around it.
    let mut lamp = 0f32;
    for (t, _, b) in towns {
        let far = dot(*t, d).clamp(-1.0, 1.0).acos() / (0.045 + 0.05 * b);
        if far < 1.0 {
            let (_, off, _) = cell(d, 46.0);
            lamp = lamp.max((1.0 - dot(off, off).sqrt() * 2.6).clamp(0.0, 1.0) * (1.0 - far) * 1.6 + (0.25 - far).max(0.0) * 1.8);
        }
    }
    pack(high, c, gloss, lamp)
}

/// A globe, or one piece of it.
#[derive(Clone, Copy)]
pub struct Ball {
    /// Middle and radius in pixels of the stage. z decides what is in front.
    pub at: V,
    pub r: f32,
    pub turn: Turn,
    /// Which piece, or all of it.
    pub piece: Option<usize>,
    /// How far the clouds have drifted, and how much of them and of the air there is.
    pub drift: f32,
    pub air: f32,
    /// How hot the inside and the edges are, from 0 to 1. On a whole globe the seams glow.
    pub heat: f32,
    /// How burnt the surface is.
    pub burnt: f32,
    /// Light from a fire: the direction it comes from, and how strong it is.
    pub fire: (V, f32),
    pub bright: f32,
}

/// Everything that can stand on the stage.
pub enum Thing {
    Ball(Ball),
    /// Boiling rock: place, radius, time and brightness.
    Core(V, f32, f32, f32),
    /// A flat triangle with its colour.
    Facet([V; 3], V),
    /// A glowing spark: place, radius, colour and brightness.
    Spark(V, f32, V, f32),
    /// Soft light that lies over what is behind it.
    Glare(V, f32, V, f32),
}

impl Thing {
    /// The rows it covers, how near its front is, and the columns.
    fn span(&self, g: &Globe) -> (f32, f32, f32, f32, f32) {
        match self {
            Thing::Ball(b) => {
                let (m, r) = b.around(g);
                // The air reaches a little further than the mountains.
                let r = if b.piece.is_none() { b.r * 1.17 } else { r };
                (m[1] - r, m[1] + r, m[2] + r, m[0] - r, m[0] + r)
            }
            Thing::Core(p, r, ..) => (p[1] - r * 1.4, p[1] + r * 1.4, p[2] + r, p[0] - r * 1.4, p[0] + r * 1.4),
            Thing::Glare(p, r, ..) => (p[1] - r, p[1] + r, p[2], p[0] - r, p[0] + r),
            Thing::Spark(p, r, ..) => (p[1] - r * 3.0, p[1] + r * 3.0, p[2], p[0] - r * 3.0, p[0] + r * 3.0),
            Thing::Facet(p, _) => {
                let of = |i: usize| (p[0][i].min(p[1][i]).min(p[2][i]), p[0][i].max(p[1][i]).max(p[2][i]));
                (of(1).0 - 1.0, of(1).1 + 1.0, of(2).1, of(0).0 - 1.0, of(0).1 + 1.0)
            }
        }
    }
}

impl Ball {
    /// The circle on the stage that holds all of it.
    fn around(&self, g: &Globe) -> (V, f32) {
        match self.piece {
            Some(i) => {
                let m = self.turn.out(g.pieces[i].mid);
                ([self.at[0] + m[0] * self.r, self.at[1] - m[1] * self.r, self.at[2] + m[2] * self.r], g.pieces[i].reach * self.r + 1.0)
            }
            None => (self.at, self.r * (1.0 + TALL + 0.02)),
        }
    }
}

/// The colour of molten rock, from dark crust to white heat.
pub fn lava(k: f32) -> V {
    let stops = [(0.0, 0x1c0a0c), (0.28, 0x7a1810), (0.52, 0xe8500f), (0.78, 0xffae2c), (1.0, 0xffefb0)];
    let n = stops.windows(2).position(|w| k <= w[1].0).unwrap_or(3);
    mix(rgb(stops[n].1), rgb(stops[n + 1].1), ((k - stops[n].0) / (stops[n + 1].0 - stops[n].0)).clamp(0.0, 1.0))
}

/// One pixel while it is being made: colour times cover, cover, and depth.
#[derive(Clone, Copy)]
struct Dot {
    c: V,
    a: f32,
    z: f32,
}
const NOTHING: Dot = Dot { c: [0.0; 3], a: 0.0, z: f32::MIN };

impl Dot {
    /// Puts something here, in front of or behind what is there already.
    fn put(&mut self, c: V, a: f32, z: f32) {
        if z >= self.z {
            self.c = std::array::from_fn(|i| c[i] * a + self.c[i] * (1.0 - a));
            self.z = z;
        } else {
            let k = a * (1.0 - self.a);
            self.c = add(self.c, c, k);
        }
        self.a += a * (1.0 - self.a);
    }
    /// Adds light without covering anything, unless something is in front of it.
    fn shine(&mut self, c: V, z: f32) {
        let k = if z >= self.z { 1.0 } else { 1.0 - self.a };
        self.c = add(self.c, c, k);
        self.a = self.a.max((c[0].max(c[1]).max(c[2]) * k * 0.6).min(1.0));
    }
}

/// A picture with depth, where the parts of a scene can hide and cut each other.
pub struct Stage {
    pub w: usize,
    pub h: usize,
    /// Where the sun is.
    pub light: V,
    pub out: Vec<u32>,
    rough: Vec<u32>,
}

impl Stage {
    pub fn new() -> Stage {
        Stage { w: 0, h: 0, light: unit([-0.66, 0.5, 0.56]), out: vec![], rough: vec![] }
    }

    /// Draws everything onto w by h pixels, on several threads.
    pub fn draw(&mut self, w: usize, h: usize, g: &Globe, mut things: Vec<Thing>) {
        (self.w, self.h) = (w, h);
        self.out.resize(w * h, 0);
        self.rough.resize(w * h, 0);
        let light = self.light;
        // From front to back, as what is hidden can then be left out.
        things.sort_by(|a, b| b.span(g).2.total_cmp(&a.span(g).2));
        let things: Vec<(Thing, _)> = things
            .into_iter()
            .map(|t| {
                let s = t.span(g);
                (t, s)
            })
            .collect();
        let threads = if w * h < 40_000 { 1 } else { std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 7) };
        const BAND: usize = 8;
        // The columns that some rows use. The rest of them stays empty.
        let columns = |top: f32, low: f32| {
            let (a, b) = things.iter().filter(|t| t.1 .0 < low && t.1 .1 > top).fold((f32::MAX, f32::MIN), |m, t| (m.0.min(t.1 .3), m.1.max(t.1 .4)));
            let (a, b) = (a.max(0.0) as usize, (b.max(0.0) as usize + 2).min(w));
            (a < b).then_some((a, b))
        };
        share_out(threads, self.rough.chunks_mut(BAND * w), |job| {
            let mut dots = vec![NOTHING; BAND * w];
            while let Some((y0, out)) = job() {
                let y0 = y0 * BAND;
                let rows = out.len() / w;
                let (top, low) = (y0 as f32, (y0 + rows) as f32);
                let Some((a, b)) = columns(top, low) else {
                    out.fill(0);
                    continue;
                };
                for row in dots.chunks_mut(w) {
                    row[a..b].fill(NOTHING);
                }
                for (t, _) in things.iter().filter(|t| t.1 .0 < low && t.1 .1 > top) {
                    let (dots, room) = (&mut dots[..rows * w], (w, y0, rows));
                    match t {
                        Thing::Ball(b) => ball(dots, room, g, b, light),
                        Thing::Core(p, r, t, bright) => core(dots, room, g, *p, *r, *t, *bright),
                        Thing::Facet(p, c) => facet(dots, room, *p, *c),
                        Thing::Spark(p, r, c, bright) => spark(dots, room, *p, *r, *c, *bright),
                        Thing::Glare(p, r, c, bright) => circle(dots, room, (p[0], p[1]), *r, |d, dx, dy| {
                            let k = (1.0 - (dx * dx + dy * dy) / (r * r)).max(0.0).powi(3) * bright;
                            d.shine(c.map(|v| v * k), p[2]);
                        }),
                    }
                }
                for (out, dots) in out.chunks_mut(w).zip(dots.chunks(w)) {
                    out[..a].fill(0);
                    out[b..].fill(0);
                    for (o, d) in out[a..b].iter_mut().zip(&dots[a..b]) {
                        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as i32 as u32;
                        *o = if d.a <= 0.0 { 0 } else { b(d.a) << 24 | b(d.c[0]) << 16 | b(d.c[1]) << 8 | b(d.c[2]) };
                    }
                }
            }
        });
        // The second round smooths the edges, for which it needs the rows around each row.
        let rough = &self.rough;
        share_out(threads, self.out.chunks_mut(BAND * w), |job| {
            let mut light = [vec![0i16; w], vec![0i16; w], vec![0i16; w]];
            while let Some((y0, out)) = job() {
                let y0 = y0 * BAND;
                let (top, low) = (y0 as f32, (y0 + out.len() / w) as f32);
                let Some((a, b)) = columns(top - 1.0, low + 1.0) else {
                    out.fill(0);
                    continue;
                };
                for (i, row) in out.chunks_mut(w).enumerate() {
                    row[..a].fill(0);
                    row[b..].fill(0);
                    smooth_row(rough, (w, h), y0 + i, (a, b), row, &mut light);
                }
            }
        });
    }
}

/// Works on the parts of a list on several threads. Each of them asks for the next part when it is
/// ready, as some cores are much slower than others.
pub fn share_out<'a>(threads: usize, parts: std::slice::ChunksMut<'a, u32>, work: impl Fn(&dyn Fn() -> Option<(usize, &'a mut [u32])>) + Sync) {
    let parts = std::sync::Mutex::new(parts.enumerate());
    let next = || parts.lock().unwrap_or_else(|e| e.into_inner()).next();
    std::thread::scope(|s| {
        for _ in 1..threads {
            s.spawn(|| work(&next));
        }
        work(&next);
    });
}

/// How bright a pixel is, with its cover, so that dark things also have an edge.
fn luma(p: u32) -> i16 {
    (((p >> 16 & 255) * 5 + (p >> 8 & 255) * 9 + (p & 255) * 2 + (p >> 24) * 4) >> 4) as i16
}

/// Copies some columns of a row, and blends the pixels on steps between bright and dark along the edge.
fn smooth_row(from: &[u32], (w, h): (usize, usize), y: usize, (x0, x1): (usize, usize), to: &mut [u32], light: &mut [Vec<i16>; 3]) {
    to[x0..x1].copy_from_slice(&from[y * w + x0..y * w + x1]);
    if y == 0 || y + 1 == h || x1 - x0 < 3 {
        return;
    }
    for (i, l) in light.iter_mut().enumerate() {
        let row = &from[(y + i - 1) * w..];
        for (l, p) in l[x0..x1].iter_mut().zip(&row[x0..x1]) {
            *l = luma(*p);
        }
    }
    let [above, own, below] = &*light;
    for (i, ((a, m), b)) in above[x0..x1].windows(3).zip(own[x0 + 1..x1].iter()).zip(below[x0..x1].windows(3)).enumerate() {
        let (nw, ne, sw, se, mid) = (a[0], a[2], b[0], b[2], *m);
        let (low, top) = (nw.min(ne).min(sw).min(se).min(mid), nw.max(ne).max(sw).max(se).max(mid));
        if top - low < 14.max(top / 7) {
            continue;
        }
        let x = x0 + 1 + i;
        // Along the edge, up to some pixels far.
        let (dx, dy) = ((sw + se - nw - ne) as f32, (nw + sw - ne - se) as f32);
        let k = 1.0 / (dx.abs().min(dy.abs()) + ((nw + ne + sw + se) as f32 * 0.03).max(2.0));
        let (dx, dy) = ((dx * k).clamp(-6.0, 6.0), (dy * k).clamp(-6.0, 6.0));
        let at = |t: f32| {
            let (px, py) = ((x as f32 + dx * t).clamp(0.0, w as f32 - 1.001), (y as f32 + dy * t).clamp(0.0, h as f32 - 1.001));
            let (i, f, g) = (py as usize * w + px as usize, px.fract(), py.fract());
            let four = [(from[i], (1.0 - f) * (1.0 - g)), (from[i + 1], f * (1.0 - g)), (from[i + w], (1.0 - f) * g), (from[i + w + 1], f * g)];
            [24, 16, 8, 0].map(|s| four.iter().map(|p| (p.0 >> s & 255) as f32 * p.1).sum::<f32>())
        };
        let pack = |c: [f32; 4]| c.iter().fold(0, |a, v| a << 8 | (v + 0.5) as u32);
        let (a, b, c, d) = (at(-1.0 / 6.0), at(1.0 / 6.0), at(-0.5), at(0.5));
        let near: [f32; 4] = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
        let far = pack(std::array::from_fn(|i| near[i] * 0.5 + (c[i] + d[i]) * 0.25));
        let l = luma(far);
        to[x] = if l < low || l > top { pack(near) } else { far };
    }
}

/// The pixels of a circle that lie in some rows: calls f with the pixel and its place.
fn circle(dots: &mut [Dot], (w, y0, rows): (usize, usize, usize), (x, y): (f32, f32), r: f32, mut f: impl FnMut(&mut Dot, f32, f32)) {
    for row in (y - r - y0 as f32).max(0.0) as usize..((y + r - y0 as f32).ceil().max(0.0) as usize).min(rows) {
        let dy = (y0 + row) as f32 + 0.5 - y;
        let half = (r * r - dy * dy).max(0.0).sqrt();
        for i in (x - half).max(0.0) as usize..((x + half).ceil().max(0.0) as usize).min(w) {
            f(&mut dots[row * w + i], i as f32 + 0.5 - x, dy);
        }
    }
}

fn ball(dots: &mut [Dot], room: (usize, usize, usize), g: &Globe, b: &Ball, light: V) {
    const NONE: &[(V, f32)] = &[];
    let whole = b.piece.is_none();
    let cuts = b.piece.map_or(NONE, |i| &g.pieces[i].cuts);
    let (mid, reach) = b.around(g);
    let front = mid[2] + reach;
    // Everything is worked out in the space of the globe.
    let (ax, ay, az) = (b.turn.back([1.0, 0.0, 0.0]), b.turn.back([0.0, 1.0, 0.0]), b.turn.back([0.0, 0.0, 1.0]));
    let sun = b.turn.back(light);
    let fire = b.turn.back(b.fire.0);
    let half = unit(add(sun, az, 1.0));
    let (ds, dc) = b.drift.sin_cos();
    let top2 = (1.0 + TALL) * (1.0 + TALL);
    let off = (mid[0] - b.at[0], mid[1] - b.at[1]);
    let glow = b.air * b.bright;
    circle(dots, room, (mid[0], mid[1]), if whole { b.r * 1.17 } else { reach }, |dot_, dx, dy| {
        if dot_.a > 0.99 && dot_.z > front {
            return;
        }
        let (sx, sy) = ((dx + off.0) / b.r, -(dy + off.1) / b.r);
        let rr = sx * sx + sy * sy;
        // The air around it, brighter towards the sun.
        let air = |d: &mut Dot| {
            if whole && glow > 0.0 && rr > 0.98 {
                let l = rr.sqrt();
                let k = (1.0 - (l - 1.0) / 0.15).clamp(0.0, 1.0).powi(3);
                let day = step(-0.75, 0.75, (sx * light[0] + sy * light[1]) / l);
                let k = k * glow * (0.05 + 0.45 * day);
                d.shine([0.22 * k, 0.55 * k, 1.0 * k], b.at[2]);
            }
        };
        if rr >= top2 {
            air(dot_);
            return;
        }
        let o = add(ax.map(|v| v * sx), ay, sy);
        let shell = (top2 - rr).sqrt();
        // The part of the ray between the cuts of this piece.
        let (mut from, mut back, mut cut) = (shell, -shell, None);
        for c in cuts {
            let (a, d) = (dot(az, c.0), c.1 - dot(o, c.0));
            if a > 1e-5 {
                if d / a < from {
                    (from, cut) = (d / a, Some(c.0));
                }
            } else if a < -1e-5 {
                back = back.max(d / a);
            } else if d < 0.0 {
                return;
            }
        }
        if from <= back {
            return;
        }
        if let Some(n) = cut {
            let p = add(o, az, from);
            let l = dot(p, p).sqrt();
            if l < 1.0 + g.tall(p) {
                if dot_.a > 0.99 && b.at[2] + from * b.r < dot_.z {
                    return;
                }
                let c = inside(g, b, p, l, n, (az, sun, fire));
                dot_.put(c.map(|v| v * b.bright), 1.0, b.at[2] + from * b.r);
                return;
            }
        }
        let floor = if rr < 0.97 { (0.97 - rr).sqrt() } else { -shell.min(0.28) };
        let hit = g.march(o, az, from, floor.max(back));
        let (t, cover) = match hit {
            // A piece ends where its next cut begins.
            Ok(t) if !whole && t <= back + 1e-4 => return,
            Ok(t) => (t, 1.0),
            Err(miss) => {
                let soft = 1.0 - miss * b.r;
                if soft <= 0.0 || back >= 0.0 || from <= 0.0 {
                    air(dot_);
                    return;
                }
                (0.0, soft.min(1.0))
            }
        };
        let p = add(o, az, t);
        let z = b.at[2] + t * b.r;
        if dot_.a > 0.99 && z < dot_.z {
            return;
        }
        let d = unit(p);
        let at = side(d);
        let (i, f, h) = Globe::four(g.n, at);
        let s = [&g.skin[i], &g.skin[i + 1], &g.skin[i + g.n], &g.skin[i + g.n + 1]];
        let k = [(1.0 - f) * (1.0 - h), f * (1.0 - h), (1.0 - f) * h, f * h];
        let mut v = [0f32; 12];
        for (s, k) in s.iter().zip(k) {
            for (v, s) in v.iter_mut().zip(*s) {
                *v += *s as f32 * k;
            }
        }
        let color = [v[0] / 255.0, v[1] / 255.0, v[2] / 255.0];
        let n = unit([v[NORMAL] - 128.0, v[NORMAL + 1] - 128.0, v[NORMAL + 2] - 128.0]);
        let (gloss, open) = (v[GLOSS] / 255.0, v[OPEN] / 255.0);
        let wide = dot(d, sun);
        // A short walk towards the sun finds the shadows of trees, houses and mountains.
        let mut lit = 1.0f32;
        if wide > -0.1 && open < 0.995 || g.rise(at) > 0.01 && wide > -0.1 {
            for j in 1..=6 {
                let q = add(p, sun, j as f32 * j as f32 * 0.0028 + 0.006);
                let l = dot(q, q).sqrt();
                if l > 1.0 + TALL {
                    break;
                }
                lit = lit.min(1.0 - (g.near(q) + 1.0 - l) * 70.0);
            }
            lit = lit.clamp(0.0, 1.0);
        }
        // Clouds float over it, and throw a shadow of their own.
        let float = |d: V| [d[0] * dc + d[2] * ds, d[1], d[2] * dc - d[0] * ds];
        let (mut puff, mut under) = (0.0, 0.0);
        if b.air > 0.0 {
            puff = g.puff(float(add(d, az, 0.03))) * b.air;
            under = g.puff(float(add(d, sun, 0.055))) * b.air;
        }
        let day = step(-0.12, 0.30, wide) * (0.12 + 0.88 * dot(n, sun).max(0.0)) * (0.22 + 0.78 * lit) * (1.0 - 0.5 * under);
        let up = 0.5 + 0.5 * dot(n, ay);
        let sky = (0.05 + 0.15 * step(-0.35, 0.5, wide)) * (0.55 + 0.45 * up) * open;
        let mut c: V = std::array::from_fn(|i| color[i] * (day * [1.34, 1.24, 1.06][i] + sky * [0.55, 0.78, 1.25][i]) * (0.4 + 0.6 * open));
        let shine = dot(n, half).max(0.0);
        let gleam = gloss * day * (0.7 * shine.powi(70) + 0.20 * shine.powi(12));
        c = add(c, [1.0, 0.95, 0.84], gleam);
        // Towns, where the sun has set.
        let dark = 1.0 - step(-0.16, 0.10, wide);
        if dark > 0.0 {
            c = add(c, [1.0, 0.68, 0.28], v[LAMP] / 255.0 * dark * 0.9 * (1.0 - b.burnt));
        }
        if puff > 0.0 {
            let thick = g.puff(float(add(add(d, az, 0.03), sun, 0.035))) * b.air;
            let k = step(-0.15, 0.4, wide) * (0.92 + 0.75 * (puff - thick)).clamp(0.5, 1.15);
            c = mix(c, [0.98 * k + 0.030, 0.98 * k + 0.045, 0.99 * k + 0.085], step(0.05, 0.55, puff) * 0.97);
        }
        // Air in front of it, thickest at the edge.
        let edge = 1.0 - dot(d, az).max(0.0);
        c = mix(c, [0.36, 0.66, 1.0].map(|v| v * step(-0.3, 0.6, wide)), edge.powi(3) * 0.62 * b.air);
        if b.fire.1 > 0.0 {
            let k = (dot(n, fire) + 0.25).max(0.0) * b.fire.1 * open;
            c = std::array::from_fn(|i| c[i] + (color[i] * 0.8 + 0.12) * k * [1.0, 0.45, 0.14][i]);
        }
        if b.burnt > 0.0 {
            let soot = b.burnt * (0.35 + 0.65 * step(0.35, 0.65, g.dust(d, 1.3)));
            c = mix(c, [c[0] * 0.42, c[1] * 0.3, c[2] * 0.26], soot);
        }
        if b.heat > 0.0 {
            // The edges glow, on a whole globe along the seams.
            let of = |cuts: &[(V, f32)]| cuts.iter().fold(9f32, |m, c| m.min(c.1 - dot(p, c.0)));
            let near = if whole { of(&g.pieces[nearest(&g.seeds, p).0].cuts) } else { of(cuts) };
            let rough = g.dust(d, 2.6);
            let k = (1.0 - near / ((0.010 + 0.045 * b.heat) * (0.35 + 1.4 * rough))).clamp(0.0, 1.0) * b.heat;
            if k > 0.0 {
                c = mix(c, lava(0.35 + 0.6 * k * (0.6 + 0.5 * rough)), (k * 1.7).min(1.0));
            }
        }
        dot_.put(c.map(|v| v * b.bright), cover, z);
        if cover < 1.0 {
            air(dot_);
        }
    });
}

/// The inside of a broken globe: a thin crust, dark rock, and heat towards the middle.
fn inside(g: &Globe, b: &Ball, p: V, l: f32, n: V, (az, sun, fire): (V, V, V)) -> V {
    let rough = g.dust(p, 1.9);
    let fine = g.dust(p, 5.0);
    // Broken rock is not flat.
    let n = unit(add(n, [g.dust(p, 3.1) - 0.5, rough - 0.5, fine - 0.5], 1.1));
    let deep = l + (rough - 0.5) * 0.05;
    let rock = if deep > 0.975 {
        mix(rgb(0xc08a4c), rgb(0x9a6838), fine)
    } else if deep > 0.90 {
        mix(rgb(0x6b4630), rgb(0x8a5c3c), fine)
    } else {
        mix(rgb(0x30201e), rgb(0x54342a), rough * 0.6 + fine * 0.4)
    };
    let day = dot(n, sun).max(0.0) * 1.1 + 0.12;
    let near = (dot(n, fire) + 0.3).max(0.0) * b.fire.1;
    let c: V = std::array::from_fn(|i| rock[i] * day * [1.1, 1.0, 0.95][i] + (rock[i] + 0.08) * near * [1.1, 0.45, 0.14][i]);
    // Glowing veins run through the rock. Deep inside all of it is molten, until it cools.
    let vein = (1.0 - ((rough - 0.5).abs() * 8.0).min(1.0)).powi(2);
    let hot = step(0.92, 0.35, deep + (fine - 0.5) * 0.35);
    let k = (vein * (0.55 + 0.45 * hot) * step(0.985, 0.9, deep)).max(hot * hot * 1.05) * (0.25 + 0.75 * b.heat);
    // A face that looks at the viewer glows more than one seen from the side.
    let tone = lava((0.26 + 0.60 * k) * (0.7 + 0.3 * b.heat)).map(|v| v * (0.62 + 0.38 * dot(n, az).max(0.0)));
    mix(c, tone, step(0.10, 0.55, k))
}

fn core(dots: &mut [Dot], room: (usize, usize, usize), g: &Globe, at: V, r: f32, t: f32, bright: f32) {
    circle(dots, room, (at[0], at[1]), r * 1.38, |dot_, dx, dy| {
        let l = dx.hypot(dy) / r;
        if l > 1.0 {
            let k = ((1.38 - l) / 0.38).clamp(0.0, 1.0).powi(3) * 0.55 * bright;
            dot_.shine([k, 0.42 * k, 0.10 * k], at[2]);
        }
        let a = ((1.0 - l) * r + 0.5).clamp(0.0, 1.0);
        let h = (1.0 - l * l).max(0.0).sqrt();
        let z = at[2] + h * r;
        if a <= 0.0 || dot_.a > 0.99 && dot_.z > z {
            return;
        }
        // Currents drift over it, with dark plates of crust between them.
        let p = [dx / r + t * 0.05, -dy / r + 0.03 * (t * 0.7).sin(), h + t * 0.03];
        let bend = g.dust(p, 0.55);
        let p = [p[0] + bend * 0.5, p[1] - bend * 0.4, p[2]];
        let (a1, a2) = (g.dust(p, 1.1), g.dust(p, 2.7));
        let seam = 1.0 - ((a1 - 0.5).abs() * 7.0).min(1.0);
        let k = 0.36 + 0.30 * (a2 - 0.5) + 0.52 * seam * seam + 0.16 * h;
        dot_.put(lava(k.clamp(0.05, 1.0)).map(|v| v * bright * (0.72 + 0.4 * h)), a, z);
    });
}

fn facet(dots: &mut [Dot], (w, y0, rows): (usize, usize, usize), p: [V; 3], c: V) {
    let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if area.abs() < 0.01 {
        return;
    }
    let of = |i: usize| (p[0][i].min(p[1][i]).min(p[2][i]), p[0][i].max(p[1][i]).max(p[2][i]));
    let ((x0, x1), (ya, yb)) = (of(0), of(1));
    for row in (ya - y0 as f32).max(0.0) as usize..((yb + 1.0 - y0 as f32).max(0.0) as usize).min(rows) {
        for x in x0.max(0.0) as usize..((x1 + 1.0).max(0.0) as usize).min(w) {
            let q = (x as f32 + 0.5, (y0 + row) as f32 + 0.5);
            let e = |a: V, b: V| ((b[0] - a[0]) * (q.1 - a[1]) - (q.0 - a[0]) * (b[1] - a[1])) / area;
            let (u, v, k) = (e(p[1], p[2]), e(p[2], p[0]), e(p[0], p[1]));
            if u >= 0.0 && v >= 0.0 && k >= 0.0 {
                let d = &mut dots[row * w + x];
                let z = u * p[0][2] + v * p[1][2] + k * p[2][2];
                if z >= d.z || d.a < 0.99 {
                    d.put(c, 1.0, z);
                }
            }
        }
    }
}

fn spark(dots: &mut [Dot], room: (usize, usize, usize), at: V, r: f32, c: V, bright: f32) {
    circle(dots, room, (at[0], at[1]), r * 3.0, |d, dx, dy| {
        let l = dx.hypot(dy) / r;
        let k = ((1.4 - l).clamp(0.0, 1.0) + 0.22 * (1.0 - l / 3.0).max(0.0).powi(2)) * bright;
        d.shine(c.map(|v| v * k), at[2]);
    });
}

/// A small broken-off stone, as triangles that are lit already.
pub fn stone(things: &mut Vec<Thing>, at: V, size: f32, turn: Turn, pick: u32, heat: f32, bright: f32, light: V) {
    let n = 5 + (pick % 3) as usize;
    let h = |i: usize, k: i32| hash(pick as i32, i as i32, k, 1);
    let ring: Vec<V> = (0..n)
        .map(|i| {
            let (s, c) = ((i as f32 + 0.6 * h(i, 0)) / n as f32 * TAU).sin_cos();
            let r = 0.65 + 0.5 * h(i, 1);
            [c * r, 0.5 * h(i, 2) - 0.25, s * r]
        })
        .collect();
    let (up, low) = ([0.2 * h(0, 3), 0.45 + 0.4 * h(1, 3), 0.1], [0.1, -0.5 - 0.4 * h(2, 3), 0.15 * h(3, 3)]);
    // Some still carry a bit of grass or sea.
    let skin = match pick / 7 % 5 {
        0 => rgb(0x6fae38),
        1 => rgb(0x2f86c8),
        _ => rgb(0x8a6246),
    };
    let mut side = |p: [V; 3], color: V, hot: f32| {
        let [a, b, c] = p.map(|v| turn.out(v));
        let mut normal = unit(cross(add(b, a, -1.0), add(c, a, -1.0)));
        if dot(normal, add(add(a, b, 1.0), c, 1.0)) < 0.0 {
            normal = normal.map(|v| -v);
        }
        if normal[2] > 0.0 {
            let day = 0.12 + 1.0 * dot(normal, light).max(0.0);
            let c: V = std::array::from_fn(|i| ((color[i] * day * (1.0 - hot) + lava(0.3 + 0.6 * hot)[i] * hot) * bright).min(1.0));
            things.push(Thing::Facet([a, b, turn.out(p[2])].map(|p| [at[0] + p[0] * size, at[1] - p[1] * size, at[2] + p[2] * size]), c));
        }
    };
    for i in 0..n {
        let j = (i + 1) % n;
        side([up, ring[i], ring[j]], skin, heat * 0.5);
        side([low, ring[i], ring[j]], rgb(0x4c3228), (heat * (0.7 + 0.6 * h(i, 5))).min(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::paint::Paint;

    fn whole(x: f32, y: f32, r: f32, turn: Turn) -> Ball {
        Ball { at: [x, y, 0.0], r, turn, piece: None, drift: 0.4, air: 1.0, heat: 0.0, burnt: 0.0, fire: ([0.0, 0.0, 1.0], 0.0), bright: 1.0 }
    }
    fn tilted(a: f32) -> Turn {
        Turn::about([1.0, 0.0, 0.0], 0.42).after(Turn::about([0.0, 0.0, 1.0], -0.2)).after(Turn::about([0.0, 1.0, 0.0], a))
    }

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
    fn turns_go_there_and_back() {
        let t = tilted(1.3).after(Turn::about([0.3, 0.5, -0.4], 2.0));
        let v = [0.3, -0.7, 0.2];
        let w = t.back(t.out(v));
        assert!((0..3).all(|i| (v[i] - w[i]).abs() < 1e-5));
        assert!((dot(t.out(v), t.out(v)) - dot(v, v)).abs() < 1e-5);
    }

    #[test]
    fn the_pieces_make_a_whole_globe() {
        let g = Globe::new(64, 3);
        let mut rng = Rng::new(5);
        for _ in 0..4000 {
            let p = [0; 3].map(|_| rng.range(-0.55, 0.55));
            let inside = g.pieces.iter().filter(|k| k.cuts.iter().all(|c| dot(p, c.0) <= c.1)).count();
            assert_eq!(inside, 1, "{inside} pieces share {p:?}");
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        let t = std::time::Instant::now();
        let g = Globe::new(384, 3);
        println!("made in {} ms", t.elapsed().as_millis());
        let mut s = Stage::new();
        let t = std::time::Instant::now();
        s.draw(1600, 800, &g, vec![Thing::Ball(whole(400.0, 400.0, 330.0, tilted(-0.35))), Thing::Ball(whole(1200.0, 400.0, 330.0, tilted(1.5)))]);
        println!("two globes of 660 pixels in {} ms", t.elapsed().as_millis());
        let show = |s: &Stage, name: &str| {
            let mut p = Paint::new(1600, 800, 1.0);
            p.picture([0.0, 0.0, 1600.0, 800.0], (1600, 800), &s.out, false);
            p.save(name);
        };
        show(&s, "globe");
        // The same one broken open.
        let mut things = vec![Thing::Core([800.0, 400.0, 0.0], 130.0, 3.0, 1.0)];
        for (i, k) in g.pieces.iter().enumerate() {
            let turn = tilted(-0.35);
            let m = turn.out(k.mid);
            let turn = Turn::about([m[1], 0.3, m[0]], 0.35).after(turn);
            let to = add(m.map(|v| v * 250.0 * 1.85), turn.out(k.mid), -250.0);
            things.push(Thing::Ball(Ball {
                at: [800.0 + to[0], 400.0 - to[1], to[2]],
                piece: Some(i),
                heat: 1.0,
                air: 0.0,
                burnt: 0.4,
                fire: (unit([-m[0], -m[1], -m[2]]), 0.7),
                ..whole(0.0, 0.0, 250.0, turn)
            }));
        }
        let t = std::time::Instant::now();
        s.draw(1600, 800, &g, things);
        println!("{} pieces in {} ms", g.pieces.len(), t.elapsed().as_millis());
        show(&s, "pieces");
        s.draw(
            1600,
            800,
            &g,
            vec![
                Thing::Ball(Ball { heat: 1.0, burnt: 0.6, air: 0.2, ..whole(400.0, 400.0, 330.0, tilted(-0.35)) }),
                Thing::Ball(Ball { heat: 0.4, burnt: 0.2, air: 0.6, ..whole(1200.0, 400.0, 330.0, tilted(-0.35)) }),
            ],
        );
        show(&s, "heal");
    }
}
