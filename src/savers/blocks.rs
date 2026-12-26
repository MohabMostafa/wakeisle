//! A world of cubes, seen from a slow flight that never ends. It leads from land to land, each with
//! its own weather, plants, houses, people and animals. The textures are painted by the code below,
//! sixteen pixels a side.

use std::collections::HashMap;

use super::floating::{Floating, Look};
use super::globe::{add, cloud, dot, share_out, unit, V};
use super::lands::{beast, border, person, round, Air, Land, Part, LANDS};
use super::scene::Pace;
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, BLACK};
use crate::config::SaverKind;
use crate::pulse::{self, Step};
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
    Cactus,
    Brick,
    Cloth,
    Moss,
    Slate,
    Pine,
    Amber,
    Rust,
    Dry,
    Thatch,
    Ice,
    Pumpkin,
    Fern,
    Shrub,
    Weed,
    Dark,
    Frost,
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
        (B::Roof | B::Slate, _) => {
            let (gap, list) = if b == B::Roof { (0x3a1a16, [0x7a3026, 0x8c3b2c, 0x9c4836]) } else { (0x1c2434, [0x34486a, 0x3e5478, 0x4a6288]) };
            if y % 4 == 3 || x == (y / 4 * 5 + 2) % 16 {
                gap
            } else {
                pick(&list, share(x / 3, y, 18))
            }
        }
        (B::Cactus, 0) => {
            // Ribs with thorns.
            if x % 4 == 3 {
                0x2c5a28
            } else if x % 4 == 1 && (y + x) % 5 == 0 {
                0xe0dcb0
            } else {
                pick(&[0x3f7a34, 0x4a8a3c, 0x569846], r(1))
            }
        }
        (B::Cactus, _) => pick(&[0x4a8a3c, 0x5c9c48, 0x6cac54], r(2)),
        (B::Brick, _) => {
            if y % 8 == 7 || x == (y / 8 * 8 + 4) % 16 {
                0x9a7a4c
            } else {
                pick(&[0xc8a468, 0xd4b278, 0xdcbe88], share(x / 3, y / 2, 24))
            }
        }
        (B::Cloth, _) => {
            if x / 4 % 2 == 0 {
                pick(&[0xa8403a, 0xb84c42], r(1))
            } else {
                pick(&[0xdccfae, 0xe8dcc0], r(2))
            }
        }
        (B::Moss, 1) => pick(&[0x2f5c2c, 0x386a32, 0x43783a, 0x548a42], blot(3)),
        (B::Moss, 0) if y < 4 + (share(x, 0, 5) * 3.0) as i32 => pick(&[0x2f5c2c, 0x386a32, 0x43783a], r(1)),
        (B::Moss, _) => pick(&[0x4a3424, 0x583e2a, 0x664a34], blot(9)),
        (B::Dry, 1) => pick(&[0x8a6a30, 0x9a7838, 0xa88640, 0x7c7034], blot(3)),
        (B::Dry, 0) if y < 3 + (share(x, 0, 5) * 3.0) as i32 => pick(&[0x8a6a30, 0x9a7838, 0xa88640], r(1)),
        (B::Dry, _) => pick(&[0x5c3f2a, 0x6e4c33, 0x80593b], blot(9)),
        (B::Dark, _) => pick(&[0x14361e, 0x1c4426, 0x26542e, 0x32663a], blot(15)),
        (B::Pine, 1) => pick(&[0xd4deea, 0xe6eef8, 0xf4f8fe], r(1)),
        (B::Pine, 0) if y < 3 + (share(x, 2, 6) * 4.0) as i32 => pick(&[0xc8d4e2, 0xe0eaf4], r(1)),
        (B::Pine, _) => pick(&[0x16342c, 0x1e4236, 0x285242], blot(15)),
        (B::Amber, _) => pick(&[0xa8641c, 0xc07c24, 0xd4942e, 0xe4ac44], blot(15)),
        (B::Rust, _) => pick(&[0x7c2c1a, 0x963a20, 0xb04c28, 0xc46234], blot(15)),
        (B::Thatch, _) => pick(&[0x8a6c34, 0xa08040, 0xb4924c, 0xc4a45c], share(x, y / 5, 25) * 0.7 + r(3) * 0.3),
        (B::Ice, _) => {
            if (x + y * 2) % 13 == 0 && share(x / 3, y / 3, 26) > 0.5 {
                0xd8ecf8
            } else {
                pick(&[0x7ca8cc, 0x88b4d6, 0x94bede], blot(27))
            }
        }
        (B::Pumpkin, 0) => {
            // Two eyes and a grin, on every side.
            let face = (3..6).contains(&y) && ((3..6).contains(&x) || (10..13).contains(&x)) || (9..12).contains(&y) && (3..13).contains(&x) && (y != 9 || x % 3 == 0);
            if face {
                glow = 230;
                0xffc850
            } else {
                pick(&[0xb8601c, 0xcc7022, 0xdc822c], share(x / 2, 1, 28))
            }
        }
        (B::Pumpkin, _) => pick(&[0xb8601c, 0xcc7022, 0x7a6a2c], share(x / 2, y / 6, 28)),
        (B::Frost, _) => pick(&[0xd8e2ee, 0xe8f0f8, 0xf6faff], r(1)),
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
    /// The way the flight goes, and where on it the first land begins.
    way: (f32, f32),
    zero: f32,
    /// The weather, where the sun or moon stands, and how many are out and about.
    pub air: Air,
    sun: V,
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
    pub fn new(seed: u32, keep: i32, way: (f32, f32)) -> World {
        let mut art = vec![];
        for b in KINDS {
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
            way,
            zero: 0.0,
            air: Air::at(95.0),
            sun: [0.0, 1.0, 0.0],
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

    /// How far along the way a place is.
    pub fn along(&self, x: f32, z: f32) -> f32 {
        x * self.way.0 + z * self.way.1 - self.zero
    }
    /// Which land a column belongs to. The borders wind, and mix a little.
    fn land(&self, x: i32, z: i32) -> Land {
        let bend = (cloud([x as f32, 5.0, z as f32], 0.03) - 0.5) * 40.0;
        let (i, _, j, _, k) = border(self.along(x as f32, z as f32) + bend, 9.0);
        LANDS[if share(x, z, self.seed + 91) < k { j } else { i }].0
    }

    fn high(&self, x: i32, z: i32) -> i32 {
        let s = self.seed as f32 % 97.0;
        let (i, _, j, _, t) = border(self.along(x as f32, z as f32), 34.0);
        let [lift, hilly, rocky] = mix(LANDS[i].0.shape(), LANDS[j].0.shape(), t);
        let p = |k: f32, o: f32| cloud([x as f32 + o, s, z as f32 - o], k);
        let base = p(0.013, 0.0) * 20.0 + p(0.04, 50.0) * 8.0 + p(0.11, 90.0) * 2.0;
        // Mountains here and there.
        let peak = (p(0.009, 300.0) - 0.62).max(0.0) * 70.0;
        let h = (base - 15.0) * hilly + 15.0 + lift + peak * rocky;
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
                let land = self.land(x, z);
                let shore = h <= SEA + 1;
                // What lies on top, and right under it.
                let (top, under) = match land {
                    Land::Desert => (B::Sand, B::Sand),
                    Land::Snow => (B::Snow, B::Dirt),
                    _ if shore => (B::Sand, B::Stone),
                    _ if h > 33 => (B::Snow, B::Stone),
                    _ if h > 29 => (B::Stone, B::Stone),
                    Land::Rain => (B::Moss, B::Dirt),
                    Land::Autumn => (B::Dry, B::Dirt),
                    _ => (B::Grass, B::Dirt),
                };
                for y in 0..TALL {
                    let b = if y > h {
                        if y > SEA {
                            B::Air
                        } else if y == SEA && land == Land::Snow {
                            B::Ice
                        } else {
                            B::Water
                        }
                    } else if y == h {
                        top
                    } else if y > h - 3 {
                        under
                    } else {
                        B::Stone
                    };
                    let i = self.spot(x, y, z);
                    self.cells[i] = b as u8;
                    self.glow[i] = 0;
                }
                // Grass and flowers, and whatever else grows on the ground.
                let (plant, rare) = match land {
                    Land::Meadow => (B::Tuft, 0.80),
                    Land::Night => (B::Tuft, 0.86),
                    Land::Rain => (B::Fern, 0.74),
                    Land::Desert => (B::Shrub, 0.975),
                    Land::Snow => (B::Shrub, 0.985),
                    Land::Autumn => (B::Weed, 0.80),
                };
                if !shore && h < 29 && self.village(x, z).is_none_or(|v| ((x - v.0) as f32).hypot((z - v.1) as f32) > 26.0) && share(x, z, self.seed + 5) > rare {
                    let i = self.spot(x, h + 1, z);
                    self.cells[i] = if land == Land::Autumn && share(x, z, 6) > 0.985 { B::Pumpkin } else { plant } as u8;
                }
            }
        }
        // Whatever stands on the ground may reach over from the chunks next to it.
        let mut put = |w: &mut World, x: i32, y: i32, z: i32, b: B, soft: bool| {
            if (x0..x0 + SIDE).contains(&x) && (z0..z0 + SIDE).contains(&z) && (0..TALL).contains(&y) {
                let i = w.spot(x, y, z);
                if !soft || matches!(KINDS[w.cells[i] as usize], B::Air | B::Tuft | B::Fern | B::Shrub | B::Weed) {
                    w.cells[i] = b as u8;
                    if matches!(b, B::Torch | B::Lamp | B::Pane | B::Pumpkin) {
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
                let land = self.land(x, z);
                // How much of the land is wood. By the water in the desert there are palms.
                let palm = land == Land::Desert && h <= SEA + 4;
                let rare = match land {
                    Land::Meadow => 0.88,
                    Land::Rain => 0.52,
                    Land::Desert if palm => 0.60,
                    Land::Desert => 0.80,
                    Land::Night => 0.74,
                    Land::Snow => 0.66,
                    Land::Autumn => 0.62,
                };
                let low = if land == Land::Snow { h <= SEA } else { h <= SEA + 1 };
                if wood + share(tx, tz, 33) * 0.35 < rare || low || h > 28 || self.village(x, z).is_some_and(|v| ((x - v.0) as f32).hypot((z - v.1) as f32) < 25.0) {
                    continue;
                }
                let some = (q >> 8) as i32 % 3;
                if land == Land::Desert && !palm {
                    // A cactus, often with arms.
                    let tall = 2 + some;
                    for y in 1..=tall {
                        put(self, x, h + y, z, B::Cactus, false);
                    }
                    if tall > 2 {
                        let (dx, dz) = [(1, 0), (0, 1), (-1, 0), (0, -1)][(q >> 12) as usize % 4];
                        put(self, x + dx, h + 2, z + dz, B::Cactus, false);
                        put(self, x + dx, h + 3, z + dz, B::Cactus, false);
                        if tall > 3 {
                            put(self, x - dx, h + 3, z - dz, B::Cactus, false);
                        }
                    }
                    continue;
                }
                let (leaf, tall) = match land {
                    Land::Rain => (B::Dark, 5 + some),
                    Land::Desert => (B::Leaves, 5 + some),
                    Land::Snow => (B::Pine, 6 + some),
                    Land::Autumn if q >> 11 & 1 == 0 => (B::Amber, 4 + some),
                    Land::Autumn => (B::Rust, 4 + some),
                    Land::Night if cloud([x as f32, 40.0, z as f32], 0.02) > 0.45 => (B::Blossom, 4 + some),
                    _ => (B::Leaves, 4 + some),
                };
                // The widths of its crown from the top down.
                let crown: &[i32] = match land {
                    Land::Rain => &[1, 2, 3, 3],
                    Land::Desert => &[0, 1],
                    Land::Snow => &[0, 1, 1, 2, 1, 2],
                    _ => &[1, 1, 2, 2],
                };
                for (n, r) in crown.iter().enumerate() {
                    let y = h + tall + 1 - n as i32;
                    for dx in -r..=*r {
                        for dz in -r..=*r {
                            let edge = *r > 0 && dx.abs() == *r && dz.abs() == *r;
                            if edge && (n == 0 || leaf == B::Pine || share(x + dx * 7 + n as i32, z + dz, 35) > 0.5) {
                                continue;
                            }
                            put(self, x + dx, y, z + dz, leaf, true);
                        }
                    }
                }
                if palm {
                    // Long leaves that hang down at their ends.
                    for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                        put(self, x + dx * 2, h + tall, z + dz * 2, leaf, true);
                        put(self, x + dx * 3, h + tall - 1, z + dz * 3, leaf, true);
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
                let land = LANDS[border(self.along(vx as f32, vz as f32), 1.0).0].0;
                // What they build with: the lowest row, walls, corners and roofs.
                let (base, wall_, post_, roof) = match land {
                    Land::Meadow => (B::Cobble, B::Plank, B::Log, B::Roof),
                    Land::Rain => (B::Cobble, B::Log, B::Cobble, B::Moss),
                    Land::Desert => (B::Brick, B::Brick, B::Brick, B::Brick),
                    Land::Night => (B::Cobble, B::Plank, B::Log, B::Slate),
                    Land::Snow => (B::Cobble, B::Log, B::Log, B::Frost),
                    Land::Autumn => (B::Cobble, B::Plank, B::Log, B::Thatch),
                };
                let street = if land == Land::Snow { B::Cobble } else { B::Path };
                let still = if land == Land::Snow { B::Ice } else { B::Water };
                // Two paths that cross at a well with lamps.
                for i in -24..=24 {
                    for k in 0..3 {
                        put(self, vx + i, h, vz + k - 1, street, false);
                        put(self, vx + k - 1, h, vz + i, street, false);
                    }
                }
                for i in -2..=2i32 {
                    for k in -2..=2i32 {
                        let rim = i.abs() == 2 || k.abs() == 2;
                        put(self, vx + i, h, vz + k, if rim { B::Cobble } else { still }, false);
                        if rim {
                            put(self, vx + i, h + 1, vz + k, B::Cobble, false);
                        }
                        if i.abs() == 2 && k.abs() == 2 {
                            put(self, vx + i, h + 2, vz + k, B::Fence, false);
                            put(self, vx + i, h + 3, vz + k, B::Fence, false);
                        }
                        put(self, vx + i, h + 4, vz + k, if land == Land::Desert { B::Cloth } else { roof }, false);
                    }
                }
                put(self, vx, h + 3, vz, B::Lamp, false);
                for (n, (ox, oz)) in [(-13, -11), (6, -13), (8, 5), (-14, 6), (19, -6), (-24, -4)].into_iter().enumerate() {
                    let q = hash(vx + n as i32, vz, self.seed + 41);
                    let (w, d, up) = (7 + (q % 3) as i32, 6 + (q >> 4) as i32 % 3, 4);
                    if n == 5 {
                        // A field with water in the middle and a fence around it. Where it snows it is a place to skate.
                        let (soil, crop) = match land {
                            Land::Rain => (B::Water, B::Fern),
                            Land::Desert => (B::Sand, B::Cactus),
                            Land::Snow => (B::Ice, B::Air),
                            Land::Autumn => (B::Dirt, B::Pumpkin),
                            _ => (B::Dirt, B::Wheat),
                        };
                        for i in 0..9 {
                            for k in 0..8 {
                                let rim = i == 0 || k == 0 || i == 8 || k == 7;
                                put(
                                    self,
                                    vx + ox + i,
                                    h,
                                    vz + oz + k,
                                    if rim {
                                        B::Dirt
                                    } else if k == 4 {
                                        still
                                    } else {
                                        soil
                                    },
                                    false,
                                );
                                if rim {
                                    put(self, vx + ox + i, h + 1, vz + oz + k, B::Fence, false);
                                } else if k != 4 && (!matches!(crop, B::Pumpkin | B::Cactus) || (i + k * 2) % 3 == 0) {
                                    put(self, vx + ox + i, h + 1, vz + oz + k, crop, false);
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
                                    post_
                                } else if !wall {
                                    B::Air
                                } else if y == 1 {
                                    base
                                } else if window && ((i == 2 || i == w - 3) && (k == 0 || k == d - 1) || (k == 2 || k == d - 3) && (i == 0 || i == w - 1)) {
                                    B::Pane
                                } else {
                                    wall_
                                };
                                put(self, wx, h + y, wz, b, false);
                            }
                            put(self, wx, h, wz, B::Plank, false);
                        }
                    }
                    if land == Land::Desert {
                        // A flat roof with a low wall around it, and striped cloth against the sun.
                        for i in 0..w {
                            for k in 0..d {
                                put(self, vx + ox + i, h + up + 1, vz + oz + k, B::Brick, false);
                                let rim = i == 0 || i == w - 1 || k == 0 || k == d - 1;
                                if rim && (i + k) % 2 == 0 {
                                    put(self, vx + ox + i, h + up + 2, vz + oz + k, B::Brick, false);
                                }
                            }
                            let out = if oz < 0 { d } else { -1 };
                            if (1..w - 1).contains(&i) {
                                put(self, vx + ox + i, h + up, vz + oz + out, B::Cloth, false);
                            }
                        }
                    }
                    // A roof like a tent, along the longer side.
                    for i in (-1..=w).filter(|_| land != Land::Desert) {
                        for k in -1..=d {
                            let up_ = (k + 1).min(d - k);
                            put(self, vx + ox + i, h + up + up_, vz + oz + k, roof, false);
                            if (i == 0 || i == w - 1) && up_ > 0 && (0..d).contains(&k) {
                                for y in 1..up_ {
                                    put(self, vx + ox + i, h + up + y, vz + oz + k, wall_, false);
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
                let shade = (0..TALL).rev().find(|y| solid(self.get(x, *y, z)) || leafy(self.get(x, *y, z))).unwrap_or(0);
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
                if g <= SEA || !(top == B::Air || plant(top)) || self.get(x.floor() as i32, g + 2, z.floor() as i32) != B::Air {
                    continue;
                }
                let s = if ahead > 0.0 { 1.0 } else { -1.0 };
                let turn = if along { (s, 0.0) } else { (0.0, s) };
                let step = (beat * far * 5.0).sin() * 0.16 * ahead.abs().min(1.0);
                let land = LANDS[border(self.along(x, z), 1.0).0].0;
                let (parts, reach) = if near.is_some() { person(land, q, step) } else { beast(land, q, step) };
                out.push(Walker { at: [x, g as f32 + 1.0, z], turn, parts, reach });
            }
        }
        out
    }

    /// Sets the light for a place along the way.
    fn weather(&mut self, s: f32, t: f32) {
        let mut a = Air::at(s);
        // The sun and the moon cross the view while the land goes by.
        let (x, z) = (self.way.0.atan2(self.way.1) - ASIDE + a.aside).sin_cos();
        self.sun = unit([x, a.tall, z]);
        // Now and then there is a soft flash behind the clouds.
        let (n, far) = ((t / 9.0).floor(), (t / 9.0).fract() * 9.0);
        if a.rain > 0.3 && share(n as i32, 7, self.seed) > 0.45 {
            let k = smooth(far * 6.0) * (-far * 2.6).exp() * a.rain;
            a.shade = add(a.shade, [0.50, 0.58, 0.75], k * 0.8);
            for v in [&mut a.high, &mut a.low, &mut a.cloud] {
                *v = add(*v, [0.50, 0.55, 0.75], k * 0.5);
            }
        }
        self.air = a;
    }

    /// Rain, snowflakes and leaves between the eye and what it sees at some distance.
    fn falling(&self, d: V, far: f32, t: f32, mut c: V) -> V {
        let a = &self.air;
        let flat = d[0].hypot(d[2]).max(0.05);
        let round = d[0].atan2(d[2]);
        if a.rain > 0.0 {
            for (i, (r, fine)) in [(3.0f32, 190.0f32), (6.0, 270.0), (12.0, 380.0), (22.0, 480.0)].into_iter().enumerate() {
                if r / flat > far {
                    break;
                }
                let col = (round * fine).floor() as i32;
                let fast = 15.0 + 5.0 * share(col, i as i32, 61);
                let v = (d[1] / flat * r + t * fast) / 2.6 + share(col, i as i32, 62) * 9.0;
                if share(col, v.floor() as i32, 63) < 0.085 * a.rain && v - v.floor() < 0.34 {
                    c = mix(c, [0.46, 0.56, 0.66], 0.42 - 0.07 * i as f32);
                }
            }
        }
        if a.snow + a.leaf > 0.0 {
            for (i, r) in [2.6f32, 4.5, 8.0, 14.0, 24.0].into_iter().enumerate() {
                if r / flat > far {
                    break;
                }
                // The wind carries them to the side, each layer a little differently.
                let u = (round * r + t * (0.35 + 0.12 * i as f32) + 0.25 * (t * 0.6 + i as f32 * 2.0).sin()) * 1.5;
                let v = (d[1] / flat * r + t * 1.25) * 1.5;
                let (p, q) = (u.floor(), v.floor());
                let who = hash(p as i32, q as i32, 71 + i as u32);
                let own = |n: u32| (who >> n & 255) as f32 / 255.0;
                // Each has its place in its cell, and sways in it.
                let (x, y) = (u - p - 0.12 - 0.6 * own(0) - 0.08 * (t * 1.7 + own(8) * 6.0).sin(), v - q - 0.8 * own(8));
                let size = 0.09 + 0.06 * own(16);
                if (0.0..size).contains(&x) && (0.0..size).contains(&y) {
                    if own(4) < 0.62 * a.snow {
                        c = mix(c, [0.80, 0.86, 0.94], 0.82 - 0.1 * i as f32);
                    } else if own(4) > 1.0 - 0.14 * a.leaf {
                        c = mix(c, rgb([0xb0541e, 0xc8862c, 0x8a3418][who as usize % 3]), 0.95);
                    }
                }
            }
        }
        c
    }

    /// Whether the sun reaches a point.
    fn sunny(&self, p: V) -> f32 {
        let d = self.sun;
        let mut cell = p.map(|v| v.floor() as i32);
        let step = d.map(|v| if v > 0.0 { 1 } else { -1 });
        let inv = d.map(|v| if v.abs() < 1e-6 { 1e6 } else { 1.0 / v.abs() });
        let mut next: V = std::array::from_fn(|i| if d[i] > 0.0 { (cell[i] as f32 + 1.0 - p[i]) * inv[i] } else { (p[i] - cell[i] as f32) * inv[i] });
        for _ in 0..34 {
            if cell[1] > self.peak {
                return 1.0;
            }
            let b = self.get(cell[0], cell[1], cell[2]);
            if solid(b) || leafy(b) {
                return 0.0;
            }
            let axis = if next[0] < next[1] && next[0] < next[2] {
                0
            } else if next[1] < next[2] {
                1
            } else {
                2
            };
            next[axis] += inv[axis];
            cell[axis] += step[axis];
        }
        1.0
    }

    /// Draws what the eye sees onto w by h pixels.
    pub fn draw(&mut self, eye: &Eye, s: f32, w: usize, h: usize, t: f32) {
        pulse::at(Step::World);
        self.visit(eye.at[0], eye.at[2]);
        pulse::at(Step::Scene);
        self.weather(s, t);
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
        let weather = self.air.rain + self.air.snow + self.air.leaf > 0.02;
        let parts = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6);
        let band = h.div_ceil(parts * 8);
        share_out(parts, out.chunks_mut(band * w), |job| {
            let mut row = vec![];
            while let Some((n, part)) = job() {
                let y0 = n * band;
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
                    let (far, c) = me.look(eye.at, d, body, t);
                    let c = if weather { me.falling(d, far, t, c) } else { c };
                    // A soft curve keeps torches from burning out.
                    let c = c.map(|v| ((v / (1.0 + v * 0.18)).clamp(0.0, 1.0) * 255.0) as u32);
                    *o = 0xff00_0000 | c[0] << 16 | c[1] << 8 | c[2];
                }
            }
        });
        self.out = out;
    }

    fn sky(&self, d: V, eye: V, t: f32) -> V {
        let (a, m) = (&self.air, self.sun);
        let up = d[1].max(0.0);
        let mut c = mix(a.low, a.high, smooth(up * 2.0));
        // The horizon is brightest under the sun.
        c = mix(c, a.glow, (1.0 - up * 4.0).clamp(0.0, 1.0) * (0.5 + 0.5 * dot(unit([d[0], 0.0, d[2]]), unit([m[0], 0.0, m[2]]))).powi(3) * 0.85);
        if a.stars > 0.0 && up > 0.05 {
            let q = d.map(|v| (v * 130.0).floor() as i32);
            let s = hash(q[0], q[1] * 977 + q[2], 91);
            if s.is_multiple_of(211) {
                c = add(c, rgb(0xcfdcff), (0.35 + 0.45 * (t * 1.3 + (s >> 9) as f32).sin()).max(0.0) * a.stars);
            }
        }
        // A square sun or moon with a glow.
        if a.disc != 0.0 && dot(d, m) > 0.0 {
            let (mr, on) = (unit([m[2], 0.0, -m[0]]), a.disc.abs());
            let (x, y) = (dot(d, mr) / 0.075, (d[1] - m[1]) / 0.075);
            let far = x.abs().max(y.abs());
            if far < 1.0 {
                let (i, j) = (((x + 1.0) * 4.0) as i32, ((y + 1.0) * 4.0) as i32);
                let own = if a.disc < 0.0 {
                    if share(i, j, 95) > 0.72 { rgb(0xa8b4c8) } else { rgb(0xdfe6f0) }.map(|v| v * 0.85)
                } else if far > 0.75 {
                    mix(rgb(0xffd890), a.sun, 0.5)
                } else {
                    mix(rgb(0xfff0c0), a.sun, 0.25)
                };
                c = mix(c, own, on);
            } else {
                let tone = if a.disc < 0.0 { rgb(0x5a78b0) } else { a.sun };
                c = add(c, tone, (1.0 - far / 3.4).max(0.0).powi(2) * 0.4 * on);
            }
        }
        // Flat clouds of blocks. The wind blows against the flight, so they never stand still.
        if d[1] > 0.02 {
            let k = (78.0 - eye[1]) / d[1];
            let (x, z) = ((eye[0] + d[0] * k + t * 3.8 * self.way.0) / 11.0, (eye[2] + d[2] * k + t * 3.8 * self.way.1) / 11.0);
            if cloud([x.floor(), 3.0, z.floor()], 0.23) > a.cover {
                c = mix(c, a.cloud, a.thick * (1.0 - k / 620.0).clamp(0.0, 1.0));
            }
        }
        c
    }

    fn look(&self, from: V, d: V, body: Option<(f32, V, V)>, t: f32) -> (f32, V) {
        let end = self.far;
        let near = body.map_or(end, |b| b.0);
        if from[1] > self.peak as f32 + 1.0 && d[1] >= 0.0 && body.is_none() {
            return (end, self.sky(d, from, t));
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
                    // Never back: along the edge of a block, rounding can put the place on the side it
                    // had left already. Stepping back there and leaping again would go on forever.
                    next = std::array::from_fn(|i| if d[i] > 0.0 { (cell[i] as f32 + 1.0 - from[i]) * inv[i] } else { (from[i] - cell[i] as f32) * inv[i] }.max(far));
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
                        let deep = mix(rgb(0x0a1e3c), self.air.low, 0.35);
                        let tone = add(mix(deep, mirror, 0.3 + 0.6 * (1.0 + d[1]).powi(3)), rgb(0xff9a3c), g * g * 0.35);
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
                        color = Some((c.0, self.shade(b, cell, add(from, d, c.0), [if d[0] > 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0])));
                        break;
                    }
                }
                B::Tuft | B::Fern | B::Shrub | B::Weed => {
                    if let Some((k, c)) = self.tuft(b, from, d, cell) {
                        color = Some((k, c));
                        break;
                    }
                }
                _ => {
                    let p = add(from, d, far);
                    let hole = leafy(b) && {
                        let (u, v) = flat(p, axis);
                        share(u + b as i32, v, 97) > 0.8
                    };
                    if !hole {
                        let mut air = cell;
                        air[axis] -= step[axis];
                        let mut n = [0.0; 3];
                        n[axis] = -step[axis] as f32;
                        color = Some((far, self.shade(b, air, p, n)));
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
        let from_ = self.air.haze;
        let haze = |k: f32| smooth((k / end - from_) / (0.98 - from_));
        let veil = |c: V, k: f32| if haze(k) > 0.0 { mix(c, self.sky(d, from, t), haze(k)) } else { c };
        match water {
            Some((at, tone)) => (at, veil(mix(c, tone, (0.62 + (k - at) * 0.12).min(0.95)), at)),
            None => (k, veil(c, k)),
        }
    }

    fn dress(&self, (c, at): (V, V)) -> V {
        let q = [at[0].floor() as i32, (at[1] + 0.5) as i32, at[2].floor() as i32];
        let g = self.glow[self.spot(q[0], q[1].min(TALL - 1), q[2])] as f32 / 14.0;
        // Lanterns shine by themselves.
        if c[0] > 1.0 {
            return c;
        }
        let sun = if self.air.sun[0] > 0.15 { self.sunny(add(at, [0.0, 1.3, 0.0], 1.0)) } else { 0.5 };
        let l = self.under(g, 1.0, 0.95, sun * 0.75);
        std::array::from_fn(|i| c[i] * l[i])
    }

    /// Light from the sky, from torches and from the sun or moon together.
    fn under(&self, torch: f32, open: f32, side: f32, sun: f32) -> V {
        let (a, m) = (&self.air, open * side);
        let f = torch.powf(1.7) * 1.35 * a.torch;
        let warm = [1.12, 0.74, 0.36];
        std::array::from_fn(|i| a.shade[i] * m * 1.25 + a.sun[i] * sun + warm[i] * f + [0.02, 0.025, 0.045][i])
    }

    /// The colour of a point on a block. "air" is the empty cell in front of it.
    fn shade(&self, b: B, air: [i32; 3], p: V, n: V) -> V {
        let (axis, face) = if n[1] != 0.0 {
            (1, if n[1] > 0.0 { 1 } else { 2 })
        } else if (p[0] - p[0].round()).abs() < (p[2] - p[2].round()).abs() {
            (0, 0)
        } else {
            (2, 0)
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
        let side = [0.8, if n[1] > 0.0 { 1.0 } else { 0.55 }, 0.62][axis];
        let k = dot(n, self.sun);
        let sun = if k <= 0.0 || self.air.sun[0] < 0.01 {
            0.0
        } else if self.air.sun[0] < 0.15 {
            // Moonlight is too weak for sharp shadows.
            open / total * k.sqrt()
        } else {
            self.sunny(add(p, n, 0.02)) * k.sqrt()
        };
        let l = self.under(torch / total, open / total, side, sun);
        std::array::from_fn(|i| c[i] * l[i])
    }

    /// Grass blades and flowers on two crossed planes.
    fn tuft(&self, b: B, from: V, d: V, cell: [i32; 3]) -> Option<(f32, V)> {
        let o = [from[0] - cell[0] as f32 - 0.5, from[1] - cell[1] as f32, from[2] - cell[2] as f32 - 0.5];
        let q = hash(cell[0], cell[2], 99);
        for s in [1.0f32, -1.0] {
            let k = -(o[0] + s * o[2]) / (d[0] + s * d[2]);
            let p = add(o, d, k);
            if k > 0.0 && p[0].abs() < 0.5 && p[2].abs() < 0.5 && (0.0..1.0).contains(&p[1]) {
                let (u, v) = (((p[0] + 0.5) * 16.0) as i32, (p[1] * 16.0) as i32);
                let flower = b == B::Tuft && q.is_multiple_of(4);
                let on = if b == B::Shrub {
                    // Dry twigs that fork.
                    let up = v - 2;
                    v < 3 && (u - 8).abs() < 1 || (0..9).contains(&up) && ((u - 8).abs() == up / 2 + 1 || (u - 8).abs() == up / 3) && share(u, v, q & 15) > 0.2
                } else if b == B::Fern {
                    // Broad leaves that hang to both sides.
                    let out = (u - 8).abs();
                    v < 13 - out && (v + out + (q & 1) as i32) % 3 != 0 && v > out / 3
                } else if flower {
                    (u - 8).abs() < 1 && v < 9 || (u - 8).pow(2) + (v - 10).pow(2) < 6
                } else {
                    v < 3 + (share(u, q as i32 & 7, 98) * 10.0) as i32 && share(u, 3, 96) > 0.25
                };
                if on {
                    let c = if flower && v >= 8 {
                        [0xe84a4a, 0xf0d040, 0x7aa0f0, 0xf0f0f0][(q >> 5) as usize % 4]
                    } else {
                        let list: [u32; 2] = match b {
                            B::Fern => [0x2f6a34, 0x468a40],
                            B::Shrub => [0x7a5a34, 0x8c6a40],
                            B::Weed => [0x9a6a2c, 0xb88a3a],
                            _ => [0x4f8a35, 0x67a844],
                        };
                        list[(u & 1) as usize]
                    };
                    let g = self.glow[self.spot(cell[0], cell[1], cell[2])] as f32 / 14.0;
                    let sun = if self.air.sun[0] > 0.15 { self.sunny([cell[0] as f32 + 0.5, cell[1] as f32 + 0.6, cell[2] as f32 + 0.5]) } else { 0.5 };
                    let l = self.under(g, 1.0, 0.9, sun * 0.75);
                    let c = rgb(c);
                    return Some((k, std::array::from_fn(|i| c[i] * l[i])));
                }
            }
        }
        None
    }
}

const KINDS: [B; 37] = [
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
    B::Cactus,
    B::Brick,
    B::Cloth,
    B::Moss,
    B::Slate,
    B::Pine,
    B::Amber,
    B::Rust,
    B::Dry,
    B::Thatch,
    B::Ice,
    B::Pumpkin,
    B::Fern,
    B::Shrub,
    B::Weed,
    B::Dark,
    B::Frost,
];

/// Grass, flowers and twigs, which one can walk through.
fn plant(b: B) -> bool {
    matches!(b, B::Tuft | B::Fern | B::Shrub | B::Weed)
}
fn leafy(b: B) -> bool {
    matches!(b, B::Leaves | B::Blossom | B::Dark | B::Pine | B::Amber | B::Rust)
}
/// Whether it stops light.
fn solid(b: B) -> bool {
    !(leafy(b) || plant(b) || matches!(b, B::Air | B::Water | B::Torch | B::Fence | B::Pane | B::Lamp | B::Pumpkin))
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
                    if p.face == 3 {
                        best = Some((k, rgb(p.color).map(|v| v * 1.1)));
                        continue;
                    }
                    let mut c = rgb(p.color);
                    let grain = share(px(0) + px(2) * 9, px(1) + side as i32 * 9, p.color);
                    c = c.map(|v| (v * (0.86 + 0.22 * grain) * [0.84, 1.0, 0.94][side]).min(0.99));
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
        ground.max(SEA) as f32 + 12.5
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::BlockWorld.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        self.flow += dt;
        let small = self.place == Place::Thumb;
        let (w, h) = c.size();
        if self.world.is_none() {
            // On average the flight turns a little from where it begins.
            let mut world = World::new(self.seed, if small { 8 } else { 16 }, (self.heading + 0.1).sin_cos());
            // It begins beside a village on a sunny day.
            let first = |w: &World| (0..50).find_map(|i| w.village(i * 76 + 40, 40)).unwrap_or((40, 40, SEA));
            let (x, z, _) = first(&world);
            world.zero = world.along(x as f32, z as f32) - 62.0;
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
            world.crowd = o.amount;
            let began = std::time::Instant::now();
            let eye = Eye { at: [self.at.0, self.high, self.at.1], yaw: self.heading - ASIDE, pitch: -0.2 };
            // The small picture stays where it is, and only its weather changes.
            let s = if small { 95.0 + (self.flow / 20.0).fract() * round() } else { world.along(self.at.0, self.at.1) };
            world.draw(&eye, s, self.size.0, self.size.1, self.flow);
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
        crate::savers::scene::film(SaverKind::BlockWorld, "film-blocks", 26.0, 32.0);
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        let mut start = 0.0;
        for (i, (land, long)) in LANDS.into_iter().enumerate() {
            let mut w = World::new(12345, 16, (0.6, 0.8));
            // The village nearest to the middle of this land.
            let goal = start + long * 0.45;
            start += long;
            let far = |v: &(i32, i32, i32)| (w.along(v.0 as f32, v.1 as f32) - goal).abs();
            let v = (0..400).filter_map(|i| w.village(i % 20 * 76 + 40, i / 20 * 76 + 40)).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
            let yaw = 0.6f32.atan2(0.8) - ASIDE + 0.25;
            let at = [v.0 as f32 - yaw.sin() * 34.0, 0.0, v.1 as f32 - yaw.cos() * 34.0];
            let eye = Eye { at: [at[0], Blocks::clear(&w, at[0], at[2], (0.0, 0.0)), at[2]], yaw, pitch: -0.2 };
            let s = w.along(at[0], at[2]);
            w.crowd = 1.0;
            let began = std::time::Instant::now();
            w.draw(&eye, s, 640, 360, 20.0);
            let first = began.elapsed().as_millis();
            w.draw(&eye, s, 640, 360, 20.0);
            println!("{land:?}: {first} ms, then {} ms", began.elapsed().as_millis() - first);
            let mut p = crate::paint::Paint::new(960, 540, 1.0);
            p.picture([0.0, 0.0, 960.0, 540.0], (640, 360), &w.out, true);
            p.save(&format!("land-{i}"));
        }
    }

    #[test]
    fn looking_along_the_edges_of_blocks_comes_to_an_end() {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut w = World::new(12345, 16, (0.6, 0.8));
            w.visit(636.0, 636.0);
            for i in 0..40 {
                for j in 0..60 {
                    // Right beside an edge, and drifting towards it or away from it very slowly.
                    let (near, drift) = (636.0 + (i - 20) as f32 * 6.1e-5, 1e-7 * 1.13f32.powi(j));
                    for (side, ahead) in [(drift, 1.0), (-drift, 1.0), (drift, -1.0), (-drift, -1.0)] {
                        for fall in [-0.0037, -0.12, -0.3] {
                            w.look([near, 40.9, 635.95], unit([side, fall, ahead]), None, 0.0);
                            w.look([635.95, 40.9, near], unit([ahead, fall, side]), None, 0.0);
                        }
                    }
                }
            }
            let _ = tell.send(());
        });
        assert!(told.recv_timeout(std::time::Duration::from_secs(60)).is_ok(), "a ray never ended");
    }

    #[test]
    fn the_flight_stays_above_the_ground() {
        let cfg = crate::config::Config::default();
        let now = crate::savers::Now::default();
        let mut s = Blocks::new(Place::Full, 4);
        // Long enough to pass through all the lands.
        for f in 0..4300 {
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
