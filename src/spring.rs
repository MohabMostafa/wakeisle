//! Interruptible springs: retarget them at any time and they keep their velocity.

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
    k: f32,
    c: f32,
}

impl Spring {
    pub const fn new(x: f32, k: f32, c: f32) -> Self {
        Spring { x, v: 0.0, to: x, k, c }
    }
    pub fn snap(&mut self, x: f32) {
        self.x = x;
        self.to = x;
        self.v = 0.0;
    }
    pub fn moving(&self) -> bool {
        self.x != self.to || self.v != 0.0
    }
    /// Advances by dt seconds. Returns true while still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving() {
            return false;
        }
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.v += (self.k * (self.to - self.x) - self.c * self.v) * h;
            self.x += self.v * h;
        }
        if (self.to - self.x).abs() < 0.004 && self.v.abs() < 0.02 || !self.x.is_finite() {
            self.x = self.to;
            self.v = 0.0;
        }
        self.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settles_exactly_on_target() {
        let mut s = Spring::new(58.0, 270.0, 23.0);
        s.to = 384.0;
        let mut steps = 0;
        while s.step(1.0 / 60.0) {
            steps += 1;
            assert!(steps < 300, "spring never settled");
        }
        assert_eq!(s.x, 384.0);
    }
    #[test]
    fn overshoots_a_little_but_not_a_lot() {
        let mut s = Spring::new(0.0, 270.0, 23.0);
        s.to = 100.0;
        let mut top: f32 = 0.0;
        while s.step(1.0 / 120.0) {
            top = top.max(s.x);
        }
        assert!(top > 100.5 && top < 115.0, "peak was {top}");
    }
}
