//! "wakeisle --snapshot FOLDER" draws every screen of the app to PNG files without opening a
//! window. Used to check the design, and to make the pictures in the README.

use std::fs;

use windows::core::Result;

use super::gfx::{Eyepiece, Gfx, Soft, Surface};
use crate::canvas::{Canvas, Color};
use crate::config::{Config, Motion, SaverKind};
use crate::island::{Act, Flag, Island, Pick};
use crate::savers::{Battery, Now, Place, Saver, Tick};

const SCALE: f32 = 2.0;

struct Studio {
    soft: Soft,
    dir: String,
}

fn png(path: &str, w: usize, h: usize, stride: usize, px: &[u32]) {
    fn crc(b: &[u8]) -> u32 {
        !b.iter().fold(!0u32, |mut c, x| {
            c ^= *x as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 };
            }
            c
        })
    }
    let mut raw = Vec::with_capacity(h * (w * 4 + 1));
    for y in 0..h {
        raw.push(0);
        for p in &px[y * stride..y * stride + w] {
            let a = p >> 24;
            let un = |c: u32| ((c & 255) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
            raw.extend([un(p >> 16), un(p >> 8), un(*p), a as u8]);
        }
    }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), x| {
        let a = (a + *x as u32) % 65521;
        (a, (a + b) % 65521)
    });
    z.extend((b << 16 | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let body = [kind, data].concat();
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    };
    let mut head = vec![];
    head.extend((w as u32).to_be_bytes());
    head.extend((h as u32).to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    let _ = fs::write(path, out);
}

fn moment() -> Now {
    Now { h: 21, m: 41, s: 8, date: "Monday 21 December".into(), battery: Some(Battery { percent: 82, charging: false }) }
}

impl Studio {
    fn settle(&mut self, i: &mut Island, secs: f64) {
        let end = i.t + secs;
        if i.dirty {
            i.retarget(&mut self.soft.pen);
        }
        // Drawing once tells the sliding highlights where to go.
        if let Ok(s) = Surface::new(8, 8) {
            let _ = self.soft.paint(&s, 8, 8, Eyepiece { scale: 1.0, x: 0.0, y: 0.0, w: 8.0, h: 8.0 }, |p| i.draw(p));
        }
        while i.t < end {
            i.t += 1.0 / 60.0;
            i.tick();
            if i.dirty {
                i.retarget(&mut self.soft.pen);
            }
            i.step(1.0 / 60.0);
        }
    }
    fn shoot(&mut self, i: &mut Island, name: &str) -> Result<()> {
        let (w, h) = (i.w.x, i.h.x);
        let (pw, ph) = ((w * SCALE).ceil() as i32, (h * SCALE).ceil() as i32);
        let mut s = Surface::new(pw, ph)?;
        for _ in 0..if i.open { 70 } else { 1 } {
            i.t += 0.033;
            self.soft.paint(&s, pw, ph, Eyepiece { scale: SCALE, x: 0.0, y: 0.0, w, h }, |p| i.draw(p))?;
        }
        let stride = s.w as usize;
        png(&format!("{}/{name}.png", self.dir), pw as usize, ph as usize, stride, s.pixels());
        Ok(())
    }
}

pub fn run(dir: &str) -> Result<()> {
    let _ = fs::create_dir_all(dir);
    let g = Gfx::new()?;
    let mut st = Studio { soft: Soft::new(&g)?, dir: dir.into() };
    let make = |cfg: Config| {
        let mut i = Island::new(cfg, false, false, 7);
        i.now = moment();
        i.set_room(1280.0, 690.0);
        i
    };

    let mut i = make(Config::default());
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "pill-off")?;
    i.pointer_move((30.0, 15.0), 640.0);
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "hover-off")?;
    i.act(Act::Start);
    st.settle(&mut i, 0.8);
    st.shoot(&mut i, "moment")?;
    st.settle(&mut i, 1.6);
    st.shoot(&mut i, "hover-on")?;
    i.pointer_leave();
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "pill-on")?;
    i.open_panel(false);
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "panel-on")?;
    i.act(Act::Stop);
    i.act(Act::Duration(-1));
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "panel-off")?;
    i.act(Act::Settings);
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "settings")?;
    i.act(Act::Choose(Pick::Color, 5));
    i.cfg.font = "Georgia".into();
    i.dirty = true;
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "settings-blue-georgia")?;
    i.act(Act::Fonts(false));
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "fonts")?;
    i.act(Act::Back);
    i.act(Act::Back);
    i.act(Act::Start);
    st.settle(&mut i, 1.0);
    st.shoot(&mut i, "panel-blue-georgia")?;
    for (n, m) in Motion::all().enumerate() {
        let mut i = make(Config { motion: m, ..Default::default() });
        i.act(Act::Start);
        st.settle(&mut i, 8.0);
        i.stir();
        // Drawn all along, as on a real screen, so that the scene has time to get going.
        for _ in 0..22 {
            st.settle(&mut i, 0.1);
        }
        st.shoot(&mut i, &format!("idle-{n:02}"))?;
    }
    let mut i = make(Config { motion: Motion::Scene(SaverKind::Christmas), ..Default::default() });
    i.open_panel(false);
    i.act(Act::Motions);
    st.settle(&mut i, 1.2);
    st.shoot(&mut i, "idle-list")?;
    for k in SaverKind::ALL {
        let mut i = make(Config { saver: k, ..Default::default() });
        i.open_panel(false);
        i.act(Act::Options);
        if k == SaverKind::Drift {
            i.act(Act::Flip(Flag::Clock));
        }
        st.settle(&mut i, 1.0);
        st.shoot(&mut i, &format!("options-{}", k.key()))?;
    }

    // The goo at the top edge, over something like a wallpaper.
    let (w, h) = (1280i32, 690i32);
    let mut s = Surface::new(w, h)?;
    let mut i = make(Config { color: 0x7be3a0, ..Default::default() });
    i.act(Act::Start);
    st.settle(&mut i, 8.0);
    i.stir();
    for f in 0..84 {
        st.settle(&mut i, 0.1);
        let [x, y, iw, ih] = i.frame();
        let clip = Eyepiece { scale: 1.0, x, y, w: iw, h: ih };
        st.soft.paint(&s, w, h, clip, |p| {
            for (n, c) in [0x33507a, 0x4a6288, 0x6d7a94, 0x9a8f96, 0xb98f7c].into_iter().enumerate() {
                p.rect(-x, n as f32 * 138.0 - y, w as f32, 138.0, Color::hex(c), 1.0);
            }
            i.draw(p)
        })?;
        let stride = s.w as usize;
        png(&format!("{dir}/goo-{f:03}.png"), w as usize, h as usize, stride, s.pixels());
    }

    // Full screens, large enough to judge.
    let (w, h) = (1600i32, 900i32);
    let mut s = Surface::new(w, h)?;
    let mut cfg = Config::default();
    cfg.text[2].message = "Render in progress".into();
    for (n, k, secs) in [
        ("matrix", SaverKind::Matrix, 6.0),
        ("matrix-washing-away", SaverKind::Matrix, 12.9),
        ("matrix-arabic", SaverKind::Matrix, 6.0),
        ("drift", SaverKind::Drift, 5.0),
        ("aurora", SaverKind::Aurora, 5.0),
        ("spring", SaverKind::Spring, 5.0),
        ("summer", SaverKind::Summer, 8.0),
        ("summer-dusk", SaverKind::Summer, 40.0),
        ("summer-night", SaverKind::Summer, 62.0),
        ("fall", SaverKind::Fall, 5.0),
        ("winter", SaverKind::Winter, 5.0),
        ("last_light", SaverKind::LastLight, 35.0),
        ("last_light-lamps", SaverKind::LastLight, 6.0),
        ("last_light-egypt", SaverKind::LastLight, 25.0),
        ("last_light-planets", SaverKind::LastLight, 59.0),
        ("last_light-galaxy", SaverKind::LastLight, 98.0),
        ("last_light-universe", SaverKind::LastLight, 130.0),
        ("pixel_town", SaverKind::PixelTown, 5.0),
        ("pixel_town-later", SaverKind::PixelTown, 60.0),
        ("block_world", SaverKind::BlockWorld, 5.0),
        ("block_world-rain", SaverKind::BlockWorld, 78.0),
        ("block_world-desert", SaverKind::BlockWorld, 143.0),
        ("block_world-night", SaverKind::BlockWorld, 209.0),
        ("block_world-snow", SaverKind::BlockWorld, 278.0),
        ("block_world-autumn", SaverKind::BlockWorld, 345.0),
        ("christmas", SaverKind::Christmas, 5.0),
        ("christmas-georgia", SaverKind::Christmas, 20.0),
    ] {
        let mut cfg = cfg.clone();
        if n == "matrix-arabic" {
            cfg.text[0].message = "سأعود بعد خمس دقائق".into();
            cfg.text[0].seconds = true;
            cfg.matrix_color = 1;
        }
        if n == "christmas-georgia" {
            cfg.text[k as usize].font = "Georgia".into();
            cfg.text[k as usize].message = "Happy holidays".into();
        }
        let mut v = Saver::new(k, Place::Full, 21);
        let now = moment();
        let mut t = 50.0;
        while t < 50.0 + secs {
            // Long flights are drawn in large steps until shortly before the picture.
            let dt = if secs > 70.0 && t < 48.0 + secs { 0.5 } else { 0.033 };
            let tick = Tick { cfg: &cfg, now: &now, t, dt: dt as f32, calm: false };
            st.soft.paint(&s, w, h, Eyepiece { scale: 1.0, x: 0.0, y: 0.0, w: w as f32, h: h as f32 }, |p| v.frame(p, &tick))?;
            if k == SaverKind::LastLight && t == 50.0 {
                // It makes its worlds in the background first, and the story waits for them.
                std::thread::sleep(std::time::Duration::from_secs(8));
            }
            t += dt;
        }
        let stride = s.w as usize;
        png(&format!("{dir}/saver-{n}.png"), w as usize, h as usize, stride, s.pixels());
    }

    // The pill waking up, frame by frame.
    let (w, h) = (420i32, 200i32);
    let mut s = Surface::new(w, h)?;
    let mut i = make(Config::default());
    st.settle(&mut i, 1.0);
    for f in 0..110 {
        match f {
            8 => i.pointer_move((30.0, 15.0), 640.0),
            30 => i.act(Act::Start),
            80 => i.pointer_leave(),
            _ => {}
        }
        st.settle(&mut i, 0.05);
        let (iw, ih) = (i.w.x, i.h.x);
        let x = (w as f32 - iw * SCALE) / 2.0;
        st.soft.paint(&s, w, h, Eyepiece { scale: SCALE, x, y: 8.0, w: iw, h: ih }, |p| i.draw(p))?;
        let stride = s.w as usize;
        png(&format!("{dir}/wake-{f:03}.png"), w as usize, h as usize, stride, s.pixels());
    }
    Ok(())
}
