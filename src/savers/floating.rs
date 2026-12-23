//! Clock, message and date that glide together, fade out and return elsewhere.
//! This is all of Drift, and the text layer of every other screensaver except Matrix.

use super::{smooth, Battery, Place, Tick};
use crate::canvas::{Align, Canvas, Color, Face, Font};
use crate::config::TextOpts;
use crate::rng::{far_from, Rng};

/// Seconds on screen, then seconds gone.
pub const SHOW: f64 = 14.0;
pub const DARK: f64 = 1.2;

pub struct Look {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub alpha: f32,
}

struct Path {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    t: f64,
}

#[derive(Clone)]
struct Digit {
    now: char,
    old: char,
    t: f64,
}

struct Row {
    text: String,
    font: Font,
    y: f32,
    a: f32,
    battery: Option<Battery>,
}

/// Width of the battery picture and of the charging mark, as a share of the letter size.
const CELL: f32 = 1.45;
const BOLT: f32 = 0.6;

/// A small battery, filled as far as the real one, with its left end at x.
fn draw_battery(c: &mut dyn Canvas, b: Battery, x: f32, base: f32, z: f32, color: Color, a: f32) {
    let (w, h) = (z * 1.02, z * 0.56);
    let (y, line) = (base - z * 0.64, (z * 0.07).max(0.6));
    c.round_line(x, y, w, h, h * 0.28, line, color, a);
    c.round(x + w + line, y + h * 0.3, z * 0.07, h * 0.4, z * 0.03, color, a);
    let gap = line * 1.6;
    c.round(x + gap, y + gap, (w - gap * 2.0) * (b.percent as f32 / 100.0).clamp(0.06, 1.0), h - gap * 2.0, h * 0.14, color, a);
}

pub struct Floating {
    place: Place,
    rng: Rng,
    path: Option<Path>,
    digits: Vec<Digit>,
}

pub fn wrap(c: &mut dyn Canvas, text: &str, font: Font, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        let joined = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if !cur.is_empty() && c.measure(&joined, font) > max {
            out.push(std::mem::replace(&mut cur, w.to_string()));
        } else {
            cur = joined;
        }
        // A single word wider than the line has to be split.
        while c.measure(&cur, font) > max && cur.chars().count() > 1 {
            let ch: Vec<char> = cur.chars().collect();
            let mut n = ch.len() - 1;
            while n > 1 && c.measure(&ch[..n].iter().collect::<String>(), font) > max {
                n -= 1;
            }
            out.push(ch[..n].iter().collect());
            cur = ch[n..].iter().collect();
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Floating {
    pub fn new(place: Place, seed: u64) -> Self {
        Floating { place, rng: Rng::new(seed), path: None, digits: vec![] }
    }

    /// Where the text is in its free space (0 to 1), and how visible it is.
    pub fn at(&self, t: f64) -> (f32, f32) {
        self.path.as_ref().map_or((0.5, 0.0), |p| (p.x, Self::fade((t - p.t) as f32)))
    }
    fn fade(age: f32) -> f32 {
        smooth((age / 1.8).min((SHOW as f32 - age) / 1.8))
    }

    fn hop(&mut self, t: f64) {
        let (x, y) = match &self.path {
            None => (0.5, 0.48),
            Some(p) => far_from(&mut self.rng, (p.x, p.y)),
        };
        let dx = self.rng.range(0.75, 1.0) * if x < 0.5 { 1.0 } else { -1.0 };
        let dy = self.rng.range(0.6, 0.85) * if y < 0.5 { 1.0 } else { -1.0 };
        self.path = Some(Path { x, y, dx, dy, t });
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick, o: &TextOpts, look: &Look) {
        if self.path.as_ref().is_none_or(|p| k.t - p.t > SHOW + DARK) {
            self.hop(k.t);
        }
        let Some(p) = &self.path else { return };
        let age = (k.t - p.t) as f32;
        let fade = Self::fade(age);
        let thumb = self.place == Place::Thumb;
        let clock = if thumb || o.clock { k.now.clock(o) } else { String::new() };
        let message = if thumb { "" } else { o.message.trim() };
        let date = if !thumb && o.date { k.now.date.as_str() } else { "" };
        let power = if thumb { None } else { k.now.power(o) };
        if fade <= 0.0 || clock.is_empty() && message.is_empty() && date.is_empty() && power.is_none() {
            return;
        }
        let face = c.family(&o.font).unwrap_or(Face::Display);
        let half = if !clock.is_empty() && !thumb && !o.h24 { k.now.half() } else { "" };
        let (w, h) = c.size();
        let full = self.place == Place::Full;
        let least: f32 = if full { 0.0 } else { 9.0 };
        let mut z = (w * 0.19).min(h * if full { 0.3 } else { 0.42 }) * look.size;

        // Lay the rows out, shrinking until the block fits.
        let (mut rows, mut bw, mut bh, mut dw, mut clock_w) = (Vec::new(), 0f32, 0f32, 0f32, 0f32);
        for _ in 0..3 {
            rows.clear();
            (bw, bh) = (0.0, 0.0);
            if !clock.is_empty() {
                let f = Font::new(face, z, look.weight);
                dw = (0..10).map(|d| c.measure(["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"][d], f)).fold(0.0, f32::max);
                clock_w = clock.chars().map(|ch| if ch == ':' { dw * 0.5 } else { dw }).sum::<f32>();
                if !half.is_empty() {
                    clock_w += z * 0.4;
                }
                bw = clock_w;
                bh = z * 0.72;
            }
            if !message.is_empty() {
                let weight = if look.weight == 700 { 600 } else { 400 };
                let mut mz = least.max(z * if clock.is_empty() { 0.46 } else { 0.25 });
                let mut lines = vec![];
                for _ in 0..14 {
                    lines = wrap(c, message, Font::new(face, mz, weight), w * 0.8);
                    if lines.len() < 4 || mz <= least {
                        break;
                    }
                    mz = least.max(mz * 0.9);
                }
                let f = Font::new(face, mz, weight);
                for (n, l) in lines.into_iter().enumerate() {
                    bh += mz
                        * if n > 0 {
                            1.3
                        } else if bh > 0.0 {
                            1.75
                        } else {
                            0.8
                        };
                    bw = bw.max(c.measure(&l, f));
                    rows.push(Row { text: l, font: f, y: bh, a: 0.92, battery: None });
                }
            }
            if !date.is_empty() {
                let only = clock.is_empty() && message.is_empty();
                let f = Font::new(face, least.max(z * if only { 0.4 } else { 0.17 }), 400);
                bh += f.size * if bh > 0.0 { 2.0 } else { 0.8 };
                bw = bw.max(c.measure(date, f));
                rows.push(Row { text: date.into(), font: f, y: bh, a: 0.62, battery: None });
            }
            if let Some(b) = power {
                let f = Font::new(face, least.max(z * if bh > 0.0 { 0.15 } else { 0.4 }), 400);
                bh += f.size * if bh > 0.0 { 1.9 } else { 0.8 };
                let text = format!("{}%", b.percent);
                bw = bw.max(c.measure(&text, f) + f.size * (CELL + if b.charging { BOLT } else { 0.0 }));
                rows.push(Row { text, font: f, y: bh, a: 0.62, battery: power });
            }
            if !rows.is_empty() {
                bh += z * 0.06;
            }
            let fit = (h * 0.8 / bh).min(w * 0.92 / bw);
            if fit >= 1.0 {
                break;
            }
            z *= fit * 0.98;
        }

        let pad = z * 0.25;
        let speed = h * 0.02;
        let along = |p: f32, d: f32, room: f32, len: f32| {
            let hi = (room - len - pad * 0.5).max(pad * 0.5);
            (pad + (room - len - pad * 2.0).max(0.0) * p + d * speed * age).clamp(pad * 0.5, hi)
        };
        let x = along(p.x, p.dx, w, bw) + bw / 2.0;
        let y = along(p.y, p.dy, h, bh);
        let a = fade * look.alpha;

        for r in &rows {
            let (z, base, a) = (r.font.size, y + r.y, a * r.a);
            let Some(b) = r.battery else {
                c.text(&r.text, r.font, x, base, Align::Center, look.color, a);
                continue;
            };
            let tw = c.measure(&r.text, r.font);
            let bolt = if b.charging { z * BOLT } else { 0.0 };
            let left = x - (tw + z * CELL + bolt) / 2.0;
            draw_battery(c, b, left, base, z, look.color, a);
            c.text(&r.text, r.font, left + z * CELL, base, Align::Left, look.color, a);
            if b.charging {
                let at = |px: f32, py: f32| (left + z * CELL + tw + z * (0.2 + px * 0.4), base - z * 0.76 + py * z * 0.8);
                c.fill(&[at(0.62, 0.0), at(0.0, 0.58), at(0.45, 0.58), at(0.3, 1.0), at(1.0, 0.38), at(0.53, 0.38)], look.color, a);
            }
        }
        if clock.is_empty() {
            return;
        }
        let f = Font::new(face, z, look.weight);
        let base = y + z * 0.72;
        let mut left = x - clock_w / 2.0;
        self.digits.truncate(clock.chars().count());
        let mut b = [0u8; 4];
        for (i, ch) in clock.chars().enumerate() {
            if self.digits.len() <= i {
                self.digits.push(Digit { now: ch, old: ch, t: -9.0 });
            }
            let d = &mut self.digits[i];
            if d.now != ch {
                *d = Digit { now: ch, old: d.now, t: k.t };
            }
            let colon = ch == ':';
            let cell = if colon { dw * 0.5 } else { dw };
            let q = if k.calm { 1.0 } else { (((k.t - d.t) / 0.7) as f32).clamp(0.0, 1.0) };
            let q = 1.0 - (1.0 - q).powi(3);
            let mid = left + cell / 2.0;
            if q < 1.0 {
                c.text(d.old.encode_utf8(&mut b), f, mid, base - z * 0.22 * q, Align::Center, look.color, a * (1.0 - q));
            }
            let lift = if colon { z * 0.06 } else { 0.0 };
            c.text(ch.encode_utf8(&mut b), f, mid, base + z * 0.22 * (1.0 - q) - lift, Align::Center, look.color, a * q * if colon { 0.6 } else { 1.0 });
            left += cell;
        }
        if !half.is_empty() {
            c.text(half, Font::new(face, z * 0.17, 400), left + z * 0.1, base, Align::Left, look.color, a * 0.62);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{fake::Fake, WHITE};
    use crate::config::Config;
    use crate::savers::Now;

    fn run(cfg: &Config, secs: f64, mut each: impl FnMut(f64, &Fake)) {
        let now = Now { h: 14, m: 7, s: 0, date: "Monday 21 December".into(), battery: Some(Battery { percent: 82, charging: true }) };
        let mut f = Floating::new(Place::Full, 7);
        let look = Look { size: 1.0, weight: 200, color: WHITE, alpha: 1.0 };
        let mut t = 0.0;
        while t < secs {
            let mut c = Fake::new(1920.0, 1080.0);
            f.frame(&mut c, &Tick { cfg, now: &now, t, dt: 0.033, calm: false }, &cfg.text[0], &look);
            each(t, &c);
            t += 0.033;
        }
    }

    #[test]
    fn text_never_rests_and_always_leaves() {
        let cfg = Config::default();
        let (mut last, mut seen, mut blank) = (None, 0.0, 0);
        run(&cfg, 60.0, |_, c| match c.texts.iter().find(|t| t.0 == "Back in five minutes") {
            Some(t) => {
                if let Some(p) = last {
                    assert_ne!(p, (t.1, t.2), "text stood still");
                }
                last = Some((t.1, t.2));
                seen += 0.033;
                assert!(seen < SHOW as f32 + 0.1, "text stayed for {seen}s");
            }
            None => {
                blank += 1;
                seen = 0.0;
                last = None;
            }
        });
        assert!(blank > 60);
    }

    #[test]
    fn battery_can_be_hidden() {
        let mut cfg = Config::default();
        for show in [true, false] {
            cfg.text[0].battery = show;
            run(&cfg, 4.0, |t, c| {
                if t > 1.0 {
                    assert_eq!(c.texts.iter().any(|x| x.0 == "82%"), show);
                }
            });
        }
    }

    #[test]
    fn long_messages_keep_every_word() {
        let mut cfg = Config::default();
        for m in ["WWWWWWWW MMMMMMMM longest wide message with final word END", "Pneumonoultramicroscopicsilicovolcanoconiosis and floccinauci"] {
            cfg.text[0].message = m.into();
            run(&cfg, 3.0, |t, c| {
                if t > 1.0 {
                    let all: String = c.texts.iter().filter(|x| x.0 != "Monday 21 December" && x.0 != "82%").map(|x| x.0.replace(' ', "")).collect();
                    assert!(all.starts_with(&m.replace(' ', "")), "lost text: {all}");
                }
            });
        }
    }
}
