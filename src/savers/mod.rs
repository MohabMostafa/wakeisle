//! The screensavers.
//!
//! OLED rule: nothing may hold still. Text appears, dissolves and returns somewhere else, and
//! light keeps moving. The tests in this folder enforce it.

mod aurora;
mod blocks;
mod christmas;
mod film;
mod floating;
mod galaxy;
mod globe;
mod lands;
mod lastlight;
mod matrix;
mod scene;
mod seasons;
mod town;
mod worlds;

#[cfg(windows)]
pub use matrix::GLYPHS;

use crate::canvas::{Canvas, Color, BLACK};
use crate::config::{Config, SaverKind, TextOpts};

pub const MATRIX_COLORS: [u32; 5] = [0x35e06f, 0xffb454, 0x62c8ff, 0xff6b6b, 0xe9ecef];
pub const DRIFT_COLORS: [u32; 5] = [0xf2efe9, 0xffb454, 0x8fd3ff, 0x9be8b4, 0xff9d8a];
const WEIGHTS: [u16; 3] = [200, 400, 700];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    /// Covering a monitor.
    Full,
    /// The large preview on the options page.
    Preview,
    /// The small picture used to choose a screensaver.
    Thumb,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// Local time, with the date already written for the user's language.
#[derive(Clone, Default, Debug)]
pub struct Now {
    pub h: u32,
    pub m: u32,
    pub s: u32,
    pub date: String,
    /// None on a PC without a battery.
    pub battery: Option<Battery>,
}

impl Now {
    pub fn power(&self, o: &TextOpts) -> Option<Battery> {
        self.battery.filter(|_| o.battery)
    }
    pub fn clock(&self, o: &TextOpts) -> String {
        let mut t = if o.h24 { format!("{:02}:{:02}", self.h, self.m) } else { format!("{}:{:02}", if self.h.is_multiple_of(12) { 12 } else { self.h % 12 }, self.m) };
        if o.seconds {
            t.push_str(&format!(":{:02}", self.s));
        }
        t
    }
    pub fn half(&self) -> &'static str {
        if self.h < 12 {
            "AM"
        } else {
            "PM"
        }
    }
}

pub struct Tick<'a> {
    pub cfg: &'a Config,
    pub now: &'a Now,
    /// Seconds on a steady clock, and since the last frame.
    pub t: f64,
    pub dt: f32,
    /// The user asked Windows for less animation.
    pub calm: bool,
}

pub enum Saver {
    Matrix(Box<matrix::Matrix>),
    Drift(floating::Floating),
    Aurora(Box<aurora::Aurora>),
    Season(Box<seasons::Season>),
    LastLight(Box<lastlight::LastLight>),
    Christmas(Box<christmas::Christmas>),
    Town(Box<town::PixelTown>),
    Blocks(Box<blocks::Blocks>),
}

impl Saver {
    pub fn new(kind: SaverKind, place: Place, seed: u64) -> Saver {
        match kind {
            SaverKind::Matrix => Saver::Matrix(Box::new(matrix::Matrix::new(place, seed))),
            SaverKind::Drift => Saver::Drift(floating::Floating::new(place, seed)),
            SaverKind::Aurora => Saver::Aurora(Box::new(aurora::Aurora::new(place, seed))),
            SaverKind::Spring | SaverKind::Summer | SaverKind::Fall | SaverKind::Winter => Saver::Season(Box::new(seasons::Season::new(kind, place, seed))),
            SaverKind::LastLight => Saver::LastLight(Box::new(lastlight::LastLight::new(place, seed))),
            SaverKind::Christmas => Saver::Christmas(Box::new(christmas::Christmas::new(place, seed))),
            SaverKind::PixelTown => Saver::Town(Box::new(town::PixelTown::new(place, seed))),
            SaverKind::BlockWorld => Saver::Blocks(Box::new(blocks::Blocks::new(place, seed))),
        }
    }
    /// Draws one frame over the whole canvas area.
    pub fn frame(&mut self, c: &mut dyn Canvas, k: &Tick) {
        let (w, h) = c.size();
        c.rect(0.0, 0.0, w, h, BLACK, 1.0);
        match self {
            Saver::Matrix(m) => m.frame(c, k),
            Saver::Aurora(a) => a.frame(c, k),
            Saver::Season(s) => s.frame(c, k),
            Saver::LastLight(s) => s.frame(c, k),
            Saver::Christmas(s) => s.frame(c, k),
            Saver::Town(s) => s.frame(c, k),
            Saver::Blocks(s) => s.frame(c, k),
            Saver::Drift(f) => {
                let look = floating::Look { size: 1.0, weight: WEIGHTS[k.cfg.weight], color: Color::hex(DRIFT_COLORS[k.cfg.drift_color]), alpha: 0.25 + 0.75 * k.cfg.drift_bright };
                f.frame(c, k, &k.cfg.text[SaverKind::Drift as usize], &look);
            }
        }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_formats() {
        let mut o = Config::default().text[0].clone();
        let n = |h| Now { h, m: 5, s: 9, ..Default::default() };
        assert_eq!(n(0).clock(&o), "00:05");
        o.h24 = false;
        assert_eq!(n(0).clock(&o), "12:05");
        assert_eq!(n(13).clock(&o), "1:05");
        o.seconds = true;
        assert_eq!(n(12).clock(&o), "12:05:09");
        assert_eq!((n(11).half(), n(12).half()), ("AM", "PM"));
    }
}
