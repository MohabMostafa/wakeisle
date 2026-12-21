//! Small, fast, dependency-free random numbers. Not for security.

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15 | 1)
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    /// 0.0 up to, but not including, 1.0.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.unit() * (b - a)
    }
}

/// Of a few random points in the unit square, the one farthest from "from".
pub fn far_from(rng: &mut Rng, from: (f32, f32)) -> (f32, f32) {
    let mut best = (0.5, 0.5);
    let mut far = -1.0;
    for _ in 0..5 {
        let p = (rng.unit(), rng.unit());
        let d = (p.0 - from.0).hypot(p.1 - from.1);
        if d > far {
            far = d;
            best = p;
        }
    }
    best
}
