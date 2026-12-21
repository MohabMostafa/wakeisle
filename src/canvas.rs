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
    /// The eye: 24 units wide at zoom 1, "open" from 0 to 1, pupil offset by (px, py).
    fn eye(&mut self, x: f32, y: f32, zoom: f32, open: f32, pupil: (f32, f32), color: Color);

    fn measure(&mut self, s: &str, font: Font) -> f32;
    /// y is the baseline.
    fn text(&mut self, s: &str, font: Font, x: f32, y: f32, align: Align, color: Color, a: f32);
    /// Centres the visible letters, not their line box, on (cx, cy).
    fn label(&mut self, s: &str, font: Font, cx: f32, cy: f32, color: Color, a: f32);

    /// Draws one rain glyph centred on (x, y). style: 0 plain, 1 glowing, 2 leading.
    fn glyph(&mut self, sheet: Sheet, index: usize, style: usize, x: f32, y: f32, a: f32);
    /// Stretches BGRA pixels over the whole drawing area.
    fn image(&mut self, w: usize, h: usize, pixels: &[u32]);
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
    }
    impl Fake {
        pub fn new(w: f32, h: f32) -> Self {
            Fake { w, h, texts: vec![], image: vec![], depth: 0 }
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
        fn rect(&mut self, _: f32, _: f32, _: f32, _: f32, _: Color, _: f32) {}
        fn round(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: Color, _: f32) {}
        fn round_line(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32, _: Color, _: f32) {}
        fn line(&mut self, _: &[(f32, f32)], _: f32, _: Color, _: f32) {}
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
        fn image(&mut self, _: usize, _: usize, p: &[u32]) {
            self.image = p.to_vec();
        }
    }
}
