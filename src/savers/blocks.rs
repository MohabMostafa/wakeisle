//! A world of cubes at night: hills, woods, water and villages lit by torches, seen from a slow
//! flight that never ends. The textures are painted by the code below, sixteen pixels a side.

use std::collections::HashMap;

use super::floating::{Floating, Look};
use super::globe::{add, cloud, dot, unit, V};
use super::scene::Pace;
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, BLACK};
use crate::config::SaverKind;
use crate::rng::Rng;

const SIDE: i32 = 16;
/// The world is this many blocks high.
const TALL: i32 = 48;
const SEA: i32 = 14;
/// The view is turned this far away from where the flight goes, so nothing stays in the middle.
const ASIDE: f32 = 1.05;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
enum B {
    Air,
    Grass,
    Dirt,
    Stone,
    Sand,
    Water,
    Log,
    Leaves,
    Plank,
    Cobble,
    Pane,
    Torch,
    Path,
    Wheat,
    Roof,
    Fence,
    Blossom,
    Tuft,
    Lamp,
    Snow,
}

fn hash(x: i32, y: i32, n: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ n.wrapping_mul(0x9e37_79b9);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}
fn share(x: i32, y: i32, n: u32) -> f32 {
    (hash(x, y, n) >> 8) as f32 / (1u32 << 24) as f32
}
fn rgb(v: u32) -> V {
    [16, 8, 0].map(|s| (v >> s & 255) as f32 / 255.0)
}
fn mix(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// One 16 by 16 picture. face: 0 sides, 1 top, 2 bottom. The last number is how much it shines.
fn paint(b: B, face: usize, x: i32, y: i32) -> ([u8; 3], u8) {
    let r = |n: u32| share(x, y, n + b as u32 * 7 + face as u32);
    // Blotches two pixels wide look more drawn than plain noise.
    let blot = |n: u32| share(x / 2, y / 2, n) * 0.6 + share(x, y, n + 1) * 0.4;
    let pick = |list: &[u32], v: f32| list[((v * list.len() as f32) as usize).min(list.len() - 1)];
    let mut glow = 0;
    let c = match (b, face) {
        (B::Grass, 1) => pick(&[0x4f8a35, 0x5b9a3c, 0x67a844, 0x78b84e], blot(3)),
        (B::Grass, 0) if y < 3 + (share(x, 0, 5) * 3.0) as i32 => pick(&[0x4f8a35, 0x5f9e3e, 0x74b34a], r(1)),
        (B::Grass, _) | (B::Dirt, _) => pick(&[0x5c3f2a, 0x6e4c33, 0x80593b, 0x8f6a48], blot(9)),
        (B::Snow, 0) if y > 4 + (share(x, 0, 6) * 3.0) as i32 => pick(&[0x5c3f2a, 0x6e4c33, 0x80593b], blot(9)),
        (B::Snow, _) => pick(&[0xdfe8f4, 0xeef4fc, 0xfafcff], r(1)),
        (B::Stone, _) => pick(&[0x66666c, 0x74747a, 0x808087, 0x8c8c92], share(x / 3, y, 12) * 0.55 + r(2) * 0.45),
        (B::Sand, _) => pick(&[0xcdb884, 0xd9c690, 0xe4d3a0], r(3)),
        (B::Water, _) => pick(&[0x23539c, 0x2a60ae, 0x3570c0], share(x / 4, y / 2, 13)),
        (B::Log, 1 | 2) => {
            let d = (x - 8).abs().max((y - 8).abs());
            if d > 6 {
                0x4b3420
            } else {
                [0xb08a54, 0x9a7444][d as usize % 2]
            }
        }
        (B::Log, _) => pick(&[0x3c2a1a, 0x4d3722, 0x5f452b], share(x, y / 5, 14) * 0.8 + r(4) * 0.2),
        (B::Leaves, _) => pick(&[0x1f4a20, 0x2b5f29, 0x397734, 0x4c9040], blot(15)),
        (B::Blossom, _) => pick(&[0x9a4a78, 0xc46a98, 0xe492b8, 0xf6bcd4], blot(16)),
        (B::Plank, _) => {
            if y % 4 == 3 || x == (y / 4 * 7 + 3) % 16 {
                0x6b4b2a
            } else {
                pick(&[0x9c7340, 0xab8049, 0xb98d54], share(x / 4, y, 17))
            }
        }
        (B::Roof, _) => {
            if y % 4 == 3 || x == (y / 4 * 5 + 2) % 16 {
                0x3a1a16
            } else {
                pick(&[0x7a3026, 0x8c3b2c, 0x9c4836], share(x / 3, y, 18))
            }
        }
        (B::Cobble, _) => {
            // Round stones: the nearest of a few points.
            let (mut a, mut b, mut who) = (99, 99, 0);
            for i in 0..12 {
                let (px, py) = ((hash(i, 1, 19) % 16) as i32, (hash(i, 2, 19) % 16) as i32);
                let wrap = |d: i32| (d.abs()).min(16 - d.abs());
                let d = wrap(px - x).pow(2) + wrap(py - y).pow(2);
                if d < a {
                    (b, a, who) = (a, d, i);
                } else if d < b {
                    b = d;
                }
            }
            if b - a < 5 {
                0x4a4a50
            } else {
                [0x7a7a80, 0x8a8a90, 0x98989e][who as usize % 3]
            }
        }
        (B::Pane, _) => {
            if x == 0 || y == 0 || x == 15 || y == 15 || x == 7 || y == 7 {
                0x4a3520
            } else {
                glow = 235;
                pick(&[0xffc860, 0xffd47c, 0xffe29a], r(5))
            }
        }
        (B::Path, _) => pick(&[0x8a7348, 0x9a8152, 0xa88e5c], blot(20)),
        (B::Wheat, 1) => pick(&[0x6a4c2e, 0xb89a3c, 0xd4b84c], r(6)),
        (B::Wheat, _) => pick(&[0x7c6a28, 0xb89a3c, 0xdcc458], share(x, y / 4, 21)),
        (B::Fence, _) => pick(&[0x7a5730, 0x8c6538, 0x9c7340], share(x, y / 6, 22)),
        (B::Lamp, _) => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                0x6a4a22
            } else {
                glow = 255;
                pick(&[0xffb84c, 0xffd884, 0xfff0b8], blot(23))
            }
        }
        _ => 0xff00ff,
    };
    ([16, 8, 0].map(|s| (c >> s) as u8), glow)
}

struct Chunk {
    at: (i32, i32),
    torches: Vec<(i32, i32, i32)>,
}

/// A box that is part of a person or an animal: middle, half size, colour, and whether it has a face.
#[derive(Clone, Copy)]
struct Part {
    mid: V,
    half: V,
    color: u32,
    face: u8,
}
struct Walker {
    at: V,
    /// Which way it looks, as sine and cosine.
    turn: (f32, f32),
    parts: Vec<Part>,
    reach: f32,
}

pub struct Eye {
    pub at: V,
    pub yaw: f32,
    pub pitch: f32,
}

pub struct World {
    seed: u32,
    /// Chunks along one side of the part that is kept, a power of two, and how far one can see.
    keep: i32,
    far: f32,
    /// The highest block of every eight by eight columns, and of everything.
    crest: Vec<u8>,
    peak: i32,
    /// How far the sky has turned, and how many are out and about.
    pub turned: f32,
    pub crowd: f32,
    cells: Vec<u8>,
    glow: Vec<u8>,
    /// The highest solid block of every column.
    roof: Vec<u8>,
    chunks: HashMap<(i32, i32), Chunk>,
    art: Vec<([u8; 3], u8)>,
    pub out: Vec<u32>,
}

impl World {
    pub fn new(seed: u32, keep: i32) -> World {
        let mut art = vec![];
        for b in 0..=B::Snow as u8 {
            let b = KINDS[b as usize];
            for face in 0..3 {
                for i in 0..256 {
                    art.push(paint(b, face, i % 16, i / 16));
                }
            }
        }
        let n = (keep * keep * SIDE * SIDE) as usize;
        World {
            seed,
            keep,
            far: keep as f32 * 6.0,
            crest: vec![0; n / 64],
            peak: 0,
            turned: 0.0,
            crowd: 0.5,
            cells: vec![0; n * TALL as usize],
            glow: vec![0; n * TALL as usize],
            roof: vec![0; n],
            chunks: HashMap::new(),
            art,
            out: vec![],
        }
    }

    /// Where a column is kept, and a block in it. The world wraps around, as only a part of it exists.
    fn column(&self, x: i32, z: i32) -> usize {
        let m = self.keep * SIDE - 1;
        ((z & m) * (m + 1) + (x & m)) as usize
    }
    fn spot(&self, x: i32, y: i32, z: i32) -> usize {
        self.column(x, z) * TALL as usize + y as usize
    }
    fn tile(&self, x: i32, z: i32) -> usize {
        let m = self.keep * SIDE / 8 - 1;
        (((z >> 3) & m) * (m + 1) + ((x >> 3) & m)) as usize
    }

    fn high(&self, x: i32, z: i32) -> i32 {
        let s = self.seed as f32 % 97.0;
        let p = |k: f32, o: f32| cloud([x as f32 + o, s, z as f32 - o], k);
        let base = p(0.013, 0.0) * 20.0 + p(0.04, 50.0) * 8.0 + p(0.11, 90.0) * 2.0;
        // Mountains here and there.
        let peak = (p(0.009, 300.0) - 0.62).max(0.0) * 70.0;
        let h = base + 3.0 + peak;
        // Villages stand on level ground.
        match self.village(x, z) {
            Some((vx, vz, vh)) => {
                let d = ((x - vx) as f32).hypot((z - vz) as f32);
                let k = smooth((32.0 - d) / 11.0);
                (h * (1.0 - k) + vh as f32 * k) as i32
            }
            None => h as i32,
        }
        .clamp(2, TALL - 12)
    }
    /// The village whose land this is: its middle and height.
    fn village(&self, x: i32, z: i32) -> Option<(i32, i32, i32)> {
        const GAP: i32 = 76;
        let (cx, cz) = (x.div_euclid(GAP), z.div_euclid(GAP));
        let q = hash(cx, cz, self.seed + 71);
        (!q.is_multiple_of(9)).then(|| (cx * GAP + 31 + (q >> 4) as i32 % 14, cz * GAP + 31 + (q >> 9) as i32 % 14, SEA + 2 + (q >> 14) as i32 % 3))
    }

    fn get(&self, x: i32, y: i32, z: i32) -> B {
        if (0..TALL).contains(&y) {
            KINDS[self.cells[self.spot(x, y, z)] as usize]
        } else {
            B::Air
        }
    }

    /// Makes sure that everything around a place exists.
    pub fn visit(&mut self, x: f32, z: f32) {
        let (cx, cz) = ((x as i32).div_euclid(SIDE), (z as i32).div_euclid(SIDE));
        let half = self.keep / 2;
        let mut fresh = vec![];
        self.chunks.retain(|k, _| (cx - half..cx + half).contains(&k.0) && (cz - half..cz + half).contains(&k.1));
        for i in cx - half..cx + half {
            for j in cz - half..cz + half {
                if !self.chunks.contains_key(&(i, j)) {
                    self.build(i, j);
                    fresh.push((i, j));
                }
            }
        }
        if fresh.is_empty() {
            return;
        }
        self.peak = self.crest.iter().copied().max().unwrap_or(0) as i32;
        // Light spreads from the torches, also from neighbours that were there before.
        let mut lit = std::collections::HashSet::new();
        for (i, j) in fresh {
            for k in 0..9 {
                let key = (i + k % 3 - 1, j + k / 3 - 1);
                if lit.insert(key) {
                    for t in self.chunks.get(&key).map_or(vec![], |c| c.torches.clone()) {
                        self.spread(t);
                    }
                }
            }
        }
    }

    fn spread(&mut self, t: (i32, i32, i32)) {
        let mut edge = vec![(t, 14u8)];
        let i = self.spot(t.0, t.1, t.2);
        self.glow[i] = 14;
        while let Some(((x, y, z), v)) = edge.pop() {
            if v <= 1 || self.glow[self.spot(x, y, z)] > v {
                continue;
            }
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                let q = (x + dx, y + dy, z + dz);
                if !(0..TALL).contains(&q.1) || solid(self.get(q.0, q.1, q.2)) {
                    continue;
                }
                let i = self.spot(q.0, q.1, q.2);
                let g = &mut self.glow[i];
                if *g < v - 1 {
                    *g = v - 1;
                    edge.insert(0, (q, v - 1));
                }
            }
        }
    }

    fn build(&mut self, cx: i32, cz: i32) {
        let (x0, z0) = (cx * SIDE, cz * SIDE);
        let mut torches = vec![];
        for x in x0..x0 + SIDE {
            for z in z0..z0 + SIDE {
                let h = self.high(x, z);
                let shore = h <= SEA + 1;
                for y in 0..TALL {
                    let b = if y > h {
                        if y <= SEA {
                            B::Water
                        } else {
                            B::Air
                        }
                    } else if y == h {
                        if shore {
                            B::Sand
                        } else if h > 33 {
                            B::Snow
                        } else if h > 29 {
                            B::Stone
                        } else {
                            B::Grass
                        }
                    } else if y > h - 3 && !shore && h <= 29 {
                        B::Dirt
                    } else {
                        B::Stone
                    };
                    let i = self.spot(x, y, z);
                    self.cells[i] = b as u8;
                    self.glow[i] = 0;
                }
                if !shore && h < 29 && self.village(x, z).is_none_or(|v| ((x - v.0) as f32).hypot((z - v.1) as f32) > 26.0) && share(x, z, self.seed + 5) > 0.86 {
                    let i = self.spot(x, h + 1, z);
                    self.cells[i] = B::Tuft as u8;
                }
            }
        }
        // Whatever stands on the ground may reach over from the chunks next to it.
        let mut put = |w: &mut World, x: i32, y: i32, z: i32, b: B, soft: bool| {
            if (x0..x0 + SIDE).contains(&x) && (z0..z0 + SIDE).contains(&z) && (0..TALL).contains(&y) {
                let i = w.spot(x, y, z);
                if !soft || matches!(KINDS[w.cells[i] as usize], B::Air | B::Tuft) {
                    w.cells[i] = b as u8;
                    if matches!(b, B::Torch | B::Lamp | B::Pane) {
                        torches.push((x, y, z));
                    }
                }
            }
        };
        for tx in (x0 - 4).div_euclid(6)..=(x0 + SIDE + 4).div_euclid(6) {
            for tz in (z0 - 4).div_euclid(6)..=(z0 + SIDE + 4).div_euclid(6) {
                let q = hash(tx, tz, self.seed + 31);
                let (x, z) = (tx * 6 + (q % 4) as i32, tz * 6 + (q >> 3) as i32 % 4);
                let wood = cloud([x as f32, 9.0, z as f32], 0.03);
                let h = self.high(x, z);
                if wood + share(tx, tz, 33) * 0.35 < 0.74 || h <= SEA + 1 || h > 28 || self.village(x, z).is_some_and(|v| ((x - v.0) as f32).hypot((z - v.1) as f32) < 25.0) {
                    continue;
                }
                let leaf = if cloud([x as f32, 40.0, z as f32], 0.02) > 0.66 { B::Blossom } else { B::Leaves };
                let tall = 4 + (q >> 8) as i32 % 3;
                for dy in -2..=1 {
                    let r: i32 = if dy < 0 { 2 } else { 1 };
                    for dx in -r..=r {
                        for dz in -r..=r {
                            if dx.abs() == r && dz.abs() == r && (dy == 1 || share(x + dx * 7 + dy, z + dz, 35) > 0.5) {
                                continue;
                            }
                            put(self, x + dx, h + tall + dy, z + dz, leaf, true);
                        }
                    }
                }
                for y in 1..=tall {
                    put(self, x, h + y, z, B::Log, false);
                }
            }
        }
        let mut seen = vec![];
        for (dx, dz) in [(-20, -20), (36, -20), (-20, 36), (36, 36), (8, 8)] {
            if let Some(v) = self.village(x0 + dx, z0 + dz).filter(|v| !seen.contains(v)) {
                seen.push(v);
                let (vx, vz, h) = v;
                // Two paths that cross at a well with lamps.
                for i in -24..=24 {
                    for k in 0..3 {
                        put(self, vx + i, h, vz + k - 1, B::Path, false);
                        put(self, vx + k - 1, h, vz + i, B::Path, false);
                    }
                }
                for i in -2..=2i32 {
                    for k in -2..=2i32 {
                        let rim = i.abs() == 2 || k.abs() == 2;
                        put(self, vx + i, h, vz + k, if rim { B::Cobble } else { B::Water }, false);
                        if rim {
                            put(self, vx + i, h + 1, vz + k, B::Cobble, false);
                        }
                        if i.abs() == 2 && k.abs() == 2 {
                            put(self, vx + i, h + 2, vz + k, B::Fence, false);
                            put(self, vx + i, h + 3, vz + k, B::Fence, false);
                        }
                        put(self, vx + i, h + 4, vz + k, B::Roof, false);
                    }
                }
                put(self, vx, h + 3, vz, B::Lamp, false);
                for (n, (ox, oz)) in [(-13, -11), (6, -13), (8, 5), (-14, 6), (19, -6), (-24, -4)].into_iter().enumerate() {
                    let q = hash(vx + n as i32, vz, self.seed + 41);
                    let (w, d, up) = (7 + (q % 3) as i32, 6 + (q >> 4) as i32 % 3, 4);
                    if n == 5 {
                        // A field of wheat with water in the middle and a fence around it.
                        for i in 0..9 {
                            for k in 0..8 {
                                let rim = i == 0 || k == 0 || i == 8 || k == 7;
                                put(self, vx + ox + i, h, vz + oz + k, if k == 4 && !rim { B::Water } else { B::Dirt }, false);
                                if rim {
                                    put(self, vx + ox + i, h + 1, vz + oz + k, B::Fence, false);
                                } else if k != 4 {
                                    put(self, vx + ox + i, h + 1, vz + oz + k, B::Wheat, false);
                                }
                            }
                        }
                        put(self, vx + ox, h + 2, vz + oz, B::Torch, false);
                        put(self, vx + ox + 8, h + 2, vz + oz + 7, B::Torch, false);
                        continue;
                    }
                    for i in 0..w {
                        for k in 0..d {
                            let (wx, wz) = (vx + ox + i, vz + oz + k);
                            let corner = (i == 0 || i == w - 1) && (k == 0 || k == d - 1);
                            let wall = i == 0 || i == w - 1 || k == 0 || k == d - 1;
                            for y in 1..=up {
                                let window = y == 2 || y == 3;
                                let b = if corner {
                                    B::Log
                                } else if !wall {
                                    B::Air
                                } else if y == 1 {
                                    B::Cobble
                                } else if window && ((i == 2 || i == w - 3) && (k == 0 || k == d - 1) || (k == 2 || k == d - 3) && (i == 0 || i == w - 1)) {
                                    B::Pane
                                } else {
                                    B::Plank
                                };
                                put(self, wx, h + y, wz, b, false);
                            }
                            put(self, wx, h, wz, B::Plank, false);
                        }
                    }
                    // A roof like a tent, along the longer side.
                    for i in -1..=w {
                        for k in -1..=d {
                            let up_ = (k + 1).min(d - k);
                            put(self, vx + ox + i, h + up + up_, vz + oz + k, B::Roof, false);
                            if (i == 0 || i == w - 1) && up_ > 0 && (0..d).contains(&k) {
                                for y in 1..up_ {
                                    put(self, vx + ox + i, h + up + y, vz + oz + k, B::Plank, false);
                                }
                            }
                        }
                    }
                    // The door faces the middle, with a torch on each side.
                    let front = if oz < 0 { d - 1 } else { 0 };
                    let out = if oz < 0 { 1 } else { -1 };
                    let door = w / 2;
                    put(self, vx + ox + door, h + 1, vz + oz + front, B::Air, false);
                    put(self, vx + ox + door, h + 2, vz + oz + front, B::Air, false);
                    put(self, vx + ox + door - 1, h + 3, vz + oz + front + out, B::Torch, false);
                    put(self, vx + ox + door + 1, h + 3, vz + oz + front + out, B::Torch, false);
                    put(self, vx + ox + w / 2, h + 1, vz + oz + d / 2, B::Lamp, false);
                }
                for (i, k) in [(-10, 3), (10, -3), (3, 12), (-3, -14), (18, 3), (-20, -3)] {
                    put(self, vx + i, h + 1, vz + k, B::Fence, false);
                    put(self, vx + i, h + 2, vz + k, B::Fence, false);
                    put(self, vx + i, h + 3, vz + k, B::Lamp, false);
                }
            }
        }
        for i in 0..4 {
            let t = self.tile(x0 + i % 2 * 8, z0 + i / 2 * 8);
            self.crest[t] = 0;
        }
        for x in x0..x0 + SIDE {
            for z in z0..z0 + SIDE {
                let shade = (0..TALL).rev().find(|y| solid(self.get(x, *y, z)) || self.get(x, *y, z) == B::Leaves).unwrap_or(0);
                let top = (0..TALL).rev().find(|y| self.get(x, *y, z) != B::Air).unwrap_or(0);
                let (c, t) = (self.column(x, z), self.tile(x, z));
                self.roof[c] = shade as u8;
                self.crest[t] = self.crest[t].max(top as u8);
            }
        }
        self.chunks.insert((cx, cz), Chunk { at: (cx, cz), torches });
    }

    /// People and animals near a place, walking back and forth.
    fn walkers(&self, eye: V, t: f32) -> Vec<Walker> {
        let mut out = vec![];
        for c in self.chunks.values() {
            let (x0, z0) = (c.at.0 * SIDE, c.at.1 * SIDE);
            if ((x0 as f32 + 8.0) - eye[0]).hypot((z0 as f32 + 8.0) - eye[2]) > self.far * 0.8 {
                continue;
            }
            let near = self.village(x0 + 8, z0 + 8).filter(|v| ((x0 + 8 - v.0) as f32).hypot((z0 + 8 - v.1) as f32) < 30.0);
            // More of them come out when the slider is moved up.
            for n in 0..if near.is_some() { 5 } else { 4 } {
                if share(c.at.0 * 5 + n, c.at.1, self.seed + 83) > 0.15 + 0.85 * self.crowd {
                    continue;
                }
                let q = hash(c.at.0 * 5 + n, c.at.1, self.seed + 81);
                let along = q >> 2 & 1 == 0;
                let far = 2.5 + (q >> 5 & 3) as f32;
                let beat = t * (0.5 + (q >> 7 & 3) as f32 * 0.12) / far + (q >> 9) as f32 % 9.0;
                let (go, ahead) = (beat.sin() * far, beat.cos());
                let (mx, mz) = match near {
                    // Villagers keep to the paths.
                    Some(v) if along => ((x0 + 8) as f32, v.1 as f32 + (n % 3 - 1) as f32 * 0.9 + 0.5),
                    Some(v) => (v.0 as f32 + (n % 3 - 1) as f32 * 0.9 + 0.5, (z0 + 8) as f32),
                    None => ((x0 + 3 + (q >> 12) as i32 % 10) as f32, (z0 + 3 + (q >> 16) as i32 % 10) as f32),
                };
                let (x, z) = if along { (mx + go, mz) } else { (mx, mz + go) };
                let g = self.high(x.floor() as i32, z.floor() as i32);
                let top = self.get(x.floor() as i32, g + 1, z.floor() as i32);
                if g <= SEA || !matches!(top, B::Air | B::Tuft) || self.get(x.floor() as i32, g + 2, z.floor() as i32) != B::Air {
                    continue;
                }
                let s = if ahead > 0.0 { 1.0 } else { -1.0 };
                let turn = if along { (s, 0.0) } else { (0.0, s) };
                let step = (beat * far * 5.0).sin() * 0.16 * ahead.abs().min(1.0);
                let (parts, reach) = if near.is_some() { person(q, step) } else { beast(q, step) };
                out.push(Walker { at: [x, g as f32 + 1.0, z], turn, parts, reach });
            }
        }
        out
    }

    /// Draws what the eye sees onto w by h pixels.
    pub fn draw(&mut self, eye: &Eye, w: usize, h: usize, t: f32) {
        self.visit(eye.at[0], eye.at[2]);
        let folk = self.walkers(eye.at, t);
        let (ys, yc) = eye.yaw.sin_cos();
        let (ps, pc) = eye.pitch.sin_cos();
        let ahead = [ys * pc, ps, yc * pc];
        let right = [yc, 0.0, -ys];
        let up = [-ys * ps, pc, -yc * ps];
        let mut out = std::mem::take(&mut self.out);
        out.clear();
        out.resize(w * h, 0);
        let me = &*self;
        let k = 1.25 / h as f32;
        // Where everyone is on the picture: middle and size in pixels.
        let folk: Vec<(Walker, f32, f32, f32)> = folk
            .into_iter()
            .filter_map(|f| {
                let c = add(add(f.at, [0.0, 0.9, 0.0], 1.0), eye.at, -1.0);
                let z = dot(c, ahead);
                let r = f.reach / z.max(0.1) / k * 1.25 + 1.0;
                let (x, y) = (w as f32 / 2.0 + dot(c, right) / z / k, h as f32 / 2.0 - dot(c, up) / z / k);
                (z > 0.8 && x + r > 0.0 && x - r < w as f32 && y + r > 0.0 && y - r < h as f32).then_some((f, x, y, r))
            })
            .collect();
        let folk = &folk;
        let parts = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
        let band = h.div_ceil(parts * 8);
        let mut jobs: Vec<Vec<(usize, &mut [u32])>> = (0..parts).map(|_| vec![]).collect();
        for (i, c) in out.chunks_mut(band * w).enumerate() {
            jobs[i % parts].push((i * band, c));
        }
        std::thread::scope(|s| {
            for job in jobs {
                s.spawn(move || {
                    let mut row = vec![];
                    for (y0, part) in job {
                        for (i, o) in part.iter_mut().enumerate() {
                            let (x, y) = ((i % w) as f32 + 0.5, (y0 + i / w) as f32 + 0.5);
                            if i % w == 0 {
                                row.clear();
                                row.extend(folk.iter().filter(|f| (f.2 - y).abs() < f.3));
                            }
                            let (u, v) = ((x - w as f32 / 2.0) * k, (h as f32 / 2.0 - y) * k);
                            let d = unit(add(add(ahead, right, u), up, v));
                            let mut body: Option<(f32, V, V)> = None;
                            for f in row.iter().filter(|f| (f.1 - x).abs() < f.3) {
                                if let Some((far, c)) = f.0.hit(eye.at, d) {
                                    if body.is_none_or(|b| far < b.0) {
                                        body = Some((far, c, f.0.at));
                                    }
                                }
                            }
                            let c = me.look(eye.at, d, body, t);
                            // A soft curve keeps torches from burning out.
                            let c = c.map(|v| ((v / (1.0 + v * 0.18)).clamp(0.0, 1.0) * 255.0) as u32);
                            *o = 0xff00_0000 | c[0] << 16 | c[1] << 8 | c[2];
                        }
                    }
                });
            }
        });
        self.out = out;
    }

    fn sky(&self, d: V, eye: V, t: f32) -> V {
        let up = d[1].max(0.0);
        let mut c = mix(rgb(0x1a2a4c), rgb(0x060a1a), smooth(up * 2.0));
        // The last light of the day on the horizon.
        c = mix(c, rgb(0x4a2a3c), (1.0 - up * 5.0).clamp(0.0, 1.0) * (0.5 + 0.5 * dot(unit([d[0], 0.0, d[2]]), [0.6, 0.0, 0.8])).powi(2) * 0.8);
        // Square stars, which turn with the moon.
        let (s, k) = self.turned.sin_cos();
        let r = [d[0] * k - d[2] * s, d[1], d[0] * s + d[2] * k];
        let q = r.map(|v| (v * 130.0).floor() as i32);
        let s = hash(q[0], q[1] * 977 + q[2], 91);
        if s.is_multiple_of(211) && up > 0.05 {
            c = add(c, rgb(0xcfdcff), (0.35 + 0.45 * (t * 1.3 + (s >> 9) as f32).sin()).max(0.0));
        }
        // A square moon with a glow.
        let (s0, c0) = self.turned.sin_cos();
        let m = unit([s0, 0.27, c0]);
        let (mr, mu) = (unit([m[2], 0.0, -m[0]]), [0.0, 1.0, 0.0]);
        if dot(d, m) > 0.0 {
            let (a, b) = (dot(d, mr) / 0.075, (dot(d, mu) - m[1]) / 0.075);
            let far = a.abs().max(b.abs());
            if far < 1.0 {
                let (i, j) = (((a + 1.0) * 4.0) as i32, ((b + 1.0) * 4.0) as i32);
                c = if share(i, j, 95) > 0.72 { rgb(0xa8b4c8) } else { rgb(0xdfe6f0) }.map(|v| v * 0.85);
            } else {
                c = add(c, rgb(0x5a78b0), (1.0 - far / 2.6).max(0.0).powi(2) * 0.4);
            }
        }
        // Flat clouds of blocks.
        if d[1] > 0.02 {
            let k = (78.0 - eye[1]) / d[1];
            let (x, z) = ((eye[0] + d[0] * k + t * 1.1) / 11.0, (eye[2] + d[2] * k) / 11.0);
            if cloud([x.floor(), 3.0, z.floor()], 0.23) > 0.60 {
                c = mix(c, rgb(0x323e54), 0.55 * (1.0 - k / 620.0).clamp(0.0, 1.0));
            }
        }
        c
    }

    fn look(&self, from: V, d: V, body: Option<(f32, V, V)>, t: f32) -> V {
        let end = self.far;
        let near = body.map_or(end, |b| b.0);
        if from[1] > self.peak as f32 + 1.0 && d[1] >= 0.0 && body.is_none() {
            return self.sky(d, from, t);
        }
        let mut cell = from.map(|v| v.floor() as i32);
        let step = d.map(|v| if v > 0.0 { 1 } else { -1 });
        let inv = d.map(|v| if v.abs() < 1e-6 { 1e6 } else { 1.0 / v.abs() });
        let mut next: V = std::array::from_fn(|i| if d[i] > 0.0 { (cell[i] as f32 + 1.0 - from[i]) * inv[i] } else { (from[i] - cell[i] as f32) * inv[i] });
        let (mut far, mut axis) = (0.0f32, 1usize);
        let mut water: Option<(f32, V)> = None;
        let mut color = None;
        while far < end {
            if cell[1] < 0 || cell[1] > self.peak && d[1] > 0.0 {
                break;
            }
            if far > near {
                break;
            }
            // High above everything nearby it can leap.
            let crest = self.crest[self.tile(cell[0], cell[2])] as i32;
            if cell[1] > crest + 1 {
                let side = |i: usize| {
                    let low = (cell[i] >> 3 << 3) as f32;
                    if d[i] > 0.0 {
                        (low + 8.0 - from[i]) * inv[i]
                    } else {
                        (from[i] - low) * inv[i]
                    }
                };
                let down = if d[1] < 0.0 { (from[1] - crest as f32 - 1.0) * inv[1] } else { f32::MAX };
                let leap = side(0).min(side(2)).min(down) - 0.01;
                if leap > far + 1.0 {
                    far = leap;
                    let p = add(from, d, far);
                    cell = p.map(|v| v.floor() as i32);
                    next = std::array::from_fn(|i| if d[i] > 0.0 { (cell[i] as f32 + 1.0 - from[i]) * inv[i] } else { (from[i] - cell[i] as f32) * inv[i] });
                }
            }
            let b = self.get(cell[0], cell[1], cell[2]);
            match b {
                B::Air => {}
                B::Water => {
                    if water.is_none() && axis == 1 && d[1] < 0.0 {
                        let p = add(from, d, far);
                        let wave = (p[0] * 1.7 + t * 1.1).sin() * 0.035 + (p[2] * 2.3 - t * 0.9).sin() * 0.035;
                        let up = unit([d[0] + wave, -d[1], d[2] + wave]);
                        let mirror = self.sky(up, p, t);
                        let g = self.glow[self.spot(cell[0], (cell[1] + 1).min(TALL - 1), cell[2])] as f32 / 14.0;
                        let tone = add(mix(rgb(0x0c2448), mirror, 0.3 + 0.6 * (1.0 + d[1]).powi(3)), rgb(0xff9a3c), g * g * 0.35);
                        water = Some((far, tone));
                    }
                }
                B::Torch => {
                    if let Some(c) = post(add(from, d, 0.0), d, cell, 0.075, 0.62) {
                        color = Some((c.0, if c.1 > 0.44 { rgb(0xffe08a).map(|v| v * 1.25) } else { rgb(0x7a5630).map(|v| v * 1.1) }));
                        break;
                    }
                }
                B::Fence => {
                    if let Some(c) = post(from, d, cell, 0.16, 1.0) {
                        color = Some((c.0, self.shade(b, cell, 0, add(from, d, c.0), 0.8)));
                        break;
                    }
                }
                B::Tuft => {
                    if let Some((k, c)) = self.tuft(from, d, cell) {
                        color = Some((k, c));
                        break;
                    }
                }
                _ => {
                    let p = add(from, d, far);
                    let soft = matches!(b, B::Leaves | B::Blossom);
                    let hole = soft && {
                        let (u, v) = flat(p, axis);
                        share(u + b as i32, v, 97) > 0.8
                    };
                    if !hole {
                        let mut air = cell;
                        air[axis] -= step[axis];
                        color = Some((
                            far,
                            self.shade(
                                b,
                                air,
                                if axis == 1 {
                                    if d[1] < 0.0 {
                                        1
                                    } else {
                                        2
                                    }
                                } else {
                                    0
                                },
                                p,
                                [0.8, 1.0, 0.62][axis],
                            ),
                        ));
                        break;
                    }
                }
            }
            axis = if next[0] < next[1] && next[0] < next[2] {
                0
            } else if next[1] < next[2] {
                1
            } else {
                2
            };
            far = next[axis];
            next[axis] += inv[axis];
            cell[axis] += step[axis];
        }
        let (k, c) = match (color, body) {
            (Some(c), Some(b)) if near < c.0 => (near, self.dress((b.1, b.2))),
            (None, Some(b)) => (near, self.dress((b.1, b.2))),
            (Some(c), _) => c,
            _ => (end, [0.0; 3]),
        };
        // Everything fades into the sky with distance.
        let haze = |k: f32| smooth((k / end - 0.48) / 0.5);
        let veil = |c: V, k: f32| if haze(k) > 0.0 { mix(c, self.sky(d, from, t), haze(k)) } else { c };
        match water {
            Some((at, tone)) => veil(mix(c, tone, (0.62 + (k - at) * 0.12).min(0.95)), at),
            None => veil(c, k),
        }
    }

    fn dress(&self, (c, at): (V, V)) -> V {
        let q = [at[0].floor() as i32, (at[1] + 0.5) as i32, at[2].floor() as i32];
        let g = self.glow[self.spot(q[0], q[1].min(TALL - 1), q[2])] as f32 / 14.0;
        let l = self.under(g, 1.0, 1.0);
        std::array::from_fn(|i| c[i] * l[i])
    }

    /// Moonlight and torchlight together.
    fn under(&self, torch: f32, open: f32, side: f32) -> V {
        let m = open * side;
        let f = torch.powf(1.7) * 1.35;
        [0.30 * m + 1.12 * f + 0.02, 0.37 * m + 0.74 * f + 0.025, 0.54 * m + 0.36 * f + 0.045]
    }

    /// The colour of a point on a block. "air" is the empty cell in front of it.
    fn shade(&self, b: B, air: [i32; 3], face: usize, p: V, side: f32) -> V {
        let axis = if face > 0 {
            1
        } else if (p[0] - p[0].round()).abs() < (p[2] - p[2].round()).abs() {
            0
        } else {
            2
        };
        let (u, v) = flat(p, axis);
        let i = (b as usize * 3 + face) * 256 + ((v & 15) * 16 + (u & 15)) as usize;
        let (c, glow) = self.art[i];
        let c = c.map(|v| v as f32 / 255.0);
        if glow > 0 {
            return c.map(|v| v * glow as f32 / 235.0);
        }
        // Light and corner shadows are blended between the four cells around each corner.
        let (a1, a2) = [(2, 1), (0, 2), (0, 1)][axis];
        let f = |a: usize| p[a] - p[a].floor() - 0.5;
        let (fu, fv) = (f(a1), f(a2));
        let (mut torch, mut open, mut total) = (0.0, 0.0, 0.0);
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let mut q = air;
            q[a1] += i * fu.signum() as i32;
            q[a2] += j * fv.signum() as i32;
            let k = (if i == 0 { 1.0 - fu.abs() } else { fu.abs() }) * (if j == 0 { 1.0 - fv.abs() } else { fv.abs() });
            total += k;
            if (0..TALL).contains(&q[1]) && !solid(self.get(q[0], q[1], q[2])) {
                torch += k * self.glow[self.spot(q[0], q[1], q[2])] as f32 / 14.0;
                let top = self.roof[self.column(q[0], q[2])] as i32;
                open += k * if q[1] > top { 1.0 } else { 0.34 };
            }
        }
        let l = self.under(torch / total, open / total, side);
        std::array::from_fn(|i| c[i] * l[i])
    }

    /// Grass blades and flowers on two crossed planes.
    fn tuft(&self, from: V, d: V, cell: [i32; 3]) -> Option<(f32, V)> {
        let o = [from[0] - cell[0] as f32 - 0.5, from[1] - cell[1] as f32, from[2] - cell[2] as f32 - 0.5];
        let q = hash(cell[0], cell[2], 99);
        for s in [1.0f32, -1.0] {
            let k = -(o[0] + s * o[2]) / (d[0] + s * d[2]);
            let p = add(o, d, k);
            if k > 0.0 && p[0].abs() < 0.5 && p[2].abs() < 0.5 && (0.0..1.0).contains(&p[1]) {
                let (u, v) = (((p[0] + 0.5) * 16.0) as i32, (p[1] * 16.0) as i32);
                let flower = q.is_multiple_of(5);
                let on = if flower {
                    (u - 8).abs() < 1 && v < 9 || (u - 8).pow(2) + (v - 10).pow(2) < 6
                } else {
                    v < 3 + (share(u, q as i32 & 7, 98) * 10.0) as i32 && share(u, 3, 96) > 0.25
                };
                if on {
                    let c = if flower && v >= 8 { [0xe84a4a, 0xf0d040, 0x7aa0f0, 0xf0f0f0][(q >> 5) as usize % 4] } else { [0x4f8a35, 0x67a844][(u & 1) as usize] };
                    let g = self.glow[self.spot(cell[0], cell[1], cell[2])] as f32 / 14.0;
                    let l = self.under(g, 1.0, 0.9);
                    let c = rgb(c);
                    return Some((k, std::array::from_fn(|i| c[i] * l[i])));
                }
            }
        }
        None
    }
}

const KINDS: [B; 20] = [
    B::Air,
    B::Grass,
    B::Dirt,
    B::Stone,
    B::Sand,
    B::Water,
    B::Log,
    B::Leaves,
    B::Plank,
    B::Cobble,
    B::Pane,
    B::Torch,
    B::Path,
    B::Wheat,
    B::Roof,
    B::Fence,
    B::Blossom,
    B::Tuft,
    B::Lamp,
    B::Snow,
];

/// Whether it stops light.
fn solid(b: B) -> bool {
    !matches!(b, B::Air | B::Water | B::Torch | B::Fence | B::Tuft | B::Leaves | B::Blossom | B::Pane | B::Lamp)
}

/// Texture pixel of a point on a side that faces along an axis.
fn flat(p: V, axis: usize) -> (i32, i32) {
    let k = |v: f32| ((v - v.floor()) * 16.0) as i32;
    match axis {
        0 => (k(p[2]), 15 - k(p[1])),
        1 => (k(p[0]), k(p[2])),
        _ => (k(p[0]), 15 - k(p[1])),
    }
}

/// Where a ray meets a thin post in the middle of a cell: how far, and how high up on it.
fn post(from: V, d: V, cell: [i32; 3], half: f32, tall: f32) -> Option<(f32, f32)> {
    let mid = [cell[0] as f32 + 0.5, cell[1] as f32 + tall / 2.0, cell[2] as f32 + 0.5];
    let k = slab(add(from, mid, -1.0), d, [half, tall / 2.0, half])?.0;
    Some((k, from[1] + d[1] * k - cell[1] as f32))
}

/// Where a ray enters a box around the origin, and through which side.
fn slab(o: V, d: V, half: V) -> Option<(f32, usize)> {
    let (mut a, mut b, mut side) = (0.0f32, 1e9f32, 0);
    for i in 0..3 {
        let inv = if d[i].abs() < 1e-6 { 1e6 } else { 1.0 / d[i] };
        let (x, y) = ((-half[i] - o[i]) * inv, (half[i] - o[i]) * inv);
        let (x, y) = (x.min(y), x.max(y));
        if x > a {
            (a, side) = (x, i);
        }
        b = b.min(y);
    }
    (a < b && a > 0.0).then_some((a, side))
}

impl Walker {
    fn hit(&self, from: V, d: V) -> Option<(f32, V)> {
        // Into its own space, where it looks along z.
        let (s, c) = self.turn;
        let own = |v: V| [v[0] * c - v[2] * s, v[1], v[0] * s + v[2] * c];
        let (o, d) = (own(add(from, self.at, -1.0)), own(d));
        let mut best: Option<(f32, V)> = None;
        for p in &self.parts {
            if let Some((k, side)) = slab(add(o, p.mid, -1.0), d, p.half) {
                if best.is_none_or(|b| k < b.0) {
                    let q = add(add(o, d, k), p.mid, -1.0);
                    let px = |i: usize| (((q[i] / p.half[i]) + 1.0) * 4.0).clamp(0.0, 7.9) as i32;
                    let mut c = rgb(p.color);
                    let grain = share(px(0) + px(2) * 9, px(1) + side as i32 * 9, p.color);
                    c = c.map(|v| v * (0.86 + 0.22 * grain) * [0.84, 1.0, 0.94][side]);
                    if p.face > 0 && side == 2 && d[2] < 0.0 {
                        let (u, v) = (px(0), px(1));
                        if v == 4 && (u == 1 || u == 6) {
                            c = rgb(0xf4f4f4);
                        } else if v == 4 && (u == 2 || u == 5) {
                            c = rgb(0x1c2030);
                        } else if p.face == 2 && (1..3).contains(&v) && (2..6).contains(&u) {
                            c = rgb(0xd89a90);
                        }
                    }
                    best = Some((k, c));
                }
            }
        }
        best
    }
}

fn person(q: u32, step: f32) -> (Vec<Part>, f32) {
    let shirt = [0x3f7ac0, 0xb84a3a, 0x4f9a50, 0xc89a3a, 0x8a5ab0, 0x3a9a9a][(q >> 3) as usize % 6];
    let skin = [0xe8b890, 0xb87c50, 0x805030][(q >> 7) as usize % 3];
    let hat = [0x6a4424, 0x2a2430, 0xd8c070][(q >> 10) as usize % 3];
    let p = |mid: V, half: V, color: u32, face: u8| Part { mid, half, color, face };
    (
        vec![
            p([-0.12, 0.33, step], [0.11, 0.33, 0.12], 0x3a4060, 0),
            p([0.12, 0.33, -step], [0.11, 0.33, 0.12], 0x343a58, 0),
            p([0.0, 0.98, 0.0], [0.25, 0.32, 0.14], shirt, 0),
            p([-0.33, 1.0, -step], [0.08, 0.3, 0.1], shirt, 0),
            p([0.33, 1.0, step], [0.08, 0.3, 0.1], shirt, 0),
            p([0.0, 1.54, 0.0], [0.24, 0.24, 0.24], skin, 1),
            p([0.0, 1.8, -0.01], [0.27, 0.06, 0.27], hat, 0),
        ],
        1.35,
    )
}

/// A sheep, a cow, a pig or a hen.
fn beast(q: u32, step: f32) -> (Vec<Part>, f32) {
    let p = |mid: V, half: V, color: u32, face: u8| Part { mid, half, color, face };
    let (coat, skin, k) = [(0xe8e4dc, 0xd8b8a0, 1.0), (0x5a3c28, 0x6a4a34, 1.15), (0xe8a0a0, 0xe8a0a0, 0.8), (0xf4f0e8, 0xf0e8d8, 0.5)][(q >> 3) as usize % 4];
    let v = |a: V| a.map(|x| x * k);
    let mut o = vec![p(v([0.0, 0.8, 0.0]), v([0.32, 0.3, 0.52]), coat, 0), p(v([0.0, 1.05, 0.66]), v([0.2, 0.2, 0.2]), skin, 2)];
    for (x, z, s) in [(-0.2, 0.36, 1.0), (0.2, 0.36, -1.0), (-0.2, -0.36, -1.0), (0.2, -0.36, 1.0)] {
        o.push(p(v([x, 0.26, z + step * s]), v([0.09, 0.26, 0.09]), skin, 0));
    }
    (o, 1.3)
}

/// Seconds the sky needs for one turn, at normal speed.
const DAY: f32 = 225.0;

/// The screensaver: a slow flight past villages, sideways, so that everything keeps moving.
pub struct Blocks {
    place: Place,
    text: Floating,
    seed: u32,
    /// Made on the first frame, as it needs a few megabytes.
    world: Option<World>,
    pace: Pace,
    size: (usize, usize),
    flow: f32,
    at: (f32, f32),
    high: f32,
    /// Which way it flies.
    heading: f32,
}

impl Blocks {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Blocks {
            place,
            text: Floating::new(place, seed ^ 5),
            seed: rng.next() >> 8,
            world: None,
            pace: Pace::new(),
            size: (1, 1),
            flow: rng.range(0.0, 60.0),
            at: (0.0, 0.0),
            high: 0.0,
            heading: rng.range(0.0, 6.0),
        }
    }

    /// The height at which it clears everything around a place.
    fn clear(w: &World, x: f32, z: f32, dir: (f32, f32)) -> f32 {
        let ground = (-1..=5).map(|i| w.high((x + dir.0 * i as f32 * 7.0) as i32, (z + dir.1 * i as f32 * 7.0) as i32)).max().unwrap_or(SEA);
        ground.max(SEA) as f32 + 11.5
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::BlockWorld.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        self.flow += dt;
        let small = self.place == Place::Thumb;
        let (w, h) = c.size();
        if self.world.is_none() {
            let world = World::new(self.seed, if small { 8 } else { 16 });
            // It begins beside a village.
            let (x, z, _) = (0..50).find_map(|i| world.village(i * 76 + 40, 40)).unwrap_or((40, 40, SEA));
            let look = self.heading - ASIDE;
            self.at = (x as f32 - look.sin() * 34.0, z as f32 - look.cos() * 34.0);
            self.high = Self::clear(&world, self.at.0, self.at.1, (0.0, 0.0));
            self.world = Some(world);
        }
        let Some(world) = &mut self.world else { return };
        if small {
            // The small picture circles around its village.
            let look = self.heading - ASIDE;
            let mid = (self.at.0 + look.sin() * 34.0, self.at.1 + look.cos() * 34.0);
            self.heading += dt * 0.09;
            let look = self.heading - ASIDE;
            self.at = (mid.0 - look.sin() * 34.0, mid.1 - look.cos() * 34.0);
        } else {
            self.heading += dt * 0.012 * (self.flow * 0.05).sin();
            let dir = self.heading.sin_cos();
            self.at = (self.at.0 + dir.0 * dt * 3.4, self.at.1 + dir.1 * dt * 3.4);
            let aim = Self::clear(world, self.at.0, self.at.1, dir);
            self.high += (aim - self.high) * (1.0 - (-dt * 0.35).exp());
        }
        if self.pace.due(k.t, if small { 0.09 } else { 0.0 }) {
            let px = c.scale();
            let step = if self.place == Place::Full { (h * px / 360.0).ceil().max(1.0) as usize } else { px.round().max(1.0) as usize } + self.pace.coarse;
            self.size = (((w * px) as usize / step).max(8), ((h * px) as usize / step).max(8));
            world.turned = -self.flow * std::f32::consts::TAU / DAY;
            world.crowd = o.amount;
            let began = std::time::Instant::now();
            let eye = Eye { at: [self.at.0, self.high, self.at.1], yaw: self.heading - ASIDE, pitch: -0.2 };
            world.draw(&eye, self.size.0, self.size.1, self.flow);
            self.pace.spent(began);
        }
        c.picture([0.0, 0.0, w, h], self.size, &world.out, true);
        c.rect(0.0, 0.0, w, h, BLACK, 0.55 * (1.0 - o.bright).powf(1.3));
        if !small {
            // The text stays in the sky.
            let look = Look { size: 1.0, weight: 400, color: Color::hex(0xfff3dc), alpha: 0.9 };
            c.push(0.0, 0.0, w, h * 0.52, 0.0);
            self.text.frame(c, k, &k.cfg.text[SaverKind::BlockWorld as usize], &look);
            c.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        crate::savers::scene::film(SaverKind::BlockWorld, "film-blocks", 8.0, 18.0);
    }

    #[test]
    fn the_flight_stays_above_the_ground() {
        let cfg = crate::config::Config::default();
        let now = crate::savers::Now::default();
        let mut s = Blocks::new(Place::Full, 4);
        for f in 0..3000 {
            let mut c = crate::canvas::fake::Fake::new(48.0, 27.0);
            s.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.1, dt: 0.1, calm: false });
            let w = s.world.as_ref().unwrap();
            for y in 0..3 {
                let b = w.get(s.at.0.floor() as i32, s.high.floor() as i32 - y, s.at.1.floor() as i32);
                assert_eq!(b, B::Air, "it flew into something after {}s", f / 10);
            }
        }
    }
}
