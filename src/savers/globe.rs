//! A cartoon Earth: carved land with sandy cliffs, green tops, trees and mountains, a glossy sea,
//! drifting clouds, a thin shell of air, and towns that light up at night. It is worked out once as a
//! relief on the six sides of a cube, and then drawn as a solid ball with light and shadow. Egypt is
//! there a second time with much more detail, for the view from close by.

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
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}
pub fn rgb(v: u32) -> V {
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
    pub fn rows(self) -> [V; 3] {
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

/// Around Egypt the coasts are drawn more exactly: Africa, Asia, Cyprus and Crete.
const SHORES: [&[(f32, f32)]; 4] = [
    &[
        (8.0, 33.2),
        (11.0, 33.5),
        (15.2, 32.3),
        (18.0, 30.4),
        (20.0, 31.0),
        (20.0, 32.2),
        (21.6, 32.9),
        (23.1, 32.6),
        (24.1, 32.0),
        (25.1, 31.6),
        (26.2, 31.55),
        (27.3, 31.3),
        (28.5, 31.05),
        (29.4, 30.9),
        (29.9, 31.2),
        (30.4, 31.47),
        (31.1, 31.6),
        (31.9, 31.53),
        (32.3, 31.27),
        (32.55, 29.95),
        (32.35, 29.55),
        (32.7, 28.95),
        (33.15, 28.15),
        (33.6, 27.6),
        (33.85, 27.15),
        (34.3, 26.1),
        (34.9, 25.0),
        (35.45, 24.1),
        (35.75, 23.9),
        (35.55, 23.2),
        (36.3, 22.6),
        (36.9, 22.0),
        (37.2, 21.0),
        (37.15, 19.6),
        (37.4, 18.8),
        (38.5, 18.0),
        (39.5, 15.5),
        (43.0, 12.0),
        (43.0, 5.0),
        (8.0, 5.0),
    ],
    &[
        (32.3, 31.27),
        (33.1, 31.1),
        (33.8, 31.13),
        (34.25, 31.3),
        (34.65, 31.85),
        (34.95, 32.8),
        (35.2, 33.2),
        (35.5, 33.9),
        (35.95, 34.6),
        (35.85, 35.6),
        (36.15, 36.6),
        (35.5, 36.6),
        (34.6, 36.75),
        (33.7, 36.15),
        (32.4, 36.1),
        (30.7, 36.85),
        (29.7, 36.2),
        (28.2, 36.7),
        (27.4, 37.0),
        (26.8, 38.3),
        (27.0, 41.0),
        (60.0, 41.0),
        (60.0, 22.0),
        (57.0, 19.0),
        (52.0, 15.5),
        (45.0, 12.8),
        (43.3, 12.7),
        (42.7, 15.0),
        (42.0, 17.0),
        (40.8, 19.2),
        (39.2, 21.3),
        (39.0, 22.3),
        (38.2, 23.8),
        (37.2, 25.0),
        (36.5, 26.1),
        (35.7, 27.4),
        (35.15, 28.05),
        (34.66, 28.05),
        (34.84, 28.9),
        (35.0, 29.52),
        (34.88, 29.5),
        (34.62, 28.9),
        (34.45, 28.0),
        (34.25, 27.75),
        (33.65, 28.2),
        (33.2, 28.75),
        (32.75, 29.4),
        (32.6, 29.93),
    ],
    &[(32.3, 35.05), (32.4, 34.7), (33.0, 34.6), (33.7, 34.95), (34.05, 35.0), (33.95, 35.3), (34.55, 35.65), (33.6, 35.38), (32.9, 35.4)],
    &[(23.55, 35.5), (23.6, 35.25), (24.8, 34.95), (26.2, 35.0), (26.3, 35.25), (25.7, 35.3), (25.1, 35.35), (24.2, 35.55)],
];
/// The Nile from Khartoum to Cairo, and its two arms through the delta.
const NILE: [(f32, f32); 38] = [
    (32.5, 15.6),
    (33.4, 16.7),
    (33.95, 17.7),
    (33.3, 19.5),
    (32.3, 18.9),
    (31.8, 18.5),
    (30.7, 18.1),
    (30.5, 19.2),
    (30.4, 19.9),
    (30.4, 20.6),
    (31.0, 21.3),
    (31.3, 21.9),
    (31.7, 22.35),
    (32.3, 22.7),
    (32.85, 23.3),
    (32.88, 24.0),
    (32.95, 24.5),
    (32.87, 24.98),
    (32.55, 25.3),
    (32.62, 25.7),
    (32.8, 26.0),
    (32.7, 26.18),
    (32.3, 26.03),
    (31.95, 26.25),
    (31.7, 26.55),
    (31.35, 26.95),
    (31.18, 27.2),
    (30.9, 27.6),
    (30.75, 28.1),
    (30.82, 28.6),
    (30.95, 28.9),
    (31.1, 29.1),
    (31.22, 29.4),
    (31.25, 29.7),
    (31.22, 29.95),
    (31.235, 30.05),
    (31.21, 30.12),
    (31.13, 30.19),
];
const ROSETTA: [(f32, f32); 6] = [(31.13, 30.19), (30.86, 30.45), (30.78, 30.8), (30.65, 31.1), (30.52, 31.3), (30.38, 31.46)];
const DAMIETTA: [(f32, f32); 7] = [(31.13, 30.19), (31.2, 30.45), (31.22, 30.75), (31.38, 31.03), (31.6, 31.2), (31.72, 31.4), (31.84, 31.52)];
const DELTA: [(f32, f32); 10] =
    [(31.2, 29.98), (30.75, 30.35), (30.25, 30.75), (29.98, 31.12), (30.4, 31.4), (31.1, 31.52), (31.85, 31.45), (32.15, 31.1), (31.95, 30.65), (31.55, 30.3)];
type Path = &'static [(f32, f32)];
/// Chains of mountains: how wide and how high they are, and where they run.
const CHAINS: [(f32, f32, Path); 5] = [
    (0.95, 0.024, &[(32.9, 28.6), (33.4, 27.2), (33.9, 26.0), (34.6, 24.6), (35.2, 23.2), (36.4, 21.6), (36.6, 19.0)]),
    (0.72, 0.034, &[(33.85, 28.75), (34.05, 28.45), (34.2, 28.2)]),
    (1.15, 0.027, &[(35.6, 29.4), (36.4, 27.8), (38.0, 25.4), (39.6, 22.6), (41.2, 19.8)]),
    (0.5, 0.020, &[(35.6, 32.9), (35.9, 33.8), (36.2, 34.6)]),
    (1.2, 0.032, &[(28.5, 37.6), (31.0, 37.3), (34.0, 37.4), (37.0, 38.0)]),
];
/// Green places in the desert: middle and size.
const OASES: [(f32, f32, f32); 6] = [(30.72, 29.33, 0.30), (25.5, 29.2, 0.13), (28.9, 28.25, 0.12), (28.0, 27.05, 0.10), (29.0, 25.55, 0.17), (30.6, 25.3, 0.14)];
/// Towns: where they are, how wide, and how many lights they have.
const CITIES: [(f32, f32, f32, f32); 31] = [
    (29.93, 31.17, 0.075, 420.0),
    (31.0, 30.79, 0.04, 130.0),
    (31.38, 31.04, 0.04, 130.0),
    (31.5, 30.58, 0.04, 120.0),
    (32.28, 31.25, 0.03, 110.0),
    (32.27, 30.6, 0.035, 90.0),
    (32.53, 29.98, 0.035, 120.0),
    (30.84, 29.31, 0.05, 110.0),
    (31.1, 29.07, 0.03, 60.0),
    (30.75, 28.1, 0.035, 80.0),
    (31.18, 27.18, 0.04, 100.0),
    (31.7, 26.56, 0.035, 80.0),
    (32.72, 26.16, 0.035, 80.0),
    (32.64, 25.7, 0.04, 120.0),
    (32.9, 24.09, 0.04, 100.0),
    (33.81, 27.24, 0.05, 90.0),
    (34.33, 27.92, 0.04, 80.0),
    (27.24, 31.33, 0.03, 40.0),
    (34.45, 31.45, 0.06, 90.0),
    (34.8, 32.05, 0.11, 330.0),
    (35.0, 32.8, 0.05, 90.0),
    (35.9, 31.95, 0.09, 240.0),
    (35.52, 33.88, 0.06, 170.0),
    (36.3, 33.5, 0.07, 170.0),
    (34.98, 29.55, 0.03, 60.0),
    (39.2, 21.5, 0.09, 220.0),
    (39.6, 24.47, 0.06, 120.0),
    (36.57, 28.4, 0.05, 70.0),
    (33.36, 35.17, 0.05, 70.0),
    (32.53, 15.6, 0.09, 180.0),
    (20.1, 32.1, 0.05, 80.0),
];
/// Where the journey starts.
const CAIRO: (f64, f64) = (31.247, 30.052);
/// The middle of the square with more detail, and its half width as a tangent.
const MIDDLE: (f32, f32) = (31.5, 27.5);
const SPAN: f32 = 0.25;

fn wrap(d: f32) -> f32 {
    (d + 540.0).rem_euclid(360.0) - 180.0
}
/// How far a point is from the outline of a shape, in degrees. Positive inside.
fn shore(shape: impl Fn(usize) -> (f32, f32), count: usize, lon: f32, lat: f32) -> f32 {
    let thin = lat.to_radians().cos().max(0.12);
    let (mut near, mut odd) = (f32::MAX, false);
    // Measured from the point itself, so that nothing breaks at the date line.
    let at = |i: usize| {
        let p = shape(i % count);
        (p.0, p.1 - lat)
    };
    let mut a = (wrap(at(0).0 - lon), at(0).1);
    for i in 1..=count {
        let q = at(i);
        let b = (a.0 + wrap(q.0 - at(i - 1).0), q.1);
        if (a.1 > 0.0) != (b.1 > 0.0) && 0.0 < (b.0 - a.0) * (0.0 - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
        near = near.min(from_line((a.0 * thin, a.1), (b.0 * thin, b.1)));
        a = b;
    }
    if odd {
        near
    } else {
        -near
    }
}
/// Distance from the origin to a line between two points.
fn from_line(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let u = (-(a.0 * dx + a.1 * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
    (a.0 + dx * u).hypot(a.1 + dy * u)
}
/// Distance to a winding line, in degrees.
fn from_path(path: &[(f32, f32)], lon: f32, lat: f32) -> f32 {
    let thin = lat.to_radians().cos();
    let at = |p: (f32, f32)| ((p.0 - lon) * thin, p.1 - lat);
    path.windows(2).map(|s| from_line(at(s[0]), at(s[1]))).fold(f32::MAX, f32::min)
}

/// Distance to the coast in degrees. Positive on land.
fn coast(lon: f32, lat: f32) -> f32 {
    let thin = lat.to_radians().cos().max(0.12);
    let mut best = -90f32;
    for (n, shape) in LAND.iter().enumerate() {
        let d = shore(|i| (shape[i].0 as f32, shape[i].1 as f32), shape.len(), lon, lat);
        best = if n + 1 == LAND.len() { best.min(-d) } else { best.max(d + 1.0) };
    }
    for (x, y, r) in ISLES {
        best = best.max(r as f32 - (wrap(x as f32 - lon) * thin).hypot(y as f32 - lat));
    }
    // Land around the south pole.
    best.max(-66.0 - lat + 3.0 * (lon.to_radians() * 3.0).sin())
}
/// The same around Egypt, more exactly.
fn near_coast(lon: f32, lat: f32) -> f32 {
    SHORES.iter().map(|s| shore(|i| s[i], s.len(), lon, lat)).fold(f32::MIN, f32::max)
}

pub fn hash(x: i32, y: i32, z: i32, n: u32) -> f32 {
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
pub fn cell(p: V, k: f32) -> (f32, V, f32) {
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

/// Egypt and what is around it, on a flat square that touches the globe there.
struct Square {
    east: V,
    north: V,
    up: V,
    n: usize,
    high: Vec<f32>,
    skin: Vec<Skin>,
}

/// A light in a town, as its way from the lamp where the journey starts.
pub struct Lamp {
    pub off: V,
    pub power: f32,
    /// A random number that makes it different.
    pub pick: f32,
}

pub struct Globe {
    n: usize,
    high: Vec<f32>,
    skin: Vec<Skin>,
    crest: Vec<f32>,
    puffs: Vec<u8>,
    grain: Vec<u8>,
    square: Square,
    pub lamps: Vec<Lamp>,
}

/// Side of the small block of noise that repeats.
const GRAIN: usize = 32;

pub fn point(face: usize, u: f32, v: f32) -> V {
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
pub fn side(d: V) -> (usize, f32, f32) {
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
pub fn fill<T: Send>(list: &mut [T], f: impl Fn(usize) -> T + Sync) {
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

impl Square {
    fn new() -> Square {
        let up = toward(MIDDLE.0, MIDDLE.1);
        let east = unit(cross([0.0, 1.0, 0.0], up));
        Square { east, north: cross(up, east), up, n: 0, high: vec![], skin: vec![] }
    }
    /// How much a point belongs to it, from 0 to 1. It has no visible edge.
    fn share(&self, d: V) -> f32 {
        let w = dot(d, self.up);
        if w < 0.8 {
            return 0.0;
        }
        let far = (dot(d, self.east) / w).hypot(dot(d, self.north) / w) / SPAN;
        if far > 1.0 {
            return 0.0;
        }
        1.0 - step(0.50, 0.97, far + (cloud(d, 14.0) - 0.5) * 0.28 * step(0.0, 0.2, 1.0 - far))
    }
    fn at(&self, i: usize) -> V {
        let k = |i: usize| ((i as f32 + 0.5) / self.n as f32 * 2.0 - 1.0) * SPAN;
        unit(add(add(self.up, self.east, k(i % self.n)), self.north, k(i / self.n)))
    }
    /// The four points around a place: the first of them, and how far past it. None outside.
    fn four(&self, u: f32, v: f32) -> Option<(usize, f32, f32)> {
        let k = |x: f32| (x / SPAN * 0.5 + 0.5) * self.n as f32 - 0.5;
        let (x, y, end) = (k(u), k(v), self.n as f32 - 1.01);
        if !(x >= 0.0 && y >= 0.0 && x < end && y < end) {
            return None;
        }
        let (i, j) = (x as i32, y as i32);
        Some((j as usize * self.n + i as usize, x - i as f32, y - j as f32))
    }
    fn rise(&self, (i, f, g): (usize, f32, f32)) -> f32 {
        let h = &self.high[i..];
        (h[0] * (1.0 - f) + h[1] * f) * (1.0 - g) + (h[self.n] * (1.0 - f) + h[self.n + 1] * f) * g
    }
    /// Follows a ray down to the ground: how far it goes, and where it ends. pixel is the size of one.
    /// hint is where the ray next to it ended, which saves most of the way.
    fn march(&self, o: V, z: V, pixel: f32, hint: f32) -> Option<(f32, (usize, f32, f32))> {
        let rr = dot(o, o);
        let top = ((1.0 + HILLS) * (1.0 + HILLS) - rr).max(0.0).sqrt();
        let mut t = top.min(hint + pixel * 5.0);
        let of = |v: V| [dot(v, self.east), dot(v, self.north), dot(v, self.up)];
        let (o, z) = (of(o), of(z));
        let mut last = (t, 1f32);
        for i in 0..28 {
            let w = 1.0 / (o[2] + z[2] * t).max(0.1);
            let four = self.four((o[0] + z[0] * t) * w, (o[1] + z[1] * t) * w)?;
            let gap = (rr + t * t).sqrt() - 1.0 - self.rise(four);
            if gap <= 0.0 && i == 0 && t < top {
                // Something high begins here.
                t = top;
                last = (t, 1.0);
                continue;
            }
            if gap <= pixel * 0.3 {
                return Some((t + (last.0 - t) * (-gap / (last.1 - gap).max(1e-6)).clamp(0.0, 1.0), four));
            }
            last = (t, gap);
            t -= (gap * 0.85).max(pixel * 0.8);
        }
        let w = 1.0 / (o[2] + z[2] * t).max(0.1);
        self.four((o[0] + z[0] * t) * w, (o[1] + z[1] * t) * w).map(|f| (t, f))
    }
}
impl Square {
    /// Works out which way the ground faces, and how much light reaches it.
    fn light(&mut self) {
        let n = self.n as i32;
        let pixel = 2.0 * SPAN / n as f32;
        let mut more = vec![(V::default(), 0f32); self.high.len()];
        let high = &self.high;
        let at = |x: i32, y: i32| high[(y.clamp(0, n - 1) * n + x.clamp(0, n - 1)) as usize];
        fill(&mut more, |i| {
            let (x, y) = (i as i32 % n, i as i32 / n);
            let (gx, gy) = ((at(x + 1, y) - at(x - 1, y)) / (2.0 * pixel), (at(x, y + 1) - at(x, y - 1)) / (2.0 * pixel));
            let me = at(x, y);
            let shut: f32 = (0..12)
                .map(|k| {
                    let (s, c) = (k as f32 * TAU / 12.0).sin_cos();
                    let r = [3.0, 9.0, 6.0][k % 3];
                    ((at(x + (c * r) as i32, y + (s * r) as i32) - me) / (r * pixel)).clamp(0.0, 1.0)
                })
                .sum();
            (unit(add(add(self.up, self.east, -gx.clamp(-2.2, 2.2)), self.north, -gy.clamp(-2.2, 2.2))), 1.0 - 0.8 * (shut / 6.0).min(1.0))
        });
        for (s, (normal, open)) in self.skin.iter_mut().zip(more) {
            s[NORMAL..OPEN].copy_from_slice(&normal.map(|v| (v * 127.0 + 128.0) as u8));
            s[OPEN] = (open * 255.0) as u8;
        }
    }
}
/// The highest anything sticks out there.
const HILLS: f32 = 0.045;

impl Globe {
    /// n is the number of points along one side of the cube, and close along a side of the square.
    pub fn new(n: usize, close: usize, seed: u64) -> Globe {
        let n = n.div_ceil(BLOCK) * BLOCK;
        let mut rng = Rng::new(seed);
        let sea = Coast::new();
        let mut square = Square::new();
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
            if square.share(d) > 0.0 {
                continue;
            }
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
        fill(&mut raw, |i| carve(at(i), &sea, &square, &peaks, &trees, &homes, &towns));
        let (high, skin): (Vec<f32>, Vec<Skin>) = raw.into_iter().unzip();
        // Steps between flat faces would show the single points, so they get a little softer.
        let sharp = high;
        let mut high = vec![0.0; sharp.len()];
        fill(&mut high, |i| {
            let (x, y) = (i % n, i / n % n);
            if x == 0 || y == 0 || x + 1 == n || y + 1 == n {
                return sharp[i];
            }
            let row = |i: usize| sharp[i - 1] + 2.0 * sharp[i] + sharp[i + 1];
            (row(i - n) + 2.0 * row(i) + row(i + n)) / 16.0
        });
        // The square once more, with all details.
        square.n = close;
        let mut raw = vec![(0f32, Skin::default()); close * close];
        fill(&mut raw, |i| carve(square.at(i), &sea, &square, &peaks, &trees, &homes, &towns));
        let (tall, near): (Vec<f32>, Vec<Skin>) = raw.into_iter().unzip();
        (square.high, square.skin) = (tall, near);
        square.light();
        let lamps = lamps(if n >= 200 { 1.0 } else { 0.25 }, &mut rng);
        let mut g = Globe { n, high, skin, crest: vec![], puffs: vec![], grain: vec![], square, lamps };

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
        g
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
    pub fn dust(&self, p: V, k: f32) -> f32 {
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
    fn march(&self, o: V, z: V, from: f32, end: f32, pixel: f32) -> Result<f32, f32> {
        let rr = dot(o, o);
        let blocks = self.n / BLOCK;
        let (mut t, mut last, mut miss) = (from, (from, 1f32), 9f32);
        let (least, small) = ((pixel * 0.35).max(0.0004), (pixel * 0.9).max(if rr > 0.9 { 0.0050 } else { 0.0022 }));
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
                if gap <= least {
                    // A little back to where it really crossed.
                    return Ok(t + (last.0 - t) * (-gap / (last.1 - gap).max(1e-5)).clamp(0.0, 1.0));
                }
                miss = miss.min(gap);
                last = (t, gap);
                (gap * (0.55 + 0.35 * (t / l).max(0.0))).max(small)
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

pub fn toward(lon: f32, lat: f32) -> V {
    let ((a, b), (c, d)) = (lon.to_radians().sin_cos(), lat.to_radians().sin_cos());
    [a * d, c, b * d]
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

fn carve(d: V, sea: &Coast, square: &Square, peaks: &[Spot], trees: &[Spot], homes: &[Spot], towns: &[Spot]) -> (f32, Skin) {
    let (lon, lat) = place(d);
    let wobble = (cloud(d, 13.0) - 0.5) * 3.4 + (cloud(d, 34.0) - 0.5) * 1.2;
    let mut land = sea.at(lon, lat) + wobble;
    // Around Egypt everything is finer.
    let close = square.share(d);
    if close > 0.0 {
        let fine = near_coast(lon, lat) + (cloud(d, 260.0) - 0.5) * 0.16 + (cloud(d, 700.0) - 0.5) * 0.06;
        land += (fine - land) * close;
    }
    let pack = |high: f32, color: V, gloss: f32, lamp: f32| {
        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let c = color.map(b);
        (high, [c[0], c[1], c[2], b(gloss), 0, 0, 0, 0, b(lamp), 0, 0, 0])
    };
    let snow = step(64.0, 70.0, lat.abs() + wobble);
    if land < 0.0 {
        // Deep blue far out, turquoise shallows, and a pale line of surf along the coast.
        let land = land * (1.0 + 10.0 * close);
        let deep = step(1.5, 17.0, -land + (cloud(d, 5.0 + 25.0 * close) - 0.5) * 5.0);
        let mut c = mix(mix(rgb(0x2fb0dc), rgb(0x1b78c8), step(0.0, 0.45, deep)), rgb(0x0f4796), step(0.35, 1.0, deep));
        // Large flat waves, and a hint of the seams between the parts of a toy globe.
        let mut high = 0.006 * cloud(d, 9.0) + 0.002 * cloud(d, 27.0);
        let near = |v: f32, by: f32| ((v / by + 0.5).rem_euclid(1.0) - 0.5).abs() * by;
        let seam = near(lat, 30.0).min(if lat.abs() < 75.0 { near(lon, 30.0) * lat.to_radians().cos() } else { 9.0 });
        let groove = (1.0 - step(0.0, 0.9, seam)) * (1.0 - close);
        high -= 0.0016 * groove;
        c = mix(c, c.map(|v| v * 0.8), groove * 0.5);
        let surf = -land + (cloud(d, 17.0 + 80.0 * close) - 0.5) * 2.6;
        let foam = (1.0 - step(0.5, 0.95, surf)).max((1.0 - step(0.0, 0.3, (surf - 1.9).abs())) * 0.55 * step(0.42, 0.6, cloud(d, 9.0)));
        c = mix(c, rgb(0xd6f1fa), foam * 0.85);
        return pack(high + 0.003 * foam, mix(c, rgb(0xe8f4ff), snow * 0.75), 1.0 - 0.6 * foam - 0.3 * snow, 0.0);
    }
    let fine = (close > 0.0).then(|| egypt(d, lon, lat, land));
    if let (Some((high, color, gloss, lamp)), true) = (fine, close >= 1.0) {
        return pack(high, color, gloss, lamp);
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
    if let Some((h, color, g, l)) = fine {
        let blend = |a: f32, b: f32| a + (b - a) * close;
        return pack(blend(high, h), mix(c, color, close), blend(gloss, g), blend(lamp, l));
    }
    pack(high, c, gloss, lamp)
}

/// The land around the Nile: height, colour, how much it shines, and its lights.
fn egypt(d: V, lon: f32, lat: f32, land: f32) -> (f32, V, f32, f32) {
    let n = |k: f32| cloud(d, k);
    let fold = |k: f32| 1.0 - (cloud(d, k) * 2.0 - 1.0).abs();
    let (soft, fine, tiny) = (n(75.0), n(230.0), n(620.0));
    // Long dunes in the west run from north to south, a little across.
    let (along, across) = (lat + lon * 0.28, lon - lat * 0.28);
    let dune = cloud([across * 5.5 + (n(60.0) - 0.5) * 2.2, along * 0.55, 3.0], 1.0) * 0.65 + cloud([across * 13.0 + fine, along * 1.3, 8.0], 1.0) * 0.35;
    let west = step(31.6, 28.2, lon) * step(33.0, 30.5, lat);
    let mut high = 0.0085 + 0.0030 * (n(24.0) - 0.5) + 0.0011 * (soft - 0.5) + 0.0004 * (fine - 0.5) + 0.0011 * (dune - 0.5) * west;
    let mut c = mix(rgb(0xd9a05a), rgb(0xf2cd8a), soft * 0.6 + fine * 0.4);
    c = mix(c, mix(rgb(0xc98a45), rgb(0xffe0a2), step(0.3, 0.7, dune)), west * 0.75);
    // Pale limestone on both sides of the valley, cut by dry rivers.
    let pale = step(3.2, 0.6, (lon - 31.0).abs()) * step(25.0, 26.5, lat) * step(30.8, 29.6, lat);
    let wadi = fold(42.0) * 0.6 + fold(110.0) * 0.4;
    c = mix(c, mix(rgb(0xb98a58), rgb(0xf0d9ae), step(0.45, 0.85, 1.0 - wadi) * 0.7 + 0.3 * tiny), pale * 0.6);
    high -= 0.0035 * step(0.72, 0.93, wadi) * pale;
    let mut gloss = 0.05;
    for (wide, tall, path) in CHAINS {
        let k = 1.0 - from_path(path, lon, lat) / (wide * (0.35 + 0.7 * n(30.0) + 0.5 * soft));
        if k > 0.0 {
            let ridge = fold(50.0) * 0.45 + fold(125.0) * 0.33 + fold(300.0) * 0.22;
            let h = tall * 0.62 * step(0.0, 0.85, k) * (0.1 + 0.95 * ridge * ridge);
            high = high.max(0.005 + h);
            let rock = mix(rgb(0x7d4b2e), rgb(0xd99a63), ridge * 0.75 + tiny * 0.25);
            c = mix(c, if tall > 0.033 { mix(rock, rgb(0xa4502c), 0.35) } else { rock }, step(0.0, 0.35, k) * 0.9);
        }
    }
    // The north is green, and a strip along the eastern coast of the Mediterranean.
    let north = step(33.9, 35.0, lat + (soft - 0.5) * 1.2).max(step(31.2, 32.3, lat) * step(1.1, 0.35, (lon - 35.2).abs() + (soft - 0.5) * 0.5));
    if north > 0.0 {
        c = mix(c, mix(rgb(0x4e8f34), rgb(0xa9b552), fine * 0.7 + 0.3 * soft), north * step(0.25, 0.6, n(120.0) + 0.15) * 0.85);
    }
    // A steep edge along the sea.
    high *= 0.25 + 0.75 * step(0.0, 0.10, land);
    c = mix(rgb(0xf3dca6), c, step(0.0, 0.09, land));

    // The valley, the delta and the oases.
    let river = from_path(&NILE, lon, lat);
    let arms = from_path(&ROSETTA, lon, lat).min(from_path(&DAMIETTA, lon, lat));
    let rag = (fine - 0.5) * 0.07 + (tiny - 0.5) * 0.03;
    let wide = 0.025 + 0.11 * step(24.6, 26.6, lat) + 0.03 * step(27.5, 29.0, lat);
    let mut green = step(wide * 1.12, wide * 0.92, river + rag) * step(23.2, 24.2, lat).max(step(21.0, 19.5, lat) * 0.6);
    green = green.max(step(-0.03, 0.05, shore(|i| DELTA[i], DELTA.len(), lon, lat) + rag));
    for (x, y, r) in OASES {
        let far = ((lon - x) * 0.88).hypot(lat - y);
        green = green.max(step(r * 1.1, r * 0.45, far + rag * (r / 0.3 + 0.4)));
    }
    if green > 0.0 {
        let field = cell(d, 480.0);
        let mut g = mix(rgb(0x2f7d2c), rgb(0x86bd3e), field.0);
        g = mix(g, rgb(0xb7a257), step(0.72, 0.95, field.0) * 0.5);
        g = mix(rgb(0x22602a), g, 0.35 + 0.65 * step(0.02, 0.16, field.2));
        c = mix(c, g, green);
        high += (0.0026 + 0.0004 * field.0 - high) * green;
        gloss = 0.08;
    }
    let lake = step(24.05, 23.7, lat) * step(21.6, 22.0, lat);
    let water = step(1.0, 0.8, (river + (fine - 0.5) * 0.12 * lake) / (0.021 + 0.05 * lake)).max(step(1.0, 0.75, arms / 0.013));
    let canal = step(1.0, 0.7, from_path(&[(32.3, 31.27), (32.32, 30.6), (32.38, 30.3), (32.55, 29.95)], lon, lat) / 0.014);
    let salt = step(0.0, 0.25, 1.0 - ((lon - 35.5) / 0.11).hypot((lat - 31.5) / 0.42)).max(step(0.0, 0.3, 1.0 - ((lon - 30.55) / 0.2).hypot((lat - 29.49) / 0.05)));
    let water = water.max(canal).max(salt);
    if water > 0.0 {
        c = mix(c, mix(rgb(0x1f6fb4), rgb(0x2a93c4), tiny), water);
        high += (0.0008 - high) * water;
        gloss += (0.9 - gloss) * water;
    }
    // A glow of lights along the river and in the delta. The single lamps are drawn on top of it.
    let people = green * step(23.8, 24.3, lat) * step(0.35, 0.75, n(330.0) * 0.6 + n(150.0) * 0.4);
    let mut lamp = 0.22 * people * (1.0 - water);
    for (x, y, r, many) in CITIES.into_iter().chain([(CAIRO.0 as f32, CAIRO.1 as f32, 0.11, 900.0)]) {
        let far = ((lon - x) * 0.88).hypot(lat - y) / (r * 1.7);
        if far < 1.0 {
            lamp += (1.0 - far * far).powi(2) * (0.18 + many / 2200.0) * (0.55 + 0.45 * tiny) * (1.0 - water * 0.8);
        }
    }
    (high, c, gloss, lamp)
}

/// Single lights: streets in Cairo, other towns, and villages along the river.
fn lamps(share: f32, rng: &mut Rng) -> Vec<Lamp> {
    let spot = |lon: f64, lat: f64| {
        let ((a, b), (c, d)) = (lon.to_radians().sin_cos(), lat.to_radians().sin_cos());
        [a * d, c, b * d]
    };
    let home = spot(CAIRO.0, CAIRO.1);
    // The first one is the lamp where everything starts.
    let mut all = vec![Lamp { off: [0.0; 3], power: 1.0, pick: 0.0 }];
    let bell = |r: &mut Rng| (r.unit() + r.unit() + r.unit() + r.unit() - 2.0) * 1.73;
    let mut light = |r: &mut Rng, x: f32, y: f32, much: f32| {
        // x and y are degrees from the first lamp, so that they stay exact.
        let p = spot(CAIRO.0 + x as f64, CAIRO.1 + y as f64);
        let power = much * (0.35 + 0.65 * r.unit().powi(2));
        all.push(Lamp { off: std::array::from_fn(|i| (p[i] - home[i]) as f32), power, pick: r.unit() });
    };
    let wet = |x: f32, y: f32| from_path(&NILE[30..], x + CAIRO.0 as f32, y + CAIRO.1 as f32) < 0.007;
    for i in 0..(230.0 * share) as usize {
        // The first streets run past the lamp where everything starts.
        let (sx, sy) = if i < 3 { (0.0, 0.0) } else { (bell(rng) * 0.085, bell(rng) * 0.075) };
        let quarter = hash((sx * 11.0).floor() as i32, (sy * 11.0).floor() as i32, 5, 3);
        let a = quarter * 1.5 + (i % 2) as f32 * 1.571 + rng.range(-0.03, 0.03);
        let (s, k) = a.sin_cos();
        // Long roads in the middle, short ones further out.
        let (gap, half) = (rng.range(0.0024, 0.0040), 4 + (rng.unit() * 15.0 * (1.0 - sx.hypot(sy) / 0.2).max(0.15)) as i32);
        for j in -half..=half {
            let (x, y) = (sx + k * gap * j as f32 * 1.15 + bell(rng) * 0.0002, sy + s * gap * j as f32 + bell(rng) * 0.0002);
            if (i >= 3 || j != 0) && !wet(x, y) {
                light(rng, x, y, 0.9);
            }
        }
    }
    // The ring road.
    for i in 0..(150.0 * share) as usize {
        let (s, k) = (i as f32 * TAU / (150.0 * share)).sin_cos();
        light(rng, 0.0 + k * 0.155, s * 0.125 - 0.01, 1.0);
    }
    for (x, y, r, many) in CITIES {
        for _ in 0..(many * share) as usize {
            let far = r * (0.35 + 0.65 * rng.unit());
            let (lon, lat) = (x + bell(rng) * far * 1.1, y + bell(rng) * far);
            if near_coast(lon, lat) > 0.0 {
                light(rng, lon - CAIRO.0 as f32, lat - CAIRO.1 as f32, 0.8);
            }
        }
    }
    // Villages, close to each other in the delta and along the valley.
    for _ in 0..(620.0 * share) as usize {
        let (lon, lat) = if rng.unit() < 0.52 {
            (rng.range(29.9, 32.3), rng.range(30.0, 31.5))
        } else {
            let i = 15 + (rng.unit() * 19.99) as usize;
            let (a, b, q) = (NILE[i], NILE[i + 1], rng.unit());
            let side = rng.range(0.03, 0.12) * if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            (a.0 + (b.0 - a.0) * q + side, a.1 + (b.1 - a.1) * q + rng.range(-0.05, 0.05))
        };
        if lat > 30.1 && shore(|i| DELTA[i], DELTA.len(), lon, lat) < 0.0 {
            continue;
        }
        for _ in 0..3 + (rng.unit().powi(2) * 13.0) as usize {
            let (dx, dy) = (bell(rng) * 0.012, bell(rng) * 0.012);
            light(rng, lon - CAIRO.0 as f32 + dx, lat - CAIRO.1 as f32 + dy, 0.55);
        }
    }
    all
}

/// The point on the globe where the journey starts.
pub fn start() -> V {
    toward(CAIRO.0 as f32, CAIRO.1 as f32)
}

/// The globe on the stage.
#[derive(Clone, Copy)]
pub struct Ball {
    /// Middle and radius in pixels of the stage.
    pub at: (f32, f32),
    pub r: f32,
    pub turn: Turn,
    /// Where the sun is.
    pub light: V,
    /// How far the clouds have drifted, and how much of them and of the air there is.
    pub drift: f32,
    pub clouds: f32,
    pub air: f32,
    pub bright: f32,
}

/// The picture of the globe, with nothing around it.
#[derive(Default)]
pub struct Stage {
    pub out: Vec<u32>,
    /// The part of the picture that is not empty: from and to, across and down.
    pub used: [usize; 4],
    rough: Vec<u32>,
}

/// How many threads may draw.
pub fn threads(pixels: usize) -> usize {
    if pixels < 40_000 {
        1
    } else {
        std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 7)
    }
}
pub const BAND: usize = 8;

impl Stage {
    /// Draws it onto w by h pixels, on several threads.
    pub fn draw(&mut self, w: usize, h: usize, g: &Globe, b: &Ball) {
        // The air reaches a little further than the mountains.
        let r = b.r * 1.17;
        let span = |m: f32, n: usize| ((m - r).clamp(0.0, n as f32) as usize, ((m + r).max(0.0) as usize + 2).min(n));
        let ((xa, xb), (ya, yb)) = (span(b.at.0, w), span(b.at.1, h));
        self.used = [xa, xb, ya, yb];
        self.out.resize(w * h, 0);
        self.rough.resize(w * h, 0);
        if xa >= xb || ya >= yb {
            self.used = [0; 4];
            return;
        }
        let eye = Eye::new(g, b);
        let threads = threads((xb - xa) * (yb - ya));
        share_out(threads, self.rough.chunks_mut(BAND * w), |job| {
            while let Some((y0, out)) = job() {
                for (i, row) in out.chunks_mut(w).enumerate() {
                    let y = y0 * BAND + i;
                    row.fill(0);
                    let dy = y as f32 + 0.5 - b.at.1;
                    let half = (r * r - dy * dy).max(0.0).sqrt();
                    let (a, z) = ((b.at.0 - half).max(0.0) as usize, ((b.at.0 + half).ceil().max(0.0) as usize).min(w));
                    let mut hint = 9.0;
                    for (x, o) in row.iter_mut().enumerate().take(z).skip(a) {
                        let (c, a) = eye.see(g, b, x as f32 + 0.5 - b.at.0, dy, &mut hint);
                        let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as i32 as u32;
                        *o = if a <= 0.0 { 0 } else { b(a) << 24 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2]) };
                    }
                }
            }
        });
        // The second round smooths the edges, for which it needs the rows around each row.
        let rough = &self.rough;
        share_out(threads, self.out.chunks_mut(BAND * w), |job| {
            let mut light = [vec![0i16; w], vec![0i16; w], vec![0i16; w]];
            while let Some((y0, out)) = job() {
                for (i, row) in out.chunks_mut(w).enumerate() {
                    let y = y0 * BAND + i;
                    if (ya..yb).contains(&y) {
                        smooth_row(rough, (w, h), y, (xa, xb), row, &mut light);
                    }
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

/// What is the same for every pixel of the globe. Everything is worked out in the space of the globe.
struct Eye {
    right: V,
    up: V,
    out: V,
    sun: V,
    half: V,
    drift: (f32, f32),
    /// How much of the detailed square is used.
    close: f32,
}

impl Eye {
    fn new(g: &Globe, b: &Ball) -> Eye {
        let (right, up, out) = (b.turn.back([1.0, 0.0, 0.0]), b.turn.back([0.0, 1.0, 0.0]), b.turn.back([0.0, 0.0, 1.0]));
        let sun = b.turn.back(b.light);
        // As soon as the points of the globe get larger than the pixels.
        let close = step(0.8, 2.0, b.r * 1.571 / g.n as f32);
        Eye { right, up, out, sun, half: unit(add(sun, out, 1.0)), drift: b.drift.sin_cos(), close }
    }

    /// The colour of a pixel, times its cover, and the cover.
    fn see(&self, g: &Globe, b: &Ball, dx: f32, dy: f32, hint: &mut f32) -> (V, f32) {
        let (sx, sy) = (dx / b.r, -dy / b.r);
        let rr = sx * sx + sy * sy;
        // The air around it, brighter towards the sun.
        let air = || {
            let l = rr.sqrt();
            let k = (1.0 - (l - 1.0) / 0.15).clamp(0.0, 1.0).powi(3);
            let day = step(-0.75, 0.75, (sx * b.light[0] + sy * b.light[1]) / l + b.light[2] * 0.6);
            let k = k * b.air * b.bright * (0.03 + 0.47 * day);
            ([0.22 * k, 0.55 * k, 1.0 * k], (k * 0.6).min(1.0))
        };
        const TOP: f32 = (1.0 + TALL) * (1.0 + TALL);
        if rr >= TOP {
            return air();
        }
        let o = add(self.right.map(|v| v * sx), self.up, sy);
        // The square is much quicker to follow, and nothing on it sticks out far.
        let near = if self.close > 0.0 && rr < 0.98 { g.square.march(o, self.out, 1.0 / b.r, *hint) } else { None };
        *hint = near.map_or(9.0, |n| n.0);
        let (t, cover) = match near {
            Some((t, _)) => (t, 1.0),
            None => {
                let shell = (TOP - rr).sqrt();
                match g.march(o, self.out, shell, if rr < 0.97 { (0.97 - rr).sqrt() } else { -shell.min(0.28) }, 1.0 / b.r) {
                    Ok(t) => (t, 1.0),
                    Err(miss) if miss * b.r < 1.0 => (0.0, 1.0 - miss * b.r),
                    _ => return air(),
                }
            }
        };
        let p = add(o, self.out, t);
        let d = unit(p);
        let mut v = [0f32; 12];
        let mut mix_in = |skin: &[Skin], n: usize, (i, f, h): (usize, f32, f32), much: f32| {
            let s = [&skin[i], &skin[i + 1], &skin[i + n], &skin[i + n + 1]];
            let k = [(1.0 - f) * (1.0 - h), f * (1.0 - h), (1.0 - f) * h, f * h];
            for (s, k) in s.iter().zip(k) {
                for (v, s) in v.iter_mut().zip(*s) {
                    *v += *s as f32 * k * much;
                }
            }
        };
        let mut tall = 0.0;
        // It has no visible edge.
        let fine = near.map_or(0.0, |(_, (i, ..))| {
            let n = g.square.n;
            let rim = (i % n).min(i / n).min(n - 1 - i % n).min(n - 1 - i / n);
            self.close * smooth(rim as f32 / (n as f32 * 0.09))
        });
        if let Some((_, four)) = near {
            mix_in(&g.square.skin, g.square.n, four, fine);
            tall = g.square.rise(four);
        }
        if fine < 1.0 {
            let at = side(d);
            mix_in(&g.skin, g.n, Globe::four(g.n, at), 1.0 - fine);
            if near.is_none() {
                tall = g.rise(at);
            }
        }
        let color = [v[0] / 255.0, v[1] / 255.0, v[2] / 255.0];
        let n = unit([v[NORMAL] - 128.0, v[NORMAL + 1] - 128.0, v[NORMAL + 2] - 128.0]);
        let (gloss, open) = (v[GLOSS] / 255.0, v[OPEN] / 255.0);
        let sun = self.sun;
        let wide = dot(d, sun);
        // A short walk towards the sun finds the shadows of trees, houses and mountains.
        let mut lit = 1.0f32;
        if wide > -0.1 && wide < 0.93 && (open < 0.995 || tall > 0.012) {
            let small = if near.is_some() { 0.3 } else { 1.0 };
            for j in 1..=6 {
                let q = add(p, sun, (j as f32 * j as f32 * 0.0028 + 0.006) * small);
                let l = dot(q, q).sqrt();
                if l > 1.0 + if near.is_some() { HILLS } else { TALL } {
                    break;
                }
                let w = dot(q, g.square.up);
                let ground = match near.and_then(|_| g.square.four(dot(q, g.square.east) / w, dot(q, g.square.north) / w)) {
                    Some(f) => g.square.rise(f),
                    None => g.near(q),
                };
                lit = lit.min(1.0 - (ground + 1.0 - l) * 70.0 / small);
            }
            lit = lit.clamp(0.0, 1.0);
        }
        // Clouds float over it, and throw a shadow of their own.
        let (ds, dc) = self.drift;
        let float = |d: V| [d[0] * dc + d[2] * ds, d[1], d[2] * dc - d[0] * ds];
        let (mut puff, mut under) = (0.0, 0.0);
        if b.clouds > 0.0 {
            puff = g.puff(float(add(d, self.out, 0.03))) * b.clouds;
            under = if wide > -0.1 { g.puff(float(add(d, sun, 0.055))) * b.clouds } else { 0.0 };
        }
        let day = step(-0.12, 0.30, wide) * (0.12 + 0.88 * dot(n, sun).max(0.0)) * (0.22 + 0.78 * lit) * (1.0 - 0.5 * under);
        let up = 0.5 + 0.5 * dot(n, self.up);
        // At night a little blue light is left.
        let sky = (0.05 + 0.15 * step(-0.35, 0.5, wide)) * (0.55 + 0.45 * up) * open;
        // The first and the last light of the day are red.
        let low = step(0.42, 0.02, wide);
        let warm = [1.34 + 0.10 * low, 1.24 - 0.42 * low, 1.06 - 0.72 * low];
        let mut c: V = std::array::from_fn(|i| color[i] * (day * warm[i] + sky * [0.55, 0.78, 1.25][i]) * (0.4 + 0.6 * open));
        let shine = dot(n, self.half).max(0.0);
        let gleam = gloss * day * (0.7 * shine.powi(70) + 0.20 * shine.powi(12));
        c = add(c, [1.0, 0.95 - 0.25 * low, 0.84 - 0.45 * low], gleam);
        // Towns, where the sun has set.
        let dark = 1.0 - step(-0.16, 0.10, wide);
        if dark > 0.0 {
            c = add(c, [1.0, 0.68, 0.28], v[LAMP] / 255.0 * dark * 0.9);
        }
        if puff > 0.0 {
            let thick = g.puff(float(add(add(d, self.out, 0.03), sun, 0.035))) * b.clouds;
            let k = step(-0.15, 0.4, wide) * (0.92 + 0.75 * (puff - thick)).clamp(0.5, 1.15);
            c = mix(c, [0.98 * k + 0.030, (0.98 - 0.2 * low) * k + 0.045, (0.99 - 0.4 * low) * k + 0.085], step(0.05, 0.55, puff) * 0.97);
        }
        // Air in front of it, thickest at the edge.
        let edge = 1.0 - dot(d, self.out).max(0.0);
        c = mix(c, [0.36, 0.66, 1.0].map(|v| v * step(-0.3, 0.6, wide)), edge.powi(3) * 0.62 * b.air);
        let k = b.bright * cover;
        if cover < 1.0 {
            let (glow, a) = air();
            return (add(c.map(|v| v * k), glow, 1.0 - cover), cover + a * (1.0 - cover));
        }
        (c.map(|v| v * k), 1.0)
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
    fn turns_go_there_and_back() {
        let t = Turn::about([1.0, 0.2, 0.0], 1.3).after(Turn::about([0.3, 0.5, -0.4], 2.0));
        let v: V = [0.3, -0.7, 0.2];
        let w = t.back(t.out(v));
        assert!((0..3).all(|i| (v[i] - w[i]).abs() < 1e-5));
        assert!((dot(t.out(v), t.out(v)) - dot(v, v)).abs() < 1e-5);
    }

    #[test]
    fn egypt_is_where_it_belongs() {
        for (lon, lat, land) in [
            (31.25, 30.05, true),
            (30.0, 27.0, true),
            (33.9, 28.7, true),
            (30.0, 32.5, false),
            (33.3, 28.5, false),
            (36.0, 25.0, false),
            (34.74, 28.6, false),
            (33.2, 35.0, true),
            (35.5, 32.0, true),
        ] {
            assert_eq!(near_coast(lon, lat) > 0.0, land, "{lon} {lat}");
        }
        assert!(from_path(&NILE, 32.64, 25.7) < 0.05, "Luxor is not at the Nile");
        let s = Square::new();
        assert_eq!((s.share(start()), s.share(toward(0.0, 50.0))), (1.0, 0.0));
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        let t = std::time::Instant::now();
        let g = Globe::new(384, 960, 3);
        println!("made in {} ms, {} lamps", t.elapsed().as_millis(), g.lamps.len());
        let view = |tilt: f32| Turn::about([1.0, 0.0, 0.0], 27.5f32.to_radians() - tilt).after(Turn::about([0.0, 1.0, 0.0], -31.5f32.to_radians()));
        for (i, (r, tilt, sun)) in [(3600f32, 0.6f32, 0.75f32), (3600.0, 0.6, 0.12), (1500.0, 0.45, 0.6), (420.0, 0.3, 0.7), (9000.0, 0.6, 0.35)].into_iter().enumerate() {
            let turn = view(tilt);
            let m = turn.out(toward(31.5, 28.0));
            let ball = Ball {
                at: (640.0 - m[0] * r, 360.0 + m[1] * r),
                r,
                turn,
                light: unit([sun.cos(), 0.1, sun.sin()]),
                drift: 0.4,
                clouds: if r < 1000.0 { 1.0 } else { 0.0 },
                air: 1.0,
                bright: 1.0,
            };
            let mut s = Stage::default();
            s.draw(1280, 720, &g, &ball);
            let t = std::time::Instant::now();
            (0..10).for_each(|_| s.draw(1280, 720, &g, &ball));
            println!("radius {r} in {} ms", t.elapsed().as_millis() / 10);
            let mut p = Paint::new(1280, 720, 1.0);
            p.picture([0.0, 0.0, 1280.0, 720.0], (1280, 720), &s.out, false);
            p.save(&format!("globe-{i}"));
        }
    }
}
