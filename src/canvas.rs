//! What the island and screensavers need from a drawing surface.
//! Windows implements it with Direct2D. Another platform only has to implement this trait.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub f32, pub f32, pub f32);

impl Color {
    pub const fn hex(v: u32) -> Color {
        Color(((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
    }
    pub fn mix(self, o: Color, t: f32) -> Color {
        Color(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t)
    }
}

pub const WHITE: Color = Color(1.0, 1.0, 1.0);
pub const BLACK: Color = Color(0.0, 0.0, 0.0);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Text,
    Display,
    Mono,
    /// A font the user chose, as returned by "family".
    Named(u16),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font {
    pub face: Face,
    pub size: f32,
    pub weight: u16,
}

impl Font {
    pub const fn new(face: Face, size: f32, weight: u16) -> Font {
        Font { face, size, weight }
    }
    pub const fn ui(size: f32, weight: u16) -> Font {
        Font { face: Face::Text, size, weight }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Which glyph sheet the Matrix rain draws from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet {
    pub color: Color,
    pub set: usize,
    pub cell: f32,
}

pub trait Canvas {
    /// Size of the current drawing area.
    fn size(&self) -> (f32, f32);
    /// Physical pixels per unit.
    fn scale(&self) -> f32;

    /// Clips to a rounded box and makes its corner the origin, until "pop".
    fn push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32);
    /// Moves, shrinks around (ax, 0) and fades everything drawn until "pop".
    fn push_look(&mut self, dx: f32, dy: f32, zoom: f32, ax: f32, alpha: f32);
    fn pop(&mut self);

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, a: f32);
    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color, a: f32);
    fn round_line(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, width: f32, color: Color, a: f32);
    fn line(&mut self, points: &[(f32, f32)], width: f32, color: Color, a: f32);
    /// A filled shape with straight edges.
    fn fill(&mut self, points: &[(f32, f32)], color: Color, a: f32);
    /// The eye: 24 units wide at zoom 1, "open" from 0 to 1, pupil offset by (px, py).
    fn eye(&mut self, x: f32, y: f32, zoom: f32, open: f32, pupil: (f32, f32), color: Color);

    /// Uses this installed font wherever Face::Text is asked for. Empty means the usual one.
    fn text_face(&mut self, name: &str);
    /// Finds an installed font by name.
    fn family(&mut self, name: &str) -> Option<Face>;
    /// Every installed font that can write text, sorted by name.
    fn families(&mut self) -> Vec<String>;
    fn measure(&mut self, s: &str, font: Font) -> f32;
    /// y is the baseline.
    fn text(&mut self, s: &str, font: Font, x: f32, y: f32, align: Align, color: Color, a: f32);
    /// Centres the visible letters, not their line box, on (cx, cy).
    fn label(&mut self, s: &str, font: Font, cx: f32, cy: f32, color: Color, a: f32);

    /// Draws one rain glyph centred on (x, y). style: 0 plain, 1 glowing, 2 leading.
    fn glyph(&mut self, sheet: Sheet, index: usize, style: usize, x: f32, y: f32, a: f32);
    /// Stretches BGRA pixels over the whole drawing area.
    fn image(&mut self, w: usize, h: usize, pixels: &[u32]) {
        let (cw, ch) = self.size();
        self.picture([0.0, 0.0, cw, ch], (w, h), pixels, false);
    }
    /// Stretches BGRA pixels, multiplied by their alpha, over a box. Crisp keeps every pixel a sharp
    /// square, for pixel art.
    fn picture(&mut self, to: [f32; 4], size: (usize, usize), pixels: &[u32], crisp: bool);
}

/// Cap height of the interface font as a share of its size.
pub const CAP: f32 = 0.7;

#[cfg(test)]
pub mod fake {
    //! Records what was drawn, so tests can check behaviour without a screen.
    use super::*;
    pub struct Fake {
        pub w: f32,
        pub h: f32,
        pub texts: Vec<(String, f32, f32, f32)>,
        pub image: Vec<u32>,
        pub depth: i32,
        /// Brightness on a coarse grid, one point every STEP units.
        pub grid: Vec<f32>,
    }
    pub const STEP: f32 = 12.0;
    impl Fake {
        pub fn new(w: f32, h: f32) -> Self {
            let grid = vec![0.0; (w / STEP) as usize * (h / STEP) as usize];
            Fake { w, h, texts: vec![], image: vec![], depth: 0, grid }
        }
        /// Paints every grid point inside the box that passes the test.
        fn mark(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), c: Color, a: f32, hit: impl Fn(f32, f32) -> bool) {
            let (nx, ny) = ((self.w / STEP) as usize, (self.h / STEP) as usize);
            let lo = |v: f32| (v / STEP - 0.5).ceil().max(0.0) as usize;
            let hi = |v: f32, n: usize| ((v / STEP - 0.5).floor().max(-1.0) + 1.0).min(n as f32) as usize;
            for gy in lo(y0)..hi(y1, ny) {
                for gx in lo(x0)..hi(x1, nx) {
                    if hit((gx as f32 + 0.5) * STEP, (gy as f32 + 0.5) * STEP) {
                        let p = &mut self.grid[gy * nx + gx];
                        let a = a.clamp(0.0, 1.0);
                        *p = *p * (1.0 - a) + c.0.max(c.1).max(c.2) * a;
                    }
                }
            }
        }
    }
    impl Canvas for Fake {
        fn size(&self) -> (f32, f32) {
            (self.w, self.h)
        }
        fn scale(&self) -> f32 {
            1.0
        }
        fn push(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32) {
            self.depth += 1;
        }
        fn push_look(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32) {
            self.depth += 1;
        }
        fn pop(&mut self) {
            self.depth -= 1;
            assert!(self.depth >= 0, "pop without push");
        }
        fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color, a: f32) {
            self.mark((x, y, x + w, y + h), c, a, |_, _| true);
        }
        fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, a: f32) {
            self.mark((x, y, x + w, y + h), c, a, |px, py| {
                let (dx, dy) = ((px - x - w / 2.0).abs() - w / 2.0 + r, (py - y - h / 2.0).abs() - h / 2.0 + r);
                dx.max(0.0).hypot(dy.max(0.0)) <= r
            });
        }
        fn round_line(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: Color, _: f32) {}
        fn line(&mut self, p: &[(f32, f32)], width: f32, c: Color, a: f32) {
            for s in p.windows(2) {
                let ((ax, ay), (bx, by), r) = (s[0], s[1], width / 2.0);
                self.mark((ax.min(bx) - r, ay.min(by) - r, ax.max(bx) + r, ay.max(by) + r), c, a, |px, py| {
                    let (dx, dy) = (bx - ax, by - ay);
                    let q = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                    (px - ax - dx * q).hypot(py - ay - dy * q) <= r
                });
            }
        }
        fn fill(&mut self, p: &[(f32, f32)], c: Color, a: f32) {
            let b = p.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, q| (b.0.min(q.0), b.1.min(q.1), b.2.max(q.0), b.3.max(q.1)));
            self.mark(b, c, a, |px, py| {
                let mut odd = false;
                for (i, u) in p.iter().enumerate() {
                    let v = p[(i + 1) % p.len()];
                    if (u.1 > py) != (v.1 > py) && px < (v.0 - u.0) * (py - u.1) / (v.1 - u.1) + u.0 {
                        odd = !odd;
                    }
                }
                odd
            });
        }
        fn text_face(&mut self, _: &str) {}
        fn family(&mut self, name: &str) -> Option<Face> {
            (name == "Georgia").then_some(Face::Named(0))
        }
        fn families(&mut self) -> Vec<String> {
            (0..60).map(|i| if i == 30 { "Georgia".into() } else { format!("Font {i:02}") }).collect()
        }
        fn eye(&mut self, _: f32, _: f32, _: f32, _: f32, _: (f32, f32), _: Color) {}
        fn measure(&mut self, s: &str, font: Font) -> f32 {
            s.chars().count() as f32 * font.size * 0.55
        }
        fn text(&mut self, s: &str, _: Font, x: f32, y: f32, _: Align, _: Color, a: f32) {
            self.texts.push((s.into(), x, y, a));
        }
        fn label(&mut self, s: &str, _: Font, cx: f32, cy: f32, _: Color, a: f32) {
            self.texts.push((s.into(), cx, cy, a));
        }
        fn glyph(&mut self, _: Sheet, _: usize, _: usize, _: f32, _: f32, _: f32) {}
        fn picture(&mut self, [x, y, tw, th]: [f32; 4], (w, h): (usize, usize), p: &[u32], _: bool) {
            assert_eq!(p.len(), w * h);
            self.image = p.to_vec();
            let nx = (self.w / STEP) as usize;
            for (i, g) in self.grid.iter_mut().enumerate() {
                let at = (((i % nx) as f32 + 0.5) * STEP - x, ((i / nx) as f32 + 0.5) * STEP - y);
                if at.0 >= 0.0 && at.1 >= 0.0 && at.0 < tw && at.1 < th {
                    let v = p[(at.1 / th * h as f32) as usize * w + (at.0 / tw * w as f32) as usize];
                    let a = (v >> 24) as f32 / 255.0;
                    *g = *g * (1.0 - a) + (v >> 16 & 255).max(v >> 8 & 255).max(v & 255) as f32 / 255.0;
                }
            }
        }
    }
}
