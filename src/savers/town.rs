//! An old town at night, in pixel art: a street that never ends, with people going about their
//! evening between lit windows, forges, taverns and ruins.
//!
//! Everything is drawn by code on a grid of large pixels. Distance is built from silhouettes that
//! pass more slowly the farther away they are, and light falls in a few hard steps.

use super::floating::{Floating, Look};
use super::scene::Pace;
use super::{Place, Tick};
use crate::canvas::{Canvas, Color, BLACK};
use crate::config::SaverKind;
use crate::rng::Rng;

/// Rows of large pixels on a screen.
pub const ROWS: usize = 270;
/// The street, in rows from the top.
const GROUND: i32 = 226;

/// 0xAARRGGBB. Alpha 0 is a hole, GLOW is a pixel that shines by itself, anything else is lit.
type Px = u32;
const SOLID: Px = 0xff00_0000;
const GLOW: Px = 0xfe00_0000;

const STONE: [u32; 5] = [0x24232e, 0x45444f, 0x67636b, 0x8d8580, 0xb6aa98];
const SANDY: [u32; 5] = [0x33231c, 0x6a4830, 0x977046, 0xc29a62, 0xe6c88f];
const ROOF: [u32; 5] = [0x3d1013, 0x7c251c, 0xb23f26, 0xd8623a, 0xf09a5c];
const SLATE: [u32; 5] = [0x161a2c, 0x2a3350, 0x3f4d72, 0x5c6d94, 0x8597b8];
const WOOD: [u32; 5] = [0x1c110d, 0x3a2417, 0x5b3a22, 0x82552f, 0xaa7743];
const LEAF: [u32; 5] = [0x12281c, 0x234a28, 0x3d7136, 0x6f9a3c, 0xb0c152];
const CLOTH: [u32; 8] = [0xa83232, 0x3f6fa8, 0x4f8a4a, 0xc08a34, 0x7a4a8c, 0xb8b0a0, 0x35607a, 0xa85a2a];
const SKIN: [u32; 4] = [0xf0c8a0, 0xd8a074, 0xa8704a, 0x74482e];
const HAIR: [u32; 5] = [0x2a1a14, 0x6a3a1c, 0xb8802c, 0x8a8a90, 0x14141c];

fn hash(x: i32, y: i32, n: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ n.wrapping_mul(0x9e37_79b9);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}
fn share(x: i32, y: i32, n: u32) -> f32 {
    (hash(x, y, n) >> 8) as f32 / (1u32 << 24) as f32
}
fn noise(x: f32, y: f32, n: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (super::smooth(x - i), super::smooth(y - j));
    let at = |a: i32, b: i32| share(i as i32 + a, j as i32 + b, n);
    (at(0, 0) * (1.0 - f) + at(1, 0) * f) * (1.0 - g) + (at(0, 1) * (1.0 - f) + at(1, 1) * f) * g
}
/// The classic pattern for mixing two colours: a threshold from 0 to 1 for every pixel.
fn weave(x: i32, y: i32) -> f32 {
    const M: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    (M[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| ((a >> s & 255) as f32 * (1.0 - t) + (b >> s & 255) as f32 * t) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// A picture made of large pixels.
#[derive(Clone, Default)]
pub struct Pix {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Px>,
}

impl Pix {
    pub fn new(w: i32, h: i32) -> Pix {
        Pix { w, h, px: vec![0; (w * h) as usize] }
    }
    fn set(&mut self, x: i32, y: i32, c: Px) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
    fn get(&self, x: i32, y: i32) -> Px {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize]
        } else {
            0
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Px) {
        for j in y..y + h {
            for i in x..x + w {
                self.set(i, j, c);
            }
        }
    }
    fn stamp(&mut self, o: &Pix, x: i32, y: i32) {
        for j in 0..o.h {
            for i in 0.max(-x)..o.w.min(self.w - x) {
                let c = o.px[(j * o.w + i) as usize];
                if c >> 24 != 0 {
                    self.set(x + i, y + j, c);
                }
            }
        }
    }

    /// Rough blocks of stone. The left side catches the light, the right side is in shadow.
    fn stone(&mut self, x: i32, y: i32, w: i32, h: i32, pal: &[u32; 5], seed: u32) {
        let (mut top, mut row) = (0, 0);
        while top < h {
            let tall = 5 + (hash(row, 1, seed) % 3) as i32;
            let mut left = -((hash(row, 2, seed) % 9) as i32);
            let mut n = 0;
            while left < w {
                let wide = 7 + (hash(row, n + 10, seed) % 9) as i32;
                let tone = share(row, n + 40, seed);
                for j in 0..tall.min(h - top) {
                    for i in left.max(0)..(left + wide).min(w) {
                        let mut v = 1.3 + tone * 1.3;
                        let (edge, last) = (i == left || j == 0, i == left + wide - 1 || j == tall - 1);
                        if last {
                            v = 0.0;
                        } else if edge {
                            v += 0.9;
                        } else if share(x + i, y + top + j, seed + 5) > 0.88 {
                            v -= 0.8;
                        }
                        // Shadow gathers on the right and at the foot.
                        let side = i as f32 / w.max(1) as f32;
                        v -= (side - 0.55).max(0.0) * 2.4;
                        let k = v.floor() + ((v - v.floor()) > weave(x + i, y + top + j)) as i32 as f32;
                        self.set(x + i, y + top + j, SOLID | pal[(k.max(0.0) as usize).min(4)]);
                    }
                }
                left += wide;
                n += 1;
            }
            top += tall;
            row += 1;
        }
    }

    /// Teeth along the top of a wall.
    fn teeth(&mut self, x: i32, y: i32, w: i32, pal: &[u32; 5], seed: u32) {
        self.stone(x - 2, y, w + 4, 5, pal, seed + 3);
        self.rect(x - 2, y + 5, w + 4, 1, SOLID | pal[0]);
        for i in (0..w + 1).step_by(9) {
            self.stone(x - 2 + i, y - 6, 6.min(w + 4 - i), 6, pal, seed + i as u32);
        }
    }

    /// Rows of round tiles on a roof that gets narrower towards the top.
    fn tiles(&mut self, x: i32, y: i32, w: i32, h: i32, top: i32, pal: &[u32; 5], seed: u32) {
        for j in 0..h {
            let k = j as f32 / (h - 1).max(1) as f32;
            let wide = (top as f32 + (w - top) as f32 * k) as i32;
            let left = x + (w - wide) / 2;
            for i in 0..wide {
                let (row, col) = (j / 4, (left + i + (j / 4 % 2) * 3) / 6);
                let (inx, iny) = ((left + i + (j / 4 % 2) * 3).rem_euclid(6), j % 4);
                let mut v = 1.4 + share(row, col, seed) * 1.5;
                if iny == 3 && inx != 0 || inx == 0 {
                    v -= 1.4;
                } else if iny == 0 {
                    v += 0.6;
                }
                v += 0.8 - 1.8 * i as f32 / wide.max(1) as f32;
                let q = v.floor() + ((v - v.floor()) > weave(left + i, y + j)) as i32 as f32;
                self.set(left + i, y + j, SOLID | pal[(q.max(0.0) as usize).min(4)]);
            }
        }
        self.rect(x - 1, y + h, w + 2, 2, SOLID | pal[0]);
    }

    fn planks(&mut self, x: i32, y: i32, w: i32, h: i32, upright: bool, seed: u32) {
        for j in 0..h {
            for i in 0..w {
                let (a, b) = if upright { (i, j) } else { (j, i) };
                let board = a / 5;
                let mut v = 1.2 + share(board, 0, seed) * 1.4 + (noise(b as f32 * 0.18, a as f32 * 0.9, seed) - 0.5) * 1.6;
                if a % 5 == 4 {
                    v = 0.0;
                }
                self.set(x + i, y + j, SOLID | WOOD[(v.max(0.0) as usize).min(4)]);
            }
        }
    }
    /// A beam with a light edge.
    fn beam(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.planks(x, y, w, h, h > w, (x * 7 + y) as u32);
        if h > w {
            self.rect(x, y, 1, h, SOLID | WOOD[3]);
            self.rect(x + w - 1, y, 1, h, SOLID | WOOD[0]);
        } else {
            self.rect(x, y, w, 1, SOLID | WOOD[3]);
            self.rect(x, y + h - 1, w, 1, SOLID | WOOD[0]);
        }
    }

    /// An opening with a round top, framed with stones. "fill" colours it by place.
    fn arch(&mut self, x: i32, y: i32, w: i32, h: i32, pal: &[u32; 5], frame: i32, mut fill: impl FnMut(i32, i32) -> Px) {
        let r = w as f32 / 2.0;
        for j in -frame..h {
            for i in -frame..w + frame {
                let (dx, dy) = (i as f32 + 0.5 - r, r - j as f32 - 0.5);
                let d = if dy > 0.0 { dx.hypot(dy) } else { dx.abs() };
                if d < r {
                    self.set(x + i, y + j, fill(i, j));
                } else if d < r + frame as f32 {
                    let a = if dy > 0.0 { (dy.atan2(dx) * r / 5.0) as i32 } else { 90 + j / 5 };
                    let part = if dy > 0.0 { (dy.atan2(dx) * r / 5.0).fract() } else { (j as f32 / 5.0).fract() };
                    let v = if part < 0.17 { 0 } else { 2 + (hash(a, dx.signum() as i32, 77) % 3) as usize };
                    self.set(x + i, y + j, SOLID | pal[v.min(4)]);
                }
            }
        }
    }

    /// A lit window with bars. Someone may be standing behind it.
    fn window(&mut self, x: i32, y: i32, w: i32, h: i32, pal: &[u32; 5], lit: u32, seed: u32) {
        let on = lit != 0;
        let body = hash(seed as i32, 3, 9).is_multiple_of(3) as i32;
        let at = 2 + (hash(seed as i32, 4, 9) % w.max(1) as u32) as i32 / 2;
        self.arch(x, y, w, h, pal, 2, |i, j| {
            if !on {
                return SOLID | if (i + j) % 5 == 0 { 0x1a2038 } else { 0x0e1220 };
            }
            let bar = i == w / 2 || j == h / 3 || j == h * 2 / 3;
            let head = body == 1 && ((i - at).pow(2) + (j - h / 2 - 1).pow(2) < 5 || (j > h / 2 + 2 && (i - at).abs() < 4));
            if bar || head {
                SOLID | blend(lit, 0x20100a, 0.82)
            } else {
                GLOW | blend(lit, 0xfff4c8, 0.45 * (1.0 - j as f32 / h as f32))
            }
        });
        self.rect(x - 3, y + h, w + 6, 2, SOLID | pal[3]);
        self.rect(x - 3, y + h + 2, w + 6, 1, SOLID | pal[0]);
    }

    fn door(&mut self, x: i32, w: i32, h: i32, pal: &[u32; 5]) {
        self.arch(x, GROUND - h, w, h, pal, 3, |i, j| {
            let v = if i % 4 == 3 { 0 } else { 1 + (share(i / 4, j / 9, 5) * 2.0) as usize };
            SOLID | if j % 11 == 6 { 0x2a2a30 } else { WOOD[v] }
        });
        self.set(x + w - 4, GROUND - h / 2, SOLID | 0xd8b050);
    }

    /// Leaves in clumps that catch light at the top left.
    fn leaves(&mut self, x: i32, y: i32, rx: i32, ry: i32, seed: u32) {
        for n in 0..(rx * ry / 9).clamp(5, 60) {
            let (a, r) = (share(n, 1, seed) * std::f32::consts::TAU, share(n, 2, seed).sqrt());
            let (cx, cy) = (x + (a.cos() * r * rx as f32) as i32, y + (a.sin() * r * ry as f32) as i32);
            let s = 3 + (hash(n, 3, seed) % 3) as i32;
            for j in -s..=s {
                for i in -s..=s {
                    if i * i + j * j > s * s + (hash(cx + i, cy + j, seed) % 5) as i32 - 2 {
                        continue;
                    }
                    let up = -((cy + j - y) as f32 / ry as f32) - (cx + i - x) as f32 / rx as f32 * 0.6 - (i + j) as f32 / s as f32 * 0.5;
                    let v = 1.6 + up * 1.1 + (share(cx + i, cy + j, seed + 8) - 0.5);
                    self.set(cx + i, cy + j, SOLID | LEAF[(v.max(0.0) as usize).min(4)]);
                }
            }
        }
    }
    fn ivy(&mut self, x: i32, y: i32, w: i32, h: i32, seed: u32) {
        for i in 0..w {
            let len = (noise(i as f32 * 0.22, 1.0, seed) * h as f32) as i32;
            for j in 0..len {
                if share(x + i, y + j, seed) > 0.28 {
                    let v = (share(x + i, y + j, seed + 1) * 3.0 + if j < 3 { 1.2 } else { 0.4 }) as usize;
                    self.set(x + i, y + j, SOLID | LEAF[v.min(4)]);
                }
            }
        }
    }
    fn banner(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for i in 0..w {
            let tail = h + (i - w / 2).abs() - w / 2;
            for j in 0..tail {
                let fold = ((i as f32 * 1.1 + j as f32 * 0.12).sin() * 0.5 + 0.5) * 0.45;
                let mark = (i - w / 2).abs() + (j - h / 2).abs() < w / 4;
                self.set(x + i, y + j, SOLID | blend(if mark { 0xe8c860 } else { c }, 0x14080c, fold));
            }
        }
        self.rect(x - 2, y - 1, w + 4, 2, SOLID | WOOD[3]);
    }
    fn barrel(&mut self, x: i32, y: i32) {
        for j in 0..13 {
            let b = if (3..10).contains(&j) { 0 } else { 1 };
            for i in b..11 - b {
                let v = if j == 3 || j == 9 { 0x4a4a52 } else { WOOD[[1, 2, 3, 3, 2, 3, 2, 2, 1, 1, 0][i as usize]] };
                self.set(x + i, y - 13 + j, SOLID | v);
            }
        }
    }
    fn crate_of(&mut self, x: i32, y: i32, fruit: u32) {
        self.planks(x, y - 7, 13, 7, false, x as u32);
        self.rect(x, y - 7, 1, 7, SOLID | WOOD[3]);
        for i in 0..5 {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                self.set(x + 1 + i * 2 + dx, y - 9 + dy + (i % 2), SOLID | blend(fruit, 0x000000, if dx + dy == 2 { 0.35 } else { 0.0 }));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fire,
    Lamp,
    Window,
    Colored(u32),
}

/// A light in a lot: place, reach and kind.
#[derive(Clone, Copy)]
struct Lamp {
    x: i32,
    y: i32,
    r: f32,
    kind: Kind,
}

/// Someone who stays at a place and does something there.
#[derive(Clone, Copy, PartialEq)]
pub enum Job {
    Walk,
    Guard,
    Smith,
    Sell,
    Drink,
    Play,
    Cook,
}

struct Body {
    x: i32,
    y: i32,
    pick: u32,
    job: Job,
    left: bool,
}

/// One building, or the space between two.
struct Lot {
    at: i32,
    pix: Pix,
    lamps: Vec<Lamp>,
    folk: Vec<Body>,
    fires: Vec<(i32, i32, i32)>,
}

impl Lot {
    fn lamp(&mut self, x: i32, y: i32, r: f32, kind: Kind) {
        self.lamps.push(Lamp { x, y, r, kind });
    }
    /// An iron lantern on a bracket.
    fn lantern(&mut self, x: i32, y: i32) {
        let p = &mut self.pix;
        p.rect(x - 1, y - 5, 1, 4, SOLID | 0x2a2a34);
        p.rect(x - 2, y - 2, 5, 1, SOLID | 0x3a3a44);
        p.rect(x - 2, y - 1, 5, 5, GLOW | 0xffc860);
        p.rect(x, y, 1, 3, GLOW | 0xfff4c0);
        p.rect(x - 2, y + 4, 5, 1, SOLID | 0x3a3a44);
        self.lamp(x, y + 1, 46.0, Kind::Lamp);
    }
    fn folk(&mut self, x: i32, y: i32, pick: u32, job: Job, left: bool) {
        self.folk.push(Body { x, y, pick, job, left });
    }

    /// The n-th lot of the street. The same number always gives the same lot.
    fn build(at: i32, n: i32, seed: u32) -> Lot {
        let mut r = Rng::new(((seed as u64) << 32) | (n as u32).wrapping_mul(0x9e37) as u64);
        // Room is left for the small numbers that are added to it below.
        let s = r.next() >> 4;
        let mut o = Lot { at, pix: Pix::default(), lamps: vec![], folk: vec![], fires: vec![] };
        let pal = if r.unit() < 0.45 { &SANDY } else { &STONE };
        let warm = [0xffc24a, 0xffa838, 0xffd878][s as usize % 3];
        // Never the same kind twice in a row.
        match (n * 5).rem_euclid(8) {
            0 => {
                // A watch tower with a pointed roof, and a guard at its foot.
                let (w, h) = (54, 128 + (s % 22) as i32);
                o.pix = Pix::new(w + 26, ROWS as i32);
                let (x, y) = (13, GROUND - h);
                o.pix.stone(x, y, w, h, pal, s);
                o.pix.teeth(x - 3, y, w + 6, pal, s);
                o.pix.stone(x + 7, y - 24, w - 14, 20, pal, s + 9);
                o.pix.tiles(x + 1, y - 58, w - 2, 34, 2, &ROOF, s);
                o.pix.rect(x + w / 2, y - 68, 1, 10, SOLID | WOOD[2]);
                for i in 0..9 {
                    o.pix.rect(x + w / 2 + 1 + i, y - 68 + i / 4, 1, 6 - i * 2 / 3, SOLID | blend(0xc8323a, 0x500a14, (i % 4) as f32 / 5.0));
                }
                for (i, j, lit) in [(22, -19, warm), (12, 24, warm), (32, 52, 0), (14, 74, warm)] {
                    o.pix.window(x + i, y + j, 9, 14, pal, lit, s.wrapping_add_signed(j));
                    if lit != 0 {
                        o.lamp(x + i + 4, y + j + 8, 26.0, Kind::Window);
                    }
                }
                o.pix.door(x + 28, 17, 29, pal);
                o.lantern(x + 20, GROUND - 32);
                o.pix.ivy(x, y + 60, 16, 40, s);
                o.folk(x + 14, GROUND, s, Job::Guard, true);
            }
            1 => {
                // A tavern with its front open, so the fire and the guests can be seen.
                let (w, h) = (132, 92);
                o.pix = Pix::new(w + 16, ROWS as i32);
                let (x, y) = (8, GROUND - h);
                o.pix.stone(x, y + 38, w, h - 38, &STONE, s);
                for j in 0..36 {
                    for i in 0..w {
                        let v = noise((x + i) as f32 * 0.2, j as f32 * 0.2, s) + share(i, j, s) * 0.3;
                        o.pix.set(x + i, y + 2 + j, SOLID | if v > 0.75 { 0xc8b088 } else { 0xb09870 });
                    }
                }
                o.pix.tiles(x - 7, y - 42, w + 14, 42, w - 44, if s.is_multiple_of(3) { &SLATE } else { &ROOF }, s);
                o.pix.stone(x + 98, y - 62, 15, 30, &STONE, s + 2);
                for i in 0..5 {
                    o.pix.beam(x + i * 32, y, 4, 38);
                }
                o.pix.beam(x - 2, y, w + 4, 4);
                for (i, lit) in [(11, warm), (43, 0), (75, warm), (107, warm)] {
                    o.pix.window(x + i, y + 11, 13, 17, &WOOD, lit, s + i as u32);
                    if lit != 0 {
                        o.lamp(x + i + 6, y + 20, 30.0, Kind::Window);
                    }
                }
                // The room.
                let (rx, ry, rw, rh) = (x + 6, y + 44, w - 12, h - 46);
                o.pix.stone(rx, ry, rw, rh, &SANDY, s + 4);
                for j in 0..rh {
                    for i in 0..rw {
                        let c = o.pix.get(rx + i, ry + j);
                        o.pix.set(rx + i, ry + j, SOLID | blend(c & 0xff_ffff, 0x2a1420, 0.5));
                    }
                }
                o.pix.beam(x - 2, y + 38, w + 4, 6);
                for i in [0, 44, 86, 126] {
                    o.pix.beam(x + i, y + 42, 6, h - 42);
                }
                let fx = x + 24;
                o.pix.stone(fx - 15, GROUND - 32, 32, 32, &STONE, s + 6);
                o.pix.arch(fx - 9, GROUND - 23, 20, 23, &SANDY, 3, |_, _| SOLID | 0x160a0c);
                o.fires.push((fx + 1, GROUND - 1, 13));
                o.lamp(fx + 1, GROUND - 10, 74.0, Kind::Fire);
                o.pix.planks(x + 54, GROUND - 13, 30, 3, false, 4);
                o.pix.rect(x + 57, GROUND - 10, 2, 10, SOLID | WOOD[2]);
                o.pix.rect(x + 79, GROUND - 10, 2, 10, SOLID | WOOD[2]);
                o.pix.rect(x + 68, GROUND - 17, 2, 4, SOLID | 0xe8e0d0);
                o.pix.rect(x + 68, GROUND - 19, 2, 2, GLOW | 0xffe080);
                o.lamp(x + 69, GROUND - 18, 34.0, Kind::Lamp);
                o.folk(x + 53, GROUND, s, Job::Drink, false);
                o.folk(x + 86, GROUND, s / 7, Job::Drink, true);
                o.pix.barrel(x + 96, GROUND);
                o.pix.barrel(x + 107, GROUND);
                o.pix.barrel(x + 101, GROUND - 13);
                o.folk(x + 121, GROUND, s / 11, Job::Play, true);
                o.pix.beam(x + w - 2, y + 48, 14, 2);
                o.pix.rect(x + w + 3, y + 50, 9, 9, SOLID | 0x6a3a1c);
                o.pix.rect(x + w + 5, y + 52, 4, 5, SOLID | 0xe8c050);
            }
            2 => {
                // A town wall with a gate to walk through, and banners.
                let (w, h) = (150, 84);
                o.pix = Pix::new(w, ROWS as i32);
                let y = GROUND - h;
                o.pix.stone(0, y, w, h, pal, s);
                o.pix.teeth(2, y, w - 4, pal, s);
                o.pix.stone(44, y - 26, 62, 26, pal, s + 1);
                o.pix.teeth(44, y - 26, 62, pal, s + 2);
                o.pix.arch(56, GROUND - 58, 38, 58, pal, 6, |_, _| 0);
                for i in 0..6 {
                    let tall = 12 + (i % 2) * 3;
                    o.pix.rect(58 + i * 7, GROUND - 60, 2, tall, SOLID | 0x30303a);
                }
                let c = CLOTH[s as usize % 5];
                o.pix.banner(24, y + 16, 15, 38, c);
                o.pix.banner(112, y + 16, 15, 38, c);
                o.lantern(48, GROUND - 34);
                o.lantern(103, GROUND - 34);
                o.pix.ivy(118, y + 4, 32, 34, s);
                o.pix.window(68, y - 17, 11, 13, pal, warm, s);
                o.lamp(73, y - 10, 28.0, Kind::Window);
                o.folk(40, GROUND, s, Job::Guard, false);
                o.folk(110, GROUND, s / 5, Job::Guard, true);
            }
            3 => {
                // A market stall under a striped awning.
                o.pix = Pix::new(96, ROWS as i32);
                let c = CLOTH[s as usize % 5];
                for i in [8, 84] {
                    o.pix.beam(i, GROUND - 48, 3, 48);
                }
                for j in 0..15 {
                    for i in 0..88 - j / 4 {
                        let stripe = (i / 8) % 2 == 0;
                        let v = blend(if stripe { c } else { 0xe8dcc0 }, 0x180a10, if j < 2 { 0.0 } else { j as f32 / 28.0 });
                        if j < 11 || (i % 8 - 4i32).abs() < 15 - j {
                            o.pix.set(4 + i, GROUND - 58 + j, SOLID | v);
                        }
                    }
                }
                o.pix.planks(8, GROUND - 16, 80, 16, true, s);
                o.pix.beam(6, GROUND - 18, 84, 3);
                for (i, f) in [0xd83a2a, 0xe8a030, 0x78a83a, 0xc86a8a, 0xe8d060].into_iter().enumerate() {
                    o.pix.crate_of(10 + i as i32 * 15, GROUND - 18, f);
                }
                o.lantern(27, GROUND - 38);
                o.lantern(68, GROUND - 38);
                o.folk(47, GROUND - 12, s, Job::Sell, s.is_multiple_of(2));
            }
            4 => {
                // A potion shop, its shelves full of bottles that glow.
                let (w, h) = (124, 84);
                o.pix = Pix::new(w + 16, ROWS as i32);
                let (x, y) = (8, GROUND - h);
                o.pix.planks(x, y, w, 34, true, s);
                o.pix.stone(x, y + 34, w, h - 34, &STONE, s);
                o.pix.stone(x + 16, y - 50, 14, 34, &STONE, s + 2);
                o.pix.tiles(x - 7, y - 36, w + 14, 38, w - 34, &SLATE, s);
                for i in [0, 40, 80, w - 4] {
                    o.pix.beam(x + i, y + 2, 4, 32);
                }
                o.pix.beam(x - 2, y + 32, w + 4, 5);
                for (i, lit) in [(15, warm), (55, warm), (96, 0)] {
                    o.pix.window(x + i, y + 10, 13, 15, &WOOD, lit, s + i as u32);
                    if lit != 0 {
                        o.lamp(x + i + 6, y + 18, 26.0, Kind::Window);
                    }
                }
                let bottles = [0xf07838, 0x3a9af0, 0x3cc888, 0xc060e0, 0xf0c040];
                for n in 0..2 {
                    let (wx, wy, ww, wh) = (x + 6 + n * 43, y + 43, 36, 28);
                    o.pix.rect(wx, wy, ww, wh, SOLID | 0x24141c);
                    for shelf in 0..2 {
                        let foot = wy + 13 + shelf * 13;
                        o.pix.rect(wx, foot, ww, 2, SOLID | WOOD[2]);
                        for i in 0..5 {
                            let q = hash(i + n * 5, shelf, s);
                            let (c, bx, wide) = (bottles[q as usize % 5], wx + 2 + i * 7, 4 + (q >> 4) as i32 % 2);
                            let tall = 4 + (q >> 6) as i32 % 3;
                            o.pix.rect(bx, foot - tall, wide, tall, GLOW | blend(c, 0x000000, 0.12));
                            o.pix.rect(bx, foot - tall, 1, tall - 1, GLOW | blend(c, 0xffffff, 0.45));
                            o.pix.rect(bx + 1, foot - tall - 2, wide - 2, 2, GLOW | blend(c, 0x000000, 0.45));
                            o.pix.rect(bx + 1, foot - tall - 3, wide - 2, 1, SOLID | WOOD[4]);
                        }
                    }
                    for (bx, by, bw, bh) in [(wx - 2, wy - 2, ww + 4, 3), (wx - 2, wy, 3, wh), (wx + ww - 1, wy, 3, wh), (wx - 4, wy + wh, ww + 8, 3)] {
                        o.pix.rect(bx, by, bw, bh, SOLID | WOOD[3]);
                    }
                    for i in 0..2 {
                        let c = bottles[hash(i * 3 + n * 5, 0, s) as usize % 5];
                        o.lamp(wx + 9 + i * 18, wy + 14, 34.0, Kind::Colored(c));
                    }
                }
                o.pix.door(x + 98, 17, 30, &STONE);
                o.lantern(x + 93, GROUND - 34);
                o.pix.barrel(x + 74, GROUND);
                o.pix.ivy(x + w - 16, y + 36, 15, 30, s + 1);
            }
            5 => {
                // An old oak with a bench and someone playing music.
                o.pix = Pix::new(104, ROWS as i32);
                for j in 0..74 {
                    let k = j as f32 / 74.0;
                    let half = 4.0 + 5.0 * (k - 0.72).max(0.0) * 4.0 + (j as f32 * 0.31).sin() * 0.8;
                    let mid = 50.0 + (j as f32 * 0.09).sin() * 3.0;
                    for i in (mid - half) as i32..(mid + half) as i32 {
                        let v = 2.4 - (i as f32 - mid + half) / half * 1.1 + (noise(i as f32 * 0.7, j as f32 * 0.12, s) - 0.5) * 2.0;
                        o.pix.set(i, GROUND - 74 + j, SOLID | WOOD[(v.max(0.0) as usize).min(4)]);
                    }
                }
                o.pix.leaves(50, GROUND - 92, 44, 28, s);
                o.pix.leaves(26, GROUND - 74, 20, 13, s + 1);
                o.pix.leaves(78, GROUND - 78, 20, 14, s + 2);
                o.pix.planks(66, GROUND - 8, 28, 3, false, 2);
                o.pix.rect(69, GROUND - 5, 2, 5, SOLID | WOOD[1]);
                o.pix.rect(89, GROUND - 5, 2, 5, SOLID | WOOD[1]);
                o.pix.rect(31, GROUND - 66, 1, 14, SOLID | WOOD[1]);
                o.lantern(32, GROUND - 48);
                o.folk(82, GROUND - 5, s, Job::Play, true);
            }
            6 => {
                // A forge: hammering, sparks and a hard orange light.
                let (w, h) = (98, 66);
                o.pix = Pix::new(w + 12, ROWS as i32);
                let (x, y) = (6, GROUND - h);
                o.pix.stone(x, y, w, h, &STONE, s);
                for j in 14..h {
                    for i in 8..w - 8 {
                        let c = o.pix.get(x + i, y + j);
                        o.pix.set(x + i, y + j, SOLID | blend(c & 0xff_ffff, 0x180c14, 0.45));
                    }
                }
                o.pix.tiles(x - 6, y - 30, w + 12, 30, w - 34, &ROOF, s);
                o.pix.stone(x + 70, y - 54, 18, 40, &STONE, s + 1);
                o.pix.beam(x, y + 8, w, 6);
                for i in [0, w - 7] {
                    o.pix.beam(x + i, y + 8, 7, h - 8);
                }
                o.pix.stone(x + 62, GROUND - 22, 28, 22, &STONE, s + 2);
                o.pix.rect(x + 65, GROUND - 24, 22, 3, GLOW | 0xff8a2a);
                o.fires.push((x + 76, GROUND - 23, 12));
                o.lamp(x + 76, GROUND - 28, 72.0, Kind::Fire);
                // Anvil, tools and a trough of water.
                o.pix.rect(x + 40, GROUND - 13, 15, 4, SOLID | 0x7a7a88);
                o.pix.rect(x + 37, GROUND - 13, 3, 2, SOLID | 0x7a7a88);
                o.pix.rect(x + 45, GROUND - 9, 5, 5, SOLID | 0x50505c);
                o.pix.rect(x + 42, GROUND - 4, 11, 4, SOLID | WOOD[2]);
                o.pix.rect(x + 45, GROUND - 14, 8, 1, GLOW | 0xffb040);
                for i in 0..5 {
                    o.pix.rect(x + 14 + i * 5, y + 20, 1, 9 + (i * 5) % 7, SOLID | 0x8a8a98);
                    o.pix.rect(x + 13 + i * 5, y + 28 + (i * 5) % 7, 3, 3, SOLID | 0xa8a8b4);
                }
                o.folk(x + 32, GROUND, s, Job::Smith, false);
            }
            _ => {
                // Ruins: broken arches, columns and grass, with a fire that travellers sit around.
                o.pix = Pix::new(146, ROWS as i32);
                for (x, h) in [(8, 74), (46, 82), (112, 46)] {
                    o.pix.stone(x, GROUND - h, 13, h, &SANDY, s + x as u32);
                    for j in 0..h {
                        for i in [3, 6, 9] {
                            o.pix.set(x + i, GROUND - h + j, SOLID | SANDY[1]);
                        }
                    }
                    o.pix.stone(x - 3, GROUND - h - 5, 19, 6, &SANDY, s);
                    o.pix.stone(x - 3, GROUND - 6, 19, 6, &SANDY, s + 1);
                }
                o.pix.stone(4, GROUND - 92, 62, 13, &SANDY, s + 5);
                for i in 0..26 {
                    let cut = (noise(i as f32 * 0.35, 2.0, s) * 15.0) as i32;
                    for j in 0..cut {
                        o.pix.set(66 - i, GROUND - 92 + j, 0);
                    }
                }
                o.pix.ivy(4, GROUND - 82, 40, 40, s + 3);
                o.pix.ivy(110, GROUND - 46, 18, 26, s + 4);
                for i in 0..12 {
                    let (gx, k) = (68 + (hash(i, 1, s) % 76) as i32, 2 + (hash(i, 2, s) % 4) as i32);
                    o.pix.stone(gx, GROUND - k, 4 + k, k, &SANDY, s + i as u32);
                }
                o.fires.push((84, GROUND, 11));
                for i in 0..4 {
                    o.pix.rect(78 + i * 3, GROUND - 2, 4, 2, SOLID | WOOD[(i % 3) as usize]);
                }
                o.lamp(84, GROUND - 8, 66.0, Kind::Fire);
                o.folk(70, GROUND, s, Job::Cook, false);
                o.folk(98, GROUND, s / 3, Job::Drink, true);
            }
        }
        o
    }
}

/// The colours of one evening.
#[derive(Clone, Copy)]
pub struct Mood {
    /// From the top of the sky to the horizon.
    sky: [u32; 5],
    moon: u32,
    far: [u32; 3],
    /// What the night leaves of every colour.
    shade: [f32; 3],
}

/// All of them stay dim enough for an OLED screen. The light comes from what moves.
pub const MOODS: [Mood; 4] = [
    // A cold blue dusk.
    Mood { sky: [0x0a1022, 0x0e1a33, 0x122640, 0x18344a, 0x24404b], moon: 0xb8d0e0, far: [0x18294a, 0x131f40, 0x0c142c], shade: [0.27, 0.32, 0.46] },
    // The last embers of a sunset.
    Mood { sky: [0x140c1c, 0x28101f, 0x401a1e, 0x4c2a1a, 0x4c3a20], moon: 0xffa850, far: [0x3a1c22, 0x26121c, 0x160a14], shade: [0.42, 0.29, 0.31] },
    // A green mist under a large moon.
    Mood { sky: [0x08141a, 0x0c2226, 0x123632, 0x1e4a3e, 0x32493e], moon: 0xc8e0c0, far: [0x173a34, 0x0f2626, 0x08161a], shade: [0.27, 0.37, 0.34] },
    // Violet night.
    Mood { sky: [0x0c0a20, 0x181234, 0x241a42, 0x322348, 0x3e2f4b], moon: 0xe0c8f0, far: [0x281c4a, 0x1a1234, 0x0e0a20], shade: [0.34, 0.28, 0.46] },
];

/// Radius of the moon in large pixels, and the seconds it needs to cross the sky.
const MOON: f32 = 42.0;
const NIGHT: f32 = 54.0;

impl Mood {
    fn mix(&self, o: &Mood, t: f32) -> Mood {
        Mood {
            sky: std::array::from_fn(|i| blend(self.sky[i], o.sky[i], t)),
            moon: blend(self.moon, o.moon, t),
            far: std::array::from_fn(|i| blend(self.far[i], o.far[i], t)),
            shade: std::array::from_fn(|i| self.shade[i] + (o.shade[i] - self.shade[i]) * t),
        }
    }
}

/// The screensaver: a walk along the street that never ends. The moon crosses the sky, and with
/// every new moon the evening takes on another colour.
pub struct PixelTown {
    place: Place,
    text: Floating,
    town: Town,
    pace: Pace,
    flow: f32,
    size: (usize, usize),
    out: Vec<u32>,
}

impl PixelTown {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        PixelTown { place, text: Floating::new(place, seed ^ 5), town: Town::new(rng.next() >> 8), pace: Pace::new(), flow: rng.range(0.1, 3.9) * NIGHT, size: (1, 1), out: vec![] }
    }

    /// The evening and where the moon is, in a view that is w pixels wide.
    fn evening(&self, w: f32) -> (Mood, (f32, f32)) {
        let (n, u) = ((self.flow / NIGHT) as usize, self.flow / NIGHT % 1.0);
        // The colours change while the moon is out of sight.
        let change = super::smooth((u - 0.93) / 0.14) + super::smooth((u + 0.07) / 0.14) - 0.5;
        let mood = if u > 0.5 { MOODS[n % 4].mix(&MOODS[(n + 1) % 4], change.clamp(0.0, 0.5)) } else { MOODS[(n + 3) % 4].mix(&MOODS[n % 4], change.clamp(0.5, 1.0)) };
        let x = w + MOON + 36.0 - (w + 2.0 * MOON + 72.0) * u;
        (mood, (x, 78.0 + 150.0 * (u - 0.5).powi(2)))
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::PixelTown.scene().unwrap_or(0)];
        self.flow += k.dt * (0.4 + o.speed * 1.2);
        let ((w, h), px) = (c.size(), c.scale());
        // Large pixels are always a whole number of real ones on a full screen, so all are the same size.
        let big = match self.place {
            Place::Full => (h * px / ROWS as f32).ceil().max(1.0) / px,
            Place::Preview => px.round().max(1.0) / px,
            Place::Thumb => h / 104.0,
        };
        let (cols, rows) = ((w / big).ceil() as usize, ((h / big).ceil() as usize).min(ROWS));
        if self.pace.due(k.t, if self.place == Place::Thumb { 0.07 } else { 0.0 }) {
            let (mood, moon) = self.evening(cols as f32);
            self.town.draw(cols as i32, self.flow * 14.0, self.flow, &mood, moon, o.amount);
            // Without room for all rows, the sky and some of the earth are left out.
            let top = (ROWS - rows).saturating_sub(if self.place == Place::Full { 8 } else { 26 });
            self.size = (cols, rows);
            self.out.clear();
            self.out.extend(self.town.view.px[top * cols..(top + rows) * cols].iter().map(|p| p | 0xff00_0000));
        }
        c.picture([0.0, 0.0, self.size.0 as f32 * big, self.size.1 as f32 * big], self.size, &self.out, self.place != Place::Thumb);
        c.rect(0.0, 0.0, w, h, BLACK, 0.55 * (1.0 - o.bright).powf(1.3));
        if self.place != Place::Thumb {
            // The text stays in the sky.
            let look = Look { size: 1.0, weight: 400, color: Color::hex(0xfff3dc), alpha: 0.9 };
            c.push(0.0, 0.0, w, h * 0.5, 0.0);
            self.text.frame(c, k, &k.cfg.text[SaverKind::PixelTown as usize], &look);
            c.pop();
        }
    }
}

pub struct Town {
    seed: u32,
    lots: Vec<Lot>,
    next: (i32, i32),
    pub view: Pix,
    dome: Pix,
    age: u32,
    sum: Vec<[f32; 3]>,
}

impl Town {
    pub fn new(seed: u32) -> Town {
        Town { seed, lots: vec![], next: (0, 0), view: Pix::default(), dome: Pix::default(), age: 0, sum: vec![] }
    }

    /// Draws one moment. "cam" is how far along the street it is, in large pixels.
    pub fn draw(&mut self, w: i32, cam: f32, t: f32, mood: &Mood, moon: (f32, f32), people: f32) {
        let h = ROWS as i32;
        // The sky changes slowly, so most of the time the last one will do.
        if self.dome.w != w || self.age.is_multiple_of(4) {
            self.view = Pix::new(w, h);
            self.sky(cam, t, mood, moon);
            self.dome = self.view.clone();
        } else {
            self.view.clone_from(&self.dome);
        }
        self.age += 1;
        self.birds(cam, t, mood);
        self.distance(cam, mood);
        let left = cam.floor() as i32;
        self.lots.retain(|l| l.at + l.pix.w > left - 40);
        while self.next.0 < left + w + 80 {
            let lot = Lot::build(self.next.0, self.next.1, self.seed);
            let gap = 4 + (hash(self.next.1, 8, self.seed) % 26) as i32;
            self.next = (self.next.0 + lot.pix.w + gap, self.next.1 + 1);
            self.lots.push(lot);
        }
        let v = &mut self.view;
        for l in &self.lots {
            v.stamp(&l.pix, l.at - left, 0);
        }
        // The street: worn slabs with a bright edge, then earth.
        for y in GROUND..h {
            for x in 0..w {
                let (wx, d) = (x + left, y - GROUND);
                let slab = (wx + (d / 7) * 9).div_euclid(17);
                let c = if d < 13 {
                    let (i, j) = ((wx + (d / 7) * 9).rem_euclid(17), d % 7);
                    let tone = share(slab, d / 7, 3);
                    let k = if i == 0 || j == 6 {
                        0
                    } else if j == 0 {
                        3
                    } else {
                        2 + (tone + (share(wx, y, 4) - 0.5) * 0.8 > 0.55) as usize
                    };
                    STONE[k]
                } else {
                    let v = noise(wx as f32 * 0.13, y as f32 * 0.3, 8) - (d - 13) as f32 * 0.035;
                    if v > 0.55 {
                        0x3a2c26
                    } else if v > 0.3 {
                        0x241a1a
                    } else {
                        0x120d10
                    }
                };
                v.set(x, y, SOLID | c);
            }
        }
        // Grass along the houses.
        for x in 0..w {
            let g = noise((x + left) as f32 * 0.05, 3.0, 11);
            if g > 0.52 {
                let tall = ((share(x + left, 1, 12) * 7.0) * (g - 0.4) * 2.4) as i32;
                for j in 0..tall {
                    v.set(x, GROUND - 1 - j, SOLID | LEAF[(1 + j * 3 / tall.max(1)).min(3) as usize]);
                }
            }
        }
        for l in &self.lots {
            for (x, y, r) in &l.fires {
                flames(v, l.at + x - left, *y, *r, t, *x as u32);
            }
            for b in &l.folk {
                person(v, l.at + b.x - left, b.y, b.pick, b.job, b.left, t + (b.pick % 97) as f32);
            }
        }
        self.passers(left, t, people);
        self.shine(left, t, mood);
        self.front(cam);
    }

    fn sky(&mut self, cam: f32, t: f32, m: &Mood, (mx, my): (f32, f32)) {
        let (w, h) = (self.view.w, GROUND);
        for y in 0..h {
            for x in 0..w {
                let u = x as f32 + cam * 0.05;
                // Long clouds with torn edges, in a few flat colours.
                let warp = noise(u * 0.02, y as f32 * 0.05, 1) * 26.0;
                let n = noise(u * 0.011 + t * 0.006, (y as f32 + warp) * 0.034, 2) * 0.62
                    + noise(u * 0.045 + t * 0.01, (y as f32 + warp) * 0.11, 3) * 0.27
                    + noise(u * 0.16, y as f32 * 0.33, 4) * 0.11;
                let k = y as f32 / h as f32 * 3.1 + (n - 0.5) * 3.4 + 0.45;
                let k = k.floor() + ((k - k.floor()) * 1.6 - 0.3 > weave(x, y)) as i32 as f32;
                let mut c = m.sky[(k.max(0.0) as usize).min(4)];
                let d = (x as f32 - mx).hypot(y as f32 - my);
                if d < MOON {
                    // The moon, with its seas, behind the thicker clouds.
                    let sea = noise(x as f32 * 0.09 - mx * 0.09, y as f32 * 0.09, 6);
                    let v = if sea + weave(x, y) * 0.22 > 0.62 { 0.62 } else { 0.86 };
                    let veil = ((n - 0.5) * 5.0).clamp(0.0, 0.8);
                    c = blend(c, m.moon, v * (1.0 - veil));
                } else if d < MOON + 34.0 && (1.0 - (d - MOON) / 34.0) * 0.5 > weave(x, y) {
                    c = blend(c, m.moon, 0.1);
                }
                self.view.set(x, y, GLOW | c);
            }
        }
    }

    /// A few birds.
    fn birds(&mut self, cam: f32, t: f32, m: &Mood) {
        let w = self.view.w;
        for i in 0..7 {
            let (bx, by) = (
                (share(i, 1, 21) * 700.0 + t * (7.0 + share(i, 2, 21) * 3.0) - cam * 0.2).rem_euclid(w as f32 + 40.0) - 20.0,
                40.0 + share(i, 3, 21) * 80.0 + (t * 0.7 + i as f32).sin() * 5.0,
            );
            let up = ((t * 7.0 + i as f32 * 2.0).sin() * 2.2) as i32;
            for (dx, dy) in [(-3, -up), (-2, -up / 2), (-1, 0), (0, 0), (1, 0), (2, -up / 2), (3, -up)] {
                self.view.set(bx as i32 + dx, by as i32 + dy, GLOW | m.far[2]);
            }
        }
    }

    /// Two skylines behind the street, the farther one paler.
    fn distance(&mut self, cam: f32, m: &Mood) {
        for (layer, slow, base, low) in [(0usize, 0.14, 150, 26), (1, 0.32, 178, 30)] {
            let off = (cam * slow) as i32;
            let c = m.far[layer];
            let edge = blend(c, m.sky[4], 0.35);
            for cell in off.div_euclid(46) - 1..=(off + self.view.w).div_euclid(46) + 1 {
                let s = hash(cell, layer as i32, 31);
                let x = cell * 46 - off + (s % 13) as i32;
                let (w, h) = (16 + (s >> 4) as i32 % 20, low + (s >> 9) as i32 % 58);
                let top = base - h;
                let v = &mut self.view;
                let mut col = |i: i32, y: i32, end: i32| {
                    for j in y..end {
                        v.set(x + i, j, GLOW | if i < 2 || j == y { edge } else { c });
                    }
                };
                match s >> 16 & 7 {
                    // Tower with teeth, house, castle tower, broken tower, pines and a bridge.
                    0 | 1 => (0..w).for_each(|i| col(i, top - if i % 6 < 3 { 4 } else { 0 }, GROUND)),
                    2 => (0..w + 8).for_each(|i| {
                        let chimney = (w - 3..w).contains(&i) as i32 * 12;
                        col(i, base - low - 12 - (w / 2 + 4 - (i - w / 2 - 4).abs()).max(chimney), GROUND);
                    }),
                    3 => (0..w + 8).for_each(|i| {
                        // The top is wider than the tower.
                        let teeth = if i % 5 < 3 { 4 } else { 0 };
                        col(i, top - teeth, if (4..w + 4).contains(&i) { GROUND } else { top + 9 });
                    }),
                    4 => (0..w).for_each(|i| col(i, top + (noise(i as f32 * 0.3, s as f32 % 99.0, 5) * 26.0) as i32, GROUND)),
                    5 | 6 => (0..40).for_each(|i| {
                        // Branches in steps, wider towards the ground.
                        let q = (i % 13 - 6i32).abs();
                        col(i, base - low - 10 - (hash(cell, i / 13, 6) % 14) as i32 + q * 3 + (q % 3) * 3, GROUND);
                    }),
                    _ => (0..46).for_each(|i| {
                        let q = (i % 15 - 7i32).abs() as f32;
                        if q > 5.0 {
                            col(i, top.max(base - 56), GROUND);
                        } else {
                            let rise = (25.0f32 - q * q).sqrt() as i32;
                            col(i, top.max(base - 56), top.max(base - 56) + 13 - rise);
                        }
                    }),
                }
                // Small lights in the nearer skyline.
                if layer == 1 {
                    for i in 0..3 {
                        let q = hash(cell, i, 41);
                        let (px, py) = (x + 3 + (q % w.max(8) as u32) as i32, top + 8 + (q >> 8) as i32 % 40);
                        if q >> 20 & 1 == 0 && self.view.get(px, py) == GLOW | c && py < GROUND - 6 {
                            self.view.rect(px, py, 1, 2, GLOW | 0xb07a34);
                        }
                    }
                }
            }
            // Mist at the foot of each skyline.
            for y in base - 14..GROUND {
                for x in 0..self.view.w {
                    let k = ((y - base + 14) as f32 / 62.0).min(0.62);
                    if k > weave(x, y) {
                        self.view.set(x, y, GLOW | blend(m.far[layer], m.sky[3], 0.5));
                    }
                }
            }
        }
    }

    /// Everyone who is on the way somewhere.
    fn passers(&mut self, left: i32, t: f32, people: f32) {
        let span = self.view.w + 120;
        for i in 0..(3.0 + 15.0 * people) as i32 {
            let q = hash(i, 5, self.seed);
            let to_left = q & 1 == 0;
            let speed = 9.0 + (q >> 3 & 7) as f32 * 1.5;
            let x = (q >> 8) as f32 % span as f32 + t * if to_left { -speed } else { speed } - left as f32;
            let lap = (x / span as f32).floor() as i32;
            let x = x.rem_euclid(span as f32) as i32 - 60;
            // Someone new comes along every time.
            let pick = hash(i, lap, self.seed + 1);
            let y = GROUND + 3 + (q >> 5 & 3) as i32;
            match pick % 11 {
                0 => dog(&mut self.view, x, y, pick, to_left, t),
                1 => cart(&mut self.view, x, y, pick, to_left, t),
                _ => person(&mut self.view, x, y, pick, Job::Walk, to_left, t * speed / 11.0 + i as f32),
            }
        }
    }

    /// Lets the light of windows, lanterns and fires fall on everything, in hard steps.
    fn shine(&mut self, left: i32, t: f32, m: &Mood) {
        let (w, h) = (self.view.w, self.view.h);
        self.sum.clear();
        self.sum.resize((w * h) as usize, [0.0; 3]);
        let mut all: Vec<(i32, i32, f32, [f32; 3])> = vec![];
        for l in &self.lots {
            for p in &l.lamps {
                let beat = (t * 9.0 + p.x as f32).sin() * 0.5 + (t * 23.0 + p.y as f32).sin() * 0.3;
                let (c, r) = match p.kind {
                    Kind::Fire => ([1.35, 0.68, 0.24], p.r * (1.0 + 0.05 * beat)),
                    Kind::Lamp => ([1.1, 0.72, 0.32], p.r * (1.0 + 0.02 * beat)),
                    Kind::Window => ([0.75, 0.52, 0.25], p.r),
                    Kind::Colored(c) => ([16, 8, 0].map(|s| (c >> s & 255) as f32 / 300.0), p.r),
                };
                all.push((l.at + p.x - left, p.y, r, c));
            }
        }
        for (x, y, r, c) in all {
            let k = r.ceil() as i32;
            for j in (y - k).max(0)..(y + k).min(h) {
                for i in (x - k).max(0)..(x + k).min(w) {
                    let d = ((i - x) as f32).hypot((j - y) as f32 * 1.1) / r;
                    if d < 1.0 {
                        let v = (1.0 - d) * 4.2;
                        let v = (v.floor() + ((v - v.floor()) > weave(i, j)) as i32 as f32) / 4.0;
                        let o = &mut self.sum[(j * w + i) as usize];
                        for n in 0..3 {
                            o[n] = o[n].max(c[n] * v);
                        }
                    }
                }
            }
        }
        for (p, s) in self.view.px.iter_mut().zip(&self.sum) {
            if *p >> 24 == 0xff {
                let c: [u32; 3] = std::array::from_fn(|n| {
                    let v = (*p >> (16 - 8 * n) & 255) as f32;
                    (v * (m.shade[n] + s[n] * 0.95)).min(255.0) as u32
                });
                *p = SOLID | c[0] << 16 | c[1] << 8 | c[2];
            }
        }
    }

    /// Dark shapes close to the viewer, which pass quickly.
    fn front(&mut self, cam: f32) {
        let off = (cam * 1.7) as i32;
        let (w, h) = (self.view.w, self.view.h);
        for x in 0..w {
            let u = x + off;
            let hill = (noise(u as f32 * 0.012, 7.0, 51) * 26.0 - 6.0) as i32;
            let blade = (share(u, 2, 52).powi(3) * 13.0 * noise(u as f32 * 0.06, 9.0, 53)) as i32;
            for y in h - (hill + blade + 6).max(3)..h {
                self.view.set(x, y, GLOW | 0x050409);
            }
        }
        for cell in off.div_euclid(230)..=(off + w).div_euclid(230) {
            let s = hash(cell, 1, 61);
            let x = cell * 230 - off + (s % 120) as i32;
            // A fence.
            for i in 0..5 {
                self.view.rect(x + i * 13, h - 36 + (i % 2) * 2, 4, 36, GLOW | 0x060409);
                self.view.set(x + i * 13 + 1, h - 37 + (i % 2) * 2, GLOW | 0x060409);
            }
            for (j, tilt) in [(0, 0.05), (12, -0.04)] {
                for i in 0..64 {
                    self.view.rect(x - 4 + i, h - 30 + j + (i as f32 * tilt) as i32, 1, 3, GLOW | 0x060409);
                }
            }
        }
    }
}

fn flames(v: &mut Pix, x: i32, y: i32, r: i32, t: f32, seed: u32) {
    for i in -r..=r {
        let k = 1.0 - (i as f32 / r as f32).powi(2);
        let tall = k * r as f32 * (0.7 + 1.1 * noise(i as f32 * 0.35, t * 5.0, seed));
        for j in 0..tall as i32 {
            let q = j as f32 / tall + (noise(i as f32 * 0.5, j as f32 * 0.3 - t * 9.0, seed + 1) - 0.5) * 0.6 + (1.0 - k) * 0.4;
            let c = if q < 0.25 {
                0xfff0a8
            } else if q < 0.5 {
                0xffc840
            } else if q < 0.78 {
                0xff8a24
            } else {
                0xd8401a
            };
            v.set(x + i, y - j, GLOW | c);
        }
    }
    // Sparks.
    for i in 0..5 {
        let q = (t * 0.7 + share(i, 1, seed)).fract();
        let sx = x + ((share(i, 2, seed) - 0.5) * r as f32 * 1.6 + (q * 7.0 + i as f32).sin() * 3.0) as i32;
        if q < 0.85 {
            v.set(sx, y - r - (q * 34.0) as i32, GLOW | if q < 0.4 { 0xffc040 } else { 0xc85020 });
        }
    }
}

/// Someone about twenty pixels tall. "pick" decides who.
fn person(v: &mut Pix, x: i32, y: i32, pick: u32, job: Job, left: bool, t: f32) {
    let d = if left { -1 } else { 1 };
    let child = job == Job::Walk && pick >> 4 & 7 == 0;
    let (cloth, legs) = (CLOTH[(pick >> 8) as usize % 8], [0x3a3244, 0x4a3a2a, 0x2c3a4a][(pick >> 12) as usize % 3]);
    let (skin, hair) = (SKIN[(pick >> 14) as usize % 4], HAIR[(pick >> 17) as usize % 5]);
    let skirt = pick >> 20 & 1 == 0 && job != Job::Smith && job != Job::Guard;
    let sits = matches!(job, Job::Drink | Job::Cook) || job == Job::Play && y < GROUND;
    let (leg, body) = if child { (4, 5) } else { (7, 8) };
    let dark = |c: u32| blend(c, 0x08060c, 0.35);
    let pace = (t * 5.2).sin();
    let bob = (job == Job::Walk && pace.abs() > 0.75) as i32;
    let foot = y;
    let hip = if sits { foot - 5 } else { foot - leg } - bob;
    let mut dot = |dx: i32, yy: i32, w: i32, h: i32, c: u32| {
        // Mirrored for whoever looks the other way.
        let x0 = if d > 0 { x + dx } else { x - dx - w + 1 };
        v.rect(x0, yy, w, h, SOLID | c);
    };
    if job == Job::Sell {
        // Hidden behind the counter.
    } else if sits {
        dot(-1, hip - 1, 6, 2, legs);
        dot(3, hip, 2, 5, legs);
        dot(3, foot - 1, 3, 1, 0x1c1418);
    } else if job == Job::Walk {
        let s = (pace * 2.6).round() as i32;
        for (side, c) in [(-1, dark(legs)), (1, legs)] {
            for j in 0..leg {
                let k = s * side * j / leg;
                let lift = (side as f32 * (t * 5.2).cos() > 0.3 && j == leg - 1) as i32;
                dot(k - 1, hip + j - lift, 2, 1, c);
            }
            dot(s * side - 1, foot - 1, 3, 1, 0x1c1418);
        }
    } else {
        dot(-2, hip, 2, leg, dark(legs));
        dot(1, hip, 2, leg, legs);
        dot(-2, foot - 1, 3, 1, 0x1c1418);
        dot(1, foot - 1, 3, 1, 0x1c1418);
    }
    let neck = hip - body;
    // Clothes, with light from the front and a belt.
    dot(-3, neck, 6, body, cloth);
    dot(-3, neck, 2, body, dark(cloth));
    if skirt && !sits && job != Job::Sell {
        dot(-3, hip, 6, 2, cloth);
        dot(-4, hip + 2, 8, leg - 4, cloth);
        dot(-4, hip + 2, 3, leg - 4, dark(cloth));
    }
    dot(-3, hip - 2, 6, 1, 0x2a1a12);
    // Head.
    let head = neck - 6;
    dot(-2, head, 5, 6, skin);
    dot(-2, head + 5, 3, 1, dark(skin));
    dot(-3, head - 1, 5, 2, hair);
    dot(-3, head, 2, if skirt { 7 } else { 4 }, hair);
    dot(2, head + 2, 1, 1, 0x14101a);
    match job {
        Job::Guard => {
            dot(-3, head - 2, 6, 4, 0x8a8c9c);
            dot(-3, head - 2, 6, 1, 0xc0c4d0);
            dot(-3, neck, 6, 5, 0x6c6e80);
            dot(5, foot - 32, 1, 32, WOOD[3]);
            dot(4, foot - 37, 3, 5, 0xc8ccd8);
            dot(1, neck + 2, 5, 2, 0x8a8c9c);
        }
        Job::Smith => {
            let up = ((t * 4.4).sin().max(-0.2) * 9.0) as i32;
            dot(-2, neck + 2, 5, body, 0x5a3a24);
            dot(2, neck + 2 - up / 3, 5, 2, skin);
            dot(6, neck - up, 1, 6, WOOD[3]);
            dot(5, neck - 3 - up, 4, 3, 0x9a9aa8);
        }
        Job::Sell => {
            let wave = ((t * 3.0).sin() * 3.0) as i32;
            dot(2, neck + 1 - wave.max(0), 5, 2, skin);
            dot(-4, head - 2, 8, 2, 0xd8b860);
        }
        Job::Drink => {
            let up = (((t * 0.9).sin() - 0.6).max(0.0) * 14.0) as i32;
            dot(2, neck + 3 - up, 4, 2, skin);
            dot(5, neck + 1 - up, 3, 4, 0xc89a50);
            dot(5, neck - up, 3, 1, 0xf4ecd8);
        }
        Job::Cook => {
            dot(2, neck + 2, 5, 2, skin);
            dot(6, neck + 3, 7, 1, WOOD[3]);
            dot(12, neck + 2, 3, 3, 0x9a4a2a);
        }
        Job::Play => {
            // A lute, and a hand that strums.
            let s = ((t * 8.0).sin() * 1.5) as i32;
            dot(0, neck + 3, 5, 5, 0xb06a2c);
            dot(1, neck + 4, 2, 2, 0x3a1c10);
            dot(5, neck + 2, 5, 1, WOOD[1]);
            dot(1, neck + 3 + s, 2, 2, skin);
            dot(-3, head - 2, 7, 2, 0x4f8a4a);
            dot(-4, head - 4, 2, 3, 0xd84040);
        }
        Job::Walk => {
            let s = (pace * 2.0).round() as i32;
            for j in 0..body - 2 {
                dot(s * j / body, neck + 1 + j, 2, 1, blend(cloth, 0xffffff, 0.14));
            }
            dot(s, neck + body - 1, 2, 2, skin);
            match pick >> 22 & 7 {
                0 => {
                    dot(-5, head - 1, 9, 1, 0x6a4a2a);
                    dot(-3, head - 4, 6, 3, 0x7a5630);
                }
                1 | 2 => {
                    dot(-3, head - 1, 6, 3, dark(cloth));
                    dot(-3, head, 2, 7, dark(cloth));
                }
                3 => {
                    dot(3, neck + 6, 5, 4, 0xa87a3c);
                    dot(3, neck + 5, 5, 1, 0xd84a3a);
                }
                4 => {
                    dot(-6, neck, 4, 7, 0x7a5a34);
                }
                _ => {}
            }
        }
    }
}

fn dog(v: &mut Pix, x: i32, y: i32, pick: u32, left: bool, t: f32) {
    let c = [0x8a5a30, 0x3a3034, 0xc8b090][pick as usize >> 6 & 1];
    let mut dot = |dx: i32, dy: i32, w: i32, h: i32, c: u32| {
        let x0 = if left { x - dx - w + 1 } else { x + dx };
        v.rect(x0, y - dy, w, h, SOLID | c);
    };
    let s = (t * 11.0).sin();
    for (at, k) in [(-4, 1.0), (-2, -1.0), (3, 1.0), (5, -1.0)] {
        dot(at + (s * k * 1.6) as i32, 4, 1, 4, blend(c, 0, 0.3));
    }
    dot(-5, 8, 11, 4, c);
    dot(5, 11, 5, 4, c);
    dot(9, 9, 2, 2, blend(c, 0, 0.3));
    dot(5, 12, 1, 2, blend(c, 0, 0.4));
    dot(-7, 10 + (s * 1.5) as i32, 2, 2, c);
    dot(8, 10, 1, 1, 0x0a0a10);
}

/// A handcart full of hay with a lantern, and whoever pushes it.
fn cart(v: &mut Pix, x: i32, y: i32, pick: u32, left: bool, t: f32) {
    let d = if left { -1 } else { 1 };
    person(v, x - 17 * d, y, pick & !0x70 | 0x10, Job::Walk, left, t);
    for i in 0..26 {
        let tall = 5 + (noise(i as f32 * 0.3, 1.0, pick) * 8.0) as i32 - (i - 13i32).abs() / 4;
        for j in 0..tall.max(1) {
            v.set(x - 10 + i, y - 13 - j, SOLID | if share(i, j, pick) > 0.5 { 0xd8b04a } else { 0xa87c30 });
        }
    }
    v.planks(x - 11, y - 13, 28, 5, false, pick);
    let turn = t * 2.2 * d as f32;
    for i in 0..40 {
        let a = i as f32 / 40.0 * std::f32::consts::TAU;
        v.set(x + 3 + (a.cos() * 5.5).round() as i32, y - 6 + (a.sin() * 5.5).round() as i32, SOLID | WOOD[3]);
    }
    for i in 0..4 {
        let (s, c) = (turn + i as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        for k in 0..5 {
            v.set(x + 3 + (c * k as f32) as i32, y - 6 + (s * k as f32) as i32, SOLID | WOOD[2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        crate::savers::scene::film(SaverKind::PixelTown, "film-town", 0.0, 16.0);
    }

    #[test]
    fn the_sky_stays_dim() {
        // The sky covers half the screen, so no part of it may be a light.
        for m in MOODS {
            for c in m.sky.iter().chain(&m.far) {
                assert!([16, 8, 0].iter().all(|s| c >> s & 255 <= 0x4c), "{c:06x} is too bright");
            }
        }
    }
}
