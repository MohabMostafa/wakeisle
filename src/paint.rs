//! A small software painter for tests, so that screens can be looked at on a PC without Windows:
//! "WAKEISLE_PICTURES=folder cargo test --release pictures -- --ignored" writes them as PPM files.
//! It draws no text.

use crate::canvas::{Align, Canvas, Color, Face, Font, Sheet};

#[derive(Clone)]
struct Level {
    s: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
    clips: Vec<[f32; 5]>,
}

pub struct Paint {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f32; 3]>,
    base: f32,
    cur: Level,
    stack: Vec<Level>,
}

/// Distance from a point to a rounded box. Negative inside.
fn far(px: f32, py: f32, [x, y, w, h, r]: [f32; 5]) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let (qx, qy) = ((px - x - w / 2.0).abs() - w / 2.0 + r, (py - y - h / 2.0).abs() - h / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

impl Paint {
    pub fn new(w: usize, h: usize, scale: f32) -> Self {
        let cur = Level { s: scale, x: 0.0, y: 0.0, w: w as f32 / scale, h: h as f32 / scale, alpha: 1.0, clips: vec![] };
        Paint { w, h, px: vec![[0.0; 3]; w * h], base: scale, cur, stack: vec![] }
    }
    /// Draws into a part of the picture, in units.
    pub fn inside(&mut self, r: [f32; 4], draw: impl FnOnce(&mut Self)) {
        self.push(r[0], r[1], r[2], r[3], 0.0);
        draw(self);
        self.pop();
        assert!(self.stack.is_empty());
    }
    pub fn save(&self, name: &str) {
        let Ok(dir) = std::env::var("WAKEISLE_PICTURES") else { return };
        let mut o = format!("P6 {} {} 255\n", self.w, self.h).into_bytes();
        o.extend(self.px.iter().flat_map(|p| p.map(|v| (v * 255.0 + 0.5) as u8)));
        std::fs::write(format!("{dir}/{name}.ppm"), o).unwrap();
    }
    fn blend(&mut self, x: usize, y: usize, c: [f32; 3], a: f32) {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let a = self.cur.clips.iter().fold(a, |a, r| a * (0.5 - far(fx, fy, *r)).clamp(0.0, 1.0));
        if a > 0.0 {
            let p = &mut self.px[y * self.w + x];
            for i in 0..3 {
                p[i] = p[i] * (1.0 - a) + c[i] * a;
            }
        }
    }
    fn cover(&mut self, b: [f32; 4], c: Color, a: f32, hit: impl Fn(f32, f32) -> f32) {
        let a = (a * self.cur.alpha).clamp(0.0, 1.0);
        let (x0, y0) = ((b[0] - 1.0).max(0.0) as usize, (b[1] - 1.0).max(0.0) as usize);
        let (x1, y1) = (((b[2] + 2.0).max(0.0) as usize).min(self.w), ((b[3] + 2.0).max(0.0) as usize).min(self.h));
        for y in y0..y1 {
            for x in x0..x1 {
                let k = hit(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                if k > 0.0 {
                    self.blend(x, y, [c.0, c.1, c.2], a * k);
                }
            }
        }
    }
    fn at(&self, p: (f32, f32)) -> (f32, f32) {
        (self.cur.x + p.0 * self.cur.s, self.cur.y + p.1 * self.cur.s)
    }
}

impl Canvas for Paint {
    fn size(&self) -> (f32, f32) {
        (self.cur.w, self.cur.h)
    }
    fn scale(&self) -> f32 {
        self.base
    }
    fn push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        self.stack.push(self.cur.clone());
        let ((x, y), s) = (self.at((x, y)), self.cur.s);
        self.cur.clips.push([x, y, w * s, h * s, radius * s]);
        (self.cur.x, self.cur.y, self.cur.w, self.cur.h) = (x, y, w, h);
    }
    fn push_look(&mut self, dx: f32, dy: f32, zoom: f32, ax: f32, alpha: f32) {
        self.stack.push(self.cur.clone());
        let c = &mut self.cur;
        c.x += (dx + ax * (1.0 - zoom)) * c.s;
        c.y += dy * c.s;
        c.s *= zoom;
        c.alpha *= alpha;
    }
    fn pop(&mut self) {
        self.cur = self.stack.pop().unwrap();
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color, a: f32) {
        self.round(x, y, w, h, 0.0, c, a);
    }
    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, a: f32) {
        let ((x, y), s) = (self.at((x, y)), self.cur.s);
        let b = [x, y, w * s, h * s, r * s];
        self.cover([x, y, x + b[2], y + b[3]], c, a, |px, py| 0.5 - far(px, py, b));
    }
    fn round_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Color, a: f32) {
        let ((x, y), s) = (self.at((x, y)), self.cur.s);
        let b = [x, y, w * s, h * s, r * s];
        self.cover([x - 4.0, y - 4.0, x + b[2] + 4.0, y + b[3] + 4.0], c, a, |px, py| width * s / 2.0 + 0.5 - far(px, py, b).abs());
    }
    fn line(&mut self, p: &[(f32, f32)], width: f32, c: Color, a: f32) {
        let q: Vec<_> = p.iter().map(|p| self.at(*p)).collect();
        let r = width * self.cur.s / 2.0;
        let b = q.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0 - r), b[1].min(p.1 - r), b[2].max(p.0 + r), b[3].max(p.1 + r)]);
        self.cover(b, c, a, |px, py| {
            let d = q.windows(2).fold(f32::MAX, |d, s| {
                let (dx, dy) = (s[1].0 - s[0].0, s[1].1 - s[0].1);
                let u = (((px - s[0].0) * dx + (py - s[0].1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                d.min((px - s[0].0 - dx * u).hypot(py - s[0].1 - dy * u))
            });
            r + 0.5 - d
        });
    }
    fn fill(&mut self, p: &[(f32, f32)], c: Color, a: f32) {
        let q: Vec<_> = p.iter().map(|p| self.at(*p)).collect();
        let b = q.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        self.cover(b, c, a, |px, py| {
            let mut n = 0;
            for i in 0..9 {
                let (px, py) = (px - 0.33 + 0.33 * (i % 3) as f32, py - 0.33 + 0.33 * (i / 3) as f32);
                let mut odd = false;
                for (j, u) in q.iter().enumerate() {
                    let v = q[(j + 1) % q.len()];
                    if (u.1 > py) != (v.1 > py) && px < (v.0 - u.0) * (py - u.1) / (v.1 - u.1) + u.0 {
                        odd = !odd;
                    }
                }
                n += odd as i32;
            }
            n as f32 / 9.0
        });
    }
    fn eye(&mut self, x: f32, y: f32, zoom: f32, open: f32, pupil: (f32, f32), color: Color) {
        let lid = |k: f32| (0..=10).map(|i| i as f32 / 5.0 - 1.0).map(|u| (x + u * 10.5 * zoom, y + k * (1.0 - u * u) * zoom)).collect::<Vec<_>>();
        if open > 0.3 {
            let r = 3.5 * zoom * open.min(1.0);
            self.round(x + pupil.0 * zoom - r, y + pupil.1 * zoom - r, r * 2.0, r * 2.0, r, color, 1.0);
        }
        self.line(&lid(-7.0 * open + 3.0 * (1.0 - open)), 2.0 * zoom, color, 1.0);
        self.line(&lid(7.0 * open + 3.0 * (1.0 - open)), 2.0 * zoom, color, 1.0);
    }
    fn text_face(&mut self, _: &str) {}
    fn family(&mut self, _: &str) -> Option<Face> {
        None
    }
    fn families(&mut self) -> Vec<String> {
        vec!["Georgia".into()]
    }
    fn measure(&mut self, s: &str, font: Font) -> f32 {
        s.chars().count() as f32 * font.size * 0.55
    }
    fn text(&mut self, _: &str, _: Font, _: f32, _: f32, _: Align, _: Color, _: f32) {}
    fn label(&mut self, _: &str, _: Font, _: f32, _: f32, _: Color, _: f32) {}
    fn glyph(&mut self, _: Sheet, _: usize, _: usize, _: f32, _: f32, _: f32) {}
    fn picture(&mut self, [x, y, w, h]: [f32; 4], (iw, ih): (usize, usize), p: &[u32], crisp: bool) {
        let ((x, y), s) = (self.at((x, y)), self.cur.s);
        let (w, h) = (w * s, h * s);
        let get = |x: i32, y: i32| {
            let v = p[y.clamp(0, ih as i32 - 1) as usize * iw + x.clamp(0, iw as i32 - 1) as usize];
            [16, 8, 0, 24].map(|s| (v >> s & 255) as f32 / 255.0)
        };
        for py in y.max(0.0) as usize..((y + h).max(0.0) as usize).min(self.h) {
            for px in x.max(0.0) as usize..((x + w).max(0.0) as usize).min(self.w) {
                let (u, v) = ((px as f32 + 0.5 - x) / w * iw as f32, (py as f32 + 0.5 - y) / h * ih as f32);
                let c = if crisp {
                    get(u.floor() as i32, v.floor() as i32)
                } else {
                    let (u, v) = (u - 0.5, v - 0.5);
                    let (i, j, f, g) = (u.floor() as i32, v.floor() as i32, u - u.floor(), v - v.floor());
                    let (a, b, c, d) = (get(i, j), get(i + 1, j), get(i, j + 1), get(i + 1, j + 1));
                    std::array::from_fn(|n| (a[n] * (1.0 - f) + b[n] * f) * (1.0 - g) + (c[n] * (1.0 - f) + d[n] * f) * g)
                };
                if c[3] > 0.0 {
                    self.blend(px, py, [c[0] / c[3], c[1] / c[3], c[2] / c[3]], c[3] * self.cur.alpha);
                }
            }
        }
    }
}
