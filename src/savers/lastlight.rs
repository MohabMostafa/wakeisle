//! Last Light: two Earths drift towards each other, slowly, and collide. Their pieces fly apart in all
//! directions. Then they are drawn back around the glowing core, and a new Earth is put together from
//! both of them. It cools, its clouds return, and the next one is already on its way.

use std::sync::{mpsc, Arc, Mutex, Weak};

use super::floating::{Floating, Look};
use super::globe::{add, dot, lava, stone, unit, Ball, Globe, Stage, Thing, Turn, V};
use super::scene::{Light, Motes, Pace};
use super::{smooth, Place, Tick};
use crate::canvas::{Canvas, Color, BLACK};
use crate::config::SaverKind;
use crate::rng::Rng;

/// The story in seconds at normal speed: they touch, the pieces are called back, all of them are in
/// place, and everything begins again.
const HIT: f32 = 24.0;
const CALL: f32 = 34.5;
const JOIN: f32 = 46.0;
const END: f32 = 57.0;
/// How long a piece needs to come back.
const HOME: f32 = 6.0;
/// Radius of an Earth, and how far apart they begin. All lengths are shares of the height.
const R: f32 = 0.235;
const FAR: f32 = 1.55;
/// Distance of the eye, for things that come closer.
const EYE: f32 = 3.0;

/// Making a globe takes a moment and some memory, so all screens share one of each size.
static GLOBES: Mutex<Vec<(usize, Weak<Globe>)>> = Mutex::new(vec![]);

fn share(n: usize) -> Arc<Globe> {
    let mut all = GLOBES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = all.iter().find(|g| g.0 == n).and_then(|g| g.1.upgrade()) {
        return g;
    }
    let g = Arc::new(Globe::new(n, 3));
    all.retain(|g| g.1.strong_count() > 0);
    all.push((n, Arc::downgrade(&g)));
    g
}

fn len(v: V) -> f32 {
    dot(v, v).sqrt()
}
fn times(v: V, k: f32) -> V {
    v.map(|x| x * k)
}

/// How something flies after it came loose: fast at first, and then on and on with a calm drift.
#[derive(Clone, Copy)]
struct Flight {
    began: f32,
    at: V,
    burst: V,
    drift: V,
    turn: Turn,
    axis: V,
    spin: f32,
}

impl Flight {
    const DRAG: f32 = 1.7;
    fn place(&self, s: f32) -> V {
        let t = (s - self.began).max(0.0);
        add(add(self.at, self.burst, Self::DRAG * (1.0 - (-t / Self::DRAG).exp())), self.drift, t)
    }
    fn turned(&self, s: f32) -> Turn {
        let t = (s - self.began).max(0.0);
        // It is thrown into its spin rather gently.
        Turn::about(self.axis, self.spin * (t - 0.5 * (1.0 - (-t / 0.5).exp()))).after(self.turn)
    }
}

/// A piece of one of the two Earths.
struct Chip {
    piece: usize,
    second: bool,
    /// Whether it becomes part of the new one, and when it is called.
    stays: bool,
    call: f32,
    /// When the shock reaches it.
    due: f32,
    flight: Option<Flight>,
}

/// Small stones and sparks.
struct Bit {
    flight: Flight,
    size: f32,
    pick: u32,
    long: f32,
}

/// A cloud of glowing dust.
struct Puff {
    flight: Flight,
    size: f32,
    long: f32,
}

pub struct LastLight {
    place: Place,
    text: Floating,
    rng: Rng,
    light: Light,
    stage: Stage,
    pace: Pace,
    globe: Option<Arc<Globe>>,
    coming: Option<mpsc::Receiver<Arc<Globe>>>,
    waited: u32,
    story: f32,
    flow: f32,
    /// Seconds that do not depend on the chosen speed.
    clock: f32,
    /// From the first Earth to the second.
    way: V,
    round: u32,
    turn: (Turn, Turn),
    chips: Vec<Chip>,
    stones: Vec<Bit>,
    sparks: Vec<Bit>,
    puffs: Vec<Puff>,
    side: Option<f32>,
    /// Slowly drifting, twinkling: place, phase and size.
    stars: Vec<(f32, f32, f32, f32)>,
}

/// How far apart their middles are.
fn gap(s: f32) -> f32 {
    let touch = 2.03 * R;
    if s < HIT {
        let q = s / HIT;
        // They pull each other, so they get a little faster.
        touch + (FAR - touch) * (1.0 - 0.72 * q - 0.28 * q.powi(3))
    } else {
        touch - 0.95 * R * (1.0 - (-(s - HIT) / 2.6).exp())
    }
}
/// Where the two are, seen from the place where they meet.
fn places(s: f32, way: V) -> (V, V) {
    let half = 0.5 * smooth(s / HIT);
    let d = gap(s);
    (times(way, -d * half), times(way, d * (1.0 - half)))
}

impl LastLight {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let story = match place {
            Place::Full => 5.0,
            // Small pictures start in the middle of it.
            Place::Preview => HIT - 4.0,
            Place::Thumb => HIT - 2.0,
        };
        let stars = (0..150).map(|_| (rng.unit(), rng.unit(), rng.range(0.0, 60.0), rng.range(0.35, 1.0))).collect();
        let tilt = |r: &mut Rng| {
            let lean = Turn::about([1.0, 0.0, 0.0], r.range(0.2, 0.5)).after(Turn::about([0.0, 0.0, 1.0], r.range(-0.45, 0.45)));
            lean.after(Turn::about([0.0, 1.0, 0.0], r.range(0.0, 6.0)))
        };
        let mut o = LastLight {
            place,
            text: Floating::new(place, seed ^ 5),
            flow: rng.range(0.0, 100.0),
            clock: rng.range(0.0, 100.0),
            turn: (tilt(&mut rng), tilt(&mut rng)),
            rng,
            light: Light::default(),
            stage: Stage::new(),
            pace: Pace::new(),
            globe: None,
            coming: None,
            waited: 0,
            chips: vec![],
            stones: vec![],
            sparks: vec![],
            puffs: vec![],
            story,
            way: [1.0, 0.0, 0.0],
            round: 0,
            side: None,
            stars,
        };
        o.next();
        o
    }

    /// The globe, once it is ready. A full screen does not wait for it.
    fn globe(&mut self) -> Option<Arc<Globe>> {
        if self.globe.is_none() {
            let n = match self.place {
                Place::Full => 384,
                Place::Preview => 144,
                Place::Thumb => 64,
            };
            if self.place != Place::Full || cfg!(test) {
                self.globe = Some(share(n));
            } else if let Some(c) = &self.coming {
                // After some seconds it does wait.
                self.waited += 1;
                self.globe = if self.waited < 150 { c.try_recv().ok() } else { c.recv().ok() };
            } else {
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || tx.send(share(n)));
                self.coming = Some(rx);
            }
        }
        self.globe.clone()
    }

    /// The next Earth comes from the other side, a little higher or lower.
    fn next(&mut self) {
        let r = &mut self.rng;
        let side = if self.round.is_multiple_of(2) { 1.0 } else { -1.0 };
        let up = r.range(0.12, 0.38) * if r.unit() < 0.5 { 1.0 } else { -1.0 };
        self.way = unit([side, up, r.range(-0.22, 0.22)]);
        self.round += 1;
        let lean = Turn::about([1.0, 0.0, 0.0], r.range(0.1, 0.5)).after(Turn::about([0.0, 0.0, 1.0], r.range(-0.5, 0.5)));
        self.turn.1 = lean.after(Turn::about([0.0, 1.0, 0.0], r.range(0.0, 6.0)));
    }

    /// Any direction, with more of it across the line between the two.
    fn across(&mut self, wide: f32) -> V {
        let r = &mut self.rng;
        let d = unit([r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-0.8, 0.8)]);
        let along = dot(d, self.way);
        unit(add(d, self.way, -along * (1.0 - wide)))
    }

    /// Breaks both of them.
    fn shatter(&mut self, g: &Globe, amount: f32) {
        let (a, b) = places(HIT, self.way);
        self.chips.clear();
        for second in [false, true] {
            let (at, turn) = if second { (b, self.turn.1) } else { (a, self.turn.0) };
            for (i, p) in g.pieces.iter().enumerate() {
                let far = len(add(at, turn.out(p.mid), R));
                // The first one gives the side that was not hit, the second one the rest.
                let first = dot(self.turn.0.out(p.mid), self.way) < 0.08;
                let due = HIT + 0.1 + far / 0.17 + self.rng.range(0.0, 0.3);
                self.chips.push(Chip { piece: i, second, stays: first != second, call: 0.0, due, flight: None });
            }
        }
        // The deep ones come home first.
        for c in &mut self.chips {
            let deep = len(g.pieces[c.piece].mid);
            c.call = CALL + (deep / 0.8).min(1.0) * 1.6 + self.rng.range(0.0, JOIN - CALL - HOME - 1.8);
        }
        let many = |place, most| Motes::count(place, amount, most);
        for _ in 0..many(self.place, 330.0) {
            let d = self.across(0.35);
            let near = self.rng.unit();
            let flight = Flight {
                began: HIT + 2.4 * near * near,
                at: times(d, R * self.rng.range(0.15, 0.75)),
                burst: times(d, self.rng.range(0.05, 0.42)),
                drift: times(d, self.rng.range(0.02, 0.17)),
                turn: Turn::about(d, self.rng.range(0.0, 6.0)),
                axis: self.across(1.0),
                spin: self.rng.range(0.3, 2.4),
            };
            let size = 0.003 + 0.034 * self.rng.unit().powi(4);
            self.stones.push(Bit { flight, size, pick: self.rng.next(), long: self.rng.range(9.0, 22.0) });
        }
        for _ in 0..many(self.place, 260.0) {
            let d = self.across(0.3);
            let near = self.rng.unit();
            let flight = Flight {
                began: HIT + 3.0 * near * near,
                at: times(d, R * self.rng.range(0.1, 0.9)),
                burst: times(d, self.rng.range(0.1, 0.75)),
                drift: times(d, self.rng.range(0.01, 0.12)),
                turn: Turn::about(d, 0.0),
                axis: d,
                spin: 0.0,
            };
            self.sparks.push(Bit { flight, size: self.rng.range(0.0008, 0.0026), pick: self.rng.next(), long: self.rng.range(2.5, 9.0) });
        }
        for _ in 0..many(self.place, 90.0) {
            let d = self.across(0.75);
            let near = self.rng.unit();
            let flight = Flight {
                began: HIT - 0.1 + 3.2 * near,
                at: times(d, R * self.rng.range(0.0, 0.6)),
                burst: times(d, self.rng.range(0.04, 0.34)),
                drift: times(d, self.rng.range(0.008, 0.055)),
                turn: Turn::about(d, 0.0),
                axis: d,
                spin: 0.0,
            };
            self.puffs.push(Puff { flight, size: self.rng.range(0.07, 0.20), long: self.rng.range(5.0, 15.0) });
        }
    }

    /// Throws a piece out as the shock reaches it.
    fn throw(&mut self, i: usize, at: V, turn: Turn) {
        let away = add(at, self.across(0.5), 0.5 * R);
        let along = dot(away, self.way);
        // It goes outwards, more to the sides than back.
        let d = unit(add(away, self.way, -along * 0.35));
        let flat = [d[0], d[1], d[2] * 0.6];
        let c = &mut self.chips[i];
        let r = &mut self.rng;
        let wild = if c.stays { r.range(0.018, 0.05) } else { r.range(0.07, 0.17) };
        c.flight = Some(Flight {
            began: c.due,
            at,
            burst: times(flat, r.range(0.06, 0.24) + if c.stays { 0.0 } else { 0.08 }),
            drift: times(flat, wild),
            turn,
            axis: unit([r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-0.6, 0.6)]),
            spin: r.range(0.12, 0.62),
        });
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::LastLight.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        let globe = self.globe();
        self.flow += dt;
        self.clock += k.dt;
        let ((w, h), t) = (c.size(), self.flow);
        let bright = 0.3 + 0.7 * o.bright;
        let before = self.story;
        if globe.is_some() {
            self.story += dt;
        }
        if self.story >= END {
            self.story -= END;
            self.next();
        }
        let s = self.story;
        let about = |t: Turn, a: f32| t.after(Turn::about([0.0, 1.0, 0.0], a));
        self.turn = (about(self.turn.0, dt * 0.075), about(self.turn.1, dt * 0.095));

        // All of it wanders over the screen, so that no light stays in one place.
        let aim = match self.place {
            Place::Thumb => 0.5,
            // Nobody should miss how they meet.
            _ if (HIT - 13.0..HIT + 3.0).contains(&s) => 0.5,
            _ if self.text.at(k.t).0 >= 0.5 => 0.42,
            _ => 0.58,
        };
        let side = self.side.get_or_insert(aim);
        *side += (aim - *side) * (1.0 - (-k.dt * 0.25).exp());
        let sway = if self.place == Place::Thumb { 0.15 } else { 1.0 };
        let a = self.clock * 0.28;
        let mid = (w * *side + h * 0.44 * sway * a.sin(), h * (0.5 + 0.20 * sway * (a * 1.31 + 1.0).cos()));
        let (first, second) = places(s, self.way);

        if let Some(g) = &globe {
            if before < HIT && s >= HIT {
                self.shatter(g, o.amount);
            }
            for i in 0..self.chips.len() {
                let p = &self.chips[i];
                if p.flight.is_none() && s >= p.due {
                    let (at, turn) = if p.second { (second, self.turn.1) } else { (first, self.turn.0) };
                    self.throw(i, add(at, turn.out(g.pieces[p.piece].mid), R), turn);
                }
            }
        }
        if s < HIT || s >= JOIN {
            self.chips.clear();
        }
        self.stones.retain(|b| s >= HIT && s - b.flight.began < b.long);
        self.sparks.retain(|b| s >= HIT && s - b.flight.began < b.long);
        self.puffs.retain(|b| s >= HIT - 0.1 && s - b.flight.began < b.long);

        // Light behind it all: dust that glows, the heat of the core, and the flash.
        self.light.clear(c, self.place);
        let see = |p: V| {
            let near = EYE / (EYE - p[2]).max(0.6);
            (mid.0 + p[0] * near * h, mid.1 - p[1] * near * h, near)
        };
        let near = smooth((s - HIT + 2.2) / 2.2) * (1.0 - smooth((s - HIT) / 3.0));
        if near > 0.0 {
            self.light.glow(mid.0, mid.1, h * 0.34, h * 0.34, Color::hex(0xff7a2a), 0.5 * near * bright);
        }
        let core = smooth((s - HIT - 0.2) / 2.5) * (1.0 - smooth((s - JOIN + 1.0) / 7.0));
        if core > 0.0 {
            let r = h * (0.62 + 0.03 * (t * 1.7).sin());
            self.light.glow(mid.0, mid.1, r, r, Color::hex(0xd8481a), 0.34 * core * bright);
        }
        for p in &self.puffs {
            let q = (s - p.flight.began) / p.long;
            if q > 0.0 {
                let (x, y, z) = see(p.flight.place(s));
                let r = h * p.size * (0.45 + 1.3 * q.sqrt()) * z;
                let tone = Color::hex(0xffc070).mix(Color::hex(0xc83a14), smooth(q * 3.0)).mix(Color::hex(0x3a1c2c), smooth(q * 1.6 - 0.3));
                self.light.glow(x, y, r, r, tone, 0.30 * (1.0 - q).powf(1.6) * smooth(q * 14.0) * bright);
            }
        }
        let q = (s - HIT) / 1.9;
        if (0.0..1.0).contains(&q) {
            let r = h * (0.3 + 1.0 * q);
            let up = smooth(q * 9.0);
            self.light.glow(mid.0, mid.1, r, r, Color::hex(0xffb060), (1.0 - q).powi(2) * 0.9 * up * bright);
            self.light.glow(mid.0, mid.1, r * 0.5, r * 0.5, Color::hex(0xfff0c8), (1.0 - q).powi(3) * up * bright);
        }
        self.light.show(c, &mut self.rng);

        for (x, y, phase, size) in &self.stars {
            let a = (0.35 + 0.65 * (t * 0.6 + phase).sin()) * bright * size;
            if a > 0.02 {
                let (x, y) = (((x + t * 0.0016) % 1.0) * w, y * h);
                let r = h * 0.0015 * size;
                c.round(x - r, y - r, r * 2.0, r * 2.0, r, Color::hex(0xd6e4ff), a);
            }
        }

        let Some(g) = globe else {
            c.rect(0.0, 0.0, w, h, BLACK, 0.0);
            return;
        };
        if self.pace.due(k.t, if self.place == Place::Thumb { 0.07 } else { 0.0 }) {
            let began = std::time::Instant::now();
            // The moments with the most to draw get by with fewer pixels, as everything moves then.
            let rows = 700.0 - 140.0 * smooth((s - HIT) / 1.5) * (1.0 - smooth((s - JOIN + 6.0) / 6.0));
            let most = if self.place == Place::Full { rows - 100.0 * self.pace.coarse as f32 } else { 400.0 };
            let e = most.min(h * c.scale()) / h;
            let u = h * e;
            let on = |p: V| {
                let (x, y, z) = see(p);
                ([x * e, y * e, p[2] * u], z)
            };
            let mut things = vec![];
            // What glows between them lights both.
            let fire = |p: V, much: f32| {
                let far = len(p) / R;
                (unit(times(p, -1.0)), much * bright / (1.0 + 0.5 * far * far))
            };
            let plain = Ball { at: [0.0; 3], r: R * u, turn: self.turn.0, piece: None, drift: t * 0.012, air: 1.0, heat: 0.0, burnt: 0.0, fire: ([0.0, 0.0, 1.0], 0.0), bright };
            if s < HIT {
                for (p, turn) in [(first, self.turn.0), (second, self.turn.1)] {
                    let (at, z) = on(p);
                    things.push(Thing::Ball(Ball { at, r: R * u * z, turn, fire: fire(p, 1.5 * near), ..plain }));
                }
            } else if s < JOIN {
                let size = R * (0.55 * smooth((s - HIT - 0.4) / 3.0) + 0.37 * smooth((s - CALL) / (JOIN - CALL - 2.0)));
                things.push(Thing::Core([mid.0 * e, mid.1 * e, 0.0], size * u, t, bright));
                let blaze = 1.6 * smooth((s - HIT) / 0.4);
                for p in &self.chips {
                    let piece = &g.pieces[p.piece];
                    let (own, turn) = if p.second { (second, self.turn.1) } else { (first, self.turn.0) };
                    let (mut at, mut turn, mut age) = (add(own, turn.out(piece.mid), R), turn, 0.0);
                    if let Some(f) = &p.flight {
                        (at, turn, age) = (f.place(s), f.turned(s), s - f.began);
                    }
                    let mut heat = smooth((s - p.due + 1.6) / 1.5) * (1.0 - 0.72 * smooth((age - 0.5) / 8.0));
                    let mut shown = 1.0;
                    if p.stays {
                        let q = ((s - p.call) / HOME).clamp(0.0, 1.0);
                        let q = smooth(q.powf(1.3));
                        // It swings in on a curve.
                        let round = Turn::about([0.0, 0.0, 1.0], 0.9 * q * (1.0 - q)).out(at);
                        at = add(times(round, 1.0 - q), self.turn.0.out(piece.mid), R * q);
                        turn = turn.toward(self.turn.0, q);
                        heat = heat.max(q);
                    } else {
                        shown = 1.0 - smooth((s - JOIN + 7.0) / 6.0);
                    }
                    if shown <= 0.0 {
                        continue;
                    }
                    let (_, z) = on(at);
                    // The ball it is part of, so that its own middle ends up in the right place.
                    let whole = add(at, turn.out(piece.mid), -R);
                    let (x, y, _) = see(at);
                    let m = times(add(whole, at, -1.0), u * z);
                    things.push(Thing::Ball(Ball {
                        at: [x * e + m[0], y * e - m[1], at[2] * u + m[2]],
                        r: R * u * z,
                        turn,
                        piece: Some(p.piece),
                        air: 1.0 - smooth(age / 1.2),
                        heat,
                        burnt: 0.62 * smooth((s - p.due + 0.5) / 2.0),
                        fire: fire(at, blaze),
                        bright: bright * shown,
                        ..plain
                    }));
                }
            } else {
                // All seams are closed. They cool, the air clears and the clouds come back.
                let q = (s - JOIN) / (END - JOIN);
                let (at, z) = on(first);
                let heat = 1.0 - smooth(q * 1.25);
                things.push(Thing::Ball(Ball { at, r: R * u * z, heat, burnt: 0.62 * (1.0 - smooth(q * 1.3 - 0.1)), air: smooth(q * 1.5 - 0.4), ..plain }));
            }
            // The glare where they touch lies over both.
            let q = (s - HIT + 0.5) / 4.2;
            if (0.0..1.0).contains(&q) {
                let a = smooth(q * 5.0) * (1.0 - q).powf(1.4) * bright * 1.7;
                let at = [mid.0 * e, mid.1 * e, R * 1.2 * u];
                things.push(Thing::Glare(at, u * (0.20 + 0.38 * q), [1.0, 0.62, 0.26], a));
                things.push(Thing::Glare(at, u * (0.09 + 0.14 * q), [1.0, 0.92, 0.72], a));
            }
            for b in &self.stones {
                let age = s - b.flight.began;
                if age > 0.0 {
                    let (at, z) = on(b.flight.place(s));
                    let dim = bright * smooth((b.long - age) / 4.0) * smooth(age / 0.3);
                    let heat = (1.0 - age / 7.0).clamp(0.0, 1.0);
                    stone(&mut things, at, b.size * u * z, b.flight.turned(s), b.pick, heat, dim, self.stage.light);
                }
            }
            for b in &self.sparks {
                let q = (s - b.flight.began) / b.long;
                if q > 0.0 {
                    let (at, z) = on(b.flight.place(s));
                    let blink = 0.7 + 0.3 * (t * 9.0 + b.pick as f32 % 7.0).sin();
                    things.push(Thing::Spark(at, (b.size * u * z).max(0.6), lava(1.0 - 0.6 * q), bright * (1.0 - q).powf(1.3) * blink));
                }
            }
            self.stage.draw((w * e) as usize, (h * e) as usize, &g, things);
            self.pace.spent(began);
        }
        let size = (self.stage.w, self.stage.h);
        if size.0 > 0 {
            c.picture([0.0, 0.0, w, h], size, &self.stage.out, false);
        }

        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xfff1e2), alpha: 0.86 };
            self.text.frame(c, k, &k.cfg.text[SaverKind::LastLight as usize], &look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        crate::savers::scene::film(SaverKind::LastLight, "film-light", 0.0, 62.0);
    }

    /// How long the parts of the story take when the picture stays sharp.
    #[test]
    #[ignore = "measures the speed"]
    fn speed() {
        let (cfg, now) = (crate::config::Config::default(), crate::savers::Now::default());
        let mut l = LastLight::new(Place::Full, 5);
        l.frame(&mut crate::canvas::fake::Fake::new(1920.0, 1080.0), &Tick { cfg: &cfg, now: &now, t: 0.0, dt: 0.01, calm: false });
        let mut spent = [(0f32, 0); 12];
        for f in 0..500 {
            l.pace = Pace::new();
            let mut c = crate::canvas::fake::Fake::new(1920.0, 1080.0);
            let began = std::time::Instant::now();
            l.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.1, dt: 0.1, calm: false });
            let part = &mut spent[(l.story / 5.0) as usize];
            *part = (part.0 + began.elapsed().as_secs_f32() * 1000.0, part.1 + 1);
        }
        for (i, (ms, n)) in spent.iter().enumerate().filter(|s| s.1 .1 > 0) {
            println!("{:2} to {:2} s: {:.1} ms", i * 5, i * 5 + 5, ms / *n as f32);
        }
    }

    #[test]
    fn they_come_together_slowly() {
        let way = [1.0, 0.0, 0.0];
        assert!((gap(HIT) - 2.03 * R).abs() < 1e-3);
        for i in 0..(CALL * 10.0) as i32 {
            let (a, b) = (places(i as f32 * 0.1, way), places(i as f32 * 0.1 + 0.1, way));
            for (a, b) in [(a.0, b.0), (a.1, b.1)] {
                assert!((a[0] - b[0]).abs() < 0.0095, "they jump at {}s", i as f32 * 0.1);
            }
        }
        // The new Earth is where the next round begins.
        assert_eq!(places(0.0, way).0, [-0.0, -0.0, -0.0]);
    }

    #[test]
    fn a_whole_new_earth_is_made_of_both() {
        let g = share(64);
        let mut l = LastLight::new(Place::Preview, 4);
        l.shatter(&g, 0.5);
        let mut from = [0, 0];
        for i in 0..g.pieces.len() {
            let c: Vec<_> = l.chips.iter().filter(|c| c.piece == i && c.stays).collect();
            assert_eq!(c.len(), 1, "piece {i} is there {} times", c.len());
            assert!(c[0].call >= CALL && c[0].call + HOME <= JOIN);
            from[c[0].second as usize] += 1;
        }
        assert!(from[0] > 3 && from[1] > 3, "{from:?}");
    }
}
