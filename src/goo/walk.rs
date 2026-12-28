//! The way home, for an island that was dragged aside: a lump of living goo under the top edge.
//!
//! Nothing here follows a path. The body is a handful of heavy drops that stick to each other. It
//! feels around for a hold, and a strand that found one pulls. Where the body goes, and how it sags,
//! leans and stretches, follows from the weight and the strands. Goo is slow to flow, so a strand
//! that is stretched for long gives way, gets thin in the middle and tears.
//!
//! All of it is worked out once at the start, which takes a few milliseconds, and then played.

use std::f32::consts::{PI, TAU};

use super::{go, mix, smooth, Duck, Rod, Shape, P};
use crate::rng::Rng;

/// The body, in drops, and the points along a strand.
const DROPS: usize = 7;
const POINTS: usize = 8;
const STEP: f32 = 1.0 / 120.0;
/// Seconds between two kept moments.
const KEPT: f32 = 1.0 / 60.0;
/// Weight of the goo, and how much a strand gives for its pull.
const WEIGHT: f32 = 380.0;
const STIFF: f32 = 115.0;
/// It melts for this long, and becomes an island again for that long.
const MELT: f32 = 0.9;
const FORM: f32 = 1.9;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Feels its way to a hold.
    Reach,
    /// Sticks to the edge.
    Hold,
    /// Found nothing, and flows back.
    Back,
    /// Torn in the middle.
    Torn,
}

#[derive(Clone, Copy, Debug)]
struct Strand {
    id: u32,
    root: usize,
    state: State,
    p: [P; POINTS],
    was: [P; POINTS],
    /// Its length without any pull.
    len: f32,
    goal: P,
    /// Only curious. It does not look for a hold.
    idle: bool,
    fast: f32,
    phase: f32,
    /// Seconds in this state.
    age: f32,
    /// How much goo is in it, and how far it has given way: it tears at 1.
    much: f32,
    tire: f32,
    /// How far it has spread where it sticks.
    grip: f32,
}

#[derive(Clone, Copy)]
struct Seen {
    id: u32,
    p: [P; POINTS],
    r: [f32; POINTS],
    torn: bool,
    /// Where it sticks: middle, half width and height.
    film: (f32, f32, f32),
}

/// One moment.
struct Frame {
    drops: [(f32, f32, f32); DROPS],
    strands: Vec<Seen>,
    eye: P,
    look: P,
}

pub struct Walk {
    frames: Vec<Frame>,
    /// When it lets go of the edge.
    drop: f32,
    blinks: Vec<f32>,
    mid: f32,
    pill: P,
    top: (f32, f32),
    /// How fast it is played. 1 is how it was worked out.
    pace: f32,
}

/// How it moves all by itself, slowly and never the same.
fn churn(t: f32, seed: f32) -> f32 {
    ((t * 1.7 + seed).sin() + (t * 2.9 + seed * 2.3).sin() * 0.6 + (t * 0.8 + seed * 4.1).sin() * 0.8) / 2.4
}
fn apart(a: P, b: P) -> (P, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy).max(1e-3);
    ((dx / d, dy / d), d)
}

impl Walk {
    /// From this far beside the middle of the room to the middle.
    pub fn new(room: P, pill: P, top: (f32, f32), from: f32, pace: f32, seed: u64) -> Walk {
        let mut rng = Rng::new(seed);
        let mid = room.0 / 2.0;
        let dir = -from.signum();
        let round = pill.1 / 2.0;
        let slot = |i: usize, x: f32, y: f32| (x + (pill.0 / 2.0 - round) * (i as f32 / (DROPS - 1) as f32 * 2.0 - 1.0), y + round);
        let mut p: [P; DROPS] = std::array::from_fn(|i| slot(i, mid + from, top.0));
        let mut v = [(0.0f32, 0.0f32); DROPS];
        // The same amount of goo, in drops of all sizes.
        let base = (pill.0 * pill.1 / (DROPS as f32 * 2.15)).sqrt().clamp(8.6, 13.0);
        let size: [f32; DROPS] = std::array::from_fn(|i| base * [0.8, 0.95, 1.1, 1.22, 1.08, 0.92, 0.76][i]);
        let mut order: [usize; DROPS] = std::array::from_fn(|i| i);
        let mut strands: Vec<Strand> = vec![];
        let (mut next, mut ids) = (0.02f32, 0u32);
        let (mut mood, mut mood_at) = (0.8f32, 0.0f32);
        let (mut eye, mut look) = ((mid + from, top.0 + round), (0.0f32, 0.0f32));
        let (mut drop, mut still, mut stood) = (f32::MAX, 0.0f32, false);
        let patience = from.abs() / 34.0 + 5.0;
        let mut frames = vec![];
        let mut n = 0u32;
        loop {
            let t = n as f32 * STEP;
            let gone = t - drop;
            let heart = (p.iter().map(|p| p.0).sum::<f32>() / DROPS as f32, p.iter().map(|p| p.1).sum::<f32>() / DROPS as f32);
            let flow = (v.iter().map(|v| v.0).sum::<f32>() / DROPS as f32, v.iter().map(|v| v.1).sum::<f32>() / DROPS as f32);
            let ahead = (mid - heart.0) * dir;
            // How liquid it is. Solid, every drop has its place in the island.
            let soft = if gone > 0.0 { 1.0 - go(gone, 0.3, 0.85) } else { go(t, 0.2, MELT) };
            let fat: [f32; DROPS] = std::array::from_fn(|i| mix(round, size[i] * (1.0 + 0.08 * churn(t * 1.6, i as f32 * 1.9)), soft));

            if n.is_multiple_of((KEPT / STEP) as u32) {
                frames.push(Frame { drops: std::array::from_fn(|i| (p[i].0, p[i].1, fat[i])), strands: strands.iter().map(Strand::seen).collect(), eye, look });
            }
            if gone >= FORM {
                break;
            }
            n += 1;

            // What it is up to. It has livelier and lazier moments, and hurries if it is far.
            if t >= mood_at {
                mood = rng.range(0.55, 1.2);
                mood_at = t + rng.range(0.7, 1.7);
            }
            let eager = mood * (from.abs() / 300.0).clamp(1.4, 2.6);
            // How much lower it hangs than it likes to.
            let slips = (heart.1 - 40.0).max(0.0);
            let holds = strands.iter().filter(|s| s.state == State::Hold && s.tire < 0.4).count();
            let busy = strands.iter().filter(|s| matches!(s.state, State::Reach | State::Hold) && s.tire < 0.3).count();
            if gone < 0.0 && t >= next && busy < 7 {
                let idle = holds >= 3 && slips == 0.0 && rng.unit() < 0.2;
                let goal = if idle {
                    let a = rng.range(-0.5, PI + 0.5);
                    let far = rng.range(24.0, 36.0);
                    (heart.0 + a.cos() * far * 1.2, heart.1 + a.sin() * far * 0.7)
                } else if ahead < 34.0 {
                    // Nearly there, it holds on to both sides.
                    let side = if strands.iter().filter(|s| s.state != State::Torn).map(|s| (s.goal.0 - mid).signum()).sum::<f32>() > 0.0 { -1.0 } else { 1.0 };
                    (mid + side * rng.range(8.0, 40.0), 0.0)
                } else if t < 0.3 || slips > 4.0 || rng.unit() < 0.12 {
                    (heart.0 + rng.range(-34.0, 34.0), 0.0)
                } else {
                    (heart.0 + dir * rng.range(42.0, 98.0).min(ahead + 30.0), 0.0)
                };
                // It grows out of the side it reaches for.
                let toward = apart(heart, goal).0;
                let root =
                    (0..DROPS).map(|i| (i, (p[i].0 - heart.0) * toward.0 + (p[i].1 - heart.1) * toward.1 + rng.range(-7.0, 7.0))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
                strands.push(Strand {
                    id: ids,
                    root,
                    state: State::Reach,
                    p: [p[root]; POINTS],
                    was: [p[root]; POINTS],
                    len: 4.0,
                    goal,
                    idle,
                    fast: rng.range(85.0, 165.0),
                    phase: rng.range(0.0, TAU),
                    age: 0.0,
                    much: rng.range(0.55, 1.25) * if idle { 0.5 } else { 1.0 },
                    tire: 0.0,
                    grip: 0.0,
                });
                ids += 1;
                next = t + if t < 0.3 {
                    rng.range(0.03, 0.12)
                } else if holds < 3 || slips > 4.0 {
                    rng.range(0.08, 0.25)
                } else {
                    rng.range(0.15, 0.6) / eager
                };
            }

            let mut f = [(0.0f32, 0.0f32); DROPS];
            for s in &mut strands {
                s.age += STEP;
                let at = p[s.root];
                let (to, far) = apart(at, s.p[POINTS - 1]);
                match s.state {
                    State::Reach => {
                        // The tip wanders, hesitates, and finds its way.
                        let tip = &mut s.p[POINTS - 1];
                        let (way, left) = apart(*tip, s.goal);
                        let turn = 1.0 * churn(t * 2.2, s.phase) * smooth(left / 40.0);
                        let (sin, cos) = turn.sin_cos();
                        let pace = s.fast * (0.65 + 0.6 * churn(t * 2.0, s.phase + 3.0)).max(0.08) * smooth(s.age / 0.25).max(0.15) * eager.clamp(0.8, 1.5);
                        tip.0 += (way.0 * cos - way.1 * sin) * pace * STEP + flow.0 * 0.5 * STEP;
                        tip.1 = (tip.1 + (way.0 * sin + way.1 * cos) * pace * STEP).max(0.4);
                        s.len = (s.len + pace * STEP).max(far * 1.03).min(far * 1.25 + 4.0);
                        if !s.idle && tip.1 < 1.2 {
                            (s.state, s.age, s.len) = (State::Hold, 0.0, far);
                        } else if gone > 0.0 || s.age > 2.2 || far > 135.0 || s.idle && (left < 4.0 || s.age > 1.3) {
                            (s.state, s.age) = (State::Back, 0.0);
                        }
                    }
                    State::Hold => {
                        s.grip += (1.0 - s.grip) * 5.0 * STEP;
                        // Behind it, or when it has had enough, it does not pull any more.
                        let hold = s.p[POINTS - 1].0;
                        let behind = (hold - at.0) * dir < 1.0 && (ahead > 26.0 || (hold - mid).abs() > 46.0);
                        let old = (behind || s.age > 3.4 + s.phase * 0.4) && (slips == 0.0 || (hold - at.0).abs() > 45.0);
                        if old || gone > 0.0 {
                            s.len += (far - s.len).max(0.0) * 7.0 * STEP;
                        } else if s.age > 0.16 {
                            s.len = (s.len - (80.0 + 45.0 * s.much) * eager * STEP).max(12.0).max(far - 44.0 - 4.0 * slips);
                        }
                        if gone > 0.0 {
                            s.tire += (1.3 + 0.45 * s.phase) * STEP;
                        } else if holds > if slips > 0.0 { 4 } else { 2 } || s.tire >= 0.4 {
                            s.tire += (if old { 0.7 * eager + 0.5 } else { 0.0 } + (far - 95.0).max(0.0) / 30.0) * STEP;
                        }
                        let pull = STIFF * (far - s.len).max(0.0) * (1.0 - s.tire * s.tire);
                        let slow = 5.0 * ((v[s.root].0 - flow.0) * to.0 + (v[s.root].1 - flow.1) * to.1);
                        // Most of it at its root, the rest through the whole body.
                        for (i, f) in f.iter_mut().enumerate() {
                            let share = 0.62 / DROPS as f32 + if i == s.root { 0.38 } else { 0.0 };
                            f.0 += to.0 * (pull - slow) * share;
                            f.1 += to.1 * (pull - slow) * share;
                        }
                        if s.tire >= 1.0 {
                            (s.state, s.age) = (State::Torn, 0.0);
                        }
                    }
                    State::Back => {
                        let tip = &mut s.p[POINTS - 1];
                        let k = (4.5 * STEP * smooth(s.age / 0.3)).min(1.0);
                        (tip.0, tip.1) = (tip.0 + (at.0 - tip.0) * k + flow.0 * STEP, tip.1 + (at.1 - tip.1) * k);
                        s.len = far * 1.02;
                    }
                    State::Torn => s.len *= 1.0 - 3.2 * STEP * smooth(s.age / 0.12).max(0.3),
                }
                s.hang(at, t);
            }
            strands.retain(|s| match s.state {
                State::Back => apart(p[s.root], s.p[POINTS - 1]).1 > 7.0,
                State::Torn => s.age < 1.3,
                _ => true,
            });

            // The body.
            stood |= holds >= 3;
            let home = if gone > 0.0 { 1.0 - soft } else { (1.0 - soft) * 0.9 + if t < 3.0 && holds < 3 && !stood { 0.1 } else { 0.0 } };
            if gone > 0.0 && gone < STEP * 1.5 {
                order.sort_by(|a, b| p[*a].0.total_cmp(&p[*b].0));
            }
            for (place, i) in order.into_iter().enumerate() {
                let f = &mut f[i];
                f.1 += WEIGHT * (1.0 - home);
                let want = if gone > 0.0 { slot(place, mid, top.1) } else { slot(place, mid + from, top.0) };
                f.0 += home * (190.0 * (want.0 - p[i].0) - 9.0 * v[i].0);
                f.1 += home * (190.0 * (want.1 - p[i].1) - 9.0 * v[i].1);
                // It keeps together, but no two drops can be in the same place.
                let loose = 1.0 - home;
                f.0 += loose * (34.0 * (heart.0 - p[i].0) + 110.0 * churn(t, i as f32 * 2.7));
                f.1 += loose * (95.0 * (heart.1 - p[i].1) + 90.0 * churn(t, i as f32 * 1.3 + 9.0));
                for j in 0..DROPS {
                    if j != i {
                        let (n, d) = apart(p[i], p[j]);
                        let press = (0.6 * (fat[i] + fat[j]) - d).max(0.0) * 150.0 * loose;
                        f.0 -= n.0 * press;
                        f.1 -= n.1 * press;
                    }
                }
                // Thick goo: it drags along what is beside it.
                f.0 += 7.0 * (flow.0 - v[i].0) - 2.6 * v[i].0;
                f.1 += 7.0 * (flow.1 - v[i].1) - 3.6 * v[i].1;
                f.1 += loose * 260.0 * (0.85 * fat[i] - p[i].1).max(0.0);
                // It feels where it belongs once it is close, and at some point it has to get there.
                let lost = go(t, patience, patience + 4.0) * 14.0;
                if gone < 0.0 {
                    f.0 += (mid - heart.0).clamp(-40.0, 40.0) * (6.0 * smooth((60.0 - ahead) / 30.0) + lost) * soft;
                }
            }
            for i in 0..DROPS {
                v[i] = (v[i].0 + f[i].0 * STEP, v[i].1 + f[i].1 * STEP);
                p[i] = (p[i].0 + v[i].0 * STEP, p[i].1 + v[i].1 * STEP);
            }

            // The eye floats in the thick of it and watches whatever is reaching out.
            let k = 1.0 - (-9.0 * STEP).exp();
            eye = (eye.0 + flow.0 * STEP * 0.6 + (heart.0 - eye.0) * k, eye.1 + (heart.1 - eye.1) * k);
            let seek = strands.iter().rev().find(|s| s.state == State::Reach && s.age > 0.12).map(|s| s.p[POINTS - 1]);
            let to = match seek {
                Some(tip) if gone < 0.0 => {
                    let (n, _) = apart(eye, tip);
                    (n.0 * 2.9, n.1 * 1.6)
                }
                _ if gone < 0.0 => (dir * 1.6, 0.0),
                _ => (0.0, 0.0),
            };
            let k = 1.0 - (-7.0 * STEP).exp();
            look = (look.0 + (to.0 - look.0) * k, look.1 + (to.1 - look.1) * k);

            if gone < 0.0 {
                still = if ahead.abs() < 11.0 && flow.0.abs() < 34.0 && t > 1.2 { still + STEP } else { 0.0 };
                if still > 0.25 || t > patience + 9.0 {
                    drop = t;
                }
            }
        }
        let mut blinks = vec![];
        let mut at = rng.range(0.9, 2.0);
        while at < drop {
            blinks.push(at);
            at += rng.range(1.4, 3.6);
        }
        Walk { frames, drop, blinks, mid, pill, top, pace }
    }

    /// How long all of it takes, in seconds.
    pub fn long(&self) -> f64 {
        ((self.drop + FORM) / self.pace) as f64
    }
    /// Whether it is where it drops.
    pub fn arrived(&self, age: f64) -> bool {
        age as f32 * self.pace >= self.drop
    }

    pub fn shape(&self, age: f64, duck: Duck) -> Shape {
        let t = age as f32 * self.pace;
        let at = (t / KEPT).clamp(0.0, (self.frames.len() - 1) as f32);
        let (i, u) = (at as usize, at.fract());
        let (a, b) = (&self.frames[i], &self.frames[(i + 1).min(self.frames.len() - 1)]);
        let gone = t - self.drop;
        let mid = |a: P, b: P| (mix(a.0, b.0, u), mix(a.1, b.1, u));
        let mut o = Shape { size: 1.0, lid: 1.0, near: 1.0, sticky: 0.9, ..Shape::default() };

        // The island it was, or becomes: it dissolves in the goo, and grows out of it.
        let melt = if gone > 0.0 { 1.0 - go(gone, 0.45, 1.05) } else { go(t, 0.12, MELT) };
        let calm = 1.0 - go(gone, FORM - 0.45, FORM - 0.03);
        let drops: [(f32, f32, f32); DROPS] = std::array::from_fn(|i| {
            let (x, y) = mid((a.drops[i].0, a.drops[i].1), (b.drops[i].0, b.drops[i].1));
            (x, y, mix(a.drops[i].2, b.drops[i].2, u))
        });
        let heart = (drops.iter().map(|d| d.0).sum::<f32>() / DROPS as f32, drops.iter().map(|d| d.1).sum::<f32>() / DROPS as f32);
        let heart = if gone > 0.0 { (mix(self.mid, heart.0, calm), mix(self.top.1 + self.pill.1 / 2.0, heart.1, calm)) } else { heart };
        if melt < 0.99 {
            let (w, h) = (mix(self.pill.0, self.pill.0 * 0.3, melt), mix(self.pill.1, 8.0, melt));
            o.pill = Some([heart.0 - w / 2.0, heart.1 - h / 2.0, w, h]);
        }
        let hidden = 14.0 * (1.0 - smooth(melt / 0.45));
        if hidden < 13.9 {
            for d in drops.windows(2) {
                o.rods.push(Rod { a: (d[0].0, d[0].1), b: (d[1].0, d[1].1), ra: d[0].2 - hidden, rb: d[1].2 - hidden, waist: 0.0, on: false });
            }
        }
        for s in &a.strands {
            let e = b.strands.iter().find(|e| e.id == s.id && e.torn == s.torn).unwrap_or(s);
            let u = if std::ptr::eq(e, s) { 0.0 } else { u };
            let on = |j: usize| (mix(s.p[j].0, e.p[j].0, u), mix(s.p[j].1, e.p[j].1, u));
            let r = |j: usize| mix(s.r[j], e.r[j], u);
            let mut goes_on = false;
            for j in 0..POINTS - 1 {
                if s.torn && j == POINTS / 2 - 1 || r(j).min(r(j + 1)) < 1.0 {
                    goes_on = false;
                    continue;
                }
                o.rods.push(Rod { a: on(j), b: on(j + 1), ra: r(j), rb: r(j + 1), waist: 0.0, on: goes_on });
                goes_on = true;
            }
            let film = (mix(s.film.0, e.film.0, u), mix(s.film.1, e.film.1, u), mix(s.film.2, e.film.2, u));
            if film.2 > 0.15 {
                o.film.push(film);
            }
        }

        let own = go(t, 0.1, 0.6) * (1.0 - go(gone, 0.55, 1.15));
        o.words = (1.0 - go(t, 0.02, 0.25)).max(go(gone, 1.05, 1.6));
        let (x, y) = mid(a.eye, b.eye);
        o.eye = (mix(heart.0, x, calm), mix(heart.1, y, calm), mix(0.8, 0.66, own), own);
        o.look = mid(a.look, b.look);
        // Asleep, it walks in its sleep: the eye opens on the way and closes when it drops.
        o.dream = 0.92 * go(t, 0.25, 0.7) * (1.0 - go(gone, -0.1, 0.35));
        o.lid = self.blinks.iter().fold(1.0, |l, &b| l * (1.0 - 0.95 * go(t, b - 0.09, b) * (1.0 - go(t, b + 0.03, b + 0.16))));
        o.duck(duck);
        o.trace();
        o
    }
}

impl Strand {
    /// Lets it hang between its ends, like a rope of goo.
    fn hang(&mut self, at: P, t: f32) {
        let last = POINTS - 1;
        self.p[0] = at;
        self.was[0] = at;
        let keep = (-9.0 * STEP).exp();
        let torn = self.state == State::Torn;
        for j in 1..last {
            let (p, was) = (self.p[j], self.was[j]);
            self.was[j] = p;
            let squirm = 260.0 * churn(t * 1.8 + j as f32 * 0.5, self.phase);
            self.p[j] = (p.0 + (p.0 - was.0) * keep + squirm * STEP * STEP, p.1 + (p.1 - was.1) * keep + 240.0 * STEP * STEP);
        }
        let piece = self.len / last as f32;
        for _ in 0..7 {
            for j in 0..last {
                if torn && j == POINTS / 2 - 1 {
                    continue;
                }
                let (n, d) = apart(self.p[j], self.p[j + 1]);
                let much = d - piece;
                if much > 0.0 {
                    let (a, b) = (j > 0, j + 1 < last);
                    let k = if a && b { 0.5 } else { 1.0 };
                    if a {
                        self.p[j] = (self.p[j].0 + n.0 * much * k, self.p[j].1 + n.1 * much * k);
                    }
                    if b {
                        self.p[j + 1] = (self.p[j + 1].0 - n.0 * much * k, self.p[j + 1].1 - n.1 * much * k);
                    }
                }
            }
        }
        self.p[1..last].iter_mut().for_each(|p| p.1 = p.1.max(0.0));
    }

    fn seen(&self) -> Seen {
        let long = apart(self.p[0], self.p[POINTS - 1]).1;
        // The longer it is, the thinner it has to be.
        let r = (430.0 * self.much / long.max(16.0)).sqrt().min(5.6);
        let left = match self.state {
            State::Torn => 1.0 - smooth(self.age / 1.2),
            _ => smooth(long / 12.0).max(0.2),
        };
        let r = std::array::from_fn(|j| {
            let v = j as f32 / (POINTS - 1) as f32;
            let ends = (2.0 * v - 1.0).abs();
            match self.state {
                State::Reach | State::Back => mix(r * 1.75, r * 0.42, v.powf(0.55)).max(1.3) * left.max(0.4),
                // It gives way where it is thinnest.
                _ => {
                    let neck = 1.0 - (0.3 + 0.62 * self.tire.min(1.0)) * (1.0 - ends.powf(1.5));
                    let root = 1.0 + 0.5 * (1.0 - v).powi(4) + 0.35 * v.powi(6);
                    (r * neck * root).max(1.35) * left
                }
            }
        });
        let spread = self.grip * left;
        Seen {
            id: self.id,
            p: self.p,
            r,
            torn: self.state == State::Torn,
            film: (self.p[POINTS - 1].0, (9.0 + 9.0 * self.much) * (0.5 + 0.5 * self.grip), (2.6 + 2.6 * self.much) * spread),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;

    fn walk(from: f32, wide: f32, seed: u64) -> Walk {
        Walk::new((3840.0, 1000.0), (wide, 30.0), (10.0, 14.0), from, 1.0, seed)
    }

    #[test]
    fn it_comes_home_whatever_happens() {
        for seed in 0..40 {
            for (from, wide) in [(-900.0f32, 91.0), (-420.0, 46.0), (30.0, 91.0), (250.0, 46.0), (560.0, 130.0), (1500.0, 91.0)] {
                let w = walk(from, wide, seed);
                let why = format!("from {from}, seed {seed}");
                assert!((1.0..from.abs() / 22.0 + 12.0).contains(&w.drop), "{why}: it takes {:.1}s", w.drop);
                let mut far = f32::MAX;
                for (i, f) in w.frames.iter().enumerate() {
                    let t = i as f32 * KEPT;
                    assert!(f.drops.iter().all(|d| d.0.is_finite() && (-5.0..90.0).contains(&d.1)), "{why}: it falls off at {t:.1}s: {:?}", f.drops);
                    let off = (f.eye.0 - 1920.0).abs();
                    // It may sway, but not lose its way.
                    assert!(off < far + 45.0, "{why}: it goes back at {t:.1}s");
                    far = far.min(off);
                    if let Some(next) = w.frames.get(i + 1) {
                        for (a, b) in f.drops.iter().zip(&next.drops) {
                            assert!((a.0 - b.0).hypot(a.1 - b.1) < 6.0, "{why}: it jumps at {t:.1}s");
                        }
                        // What sticks does not slide.
                        for a in f.strands.iter().filter(|s| s.film.2 > 0.1) {
                            assert!(next.strands.iter().all(|b| b.id != a.id || (a.film.0 - b.film.0).abs() < 0.01), "{why}: a strand slides at {t:.1}s");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn it_starts_and_ends_as_the_island() {
        for (from, wide, seed) in [(-420.0f32, 91.0f32, 1), (250.0, 46.0, 2), (40.0, 130.0, 3)] {
            let w = walk(from, wide, seed);
            for (at, x, top) in [(0.0, 1920.0 + from, 10.0), (w.long(), 1920.0, 14.0)] {
                let s = w.shape(at, Duck::default());
                let b = s
                    .loops
                    .iter()
                    .flatten()
                    .filter(|p| p.1 > 4.0)
                    .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                let want = [x - wide / 2.0, top, x + wide / 2.0, top + 30.0];
                assert!(b.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.8), "{b:?} is not {want:?}");
                assert!(s.words > 0.99 && s.eye.3 < 0.01 && (s.eye.0 - x).abs() < 0.1);
            }
            assert!(!w.arrived(1.0) && w.arrived(w.long() - 1.0));
            // The eye never leaves the goo, and nothing changes from one picture to the next too much.
            for i in 0..(w.long() * 15.0) as usize {
                let s = w.shape(i as f64 / 15.0, Duck::default());
                let strands: Vec<(&[Rod], [f32; 4])> = s.rods.chunk_by(|_, b| b.on).map(|r| (r, [f32::MIN, f32::MIN, f32::MAX, f32::MAX])).collect();
                let deep = s.far((s.eye.0, s.eye.1), s.hang(s.eye.0), &strands);
                assert!(deep < -5.0, "seed {seed}: the eye is {deep} outside at {:.1}s", i as f64 / 15.0);
            }
        }
    }

    #[test]
    #[ignore = "prints numbers to look at"]
    fn numbers() {
        for from in [-900.0f32, -500.0, -250.0, -60.0, 300.0] {
            for seed in 0..4 {
                let now = std::time::Instant::now();
                let w = walk(from, if seed % 2 == 0 { 91.0 } else { 46.0 }, seed);
                let cost = now.elapsed();
                let xs: Vec<f32> = w.frames.iter().map(|f| f.eye.0).collect();
                let speed: Vec<f32> = xs.windows(20).map(|x| (x[19] - x[0]).abs() / (19.0 * KEPT)).collect();
                let ys = w.frames.iter().skip(60).map(|f| f.eye.1);
                let holds = w.frames.iter().map(|f| f.strands.iter().filter(|s| !s.torn && s.film.2 > 0.5).count()).sum::<usize>() as f32 / w.frames.len() as f32;
                println!(
                    "{from:6} #{seed}: drop {:5.2}s, average {:4.0}/s, fastest {:4.0}/s, y {:.0} to {:.0}, {holds:.1} holds, {cost:?}",
                    w.drop,
                    from.abs() / w.drop,
                    speed.iter().fold(0.0f32, |a, b| a.max(*b)),
                    ys.clone().fold(f32::MAX, f32::min),
                    ys.fold(0.0, f32::max)
                );
            }
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn walk_pictures() {
        let mut p = crate::paint::Paint::new(1920, 1440, 3.0);
        for i in 0..32 {
            let w = if i < 20 { walk(-300.0, 91.0, 3) } else { walk(300.0, 46.0, 5) };
            let t = match i {
                0..6 => 0.1 + i as f64 * 0.17,
                6..14 => 1.3 + (i - 6) as f64 * 0.16,
                14..20 => w.long() - 1.9 + (i - 14) as f64 * 0.25,
                _ => 0.4 + (i - 20) as f64 * (w.long() - 0.6) / 12.0,
            };
            let s = w.shape(t, Duck::default());
            let at = s.eye.0 - 80.0;
            p.inside([(i % 4) as f32 * 160.0, (i / 4) as f32 * 60.0, 159.0, 59.0], |p| {
                crate::goo::tests::wall(p, 160.0, 60.0);
                p.push_look(-at, 0.0, 1.0, 0.0, 1.0);
                crate::goo::tests::show(p, &s);
                p.pop();
            });
        }
        p.save("goo-walk");
    }
}
