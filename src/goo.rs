//! The lap of the resting island: it sinks into the top edge of the screen, slides around all four
//! edges as one smooth black drop, falls where it began and is an island again.
//!
//! Black pixels are switched off on an OLED screen, so the drop rests every pixel it covers. The
//! only light it carries, its thin outline and its eye, moves along with it.

use crate::canvas::{Canvas, Color, BLACK};

/// How long each part takes, in seconds.
const SINK: f64 = 0.7;
const RUN: f64 = 4.8;
const FALL: f64 = 0.45;
const SETTLE: f64 = 0.45;
pub const LAP: f64 = SINK + RUN + FALL + SETTLE;
/// How far the back is behind the front, as a share of the run. It makes the drop longer at speed.
const LAG: f32 = 0.022;
/// Length and thickness of the drop when it is slow.
const LONG: f32 = 124.0;
const THICK: f32 = 17.0;

type P = (f32, f32);

/// One lap: the space it runs around, and the island it comes from and turns back into.
#[derive(Clone, Copy, Debug)]
pub struct Goo {
    pub room: P,
    /// Size of the resting island, and its distance from the top before and after.
    pub pill: P,
    pub top: (f32, f32),
    /// 1 on the screen, less in the small preview.
    pub size: f32,
    /// Runs the other way around.
    pub back: bool,
}

/// What it looks like at one moment.
#[derive(Default, Debug)]
pub struct Shape {
    /// Centre and radius.
    pub blobs: Vec<(f32, f32, f32)>,
    /// The part that is still, or again, an island: x, y, width, height.
    pub pill: Option<[f32; 4]>,
    /// How visible the text of the island is.
    pub words: f32,
    /// Where the eye sits, how large it is, and how much it belongs to the drop instead of the island.
    pub eye: (f32, f32, f32, f32),
    /// The way it is heading.
    pub look: P,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// How much of the lap is done at a moment of the run. It starts and stops gently.
fn way(q: f32) -> f32 {
    let q = q.clamp(0.0, 1.0);
    mix(q, smooth(q), 0.75)
}

impl Goo {
    fn around(&self) -> f32 {
        2.0 * (self.room.0 + self.room.1)
    }

    /// The point on the edge at a distance from the middle of the top, and the way into the screen.
    fn edge(&self, s: f32) -> (P, P) {
        let (w, h) = self.room;
        let s = (s + w / 2.0).rem_euclid(self.around());
        let (p, n) = if s < w {
            ((s, 0.0), (0.0, 1.0))
        } else if s < w + h {
            ((w, s - w), (-1.0, 0.0))
        } else if s < 2.0 * w + h {
            ((2.0 * w + h - s, h), (0.0, -1.0))
        } else {
            ((0.0, 2.0 * (w + h) - s), (1.0, 0.0))
        };
        if self.back {
            ((w - p.0, p.1), (-n.0, n.1))
        } else {
            (p, n)
        }
    }
    /// A point a little way into the screen, which takes the corners in a curve.
    fn inside(&self, s: f32, deep: f32) -> P {
        let mut o = (0.0, 0.0);
        for i in -3..=3 {
            let ((x, y), n) = self.edge(s + i as f32 * 6.0 * self.size);
            // The eye is wider than high, so it needs more room at the sides.
            o = (o.0 + (x + n.0 * deep * 1.12) / 7.0, o.1 + (y + n.1 * deep) / 7.0);
        }
        o
    }

    /// Where the front and the back are.
    fn ends(&self, age: f64) -> (f32, f32) {
        let q = ((age - SINK) / RUN) as f32;
        let half = LONG * self.size / 2.0;
        (self.around() * way(q) + half, self.around() * way(q - LAG) - half)
    }

    /// The island as it falls out of the edge, a little too low, and comes to rest.
    fn falling(&self, t: f32) -> [f32; 4] {
        let k = self.size;
        let rest = self.top.1 + self.pill.1 / 2.0;
        let (fall, back) = (smooth(t / FALL as f32), smooth((t - FALL as f32) / SETTLE as f32));
        let y = mix(-4.0 * k, rest + 12.0 * k, fall) - 12.0 * k * back;
        let wide = smooth((t - FALL as f32 * 0.5) / (FALL as f32 * 0.5 + SETTLE as f32));
        let (w, h) = (mix(26.0 * k, self.pill.0, wide), mix(26.0 * k, self.pill.1, wide));
        [self.room.0 / 2.0 - w / 2.0, y - h / 2.0, w, h]
    }

    /// Size, place and speed with which the island goes on by itself after the lap:
    /// width, height and top, each with its speed.
    pub fn landing(&self) -> [(f32, f32); 3] {
        let end = (FALL + SETTLE) as f32;
        let (a, b) = (self.falling(end - 0.004), self.falling(end));
        [2, 3, 1].map(|i| (b[i], (b[i] - a[i]) / 0.004))
    }

    pub fn shape(&self, age: f64) -> Shape {
        let mut o = Shape::default();
        let (k, mid) = (self.size, self.room.0 / 2.0);
        let (head, tail) = self.ends(age);
        let deep = |thick: f32| thick * 0.48;
        if age < SINK {
            // The island rises into the edge, which swells to take it in.
            let q = (age / SINK) as f32;
            let up = smooth(q);
            let (w, h) = (mix(self.pill.0, 30.0 * k, up), mix(self.pill.1, 22.0 * k, up));
            let y = mix(self.top.0, -11.0 * k, up);
            o.pill = Some([mid - w / 2.0, y, w, h]);
            self.body(&mut o, head, tail, smooth((q - 0.25) / 0.75));
            o.words = 1.0 - smooth(q / 0.35);
            o.eye = (mid, mix(y + h / 2.0, deep(THICK * k), up), 0.55 * k, up);
            return o;
        }
        if age < SINK + RUN {
            self.body(&mut o, head, tail, 1.0);
            let at = (head + tail) / 2.0;
            let (a, b) = (self.inside(at, deep(self.thick(head, tail))), self.inside(at + 2.0, deep(self.thick(head, tail))));
            let left = (SINK + RUN - age) as f32;
            let turn = smooth((age - SINK) as f32 / 0.5) * smooth(left / 0.5);
            o.look = ((b.0 - a.0) * 1.5 * turn, (b.1 - a.1) * 0.85 * turn);
            o.eye = (a.0, a.1, 0.55 * k, 1.0);
            return o;
        }
        // It lets go of the edge, joined to it for a moment by a neck that gets thinner.
        let t = (age - SINK - RUN) as f32;
        let q = t / FALL as f32;
        let p = self.falling(t);
        self.body(&mut o, head, tail, 1.0 - smooth(q * 0.95));
        let (y, thin) = (p[1] + p[3] / 2.0, 11.0 * k * (1.0 - smooth(q * 1.1)));
        if thin > 0.6 && y > 0.0 {
            let n = (y / 1.5).ceil().clamp(4.0, 40.0) as usize;
            for i in 0..=n {
                let u = i as f32 / n as f32;
                o.blobs.push((mid, y * u, mix(thin, (thin * 1.5).max(p[3] * 0.4 * u), (2.0 * u - 1.0).abs().powi(3))));
            }
        }
        o.pill = Some(p);
        let e = smooth(t / (FALL + SETTLE) as f32 * 1.5 - 0.5);
        o.words = smooth((t - FALL as f32) / SETTLE as f32 * 1.6 - 0.6);
        o.eye = (mid, y.max(deep(THICK * k)), mix(0.55, 0.8, e) * k, 1.0 - e);
        o
    }

    /// The faster it runs, the longer and thinner it gets.
    fn thick(&self, head: f32, tail: f32) -> f32 {
        let long = (head - tail).max(1.0) / (LONG * self.size);
        THICK * self.size * long.max(1.0).powf(-0.2)
    }

    /// One smooth swelling of the edge, highest in the middle and flat at both ends.
    fn body(&self, o: &mut Shape, head: f32, tail: f32, amount: f32) {
        let (long, thick) = (head - tail, self.thick(head, tail) * amount);
        let n = (long / (2.0 * self.size)).ceil().max(8.0) as usize;
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let r = thick * (0.5 - 0.5 * (u * std::f32::consts::TAU).cos()).powf(0.85);
            if r > 0.4 {
                let ((x, y), _) = self.edge(tail + long * u);
                o.blobs.push((x, y, r));
            }
        }
    }
}

impl Shape {
    /// The part of the room it covers, as x, y, width and height in whole units.
    pub fn bounds(&self, room: P) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut grow = |x: f32, y: f32, r: f32| {
            b = [b[0].min(x - r), b[1].min(y - r), b[2].max(x + r), b[3].max(y + r)];
        };
        for (x, y, r) in &self.blobs {
            grow(*x, *y, *r);
        }
        if let Some([x, y, w, h]) = self.pill {
            grow(x, y, 0.0);
            grow(x + w, y + h, 0.0);
        }
        grow(self.eye.0, self.eye.1, 12.0 * self.eye.2);
        let (x0, y0) = ((b[0] - 3.0).floor().clamp(0.0, room.0 - 1.0), (b[1] - 3.0).floor().clamp(0.0, room.1 - 1.0));
        let (x1, y1) = ((b[2] + 3.0).ceil().clamp(x0 + 1.0, room.0), (b[3] + 3.0).ceil().clamp(y0 + 1.0, room.1));
        [x0, y0, x1 - x0, y1 - y0]
    }

    /// First a slightly larger copy in the colour of the outline, then the black on top of it.
    pub fn draw(&self, c: &mut dyn Canvas, accent: Color, strong: f32) {
        for (grow, color) in [(0.9, BLACK.mix(accent, strong)), (0.0, BLACK)] {
            for (x, y, r) in &self.blobs {
                let r = r + grow;
                c.round(x - r, y - r, r * 2.0, r * 2.0, r, color, 1.0);
            }
            if let Some([x, y, w, h]) = self.pill {
                let r = (w.min(h) / 2.0).max(1.0);
                c.round(x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow, r + grow, color, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goo(back: bool) -> Goo {
        Goo { room: (1280.0, 672.0), pill: (91.0, 30.0), top: (10.0, 14.0), size: 1.0, back }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn pictures() {
        // Twenty moments of a lap on one sheet, over something like a wallpaper.
        let mut p = crate::paint::Paint::new(1920, 1310, 0.375);
        let g = goo(false);
        for (i, at) in [0.0, 0.2, 0.4, 0.6, 0.8, 1.1, 1.5, 1.9, 2.3, 2.7, 3.1, 3.5, 3.9, 4.4, 4.9, 5.4, 5.6, 5.8, 6.0, 6.3].into_iter().enumerate() {
            let r = [(i % 4) as f32 * 1280.0, (i / 4) as f32 * 699.0, 1270.0, 672.0];
            p.inside(r, |p| {
                for (n, c) in [0x33507a, 0x4a6288, 0x6d7a94, 0x9a8f96, 0xb98f7c].into_iter().enumerate() {
                    p.rect(0.0, n as f32 * 135.0, 1280.0, 136.0, Color::hex(c), 1.0);
                }
                let s = g.shape(at);
                s.draw(p, Color::hex(0x7be3a0), 0.4);
                p.eye(s.eye.0, s.eye.1, s.eye.2, 0.95, s.look, Color::hex(0x7be3a0));
            });
        }
        p.save("lap");
        // Up close.
        let mut p = crate::paint::Paint::new(1920, 1200, 2.0);
        for (i, (at, x, y)) in [
            (0.3, 480.0, 0.0),
            (0.5, 480.0, 0.0),
            (1.2, 560.0, 0.0),
            (1.82, 960.0, 0.0),
            (2.3, 960.0, 236.0),
            (5.68, 480.0, 0.0),
            (5.78, 480.0, 0.0),
            (5.9, 480.0, 0.0),
            (6.15, 480.0, 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            p.inside([(i % 3) as f32 * 320.0, (i / 3) as f32 * 200.0, 318.0, 198.0], |p| {
                p.rect(0.0, 0.0, 320.0, 200.0, Color::hex(0x5a6f92), 1.0);
                p.push_look(-x, -y, 1.0, 0.0, 1.0);
                let s = g.shape(at);
                s.draw(p, Color::hex(0x7be3a0), 0.4);
                p.eye(s.eye.0, s.eye.1, s.eye.2, 0.95, s.look, Color::hex(0x7be3a0));
                p.pop();
            });
        }
        p.save("lap-close");
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn film() {
        for f in 0..(LAP * 30.0) as usize + 24 {
            let mut p = crate::paint::Paint::new(1280, 672, 1.0);
            for (n, c) in [0x33507a, 0x4a6288, 0x6d7a94, 0x9a8f96, 0xb98f7c].into_iter().enumerate() {
                p.rect(0.0, n as f32 * 135.0, 1280.0, 136.0, Color::hex(c), 1.0);
            }
            let at = ((f as f64 - 12.0) / 30.0).clamp(0.0, LAP);
            let s = goo(false).shape(at);
            s.draw(&mut p, Color::hex(0x7be3a0), 0.4);
            p.eye(s.eye.0, s.eye.1, s.eye.2, 0.95, s.look, Color::hex(0x7be3a0));
            p.save(&format!("film-lap-{f:04}"));
        }
    }

    #[test]
    fn it_visits_every_edge_and_comes_home() {
        for back in [false, true] {
            let g = goo(back);
            let (mut seen, mut last) = ([false; 4], None::<P>);
            for i in 0..(LAP * 60.0) as usize {
                let s = g.shape(i as f64 / 60.0);
                let b = s.bounds(g.room);
                assert!(b[0] >= 0.0 && b[1] >= 0.0 && b[0] + b[2] <= 1280.0 && b[1] + b[3] <= 672.0, "it left the screen: {b:?}");
                assert!(b[2] * b[3] < 420_000.0, "the window would be {}x{}", b[2], b[3]);
                for (e, on) in [b[1] < 1.0, b[0] + b[2] > 1279.0, b[1] + b[3] > 671.0, b[0] < 1.0].into_iter().enumerate() {
                    seen[e] |= on;
                }
                let eye = (s.eye.0, s.eye.1);
                if let Some(l) = last {
                    assert!((eye.0 - l.0).hypot(eye.1 - l.1) < 60.0, "the eye jumped at {:.2}s", i as f64 / 60.0);
                }
                last = Some(eye);
            }
            assert_eq!(seen, [true; 4]);
        }
    }

    #[test]
    fn it_starts_and_ends_as_an_island_in_the_centre() {
        let g = goo(false);
        assert_eq!(g.shape(0.0).pill, Some([640.0 - 45.5, 10.0, 91.0, 30.0]));
        for i in 0..=(LAP * 60.0) as usize {
            if let Some(p) = g.shape(i as f64 / 60.0).pill {
                assert!((p[0] + p[2] / 2.0 - 640.0).abs() < 0.01);
            }
        }
        let [w, h, y] = g.landing();
        assert!((w.0 - 91.0).abs() < 12.0 && (h.0 - 30.0).abs() < 4.0 && (y.0 - 14.0).abs() < 8.0, "{w:?} {h:?} {y:?}");
    }

    #[test]
    fn its_light_never_rests() {
        // Everything that can carry light: the outline of the drop, on a grid of 8 units.
        let g = goo(false);
        let (nx, ny, step) = (160usize, 84usize, 1.0 / 60.0);
        let (mut run, mut worst) = (vec![0f32; nx * ny], 0f32);
        for i in 0..(LAP / step) as usize {
            let s = g.shape(i as f64 * step);
            let mut lit = vec![false; nx * ny];
            for (x, y, r) in &s.blobs {
                for a in 0..12 {
                    let a = a as f32 / 12.0 * std::f32::consts::TAU;
                    let (px, py) = (x + a.cos() * r, y + a.sin() * r);
                    if px >= 0.0 && py >= 0.0 && px < 1280.0 && py < 672.0 {
                        lit[(py / 8.0) as usize * nx + (px / 8.0) as usize] = true;
                    }
                }
            }
            for (l, r) in lit.iter().zip(run.iter_mut()) {
                *r = if *l { *r + step as f32 } else { 0.0 };
                worst = worst.max(*r);
            }
        }
        assert!(worst < 2.5, "the outline stayed for {worst:.1}s");
    }
}
