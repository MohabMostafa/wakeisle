//! The idle animation of the resting island: it shoots strands at the top edge of the screen, pulls
//! itself up, clings there as living black goo that feels its way around, and then drops back into
//! place as an island.
//!
//! Black pixels are switched off on an OLED screen, so the goo rests every pixel it covers. The
//! only light it carries, a thin outline, a few wet glints and its eye, keeps moving.

use std::collections::HashMap;

use crate::canvas::{Canvas, Color, BLACK, WHITE};

/// The moments of it, in seconds: strands fly, it is pulled up, it hits the edge, it clings, it
/// gathers, it lets go, it is caught by its own weight, and it is an island again.
const PULL: f32 = 0.26;
const SPLAT: f32 = 0.6;
const CLING: f32 = 0.95;
const GATHER: f32 = 3.2;
const DROP: f32 = 3.95;
const LAND: f32 = 4.33;
const END: f32 = 5.8;
pub const LAP: f64 = END as f64;

type P = (f32, f32);

/// One time: the space it has, and the island it comes from and turns back into.
#[derive(Clone, Copy, Default, Debug)]
pub struct Goo {
    pub room: P,
    /// Size of the resting island, and its distance from the top before and after.
    pub pill: P,
    pub top: (f32, f32),
    /// 1 on the screen, less in the small preview.
    pub size: f32,
    /// Mirrors it, so that it does not always reach for the same places.
    pub back: bool,
    pub turn: usize,
    /// How far from the centre it starts. It then crawls to the centre before it drops.
    pub from: f32,
}

/// A strand between two points. It can be thinner in the middle.
#[derive(Clone, Copy, Debug)]
struct Rod {
    a: P,
    b: P,
    ra: f32,
    rb: f32,
    waist: f32,
    /// Goes on from the one before it, as part of the same curve.
    on: bool,
}

/// What it looks like at one moment.
#[derive(Default, Debug)]
pub struct Shape {
    /// Swellings of the edge: middle, half width and height.
    film: Vec<(f32, f32, f32)>,
    rods: Vec<Rod>,
    /// The part that is still, or again, an island: x, y, width, height.
    pub pill: Option<[f32; 4]>,
    size: f32,
    /// The outline of all of it together, as closed loops.
    loops: Vec<Vec<P>>,
    /// How visible the text of the island is.
    pub words: f32,
    /// Where the eye sits, how large it is, and how much it belongs to the goo instead of the island.
    pub eye: (f32, f32, f32, f32),
    /// Where it looks, and how far it is open.
    pub look: P,
    pub lid: f32,
    /// How far the eye opens when the island is asleep: it sleepwalks.
    pub dream: f32,
    /// How large the eye still is while the goo makes way for the mouse.
    pub near: f32,
    /// Where the goo on the edge parts, and how much.
    gap: (f32, f32),
}

/// Making way for the mouse: how flat the goo lies against the edge (0 is not at all, and a little
/// less than that is the bounce afterwards), where the mouse is, and how far it is called back.
#[derive(Clone, Copy, Default, Debug)]
pub struct Duck {
    pub flat: f32,
    pub mouse: P,
    pub call: f32,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// From 0 to 1 between two moments.
fn go(t: f32, a: f32, b: f32) -> f32 {
    smooth((t - a) / (b - a))
}
/// From 0 to 1 with a wobble around 1.
fn wobble(t: f32, fast: f32, calm: f32) -> f32 {
    1.0 - (-t.max(0.0) * calm).exp() * (t.max(0.0) * fast).cos()
}
fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}

impl Goo {
    /// How many strides it takes to the centre, and how long that takes.
    fn way(&self) -> (f32, f32) {
        let n = (self.from.abs() / 150.0).ceil().clamp(2.0, 7.0);
        (n, (n * 0.42).max(1.3))
    }
    /// How long all of it takes, in seconds.
    pub fn long(&self) -> f64 {
        LAP + if self.from == 0.0 { 0.0 } else { (self.way().1 - (GATHER - CLING)) as f64 }
    }
    /// Whether it is where it drops.
    pub fn arrived(&self, age: f64) -> bool {
        self.from == 0.0 || age as f32 >= CLING + self.way().1
    }
    /// It crawls instead of clinging in one place, for as long as the way takes.
    fn clock(&self, age: f32) -> f32 {
        let long = self.way().1;
        if self.from == 0.0 || age <= CLING {
            age
        } else if age < CLING + long {
            CLING + (age - CLING) / long * (GATHER - CLING)
        } else {
            age - long + GATHER - CLING
        }
    }

    pub fn shape(&self, age: f64, duck: Duck) -> Shape {
        let (t, k) = (self.clock(age as f32), self.size);
        let side = if self.back { -1.0 } else { 1.0 };
        let mid = self.room.0 / 2.0;
        // A small island makes less goo.
        let much = (self.pill.0 / (91.0 * k)).clamp(0.72, 1.1);
        // Drawn around the middle, at full size.
        let at = |x: f32, y: f32| (mid + x * side * k * much, y * k);
        let (pw, ph) = (self.pill.0 / k, self.pill.1 / k);
        let mut o = Shape { size: k, lid: 1.0, near: 1.0, ..Shape::default() };
        let film = |o: &mut Shape, x: f32, wide: f32, tall: f32| {
            if tall > 0.2 && wide > 1.0 {
                o.film.push((at(x, 0.0).0, wide * k * much, tall * k));
            }
        };
        let rod =
            |o: &mut Shape, a: P, b: P, ra: f32, rb: f32, waist: f32| o.rods.push(Rod { a: at(a.0, a.1), b: at(b.0, b.1), ra: ra * k, rb: rb * k, waist: waist * k, on: false });
        let set = |o: &mut Shape, y: f32, w: f32, h: f32| o.pill = Some([mid - w * k / 2.0, (y - h / 2.0) * k, w * k, h * k]);
        let mut eye = (0.0, 11.0);

        if t < CLING {
            // It ducks, strands shoot up, and they pull it to the edge.
            let duck = (t / PULL).clamp(0.0, 1.0);
            let duck = (duck * std::f32::consts::PI).sin();
            let q = ((t - PULL) / (SPLAT - PULL)).clamp(0.0, 1.0);
            let rest = self.top.0 / k + ph / 2.0;
            let y = mix(rest + 3.5 * duck, 1.0, q * q);
            let gone = go(t, SPLAT, CLING);
            let (w, h) = (mix(pw * (1.0 + 0.05 * duck), pw * 0.6, smooth(q)) * (1.0 - gone), mix(ph * (1.0 - 0.1 * duck), 24.0, q * q) * (1.0 - gone));
            if gone < 0.95 {
                set(&mut o, y, w.max(1.0), h.max(1.0));
            }
            for (i, (x, late)) in [(-0.36f32, 0.05f32), (-0.12, 0.0), (0.1, 0.09), (0.38, 0.03)].into_iter().enumerate() {
                let fly = 1.0 - (1.0 - ((t - late) / 0.17).clamp(0.0, 1.0)).powi(3);
                if fly <= 0.0 || gone > 0.6 {
                    continue;
                }
                let root = (x * w / much, y - h * 0.32);
                let tip = (x * pw * 1.75 / much + (i as f32 - 1.5) * 3.0, 0.0);
                let end = (mix(root.0, tip.0, fly), mix(root.1, tip.1, fly));
                rod(&mut o, root, end, 4.2, 2.2, 1.7 * (1.0 - q));
                film(&mut o, tip.0, 13.0 + 8.0 * q, 5.0 * go(t, late + 0.13, late + 0.24) * (1.0 - gone));
            }
            eye = (0.0, y.max(11.0 * go(t, PULL, SPLAT)));
            o.words = 1.0 - go(t, 0.02, 0.22);
        }
        let hit = t - SPLAT;
        if hit > 0.0 && t < LAND + 0.9 {
            // The goo on the edge: it splashes wide, breathes, and flows back together.
            let wide = wobble(hit, 9.0, 4.5);
            let all = go(t, GATHER, DROP - 0.1);
            let left = 1.0 - all;
            let off = go(t, DROP, LAND + 0.1);
            let last = 1.0 - go(t, LAND, LAND + 0.8);
            let breath = |a: f32, b: f32| (t * a + b).sin();
            let sway = 10.0 * breath(2.2, 0.0) * go(t, SPLAT, CLING + 0.3) * left;
            let belly = mix(20.0 + 3.0 * breath(3.7, 0.0), 32.0, all) * (0.35 + 0.65 * wide);
            film(&mut o, sway, mix(58.0 * (0.4 + 0.6 * wide), 33.0, all) + 10.0 * off, mix(belly, 9.0 + 3.0 * breath(16.0, 0.0) * last, off) * last);
            film(&mut o, -52.0 * wide * left + sway, 44.0 * (1.0 - 0.6 * all), (10.0 + 2.6 * breath(2.3, 1.0)) * wide * left);
            film(&mut o, 57.0 * wide * left + sway, 38.0 * (1.0 - 0.6 * all), (8.5 + 2.6 * breath(2.9, 2.6)) * wide * left);
            film(&mut o, 1.2 * sway, 122.0 * wide * (1.0 - 0.75 * all), 3.6 * left);
            eye = if all > 0.0 { (sway * (1.0 - all), mix(11.0, 19.0, all)) } else { (sway, mix(eye.1, 10.5, go(t, SPLAT, CLING))) };
            // Fingers lift off, reach over and hold on further out.
            for (i, (x, far, from, to)) in
                [(-70.0f32, 52.0f32, 0.0f32, 1.5f32), (74.0, 46.0, 0.25, 1.75), (-88.0, 66.0, 1.05, 2.15), (84.0, 70.0, 0.95, 2.2), (-46.0, 40.0, 0.6, 1.9)].into_iter().enumerate()
            {
                let more = 1.0 + 0.16 * ((i * 7 + self.turn * 5) as f32).sin();
                let e = go(t, CLING - 0.25 + from, CLING + 0.12 + from) * (1.0 - go(t, CLING - 0.2 + to, CLING + 0.12 + to));
                if e <= 0.02 {
                    continue;
                }
                let s = x.signum();
                let (root, tip) = ((x * 0.8 + sway, 4.0), (x + s * far * more * e, 0.0));
                let lift = (12.0 + 3.0 * (t * 4.0 + i as f32).sin()) * (e * std::f32::consts::PI * 0.6).sin();
                let on = |u: f32| (mix(root.0, tip.0, u), mix(root.1, tip.1, u) + lift * 4.0 * u * (1.0 - u) * (1.25 - 0.5 * u));
                for j in 0..7 {
                    let (u, v) = (j as f32 / 7.0, (j + 1) as f32 / 7.0);
                    let thick = |u: f32| mix(5.2, 1.5, u.powf(0.6)) * e;
                    rod(&mut o, on(u), on(v), thick(u), thick(v), 0.0);
                    o.rods.last_mut().unwrap().on = j > 0;
                }
                film(&mut o, tip.0, 13.0, 4.4 * e);
            }
            // Drips stretch and are pulled in again.
            for (x, long, from) in [(-31.0f32, 19.0f32, 0.35f32), (36.0, 24.0, 1.0), (-62.0, 13.0, 1.55)] {
                let q = (t - CLING - from) / 0.95;
                if (0.0..1.0).contains(&q) {
                    let l = long * (q * std::f32::consts::PI).sin().powf(1.4) + 5.0;
                    let e = (q * 6.0).min((1.0 - q) * 6.0).min(1.0);
                    rod(&mut o, (x + sway, 2.0), (x + sway, l), 4.0 * e, 3.3 * e, 1.7 * e * (l / 24.0));
                }
            }
        }
        if t >= DROP {
            // It falls on strands that get thinner and snap, and bounces into shape.
            let rest = self.top.1 / k + ph / 2.0;
            let (q, u) = (((t - DROP) / (LAND - DROP)).clamp(0.0, 1.0), (t - LAND).max(0.0));
            let y = if u > 0.0 { rest + 13.0 * (-u * 5.5).exp() * (u * 12.0).cos() } else { mix(17.0, rest + 13.0, q.powf(1.7)) };
            let w = if u > 0.0 { mix(27.0, pw, wobble(u, 10.0, 6.0)) } else { mix(23.0, 27.0, q) };
            let h = if u > 0.0 { mix(29.0, ph, smooth(u / 0.3)) * (1.0 - 0.2 * (-u * 5.0).exp() * (u * 13.0).sin()) } else { mix(23.0, 29.0, q) };
            // At the very end nothing is left of the wobble.
            let calm = go(t, END - 0.35, END - 0.02);
            let (y, w, h) = (mix(y, rest, calm), mix(w, pw, calm), mix(h, ph, calm));
            set(&mut o, y, w, h);
            for (x, thick, snap) in [(0.0f32, 7.5f32, 0.2f32), (-11.0, 3.4, 0.05), (12.0, 3.0, 0.12)] {
                let thin = 1.0 - go(t, DROP, LAND + snap);
                let (up, low) = ((x * 1.5, 2.0), (x * 0.55 / much, y - h * 0.34));
                if thin > 0.03 {
                    let r = thick * thin.powf(0.7) + 0.5;
                    rod(&mut o, up, low, r + 1.5 * thin, r + 1.0, r * 0.62);
                } else {
                    // Both ends spring back.
                    let s = 1.0 - ((t - LAND - snap) / 0.22).clamp(0.0, 1.0).powf(0.6);
                    if s > 0.05 {
                        let gap = (low.1 - up.1) * 0.42 * s;
                        rod(&mut o, up, (up.0, up.1 + gap), 2.4 * s, 1.7 * s, 0.0);
                        rod(&mut o, low, (low.0, low.1 - gap * 0.7), 2.2 * s, 1.3 * s, 0.0);
                    }
                }
            }
            eye = (0.0, y);
            o.words = go(t, LAND + 0.25, LAND + 0.75);
        }
        let own = go(t, PULL * 0.6, SPLAT) * (1.0 - go(t, LAND + 0.12, LAND + 0.7));
        let (x, y) = at(eye.0, eye.1);
        o.eye = (x, y, mix(0.8, 0.62, own) * k, own);
        // It watches its fingers, blinks, and looks down before it jumps.
        let see = |a: f32, b: f32| go(t, a, a + 0.16) * (1.0 - go(t, b, b + 0.16));
        let x = -2.6 * see(CLING - 0.1, 1.75) + 2.8 * see(1.95, 2.95);
        o.look = (x * side, 0.5 * see(CLING, 2.9) + 2.0 * see(3.1, LAND) - 1.8 * see(0.05, SPLAT));
        o.lid = 1.0 - 0.95 * see(1.72, 1.8) - 0.95 * see(SPLAT - 0.1, SPLAT + 0.06);
        // Asleep, the impact throws its eye wide open. It nods off while it gathers, starts up once
        // more, and is fast asleep when it falls.
        let up = SPLAT + 0.2;
        let nod = 0.72 * go(t, GATHER - 0.5, GATHER) * (1.0 - go(t, GATHER + 0.12, GATHER + 0.24));
        o.dream = go(t, SPLAT, up) * (0.95 + 0.13 * (-(t - up).max(0.0) * 4.0).exp()) * (1.0 - nod) * (1.0 - go(t, DROP - 0.25, DROP + 0.15));
        if self.from != 0.0 {
            self.crawl(&mut o, mid, age as f32);
        }
        o.duck(duck);
        o.trace();
        o
    }

    /// Moves it along the edge like an inchworm: an arm reaches ahead and holds on, the front
    /// follows, and the rest is pulled after it.
    fn crawl(&self, o: &mut Shape, mid: f32, age: f32) {
        let (n, long) = self.way();
        let s = ((age - CLING) / long).clamp(0.0, 1.0) * n;
        let i = s.floor().min(n - 1.0);
        let u = s - i;
        let off = |v: f32| self.from * (1.0 - v / n);
        let (front, rear) = (off(i + smooth(u / 0.62)), off(i + smooth((u - 0.38) / 0.62)));
        let dir = -self.from.signum();
        let put = |x: f32| x + mix(rear, front, smooth(dir * (x - mid) / 220.0 + 0.5));
        for (m, wide, high) in &mut o.film {
            let (a, b) = (put(*m - *wide), put(*m + *wide));
            // What gets longer gets thinner.
            *high *= (2.0 * *wide / (b - a)).clamp(0.25, 1.0).sqrt();
            (*m, *wide) = ((a + b) / 2.0, (b - a) / 2.0);
        }
        for r in &mut o.rods {
            (r.a.0, r.b.0) = (put(r.a.0), put(r.b.0));
        }
        if let Some(p) = &mut o.pill {
            p[0] += put(p[0] + p[2] / 2.0) - p[0] - p[2] / 2.0;
        }
        o.eye.0 = put(o.eye.0);
        let e = smooth(u / 0.3) * (1.0 - smooth((u - 0.7) / 0.3));
        if s > 0.0 && s < n && e > 0.02 {
            let root = (put(mid + dir * 48.0), 5.0);
            let hold = mid + off(i + 1.0) + dir * 105.0;
            let tip = (mix(root.0, hold, smooth(u / 0.3)), 0.0);
            let on = |v: f32| (mix(root.0, tip.0, v), mix(root.1, tip.1, v) + 58.0 * e * v * (1.0 - v) * (1.25 - 0.5 * v));
            for j in 0..9 {
                let (v, w) = (j as f32 / 9.0, (j + 1) as f32 / 9.0);
                let thick = |v: f32| mix(6.0, 2.0, v.powf(0.6)) * e;
                o.rods.push(Rod { a: on(v), b: on(w), ra: thick(v), rb: thick(w), waist: 0.0, on: j > 0 });
            }
            o.film.push((tip.0, 15.0, 5.0 * e));
        }
        // It looks where it goes.
        let go = smooth(s * 3.0) * (1.0 - smooth((s - n + 0.5) * 2.0));
        o.look = (mix(o.look.0, dir * 2.9, go), mix(o.look.1, 0.3, go));
    }

    /// The resting island, as x, y, width and height, making way for the mouse.
    pub fn still(pill: [f32; 4], duck: Duck) -> Shape {
        let mut o = Shape { size: 1.0, lid: 1.0, near: 1.0, words: 1.0, pill: Some(pill), ..Shape::default() };
        o.eye = (pill[0] + pill[2] / 2.0, pill[1] + pill[3] / 2.0, 0.8, 0.0);
        o.duck(duck);
        o.trace();
        o
    }

    /// Size, place and speed with which the island goes on by itself afterwards:
    /// width, height and top, each with its speed.
    pub fn landing(&self) -> [(f32, f32); 3] {
        [(self.pill.0, 0.0), (self.pill.1, 0.0), (self.top.1, 0.0)]
    }
}

impl Shape {
    /// Pulls everything up against the edge, where it lies flat and parts around the mouse.
    fn duck(&mut self, Duck { flat, mouse, call }: Duck) {
        if flat == 0.0 {
            return;
        }
        let q = flat.clamp(-0.3, 1.0);
        let on = q.max(0.0);
        self.film.iter_mut().for_each(|f| f.2 *= 1.0 - q);
        for r in &mut self.rods {
            (r.a.1, r.b.1) = (r.a.1 * (1.0 - q), r.b.1 * (1.0 - q));
            (r.ra, r.rb, r.waist) = (r.ra * (1.0 - on), r.rb * (1.0 - on), r.waist * (1.0 - on));
        }
        if on > 0.96 {
            self.rods.clear();
        }
        let mid = self.eye.0;
        let mut half = 40.0;
        if let Some([x, y, w, h]) = self.pill {
            half = w / 2.0;
            let (m, slim) = (x + half, w * (1.0 - 0.35 * on));
            let up = mix(y, -h - 4.0, q);
            self.pill = (on < 0.97).then_some([m - slim / 2.0, up, slim, h]);
            // It hauls itself up on strands, and hangs from them on the way back.
            let thick = 4.6 * (on * std::f32::consts::PI).sin();
            if thick > 0.6 && up > 1.0 {
                for (n, s) in [(-0.62f32, 1.0f32), (0.08, 0.7), (0.58, 0.9)] {
                    let r = thick * s;
                    self.rods.push(Rod { a: (m + n * half * 1.5, 0.0), b: (m + n * slim / 2.0, up + h * 0.3), ra: r, rb: r * 0.8, waist: r * 0.45, on: false });
                }
            }
        }
        // Two flat lips to both sides of the mouse.
        for s in [-1.0, 1.0] {
            self.film.push((mid + s * (half * 0.75 + 10.0), half * 0.7 + 26.0, 5.0 * on));
        }
        self.gap = (mouse.0, 0.85 * on * (1.0 - call));
        // Called back, it swells towards the mouse.
        if call > 0.0 {
            self.film.push((mix(mid, mouse.0, 0.5), 30.0 + 12.0 * call, 13.0 * call * on));
        }
        self.words *= (1.0 - 2.5 * on).max(0.0);
        self.near = 1.0 - smooth(on * 1.15);
        let (dx, dy) = (mouse.0 - self.eye.0, mouse.1 - self.eye.1);
        let far = dx.hypot(dy).max(12.0);
        self.look = (mix(self.look.0, dx / far * 3.0, on), mix(self.look.1, dy / far * 1.7, on));
        self.eye.1 = mix(self.eye.1, 0.0, on);
    }

    /// How far the swelling of the edge hangs down at a place.
    fn hang(&self, x: f32) -> f32 {
        let one = |(m, wide, high): &(f32, f32, f32)| {
            let u = ((x - m) / wide).clamp(-1.0, 1.0);
            high * (1.0 - u * u).powi(2)
        };
        let (at, much) = self.gap;
        let open = if much > 0.0 { much * (-((x - at) / 17.0).powi(2)).exp() } else { 0.0 };
        self.film.iter().map(|f| one(f).powi(2)).sum::<f32>().sqrt() * (1.0 - open)
    }

    /// Distance to the surface of all parts, melted together. Negative inside.
    fn far(&self, (x, y): P, tall: f32, strands: &[(&[Rod], [f32; 4])]) -> f32 {
        let k = self.size;
        let mut d = 60.0 * k;
        for (rods, b) in strands {
            // Too far away to matter.
            if x < b[0] || y < b[1] || x > b[2] || y > b[3] {
                continue;
            }
            let near = rods.iter().fold(f32::MAX, |near, r| {
                let (dx, dy) = (r.b.0 - r.a.0, r.b.1 - r.a.1);
                let u = (((x - r.a.0) * dx + (y - r.a.1) * dy) / (dx * dx + dy * dy).max(1e-4)).clamp(0.0, 1.0);
                let thick = mix(r.ra, r.rb, u) - r.waist * 4.0 * u * (1.0 - u);
                near.min((x - r.a.0 - dx * u).hypot(y - r.a.1 - dy * u) - thick.max(0.45 * k))
            });
            d = join(d, near, 7.0 * k);
        }
        if let Some([px, py, w, h]) = self.pill {
            let r = w.min(h) / 2.0;
            let (qx, qy) = ((x - px - w / 2.0).abs() - w / 2.0 + r, (y - py - h / 2.0).abs() - h / 2.0 + r);
            d = join(d, qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r, 11.0 * k);
        }
        // Where the edge is bare it does not attract anything.
        let film = if tall > 0.25 * k { (y - tall) * 0.85 } else { y.max(0.0) + 3.0 * k };
        join(d, film, 0.01 + 11.0 * k * (tall / (4.0 * k)).min(1.0))
    }

    /// Finds the outline on a fine grid.
    fn trace(&mut self) {
        let step = 1.6 * self.size;
        let mut b = [f32::MAX, f32::MIN, 0.0f32];
        let mut grow = |x0: f32, x1: f32, y: f32| b = [b[0].min(x0), b[1].max(x1), b[2].max(y)];
        self.film.iter().for_each(|(m, w, h)| grow(m - w, m + w, h * 1.5));
        self.rods.iter().for_each(|r| grow(r.a.0.min(r.b.0) - r.ra.max(r.rb), r.a.0.max(r.b.0) + r.ra.max(r.rb), r.a.1.max(r.b.1) + r.ra.max(r.rb)));
        if let Some([x, y, w, h]) = self.pill {
            grow(x, x + w, y + h);
        }
        let pad = 4.0 * step;
        let (x0, y0) = (b[0] - pad, -4.0 * step);
        let (nx, ny) = (((b[1] - x0 + pad) / step) as usize + 1, ((b[2] - y0 + pad) / step) as usize + 1);
        let mut v = vec![1f32; nx * ny];
        // Every finger is one strand of several rods.
        let mut strands: Vec<(&[Rod], [f32; 4])> = vec![];
        for rods in self.rods.chunk_by(|_, b| b.on) {
            let reach = 19.0 * self.size;
            strands.push((
                rods,
                rods.iter()
                    .flat_map(|r| [r.a, r.b])
                    .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0 - reach), b[1].min(p.1 - reach), b[2].max(p.0 + reach), b[3].max(p.1 + reach)]),
            ));
        }
        for i in 1..nx - 1 {
            let x = x0 + i as f32 * step;
            let tall = self.hang(x);
            for j in 1..ny - 1 {
                v[j * nx + i] = self.far((x, y0 + j as f32 * step), tall, &strands);
            }
        }
        // Every square of the grid adds a piece from one of its sides to another.
        let mut next: HashMap<usize, (usize, P)> = HashMap::new();
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let on = c.map(|(x, y)| v[y * nx + x]);
                // A side is named by the grid point it starts at and its direction.
                let side = |n: usize| {
                    let ((ax, ay), (bx, by)) = (c[n], c[(n + 1) % 4]);
                    let f = on[n] / (on[n] - on[(n + 1) % 4]);
                    let at = (x0 + mix(ax as f32, bx as f32, f) * step, y0 + mix(ay as f32, by as f32, f) * step);
                    ((ay.min(by) * nx + ax.min(bx)) * 2 + (ax == bx) as usize, at)
                };
                let into: Vec<usize> = (0..4).filter(|n| on[*n] >= 0.0 && on[(n + 1) % 4] < 0.0).collect();
                for n in into {
                    // Follow the inside around to where it ends.
                    let mut m = (n + 1) % 4;
                    while on[(m + 1) % 4] < 0.0 {
                        m = (m + 1) % 4;
                    }
                    let (from, to) = (side(m), side(n));
                    next.insert(from.0, (to.0, from.1));
                }
            }
        }
        while let Some(first) = next.keys().next().copied() {
            let (mut key, mut out) = (first, vec![]);
            while let Some((to, at)) = next.remove(&key) {
                out.push(at);
                key = to;
            }
            if out.len() > 5 {
                self.loops.push(out);
            }
        }
        self.cut();
    }

    /// Holes run the other way around. Each is joined to the outline around it by a cut without width.
    fn cut(&mut self) {
        let area = |l: &Vec<P>| (0..l.len()).map(|i| l[i].0 * l[(i + 1) % l.len()].1 - l[(i + 1) % l.len()].0 * l[i].1).sum::<f32>();
        let (mut whole, holes): (Vec<_>, Vec<_>) = std::mem::take(&mut self.loops).into_iter().partition(|l| area(l) > 0.0);
        for h in holes {
            let mut best = (f32::MAX, 0, 0, 0);
            for (n, l) in whole.iter().enumerate() {
                for (i, p) in l.iter().enumerate() {
                    for (j, q) in h.iter().enumerate() {
                        let d = (p.0 - q.0).hypot(p.1 - q.1);
                        if d < best.0 {
                            best = (d, n, i, j);
                        }
                    }
                }
            }
            if let Some(l) = whole.get_mut(best.1) {
                let ring: Vec<P> = h[best.3..].iter().chain(&h[..=best.3]).copied().chain([l[best.2]]).collect();
                l.splice(best.2 + 1..best.2 + 1, ring);
            }
        }
        self.loops = whole;
    }

    /// The part of the room it covers, as x, y, width and height in whole units.
    pub fn bounds(&self, room: P) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |x: f32, y: f32, r: f32| {
            b = [b[0].min(x - r), b[1].min(y - r), b[2].max(x + r), b[3].max(y + r)];
        };
        self.loops.iter().flatten().for_each(|p| grow(p.0, p.1, 0.0));
        grow(self.eye.0, self.eye.1, 12.0 * self.eye.2 * self.near);
        let (x0, y0) = ((b[0] - 3.0).floor().clamp(0.0, room.0 - 1.0), (b[1] - 3.0).floor().clamp(0.0, room.1 - 1.0));
        let (x1, y1) = ((b[2] + 3.0).ceil().clamp(x0 + 1.0, room.0), (b[3] + 3.0).ceil().clamp(y0 + 1.0, room.1));
        [x0, y0, x1 - x0, y1 - y0]
    }

    /// The black, a thin outline in the colour of the island, and wet glints just inside it.
    pub fn draw(&self, c: &mut dyn Canvas, accent: Color, strong: f32) {
        for l in &self.loops {
            let n = l.len();
            let mut ring = l.clone();
            ring.push(l[0]);
            if strong > 0.01 {
                c.line(&ring, 1.8, BLACK.mix(accent, strong), 1.0);
            }
            c.fill(l, BLACK, 1.0);
            // The light comes from below on the left, where the goo hangs into the screen.
            let mut run: Vec<P> = vec![];
            let lit = |i: usize| {
                let (a, b) = (l[(i + n - 3) % n], l[(i + 3) % n]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = dx.hypot(dy).max(1e-3);
                // Out of the goo, whichever way around the loop runs.
                let out = (dy / len, -dx / len);
                (out, -out.0 * 0.62 + out.1 * 0.78)
            };
            for i in 0..=n {
                let (out, face) = lit(i % n);
                let p = l[i % n];
                if i < n && face > 0.8 && p.1 > 3.0 * self.size {
                    run.push((p.0 - out.0 * 3.4 * self.size, p.1 - out.1 * 3.4 * self.size));
                } else {
                    if run.len() > 4 {
                        c.line(&run[1..run.len() - 1], 1.3 * self.size, accent.mix(WHITE, 0.6), 0.62 * (strong * 2.2).min(1.0));
                    }
                    run.clear();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goo(back: bool) -> Goo {
        Goo { room: (1280.0, 672.0), pill: (91.0, 30.0), top: (10.0, 14.0), size: 1.0, back, turn: 0, from: 0.0 }
    }
    fn wall(p: &mut crate::paint::Paint, w: f32, h: f32) {
        for (n, c) in [0x33507a, 0x4a6288, 0x6d7a94, 0x9a8f96, 0xb98f7c].into_iter().enumerate() {
            p.rect(0.0, n as f32 * h / 5.0, w, h / 5.0 + 1.0, Color::hex(c), 1.0);
        }
    }
    fn show(p: &mut crate::paint::Paint, s: &Shape) {
        let green = Color::hex(0x7be3a0);
        s.draw(p, green, 0.4);
        p.eye(s.eye.0, s.eye.1, s.eye.2, 0.95 * s.lid, s.look, green);
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        let mut p = crate::paint::Paint::new(1920, 1440, 1.5);
        let g = goo(false);
        for i in 0..32 {
            let at = [
                0.0, 0.08, 0.16, 0.24, 0.36, 0.48, 0.56, 0.64, 0.74, 0.9, 1.1, 1.3, 1.5, 1.7, 1.9, 2.1, 2.3, 2.6, 2.9, 3.2, 3.5, 3.8, 3.95, 4.05, 4.15, 4.25, 4.35, 4.45, 4.55,
                4.7, 4.9, 5.2,
            ][i];
            p.inside([(i % 4) as f32 * 320.0, (i / 4) as f32 * 120.0, 318.0, 118.0], |p| {
                wall(p, 320.0, 120.0);
                p.push_look(-480.0, 0.0, 1.0, 0.0, 1.0);
                show(p, &g.shape(at, Duck::default()));
                p.pop();
            });
        }
        p.save("goo");
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn asleep_pictures() {
        let mut p = crate::paint::Paint::new(1920, 1440, 1.5);
        let g = goo(true);
        for i in 0..32 {
            let s = Goo { pill: (46.0, 30.0), ..g }.shape(i as f64 * LAP / 31.0, Duck::default());
            p.inside([(i % 4) as f32 * 320.0, (i / 4) as f32 * 120.0, 318.0, 118.0], |p| {
                wall(p, 320.0, 120.0);
                p.push_look(-480.0, 0.0, 1.0, 0.0, 1.0);
                let green = Color::hex(0x7be3a0);
                s.draw(p, green, 0.4);
                let open = s.dream * s.lid * s.eye.3;
                p.eye(s.eye.0, s.eye.1, s.eye.2, open, s.look, Color::hex(0x98989f).mix(green, open.min(1.0)));
                p.pop();
            });
        }
        p.save("goo-asleep");
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn way_pictures() {
        let mut p = crate::paint::Paint::new(1920, 1440, 1.5);
        let pill = [594.5, 14.0, 91.0, 30.0];
        for (row, from) in [None, Some(2.0), Some(4.1)].into_iter().enumerate() {
            for (i, flat) in [-0.1, 0.1, 0.25, 0.4, 0.55, 0.7, 0.85, 1.0].into_iter().enumerate() {
                let duck = Duck { flat, mouse: (650.0, 24.0), call: 0.0 };
                let s = from.map_or_else(|| Goo::still(pill, duck), |t| goo(false).shape(t, duck));
                let i = row * 8 + i;
                p.inside([(i % 4) as f32 * 320.0, (i / 4) as f32 * 120.0, 318.0, 118.0], |p| {
                    wall(p, 320.0, 120.0);
                    p.push_look(-480.0, 0.0, 1.0, 0.0, 1.0);
                    s.draw(p, Color::hex(0x7be3a0), 0.4);
                    p.round(648.0, 22.0, 4.0, 4.0, 2.0, WHITE, 1.0);
                    p.pop();
                });
            }
        }
        for (i, call) in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].into_iter().enumerate() {
            let s = Goo::still(pill, Duck { flat: 1.0, mouse: (650.0, 1.0), call });
            p.inside([(i % 4) as f32 * 320.0, (6 + i / 4) as f32 * 120.0, 318.0, 118.0], |p| {
                wall(p, 320.0, 120.0);
                p.push_look(-480.0, 0.0, 1.0, 0.0, 1.0);
                s.draw(p, Color::hex(0x7be3a0), 0.4);
                p.pop();
            });
        }
        p.save("goo-way");
    }

    #[test]
    fn it_leaves_room_for_the_mouse() {
        let flat = |t: Option<f64>, x: f32| {
            let duck = Duck { flat: 1.0, mouse: (x, 20.0), call: 0.0 };
            t.map_or_else(|| Goo::still([594.5, 14.0, 91.0, 30.0], duck), |t| goo(false).shape(t, duck))
        };
        for x in [596.0, 640.0, 684.0] {
            for t in std::iter::once(None).chain((0..=58).map(|i| Some(i as f64 / 10.0))) {
                let low = flat(t, x).loops.iter().flatten().fold(0f32, |l, p| l.max(p.1));
                assert!(low > 1.0 && low < 8.0, "it hangs down to {low} at {t:?} with the mouse at {x}");
            }
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn crawl_pictures() {
        let mut p = crate::paint::Paint::new(1920, 1440, 1.5);
        let g = Goo { from: -420.0, ..goo(false) };
        for i in 0..24 {
            let s = g.shape(0.2 + i as f64 * 0.15, Duck::default());
            p.inside([(i % 2) as f32 * 640.0, (i / 2) as f32 * 80.0, 638.0, 78.0], |p| {
                wall(p, 640.0, 80.0);
                p.push_look(-120.0, 0.0, 1.0, 0.0, 1.0);
                show(p, &s);
                p.pop();
            });
        }
        p.save("goo-crawl");
    }

    #[test]
    fn it_crawls_to_the_centre_along_the_edge() {
        for from in [-560.0f32, -200.0, 40.0, 330.0, 580.0] {
            let g = Goo { from, ..goo(from > 0.0) };
            let (mut last, mut far) = (f32::MAX, 0f32);
            for i in 0..=(g.long() * 60.0) as usize {
                let t = i as f64 / 60.0;
                let s = g.shape(t, Duck::default());
                let b = s.bounds(g.room);
                assert!(!s.loops.is_empty() && b[1] + b[3] < 80.0, "it hangs down too far at {t:.2}s: {b:?}");
                assert!(s.pill.is_some() || b[1] < 1.0, "it lost the edge at {t:.2}s");
                // Swaying aside, it only ever comes closer.
                let off = (s.eye.0 - 640.0).abs();
                assert!(off < last + 12.0, "it went back at {t:.2}s");
                if last != f32::MAX {
                    far = far.max((off - last).abs());
                }
                last = off;
            }
            assert!(far < 22.0, "the eye jumped {far}");
            let (a, b) = (g.shape(0.0, Duck::default()).pill.unwrap(), g.shape(g.long(), Duck::default()).pill.unwrap());
            assert!((a[0] - 594.5 - from).abs() < 0.2 && (b[0] - 594.5).abs() < 0.2 && (b[1] - 14.0).abs() < 0.2, "{a:?} {b:?}");
            assert!(!g.arrived(1.5) && g.arrived(g.long() - 2.0));
        }
    }

    #[test]
    fn asleep_it_opens_its_eye_only_on_the_edge() {
        let open = |t: f64| goo(false).shape(t, Duck::default()).dream;
        assert!(open(0.0) == 0.0 && open(0.5) == 0.0 && open(LAND as f64) == 0.0 && open(LAP) == 0.0);
        assert!([1.0, 1.5, 2.0, 2.5].into_iter().all(|t| open(t) > 0.9));
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        for f in 0..(LAP * 30.0) as usize + 30 {
            let mut p = crate::paint::Paint::new(1280, 480, 2.0);
            wall(&mut p, 640.0, 240.0);
            let at = ((f as f64 - 15.0) / 30.0).clamp(0.0, LAP);
            p.push_look(-320.0, 0.0, 1.0, 0.0, 1.0);
            show(&mut p, &goo(false).shape(at, Duck::default()));
            p.pop();
            p.save(&format!("film-goo-{f:04}"));
        }
    }

    #[test]
    #[ignore = "measures how much work it is"]
    fn speed() {
        let began = std::time::Instant::now();
        (0..1000).for_each(|i| drop(goo(false).shape(i as f64 * LAP / 1000.0, Duck::default())));
        println!("{:.2} ms for a shape", began.elapsed().as_secs_f32());
    }

    #[test]
    fn it_stays_at_the_top_and_moves_smoothly() {
        for (back, wide) in [(false, 91.0), (true, 91.0), (false, 44.0), (true, 140.0)] {
            let g = Goo { pill: (wide, 30.0), ..goo(back) };
            let mut last = None::<P>;
            for i in 0..=(LAP * 60.0) as usize {
                let t = i as f64 / 60.0;
                let s = g.shape(t, Duck::default());
                let b = s.bounds(g.room);
                assert!(!s.loops.is_empty(), "nothing is left at {t:.2}s");
                assert!(b[0] > 400.0 && b[0] + b[2] < 880.0 && b[1] + b[3] < 80.0, "it went too far at {t:.2}s: {b:?}");
                assert!((CLING as f64..DROP as f64).contains(&t) == (b[1] < 1.0) || b[1] < 1.0 || t < 0.4 || t > LAND as f64, "it lost the edge at {t:.2}s");
                let eye = (s.eye.0, s.eye.1);
                if let Some(l) = last {
                    assert!((eye.0 - l.0).hypot(eye.1 - l.1) < 5.0, "the eye jumped at {t:.2}s");
                }
                last = Some(eye);
            }
        }
    }

    #[test]
    fn it_starts_and_ends_as_the_same_island_in_the_centre() {
        for (at, top) in [(0.0, 10.0), (LAP, 14.0)] {
            let s = goo(false).shape(at, Duck::default());
            let [x, y, w, h] = s.pill.unwrap();
            assert!((x - 594.5).abs() < 0.2 && (y - top).abs() < 0.2 && (w - 91.0).abs() < 0.2 && (h - 30.0).abs() < 0.2, "{:?}", s.pill);
            assert!((s.words - 1.0).abs() < 0.01 && s.eye.3 < 0.01);
            // Nothing but the island is there.
            let b = s.loops.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
            assert!(s.loops.len() == 1 && (b[1] - top).abs() < 0.6 && (b[3] - top - 30.0).abs() < 0.6 && (b[2] - b[0] - 91.0).abs() < 1.2, "{} {b:?}", s.loops.len());
        }
    }

    #[test]
    fn its_light_never_rests() {
        // Everything that can carry light, on a grid of 4 units.
        let g = goo(false);
        let (nx, ny, step) = (320usize, 24usize, 1.0 / 30.0);
        let (mut run, mut worst) = (vec![0f32; nx * ny], 0f32);
        for i in 0..(LAP / step) as usize {
            let s = g.shape(i as f64 * step, Duck::default());
            let mut lit = vec![false; nx * ny];
            for p in s.loops.iter().flatten().filter(|p| p.1 >= 0.0 && p.1 < 96.0) {
                lit[(p.1 / 4.0) as usize * nx + (p.0 / 4.0) as usize] = true;
            }
            for (l, r) in lit.iter().zip(run.iter_mut()) {
                *r = if *l { *r + step as f32 } else { 0.0 };
                worst = worst.max(*r);
            }
        }
        assert!(worst < 2.5, "the outline stayed for {worst:.1}s");
    }
}
