//! Matrix rain that writes the clock and message, then washes them away again.

use super::{Place, Tick, MATRIX_COLORS};
use crate::canvas::{Align, Canvas, Color, Face, Font, Sheet, WHITE};
use crate::config::SaverKind;
use crate::rng::{far_from, Rng};

/// Seconds the text is on show, being washed away, and gone.
pub const SHOW: f64 = 12.0;
pub const MELT: f64 = 2.4;
pub const GAP: f64 = 4.0;

pub const GLYPHS: [&str; 3] = ["ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜ0123456789", "ABCDEFGHJKLMNPQRSTUVWXYZ0123456789#$%&*+<>=", "01"];

/// 5x7 digits, one byte per row.
const DIGITS: [[u8; 7]; 10] = [
    [14, 17, 17, 17, 17, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 31],
    [14, 17, 1, 6, 1, 17, 14],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 30, 1, 1, 17, 14],
    [6, 8, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 2, 12],
];

struct Drop {
    x: usize,
    y: f32,
    len: f32,
    v: f32,
}

struct Line {
    text: String,
    /// Letter size in cells, and the row its middle sits on.
    z: f32,
    y: f32,
    soft: bool,
}

pub struct Matrix {
    place: Place,
    rng: Rng,
    size: (f32, f32),
    cell: f32,
    nx: usize,
    ny: usize,
    glyph: Vec<u16>,
    lum: Vec<f32>,
    /// How strongly each cell is part of a digit now, and whether it should be.
    held: Vec<f32>,
    want: Vec<bool>,
    /// Dims the rain behind the text.
    hush: Vec<f32>,
    drops: Vec<Drop>,
    wash: Vec<Drop>,
    born: Option<f64>,
    formed: f64,
    out: Option<f64>,
    fresh: bool,
    at: (f32, f32),
    shown: [String; 4],
    lines: Vec<Line>,
    mid: f32,
    top: f32,
}

fn joined_script(s: &str) -> bool {
    s.chars().any(|c| !matches!(c as u32, 0..=0x24f | 0x2000..=0x206f))
}

/// When letter j of a line locks in (or lets go), in seconds.
fn due(j: usize, len: usize, leaving: bool) -> f32 {
    let h = ((j as f32 * 7.31 + len as f32 * 3.7) % 10.0) / 10.0;
    if leaving {
        0.15 + h * 1.3
    } else {
        0.5 + h * 1.7
    }
}

impl Matrix {
    pub fn new(place: Place, seed: u64) -> Self {
        Matrix {
            place,
            rng: Rng::new(seed),
            size: (0.0, 0.0),
            cell: 1.0,
            nx: 0,
            ny: 0,
            glyph: vec![],
            lum: vec![],
            held: vec![],
            want: vec![],
            hush: vec![],
            drops: vec![],
            wash: vec![],
            born: None,
            formed: 0.0,
            out: None,
            fresh: true,
            at: (0.5, 0.46),
            shown: Default::default(),
            lines: vec![],
            mid: 0.0,
            top: 0.0,
        }
    }

    fn respawn(rng: &mut Rng, d: &mut Drop, ny: f32, density: f32, first: bool) {
        d.len = rng.range(0.18, 0.55) * ny + 4.0;
        d.v = rng.range(0.35, 1.0) * (ny * 0.42).max(16.0);
        d.y = if first { rng.range(-ny * 1.4, ny * 1.3) } else { -rng.range(0.0, ny * (2.4 - 2.2 * density)) };
    }

    fn resize(&mut self, w: f32, h: f32, density: f32) {
        self.size = (w, h);
        self.cell = match self.place {
            Place::Full => (h / 58.0).round().max(13.0),
            Place::Preview => 6.5,
            Place::Thumb => 7.0,
        };
        self.nx = (w / self.cell).ceil() as usize + 1;
        self.ny = (h / self.cell).ceil() as usize + 1;
        let n = self.nx * self.ny;
        self.glyph = (0..n).map(|_| self.rng.next() as u16).collect();
        self.lum = vec![0.0; n];
        self.held = vec![0.0; n];
        self.want = vec![false; n];
        self.hush = vec![1.0; n];
        self.wash.clear();
        self.drops.clear();
        for x in 0..self.nx {
            for _ in 0..2 {
                let mut d = Drop { x, y: 0.0, len: 0.0, v: 0.0 };
                Self::respawn(&mut self.rng, &mut d, self.ny as f32, density, true);
                self.drops.push(d);
            }
        }
        self.born = None;
        self.out = None;
        self.shown = Default::default();
        self.at = (0.5, 0.46);
        self.lines.clear();
    }

    fn quiet(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, v: f32) {
        for y in y0.floor().max(0.0) as usize..(y1.max(0.0).ceil() as usize).min(self.ny) {
            for x in x0.floor().max(0.0) as usize..(x1.max(0.0).ceil() as usize).min(self.nx) {
                self.hush[y * self.nx + x] = v;
            }
        }
    }

    /// Decides which cells spell the time and where the message goes.
    fn layout(&mut self, k: &Tick) {
        let o = &k.cfg.text[SaverKind::Matrix as usize];
        let clock = if o.clock { k.now.clock(o) } else { String::new() };
        let mut date = if o.date { k.now.date.clone() } else { String::new() };
        if o.clock && !o.h24 {
            date = if date.is_empty() { k.now.half().into() } else { format!("{date}, {}", k.now.half()) };
        }
        let power = k.now.power(o).map_or(String::new(), |b| format!("{}% {}", b.percent, if b.charging { "charging" } else { "battery" }));
        let next = [clock, date, o.message.trim().to_string(), power];
        if next == self.shown && (!self.lines.is_empty() || next.iter().all(|s| s.is_empty())) {
            return;
        }
        if self.shown[1..] != next[1..] {
            self.formed = k.t;
        }
        self.want.fill(false);
        self.hush.fill(1.0);
        let (nx, ny) = (self.nx as f32, self.ny as f32);
        let [clock, date, message, power] = &next;
        let full = self.place == Place::Full;
        let has = !clock.is_empty();
        let wide = clock.chars().map(|c| if c == ':' { 2 } else { 6 }).sum::<usize>().saturating_sub(1) as f32;
        let s = if has { ((nx * 0.82 / wide).floor().min((ny * 0.3 / 7.0).floor())).clamp(1.0, 4.0) } else { 0.0 };

        let z = match (full, has) {
            (true, true) => 2.0,
            (true, false) => 3.0,
            (false, true) => 1.75,
            (false, false) => 2.4,
        };
        let per = (nx * 0.84 / (z * 0.66)).floor().max(4.0) as usize;
        let mut rows: Vec<String> = vec![];
        let mut cur: Vec<char> = vec![];
        for w in message.split_whitespace() {
            let w: Vec<char> = w.chars().collect();
            if !cur.is_empty() && cur.len() + 1 + w.len() > per {
                rows.push(cur.drain(..).collect());
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.extend(w);
            while cur.len() > per {
                rows.push(cur.drain(..per).collect());
            }
        }
        if !cur.is_empty() {
            rows.push(cur.into_iter().collect());
        }
        let mut lines: Vec<Line> = rows.into_iter().map(|text| Line { text, z, y: 0.0, soft: false }).collect();
        for s in [date, power].into_iter().filter(|s| !s.is_empty()) {
            lines.push(Line { text: s.clone(), z: if full { 1.15 } else { 1.5 }, y: 0.0, soft: true });
        }
        let mut high = 7.0 * s;
        let mut widest = wide * s;
        for (i, l) in lines.iter_mut().enumerate() {
            l.y = high + if i > 0 || has { 1.4 } else { 0.0 } + l.z * 0.6;
            high = l.y + l.z * 0.6;
            widest = widest.max(l.text.chars().count() as f32 * l.z * 0.66);
        }
        let left = (3.0 + (nx - widest - 6.0).max(0.0) * self.at.0).round();
        self.top = (3.0 + (ny - high - 6.0).max(0.0) * self.at.1).round();
        self.mid = left + widest / 2.0;
        for l in &lines {
            let half = l.text.chars().count() as f32 * l.z * 0.33 + 1.5;
            let y = self.top + l.y;
            self.quiet(self.mid - half, y - l.z * 0.75, self.mid + half, y + l.z * 0.75, 0.1);
        }
        if has {
            let mut x = (self.mid - wide * s / 2.0).round();
            self.quiet(x - 1.0, self.top - 1.0, x + wide * s + 1.0, self.top + 7.0 * s + 1.0, 0.22);
            let n = s as usize;
            for ch in clock.chars() {
                let cols = if ch == ':' { 1 } else { 5 };
                #[allow(clippy::needless_range_loop)]
                for r in 0..7 {
                    for q in 0..cols {
                        let lit = match ch.to_digit(10) {
                            Some(d) => DIGITS[d as usize][r] >> (4 - q) & 1 == 1,
                            None => r == 2 || r == 4,
                        };
                        if !lit {
                            continue;
                        }
                        for a in 0..n {
                            for b in 0..n {
                                let (gx, gy) = (x + (q * n + a) as f32, self.top + (r * n + b) as f32);
                                if gx >= 0.0 && gy >= 0.0 && gx < nx && gy < ny {
                                    self.want[gy as usize * self.nx + gx as usize] = true;
                                }
                            }
                        }
                    }
                }
                x += (cols + 1) as f32 * s;
            }
        }
        self.lines = lines;
        self.shown = next;
    }

    /// One drop per column falls through the text and carries it off.
    fn melt(&mut self, t: f64) {
        self.out = Some(t);
        self.hush.fill(1.0);
        let ny = self.ny as f32;
        let v = (ny * 0.5).max(16.0);
        for x in 0..self.nx {
            if let Some(y) = (0..self.ny).find(|y| self.want[y * self.nx + x]) {
                let d = Drop { x, y: y as f32 - self.rng.range(0.05, 1.1) * v, len: self.rng.range(0.2, 0.45) * ny + 4.0, v };
                self.wash.push(d);
            }
        }
        for l in &self.lines {
            let n = l.text.chars().count();
            for (j, ch) in l.text.chars().enumerate().step_by(2) {
                let x = (self.mid - (n as f32 - 1.0) * l.z * 0.31 + j as f32 * l.z * 0.62).round();
                if ch != ' ' && x >= 0.0 && x < self.nx as f32 {
                    let d = Drop { x: x as usize, y: self.top + l.y - due(j, n, true) * v, len: self.rng.range(0.12, 0.35) * ny + 4.0, v };
                    self.wash.push(d);
                }
            }
        }
    }

    fn timeline(&mut self, k: &Tick) {
        let born = *self.born.get_or_insert_with(|| {
            self.formed = k.t;
            self.fresh = true;
            k.t
        });
        match self.out {
            None if k.t - born > SHOW => self.melt(k.t),
            None => self.layout(k),
            Some(o) => {
                if k.t - o > MELT {
                    self.want.fill(false);
                    self.lines.clear();
                }
                if k.t - o > MELT + GAP {
                    self.at = far_from(&mut self.rng, self.at);
                    self.out = None;
                    self.fresh = true;
                    self.formed = k.t;
                    self.born = Some(k.t);
                    self.shown = Default::default();
                    self.layout(k);
                }
            }
        }
        if k.t - self.formed > 3.2 {
            self.fresh = false;
        }
    }

    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let density = k.cfg.density;
        if c.size() != self.size {
            let (w, h) = c.size();
            self.resize(w, h, density);
        }
        let texts = self.place != Place::Thumb;
        if texts {
            self.timeline(k);
        }
        let (nx, ny) = (self.nx, self.ny);
        self.lum.fill(0.0);
        let speed = 0.25 + k.cfg.matrix_speed * 1.5;
        self.wash.retain(|d| d.y - d.len < ny as f32);
        for (i, washing) in (0..self.drops.len()).map(|i| (i, false)).chain((0..self.wash.len()).map(|i| (i, true))) {
            let d = if washing { &mut self.wash[i] } else { &mut self.drops[i] };
            let was = d.y.floor();
            d.y += d.v * if washing { 1.0 } else { speed } * k.dt;
            if !washing && d.y - d.len > ny as f32 {
                Self::respawn(&mut self.rng, d, ny as f32, density, false);
            }
            if !washing && i % 2 == 1 && density < 0.5 {
                continue;
            }
            let head = d.y.floor() as i32;
            let mut n = 0;
            while (n as f32) < d.len {
                let y = head - n;
                if y >= 0 && (y as usize) < ny {
                    let v = if n == 0 { 2.0 } else { (1.0 - n as f32 / d.len).powf(1.1) * 0.86 };
                    let p = &mut self.lum[y as usize * nx + d.x];
                    *p = p.max(v);
                }
                n += 1;
            }
            for y in (was as i32 + 1).max(0)..=head.min(ny as i32 - 1) {
                let p = y as usize * nx + d.x;
                self.glyph[p] = self.rng.next() as u16;
                if self.want[p] {
                    if self.out.is_none() {
                        self.held[p] = 1.0;
                    } else if washing {
                        self.want[p] = false;
                        self.held[p] = 0.0;
                    }
                }
            }
        }

        // The grid creeps by up to one cell so the gaps between columns share the wear.
        let (cell, px, t) = (self.cell, c.scale(), k.t as f32);
        let creep = |v: f32| ((v.sin() * 0.5 - 0.5) * cell * px).round() / px;
        let (ox, oy) = (creep(t * 0.071), creep(t * 0.053 + 1.0));
        let glint = |x: f32, y: f32| 0.5 + 0.5 * ((x + y * 0.7) * 0.34 - t * 2.6).sin();
        let base = Color::hex(MATRIX_COLORS[k.cfg.matrix_color]);
        let sheet = Sheet { color: base, set: k.cfg.glyphs, cell };
        let count = GLYPHS[k.cfg.glyphs].chars().count();
        let since = (k.t - self.formed) as f32;
        for i in 0..nx * ny {
            if self.want[i] {
                if self.held[i] < 1.0 && (!self.fresh || since > 1.0 && self.rng.unit() < k.dt * 1.6) {
                    self.held[i] = (self.held[i] + k.dt * 6.0).min(1.0);
                }
            } else if self.held[i] > 0.0 {
                self.held[i] = (self.held[i] - k.dt * 3.0).max(0.0);
            }
            if self.rng.unit() < k.dt * 0.35 {
                self.glyph[i] = self.rng.next() as u16;
            }
            let lum = self.lum[i] * if self.out.is_some() { 1.0 } else { self.hush[i] };
            let held = self.held[i];
            if lum < 0.06 && held < 0.05 {
                continue;
            }
            let (gx, gy) = ((i % nx) as f32, (i / nx) as f32);
            let mut level = lum.min(0.99);
            let (x, y) = (ox + gx * cell, oy + gy * cell);
            if held > 0.05 {
                let g = glint(gx, gy);
                level = level.max(held * (0.5 + 0.5 * g));
                c.rect(x, y, cell - 0.6, cell - 0.6, base, (0.12 + 0.42 * g) * held);
            }
            let (style, a) = if lum > 1.5 { (2, 1.0) } else { ((level > 0.76) as usize, (level + 0.08).min(1.0).powf(1.35)) };
            c.glyph(sheet, self.glyph[i] as usize % count, style, x + cell / 2.0, y + cell / 2.0, a);
        }
        if texts {
            self.words(c, k, (ox, oy), base, glint);
        }
    }

    fn words(&mut self, c: &mut dyn Canvas, k: &Tick, (ox, oy): (f32, f32), base: Color, glint: impl Fn(f32, f32) -> f32) {
        let gone = self.out.map(|o| (k.t - o) as f32);
        let age = (k.t - self.formed) as f32;
        let set: Vec<char> = GLYPHS[k.cfg.glyphs].chars().collect();
        let chosen = c.family(&k.cfg.text[SaverKind::Matrix as usize].font);
        let mut b = [0u8; 4];
        for l in &self.lines {
            let z = l.z * self.cell;
            let step = z * 0.62;
            let weight = if l.soft { 400 } else { 600 };
            let color = if l.soft { base } else { base.mix(WHITE, 0.72) };
            let (mid, y) = (ox + self.mid * self.cell, oy + (self.top + l.y) * self.cell + z * 0.34);
            let n = l.text.chars().count();
            let row = self.top + l.y;
            // Arabic and similar scripts join their letters, so fade the line as a whole.
            if joined_script(&l.text) {
                let leave = gone.map_or(1.0, |g| (1.0 - g / 1.4).clamp(0.0, 1.0));
                let a = leave * ((age - 0.5) / 1.2).clamp(0.0, 1.0) * (0.6 + 0.4 * glint(self.mid, row));
                if a > 0.0 {
                    c.text(&l.text, Font::new(chosen.unwrap_or(Face::Display), z, weight), mid, y, Align::Center, color, a);
                }
                continue;
            }
            let f = Font::new(chosen.unwrap_or(Face::Mono), z, weight);
            let x0 = mid - (n as f32 - 1.0) * step / 2.0;
            for (j, ch) in l.text.chars().enumerate() {
                let lock = due(j, n, false);
                if ch == ' ' || age < lock - 0.9 {
                    continue;
                }
                let x = x0 + j as f32 * step;
                let mut locked = age > lock;
                let mut a = if l.soft { 0.85 } else { 1.0 };
                if let Some(end) = gone.map(|g| g - due(j, n, true)).filter(|e| *e > 0.0) {
                    if end > 0.35 {
                        continue;
                    }
                    locked = false;
                    a = 1.0 - end / 0.35;
                }
                a *= if locked { 0.5 + 0.5 * glint(x / self.cell, row) } else { 0.5 };
                let shown = if locked { ch } else { set[self.rng.next() as usize % set.len()] };
                let s: &str = shown.encode_utf8(&mut b);
                if !l.soft {
                    let r = z * 0.07;
                    for (dx, dy) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r)] {
                        c.text(s, f, x + dx, y + dy, Align::Center, base, a * 0.16);
                    }
                }
                c.text(s, f, x, y, Align::Center, color, a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::fake::Fake;
    use crate::config::Config;
    use crate::savers::Now;

    fn run(cfg: &Config, secs: f64, mut each: impl FnMut(f64, &Matrix, &Fake)) {
        let now = Now { h: 14, m: 38, s: 0, date: "Monday 21 December".into(), battery: None };
        let mut m = Matrix::new(Place::Full, 11);
        let mut t = 100.0;
        while t < 100.0 + secs {
            let mut c = Fake::new(1920.0, 1080.0);
            m.frame(&mut c, &Tick { cfg, now: &now, t, dt: 0.033, calm: false });
            each(t - 100.0, &m, &c);
            t += 0.033;
        }
    }

    #[test]
    fn clock_forms_then_washes_away_and_moves() {
        let cfg = Config::default();
        let (mut places, mut lit, mut longest, mut empty) = (vec![], vec![], 0f32, 0);
        run(&cfg, 90.0, |t, m, c| {
            lit.resize(m.held.len(), 0f32);
            for (h, l) in m.held.iter().zip(lit.iter_mut()) {
                *l = if *h > 0.05 { *l + 0.033 } else { 0.0 };
                longest = longest.max(*l);
            }
            if t > 4.0 && t < 11.0 {
                let on = m.want.iter().filter(|w| **w).count();
                let held = m.held.iter().filter(|h| **h > 0.9).count();
                assert!(on > 100 && held * 10 > on * 7, "clock not readable at {t:.1}: {held}/{on}");
            }
            if m.held.iter().all(|h| *h < 0.05) && c.texts.is_empty() {
                empty += 1;
            }
            if places.last() != Some(&m.at) {
                places.push(m.at);
            }
        });
        assert!(longest < (SHOW + MELT + 1.0) as f32, "a digit cell was held for {longest:.1}s");
        assert!(places.len() >= 4, "text did not move around");
        assert!(empty > 200, "there must be spells of pure rain");
    }

    #[test]
    fn message_only_and_nothing_at_all_both_work() {
        let mut cfg = Config::default();
        cfg.text[0].clock = false;
        cfg.text[0].date = false;
        let mut seen = String::new();
        run(&cfg, 6.0, |t, _, c| {
            if t > 5.0 {
                seen = c.texts.iter().filter(|x| x.3 > 0.4).map(|x| x.0.as_str()).collect();
            }
        });
        assert_eq!(seen, "Backinfiveminutes");
        cfg.text[0].message.clear();
        run(&cfg, 25.0, |_, _, c| assert!(c.texts.is_empty()));
    }
}
