//! Last Light: a journey outwards that never ends. It starts at a street lamp in Cairo. Below, the Nile
//! and its delta shine in the night, the sun rises over Egypt, and the Earth shrinks to a ball. The
//! Moon, the Sun and the planets pass by, then stars, glowing clouds, the Milky Way, other galaxies, and
//! at last the web that all of them form. The whole universe shrinks to a single point of light, which
//! turns out to be a street lamp in Cairo.

use std::sync::{mpsc, Arc, Mutex, Weak};

use super::film::{during, tip, Eye, Film, Haze, Solid};
use super::floating::{Floating, Look};
use super::galaxy::{web_tone, Disc, Mist, Spiral, Web};
use super::globe::{add, dot, hash, mix, rgb, start, step, toward, unit, Ball, Globe, Stage, Turn, V};
use super::scene::{Motes, Pace};
use super::worlds::{Kind, Orb, Sun, World};
use super::{Place, Tick};
use crate::canvas::{Canvas, Color};
use crate::config::SaverKind;
use crate::rng::Rng;

/// The way out: seconds at normal speed, and how far the eye is away. Each step of 1 doubles the
/// distance, and at 0 it is the radius of the Earth. Between the planets, the stars and the galaxies
/// there is much less empty space than in reality.
const PATH: [(f32, f32); 19] = [
    (0.0, -12.6),
    (9.0, -6.6),
    (16.0, -3.3),
    (22.5, -2.0),
    (27.5, 0.1),
    (33.0, 1.9),
    (39.5, 4.3),
    (48.0, 7.1),
    (55.0, 8.4),
    (62.0, 9.6),
    (69.0, 11.2),
    (76.0, 15.0),
    (85.0, 19.4),
    (93.0, 22.9),
    (101.0, 24.7),
    (109.0, 27.0),
    (120.0, 32.4),
    (131.0, 35.8),
    (140.0, 43.6),
];
const END: f32 = PATH[PATH.len() - 1].0;

/// How far out the journey is after some seconds.
fn zoom(s: f32) -> f32 {
    let n = PATH.len();
    let s = s.clamp(0.0, END);
    let i = PATH.iter().rposition(|p| p.0 <= s).unwrap_or(0).min(n - 2);
    let slope = |i: usize| (PATH[i + 1].1 - PATH[i].1) / (PATH[i + 1].0 - PATH[i].0);
    // The speed at a point lies between those before and after it, so it never turns back.
    let speed = |i: usize| {
        if i == 0 || i == n - 1 {
            slope(i.min(n - 2))
        } else {
            let (a, b) = (slope(i - 1), slope(i));
            2.0 * a * b / (a + b)
        }
    };
    let (long, q) = (PATH[i + 1].0 - PATH[i].0, (s - PATH[i].0) / (PATH[i + 1].0 - PATH[i].0));
    let (q2, q3) = (q * q, q * q * q);
    PATH[i].1 * (2.0 * q3 - 3.0 * q2 + 1.0) + speed(i) * long * (q3 - 2.0 * q2 + q) + PATH[i + 1].1 * (3.0 * q2 - 2.0 * q3) + speed(i + 1) * long * (q3 - q2)
}

/// The planets: distance from the Sun, size, and where on its way around the Sun each of them is.
/// A quarter turn (1.57) is in front of the Sun, where the eye comes by.
const PLANETS: [(Kind, f32, f32, f32, u32); 7] = [
    (Kind::Mercury, 62.0, 2.0, 2.5, 0xb8a894),
    (Kind::Venus, 102.0, 3.6, 0.35, 0xf6dfa6),
    (Kind::Mars, 212.0, 6.5, 1.62, 0xe8844a),
    (Kind::Jupiter, 350.0, 23.0, 1.33, 0xe6c8a0),
    (Kind::Saturn, 540.0, 19.0, 1.70, 0xf0d9a0),
    (Kind::Uranus, 730.0, 11.0, 1.36, 0xa8e4e8),
    (Kind::Neptune, 900.0, 11.0, 1.80, 0x4a7cf0),
];
const EARTH: (f32, f32) = (150.0, -2.39);
const SUN: f32 = 24.0;
/// How far out the unit of the Milky Way is, its radius, and that of the universe.
const GALAXY: f32 = 23.0;
const UNIVERSE: f32 = 34.3;

/// How fast the middle of the picture wanders.
const WANDER: f32 = 0.27;

/// Everything that takes a moment to make.
struct Sky {
    globe: Globe,
    worlds: Vec<World>,
    spiral: Spiral,
    mist: Mist,
    web: Web,
}

/// All screens share one of each size.
static SKIES: Mutex<Vec<(Place, Weak<Sky>)>> = Mutex::new(vec![]);

fn share(place: Place) -> Arc<Sky> {
    let mut all = SKIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(g) = all.iter().find(|g| g.0 == place).and_then(|g| g.1.upgrade()) {
        return g;
    }
    let (globe, close, world, spiral, stars, mist, web) = match place {
        Place::Full => (384, 960, 192, 1024, 13_000, 384, 62_000),
        Place::Preview => (144, 320, 96, 256, 3000, 128, 15_000),
        Place::Thumb => (64, 128, 40, 128, 700, 64, 4000),
    };
    let sky = Arc::new(Sky {
        globe: Globe::new(globe, close, 3),
        worlds: Kind::ALL.map(|k| World::new(k, world)).into(),
        spiral: Spiral::new(spiral, stars),
        mist: Mist::new(mist),
        web: Web::new(web),
    });
    all.retain(|g| g.1.strong_count() > 0);
    all.push((place, Arc::downgrade(&sky)));
    sky
}

pub struct LastLight {
    place: Place,
    text: Floating,
    stage: Stage,
    film: Film,
    pace: Pace,
    sky: Option<Arc<Sky>>,
    coming: Option<mpsc::Receiver<Arc<Sky>>>,
    waited: u32,
    story: f32,
    /// Seconds that follow the chosen speed, and seconds that do not.
    flow: f32,
    clock: f32,
    /// How far the Earth has turned since the start.
    spin: f32,
}

/// A star's colour, from cool to hot. Most are white.
fn star_tone(k: f32) -> V {
    let stops = [0xffa66a, 0xffd2a1, 0xfff1e0, 0xe6ecff, 0xc4d4ff, 0x94b2ff];
    let k = k.clamp(0.0, 0.999) * 5.0;
    mix(rgb(stops[k as usize]), rgb(stops[k as usize + 1]), k.fract())
}
/// An even direction from two random numbers.
fn any_way(a: f32, b: f32) -> V {
    let z = a * 2.0 - 1.0;
    let ((s, c), r) = ((b * std::f32::consts::TAU).sin_cos(), (1.0 - z * z).max(0.0).sqrt());
    [c * r, z, s * r]
}
fn times(v: V, k: f32) -> V {
    v.map(|x| x * k)
}
/// The light on a planet. It comes from the side where the Sun is, but always a little from the front:
/// the eye is far outside, and would only see the dark sides otherwise.
fn sunlight(p: V) -> V {
    let l = p[0].hypot(p[1]).max(1e-3);
    unit([-p[0] / l * 0.80, -p[1] / l * 0.80, 0.60])
}

impl LastLight {
    pub fn new(place: Place, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        LastLight {
            place,
            text: Floating::new(place, seed ^ 5),
            stage: Stage::default(),
            film: Film::default(),
            pace: Pace::new(),
            sky: None,
            coming: None,
            waited: 0,
            // Small pictures start where the Earth is in sight.
            story: match place {
                Place::Full => 0.0,
                Place::Preview => 30.0,
                Place::Thumb => 33.0,
            },
            flow: rng.range(0.0, 100.0),
            clock: rng.range(0.0, 100.0),
            spin: 0.0,
        }
    }

    /// All that is needed, once it is ready. A full screen does not wait for it.
    fn sky(&mut self) -> Option<Arc<Sky>> {
        if self.sky.is_none() {
            let place = self.place;
            if place != Place::Full || cfg!(test) {
                self.sky = Some(share(place));
            } else if let Some(c) = &self.coming {
                // After some seconds it does wait.
                self.waited += 1;
                self.sky = if self.waited < 150 { c.try_recv().ok() } else { c.recv().ok() };
            } else {
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || tx.send(share(place)));
                self.coming = Some(rx);
            }
        }
        self.sky.clone()
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let o = k.cfg.scenes[SaverKind::LastLight.scene().unwrap_or(0)];
        let dt = k.dt * (0.4 + o.speed * 1.2);
        let sky = self.sky();
        self.flow += dt;
        self.clock += k.dt;
        if sky.is_some() {
            self.story += dt;
        }
        if self.story >= END {
            self.story %= END;
        }
        let z = zoom(self.story);
        // The Earth starts to turn once all of it can be seen.
        self.spin = if z < -8.0 { 0.0 } else { self.spin + dt * 0.045 * step(-0.5, 1.5, z) };

        let (w, h) = c.size();
        if let Some(sky) = sky {
            if self.pace.due(k.t, if self.place == Place::Thumb { 0.07 } else { 0.0 }) {
                let began = std::time::Instant::now();
                // Close to the ground every pixel takes the most work, but nothing there is thin.
                let rows = match self.place {
                    // Each step of coarseness counts fully only where the work is.
                    Place::Full => {
                        780.0
                            - 320.0 * during(z, [-7.0, -4.5, 0.6, 2.8])
                            - 100.0 * during(z, [17.0, 19.5, 23.5, 25.0])
                            - 40.0 * self.pace.coarse as f32 * (1.0 + during(z, [-7.0, -4.5, 0.6, 2.8]))
                    }
                    _ => 400.0,
                };
                let rows = rows.min(h * c.scale()).max(24.0);
                self.draw(&sky, (((w / h * rows) as usize).max(24), rows as usize), z, o.amount, 0.3 + 0.7 * o.bright);
                self.pace.spent(began);
            }
            if !self.film.out.is_empty() {
                c.picture([0.0, 0.0, w, h], (self.film.w, self.film.h), &self.film.out, false);
            }
        }
        if self.place != Place::Thumb {
            let look = Look { size: if self.place == Place::Full { 0.62 } else { 0.8 }, weight: 300, color: Color::hex(0xfff1e2), alpha: 0.86 };
            self.text.frame(c, k, &k.cfg.text[SaverKind::LastLight as usize], &look);
        }
    }

    fn draw(&mut self, sky: &Sky, (w, h): (usize, usize), z: f32, amount: f32, bright: f32) {
        let u = h as f32;
        // The size of a small star in pixels.
        let dot_size = (u / 720.0).max(0.55);
        let count = |most: f32| Motes::count(self.place, amount, most);
        // The middle of the picture wanders, so that no light stays in one place.
        let a = self.clock * WANDER;
        let sway = if self.place == Place::Thumb { 0.2 } else { 1.0 };
        // The Earth moves across to the other side while it gets small, for the same reason.
        let sway = sway * (1.0 - 0.7 * during(z, [-2.0, -0.5, 3.0, 5.0]));
        let across = if self.place == Place::Thumb { 0.0 } else { -0.13 * step(-1.0, 1.0, z) + 0.30 * step(1.3, 3.2, z) - 0.17 * step(4.0, 7.0, z) };
        let mid = (w as f32 * (0.5 + across + 0.15 * sway * a.sin()), u * (0.5 + 0.13 * sway * (a * 1.37 + 1.0).cos()));
        let far = z.exp2();
        let t = self.flow;
        let film = &mut self.film;
        film.clear(w, h);
        let mut haze: Vec<Haze> = vec![];
        let mut solids: Vec<(f32, Solid)> = vec![];
        let mut earth = false;

        // Around the Sun. Seen almost from the side first, then more from above.
        let up = 0.14 + 0.50 * step(9.3, 11.6, z);
        let plane = Turn::about([0.0, 0.0, 1.0], 0.30).after(tip(up, 0.0));
        let orbit = |r: f32, a: f32| plane.out([r * a.cos(), 0.0, r * a.sin()]);
        let home = orbit(EARTH.0, EARTH.1);
        let focus = times(home, 1.0 - step(7.0, 9.4, z));
        let eye = Eye { mid, u, far };

        // The Earth.
        let r = u / far;
        if z < 9.0 && r > 0.8 {
            let ahead = toward(31.2, 27.6);
            let lean = 0.62 - 0.30 * step(-1.5, 2.2, z);
            let turn = Turn::about([1.0, 0.0, 0.0], 27.6f32.to_radians() - lean).after(Turn::about([0.0, 1.0, 0.0], self.spin - 31.2f32.to_radians()));
            // First the eye looks at the lamp, then at Egypt, then at the whole Earth.
            let whole = step(-1.5, 1.4, z);
            let off = times(add(ahead, start(), -1.0), step(-5.5, -2.2, z));
            let look = add(times(off, 1.0 - whole), start(), -whole);
            // From above, night ends in Egypt while the eye rises.
            let sun = unit(times(home, -1.0));
            let dawn = -0.34 + (sun[2].atan2(sun[0]) + 0.34) * step(-3.0, -1.0, z);
            let light = unit([dawn.cos(), sun[1] * step(-3.0, 0.0, z), dawn.sin()]);
            let m = turn.out(add(start(), look, 1.0));
            let place = eye.see(add(home, focus, -1.0)).map_or(mid, |p| (p.0, p.1));
            let at = (place.0 - m[0] * r, place.1 + m[1] * r);
            let ground = step(-6.6, -4.4, z);
            if z > -6.6 {
                let ball = Ball { at, r, turn, light, drift: t * 0.010 + 0.5, clouds: step(-1.2, 0.8, z), air: 1.0, bright: bright * 0.86 * ground };
                self.stage.draw(w, h, &sky.globe, &ball);
                film.balls.push((at.0, at.1, r));
                earth = true;
            }
            // The lamps, as long as it is night where they are.
            if z < 0.8 {
                let hidden = std::mem::take(&mut film.balls);
                let rows = turn.rows();
                let out = |v: V| [dot(rows[0], v), dot(rows[1], v), dot(rows[2], v)];
                let (base, shift) = (out(start()), out(look));
                let size = dot_size * (0.66 + 2.0 * step(-6.5, -12.0, z));
                let much = bright * (1.0 - step(-0.6, 0.8, z)) * (0.30 + 0.45 * step(-3.0, -5.5, z) + 0.75 * step(-5.5, -9.0, z));
                for (i, l) in sky.globe.lamps.iter().enumerate() {
                    let p = out(l.off);
                    let n = add(base, p, 1.0);
                    let wide = dot(n, light) + (l.pick - 0.5) * 0.10;
                    let on = 1.0 - step(-0.10, 0.02, wide);
                    let shown = if i == 0 { 1.0 } else { step(-12.6, -11.2, z) };
                    let blink = 0.86 + 0.14 * (t * (1.0 + l.pick * 3.0) + l.pick * 90.0).sin();
                    let tone = if l.pick > 0.9 { rgb(0xdfeaff) } else { mix(rgb(0xff9a3c), rgb(0xffd9a0), l.pick) };
                    film.star(place.0 + (p[0] - shift[0]) * r, place.1 - (p[1] - shift[1]) * r, size * (0.75 + 0.5 * l.power), tone, l.power * much * on * shown * blink);
                }
                film.balls = hidden;
            }
        }

        // Stars that are so far away that they do not move. Many lie in the band of the Milky Way.
        let still = step(-0.3, 1.5, z) * (1.0 - step(11.5, 14.5, z));
        if still > 0.0 {
            let turn = Turn::about([0.3, 1.0, 0.2], self.clock * 0.006);
            for i in 0..count(2600.0) as i32 {
                let h = |k: i32| hash(i, k, 3, 21);
                let mut d = any_way(h(0), h(1));
                if h(2) < 0.55 {
                    let axis = unit([0.45, 0.80, 0.35]);
                    d = unit(add(d, axis, -dot(d, axis) * (0.80 + 0.17 * h(3))));
                }
                let d = turn.out(d);
                if d[2] < -0.25 {
                    let k = u * 0.95 / -d[2];
                    let power = 0.20 + 1.1 * h(4).powi(9);
                    let blink = 0.8 + 0.2 * (t * (0.8 + h(5)) + h(6) * 60.0).sin();
                    film.star(w as f32 * 0.5 + d[0] * k, u * 0.5 - d[1] * k, dot_size * (0.6 + 0.7 * power), star_tone(h(7)), power * still * blink * bright);
                }
            }
        }

        // The Moon.
        if (0.6..8.0).contains(&z) {
            let a = t * 0.012;
            let p = add([3.3 * a.cos(), 1.15, 2.5], [0.0, 0.0, 1.0], a.sin());
            if let Some((x, y, k)) = eye.see(add(p, add(home, focus, -1.0), 1.0)) {
                let r = 0.46 * k;
                if r > 0.7 {
                    film.balls.push((x, y, r));
                    let turn = tip(0.2, t * 0.03 + 1.0);
                    solids.push((p[2], Solid::Orb(Orb { world: &sky.worlds[0], at: (x, y), r, turn, light: unit(times(home, -1.0)), bright })));
                }
            }
        }

        // The Sun and the planets.
        if (5.5..16.5).contains(&z) {
            let fade = 1.0 - step(13.5, 16.0, z);
            let lines = during(z, [8.6, 10.4, 12.6, 14.0]) * bright;
            for (n, (kind, away, size, a, tone)) in PLANETS.into_iter().enumerate() {
                let p = orbit(away, a + t * 0.35 / away.sqrt() * 0.02);
                if let Some((x, y, k)) = eye.see(add(p, focus, -1.0)) {
                    let r = size * k;
                    if r > 1.3 && x + r * 2.4 > 0.0 && x - r * 2.4 < w as f32 && y + r * 2.4 > 0.0 && y - r * 2.4 < u {
                        film.balls.push((x, y, r));
                        let lean = [0.05, 0.05, 0.44, 0.10, 0.46, 1.5, 0.5][n];
                        let turn = Turn::about([0.0, 0.0, 1.0], -lean).after(tip(if kind == Kind::Saturn { 0.42 } else { 0.15 }, t * 0.10 + n as f32));
                        solids.push((p[2], Solid::Orb(Orb { world: &sky.worlds[n + 1], at: (x, y), r, turn, light: sunlight(p), bright })));
                    } else if r <= 1.3 {
                        film.star(x, y, dot_size * 0.95, rgb(tone), 0.9 * fade * bright);
                    }
                }
            }
            if let Some((x, y, _)) = eye.see(add(home, focus, -1.0)).filter(|_| r <= 0.8) {
                film.star(x, y, dot_size, rgb(0x7ab8ff), 1.0 * fade * bright);
            }
            if lines > 0.0 {
                for (away, tone) in PLANETS.iter().map(|p| (p.1, p.4)).chain([(EARTH.0, 0x6aa8ff)]) {
                    let mut last: Option<(f32, f32)> = None;
                    for i in 0..=150 {
                        let p = eye.see(add(orbit(away, i as f32 / 150.0 * std::f32::consts::TAU), focus, -1.0)).map(|p| (p.0, p.1));
                        if let (Some(a), Some(b)) = (last, p) {
                            let long = (a.0 - b.0).hypot(a.1 - b.1);
                            let out = a.0.max(b.0) < 0.0 || a.1.max(b.1) < 0.0 || a.0.min(b.0) > w as f32 || a.1.min(b.1) > u;
                            if !out && long < u {
                                let steps = (long / 1.3).ceil().max(1.0);
                                for j in 0..steps as i32 {
                                    let q = j as f32 / steps;
                                    film.star(a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q, 0.5, rgb(tone), 0.24 * lines);
                                }
                            }
                        }
                        last = p;
                    }
                }
            }
            // The belt of rocks between Mars and Jupiter.
            let belt = during(z, [7.4, 8.4, 12.0, 13.5]) * bright;
            for i in 0..if belt > 0.0 { count(2600.0) as i32 } else { 0 } {
                let h = |k: i32| hash(i, k, 5, 22);
                let r = 252.0 + 52.0 * (h(0) + h(1)) * 0.5;
                let a = h(2) * std::f32::consts::TAU + t * 0.004;
                let p = plane.out([r * a.cos(), (h(3) - 0.5) * 14.0, r * a.sin()]);
                if let Some((x, y, k)) = eye.see(add(p, focus, -1.0)) {
                    film.star(x, y, ((0.10 + 0.35 * h(4)) * k).clamp(0.45, 3.0 * dot_size), mix(rgb(0x9a7048), rgb(0xe0b888), h(5)), (0.10 + 0.32 * h(6)) * belt);
                }
            }
            if let Some((x, y, k)) = eye.see(times(focus, -1.0)) {
                let r = SUN * k;
                // It comes from behind the eye, and its light rises slowly.
                let glow = bright * (1.0 - step(12.5, 15.0, z)) * step(0.0, 0.45, u / (k * far));
                if r > 1.2 {
                    film.balls.push((x, y, r));
                    solids.push((0.0, Solid::Sun(Sun { at: (x, y), r, time: t, bright })));
                }
                haze.push(Haze::Glow((x, y), r * 1.75 + 3.0, times([1.0, 0.62, 0.22], 0.85 * glow), 3));
                haze.push(Haze::Glow((x, y), r * 4.2 + 9.0, times([1.0, 0.50, 0.16], 0.36 * glow), 5));
                haze.push(Haze::Glow((x, y), r * 11.0 + 20.0, times([0.9, 0.36, 0.14], 0.14 * glow), 6));
            }
        }
        // From far away the Sun is a star like the others.
        let sun = step(11.5, 13.5, z) * (1.0 - step(19.0, 21.0, z)) * bright;
        if sun > 0.0 {
            film.star(mid.0, mid.1, dot_size * 1.7, rgb(0xffe2b0), 1.5 * sun);
            film.rays(mid.0, mid.1, 13.0 * dot_size, rgb(0xffd9a0), 0.5 * sun);
        }

        // Stars at every distance. They come by, and draw together in the middle.
        let near = during(z, [11.0, 13.5, 20.0, 22.0]) * bright;
        let slow = |k: f32| tip(0.35, k * z + self.clock * 0.008);
        if near > 0.0 {
            let turn = slow(0.09);
            for n in z as i32 - 5..=z as i32 + 1 {
                for i in 0..count(620.0) as i32 {
                    let h = |k: i32| hash(i, n, k, 23);
                    let away = n as f32 + h(0) - z;
                    let p = times(turn.out(any_way(h(1), h(2))), far * away.exp2());
                    if let Some((x, y, _)) = eye.see(p) {
                        let close = (0.7 * far / (far - p[2])).min(3.0);
                        let power = (0.13 + 1.3 * h(3).powi(10)) * (0.5 + 0.7 * close);
                        let a = power * near * step(-4.8, -3.2, away);
                        film.star(x, y, dot_size * (0.55 + 0.55 * power.min(2.0)), star_tone(h(4)), a);
                        if power > 1.0 {
                            film.rays(x, y, 9.0 * power * dot_size, star_tone(h(4)), a * 0.3);
                        }
                    }
                }
            }
        }
        // Clouds where stars are born, and one that a dying star has left.
        for (at, place, size, tints) in [
            (15.6, [0.62, 0.20, 0.55], 0.62, [0xff4f7a, 0x4a6cff, 0xffc89a]),
            (17.2, [-0.58, -0.22, 0.45], 0.66, [0x24b8c8, 0xc04a9c, 0xd8f4ff]),
            (18.6, [0.42, -0.36, 0.40], 0.60, [0xff8a3c, 0x8a3cd0, 0xffe6b0]),
        ] {
            let much = during(z, [at - 2.6, at - 0.6, at + 1.9, at + 3.6]) * bright;
            if much > 0.0 {
                let unit = f32::exp2(at);
                haze.extend(sky.mist.haze(eye, times(place, unit), size * unit, at + self.clock * 0.004, tints.map(rgb), much));
            }
        }

        // The Milky Way, and the galaxies around it.
        let g = GALAXY.exp2();
        let whirl = Turn::about([0.0, 0.0, 1.0], 0.32).after(tip(0.92 - 0.22 * step(23.0, 26.0, z), 0.6 - self.clock * 0.010));
        let from = times(whirl.out([0.50, 0.0, 0.14]), g * (1.0 - step(20.4, 23.9, z)));
        let milky = step(18.4, 21.2, z) * (1.0 - step(30.0, 31.5, z)) * bright;
        if milky > 0.0 {
            let at = times(from, -1.0);
            if u / (far / g) > 3.0 {
                haze.extend(Disc { shape: &sky.spiral, at, size: g, turn: whirl, tint: [milky * 1.15; 3], layers: if z < 26.0 { 3 } else { 1 } }.haze(eye));
            } else {
                film.star(mid.0, mid.1, dot_size * 1.2, rgb(0xffe6c4), milky);
            }
            let fine = during(z, [19.0, 21.5, 24.2, 26.2]) * bright;
            for (p, tone, power) in sky.spiral.stars.iter().take(if fine > 0.0 { count(26_000.0) } else { 0 }) {
                if let Some((x, y, k)) = eye.see(add(at, whirl.out(*p), g)) {
                    let close = (k * far / u).min(4.0);
                    film.star(x, y, dot_size * (0.45 + 0.45 * power * close), *tone, power * fine * (0.40 + 0.50 * close));
                }
            }
        }
        let others = step(22.6, 24.2, z) * (1.0 - step(30.8, 33.0, z)) * bright;
        if others > 0.0 {
            let mut show = |at: V, size: f32, pick: f32, tint: V, much: f32| {
                let Some((x, y, k)) = eye.see(at) else { return };
                let r = size * k;
                if x + r < 0.0 || y + r < 0.0 || x - r > w as f32 || y - r > u {
                    return;
                }
                if r > 3.2 {
                    // Never quite from the side, where nothing of the spiral can be seen.
                    let lean = Turn::about([0.0, 0.0, 1.0], pick * 60.0);
                    let turn = lean.after(tip(0.42 + 1.0 * (pick * 7.0).fract(), pick * 40.0 + self.clock * 0.006));
                    haze.extend(Disc { shape: &sky.spiral, at, size, turn, tint: times(tint, much), layers: if r > 90.0 { 3 } else { 1 } }.haze(eye));
                }
                film.star(x, y, (r * 0.10).clamp(0.6, 2.2) * dot_size, mix(tint, [1.0, 0.9, 0.75], 0.5), much * 0.8);
            };
            // Andromeda, Triangulum and the small ones close to us.
            for (at, size, pick, tint) in [
                ([3.1, 1.25, 2.7], 1.35, 0.33, [1.0, 0.92, 0.95]),
                ([-2.1, -1.5, 1.6], 0.55, 0.71, [0.85, 0.95, 1.15]),
                ([-0.95, 0.80, 0.55], 0.17, 0.52, [0.9, 0.95, 1.1]),
                ([0.75, -0.85, 0.75], 0.11, 0.18, [0.9, 0.95, 1.1]),
                ([-3.9, 2.3, 5.2], 0.70, 0.90, [1.1, 0.88, 0.72]),
            ] {
                show(add(times(from, -1.0), at, g), size * g, pick, tint, others);
            }
            let turn = slow(0.07);
            for n in 26..=z as i32 + 1 {
                for i in 0..count(150.0) as i32 {
                    let h = |k: i32| hash(i, n, k, 24);
                    let away = n as f32 + h(0) - z;
                    let much = others * step(-5.0, -3.6, away) * step(24.6, 26.4, z);
                    if much > 0.0 {
                        let tint = mix([1.15, 0.85, 0.62], [0.72, 0.88, 1.25], h(5));
                        show(times(turn.out(any_way(h(1), h(2))), far * away.exp2()), g * (0.35 + 1.0 * h(3) * h(3)), h(4), tint, much * (0.45 + 0.55 * h(6)));
                    }
                }
            }
        }

        // The web, and the edge of all that can be seen.
        let web = step(28.6, 31.4, z);
        if web > 0.0 {
            let size = UNIVERSE.exp2();
            let turn = tip(0.3, self.clock * 0.012 + z * 0.05);
            let rows = turn.rows();
            // The smaller it gets, the more lights share a pixel.
            let crowd = (UNIVERSE + 1.6 - z).min(0.0).exp2().powf(1.35);
            let much = web * crowd * bright * (1.25 + 2.6 * step(35.2, 32.0, z));
            for (p, dense, pick) in sky.web.points.iter().take(count(110_000.0)) {
                let q = times([dot(rows[0], *p), dot(rows[1], *p), dot(rows[2], *p)], size);
                if let Some((x, y, k)) = eye.see(q) {
                    let close = (k * far / u).min(5.0);
                    let blink = 0.85 + 0.15 * (t * 0.9 + pick * 80.0).sin();
                    film.star(x, y, dot_size * (0.45 + 0.42 * close * pick), web_tone(dense * 0.85 + 0.15 * pick), much * blink * (0.13 + 0.42 * dense) * (0.5 + 0.55 * close));
                }
            }
            let edge = step(35.0, 36.0, z) * (1.0 - step(39.0, 42.0, z)) * bright;
            if edge > 0.0 && far > size * 1.2 {
                let r = size * 1.04 * u / (far * far - size * size).sqrt();
                let globe = &sky.globe;
                let span = [mid.0 - r * 1.3, mid.1 - r * 1.3, mid.0 + r * 1.3, mid.1 + r * 1.3];
                haze.push(Haze::Any(
                    span,
                    Box::new(move |x, y| {
                        let (dx, dy) = ((x - mid.0) / r, (y - mid.1) / r);
                        let l = dx.hypot(dy);
                        if l < 1.0 {
                            // The oldest light there is, spotted warm and cold.
                            let p = turn.back([dx, -dy, (1.0 - l * l).sqrt()]);
                            let spots = globe.dust(p, 0.9) * 0.6 + globe.dust(p, 2.3) * 0.4;
                            let tone = mix([0.30, 0.42, 1.0], [1.0, 0.50, 0.22], step(0.38, 0.62, spots));
                            times(tone, edge * (0.045 + 0.62 * l.powi(9)))
                        } else {
                            times([0.62, 0.50, 1.0], edge * 0.40 * (1.0 - (l - 1.0) / 0.3).max(0.0).powi(4))
                        }
                    }),
                ));
            }
            // In the end all of it is one light, just like the lamp at the start.
            let end = step(38.5, 43.0, z) * bright;
            film.star(mid.0, mid.1, dot_size * 2.62 * 1.25, rgb(0xff9a3c), 1.3 * end);
        }

        solids.sort_by(|a, b| a.0.total_cmp(&b.0));
        let solids: Vec<Solid> = solids.into_iter().map(|s| s.1).collect();
        film.finish(&haze, earth.then_some(&self.stage), &solids, &sky.globe);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        crate::savers::scene::film(SaverKind::LastLight, "film-light", 0.0, END as f64);
    }

    /// Single moments: AT="10 20 30" cargo test moments -- --ignored
    #[test]
    #[ignore = "draws pictures to look at"]
    fn moments() {
        let (cfg, now) = (crate::config::Config::default(), crate::savers::Now::default());
        for s in std::env::var("AT").unwrap_or_default().split_whitespace().filter_map(|s| s.parse::<f32>().ok()) {
            let mut l = LastLight::new(Place::Full, 8);
            (l.story, l.clock, l.spin) = (s, s, (s - 27.0).max(0.0) * 0.045);
            let mut p = crate::paint::Paint::new(1280, 720, 1.0);
            let _keep = l.sky();
            let began = std::time::Instant::now();
            l.frame(&mut p, &Tick { cfg: &cfg, now: &now, t: 0.0, dt: 0.01, calm: false });
            println!("{s}: out at {:.1}, {} ms", zoom(s), began.elapsed().as_millis());
            p.save(&format!("light-{s:05.1}"));
        }
    }

    /// How long the parts of the journey take when the picture stays sharp.
    #[test]
    #[ignore = "measures the speed"]
    fn speed() {
        let (cfg, now) = (crate::config::Config::default(), crate::savers::Now::default());
        let mut l = LastLight::new(Place::Full, 5);
        l.sky();
        let mut spent = [(0f32, 0); 28];
        for f in 0..(END * 5.0) as usize {
            l.pace = Pace::new();
            let mut c = crate::canvas::fake::Fake::new(1920.0, 1080.0);
            let began = std::time::Instant::now();
            l.frame(&mut c, &Tick { cfg: &cfg, now: &now, t: f as f64 * 0.2, dt: 0.2, calm: false });
            let part = &mut spent[(l.story / 5.0) as usize % 28];
            *part = (part.0 + began.elapsed().as_secs_f32() * 1000.0, part.1 + 1);
        }
        for (i, (ms, n)) in spent.iter().enumerate().filter(|s| s.1 .1 > 0) {
            println!("{:3} to {:3} s: {:.1} ms", i * 5, i * 5 + 5, ms / *n as f32);
        }
    }

    #[test]
    fn it_only_ever_goes_outwards() {
        let mut last = zoom(0.0);
        for i in 1..=(END * 10.0) as i32 {
            let z = zoom(i as f32 * 0.1);
            assert!(z > last && z - last < 0.2, "from {last} to {z} at {}s", i as f32 * 0.1);
            last = z;
        }
        assert_eq!((zoom(0.0), zoom(END)), (PATH[0].1, PATH[PATH.len() - 1].1));
    }

    /// The picture at the end of a round and at the start of the next one show the same single light.
    #[test]
    fn the_end_is_the_beginning() {
        let sky = share(Place::Preview);
        let mut light = [0f32; 2];
        for (i, z) in [zoom(END), zoom(0.0)].into_iter().enumerate() {
            let mut l = LastLight::new(Place::Preview, 4);
            l.clock = 3.0;
            l.draw(&sky, (320, 180), z, 0.5, 1.0);
            let lit: Vec<usize> = (0..320 * 180).filter(|p| l.film.out[*p] & 0x00ff_ff00 > 0x0040_4000).collect();
            assert!(!lit.is_empty() && lit.len() < 60, "{} points are lit", lit.len());
            light[i] = lit.iter().map(|p| (l.film.out[*p] >> 16 & 255) as f32).sum();
            let (x, y) = (lit[lit.len() / 2] % 320, lit[lit.len() / 2] / 320);
            let a = l.clock * WANDER;
            let mid = (320.0 * (0.5 + 0.15 * a.sin()), 180.0 * (0.5 + 0.13 * (a * 1.37 + 1.0).cos()));
            assert!((x as f32 - mid.0).abs() < 5.0 && (y as f32 - mid.1).abs() < 5.0, "the light is at {x} x {y}");
        }
        assert!((light[0] / light[1] - 1.0).abs() < 0.6, "{light:?}");
    }
}
