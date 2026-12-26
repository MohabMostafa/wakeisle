//! A running screensaver: one window per monitor.

use std::rc::Rc;

use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::gfx::{Eyepiece, Gfx, Hard};
use super::{instance, post, sys, watch, Ev};
use crate::canvas::BLACK;
use crate::config::Config;
use crate::savers::{Now, Place, Saver, Tick};
use crate::{debug, error, info, warn};

/// Input in the first moments is usually the click that started it.
const GRACE: f64 = 0.9;
const FADE_IN: f64 = 1.1;
const FADE_OUT: f64 = 0.35;

struct Screen {
    hwnd: HWND,
    m: sys::Monitor,
    hard: Option<Hard>,
    saver: Saver,
    faults: u32,
}

pub struct Session {
    screens: Vec<Screen>,
    began: f64,
    ending: Option<f64>,
    alpha: u8,
    home: Option<POINT>,
    seen: (u32, POINT),
    before: HWND,
    focused: bool,
    last: f64,
    frames: u32,
}

#[derive(PartialEq)]
pub enum Life {
    Running,
    Over,
}

impl Session {
    pub fn new(g: &Rc<Gfx>, cfg: &Config, t: f64) -> Option<Session> {
        let before = unsafe { GetForegroundWindow() };
        let mut screens = vec![];
        for (i, m) in sys::monitors().into_iter().enumerate() {
            let r = m.rect;
            let made = || -> Result<Screen> {
                unsafe {
                    let hwnd = CreateWindowExW(
                        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                        w!("WakeisleSaver"),
                        w!("Wakeisle screensaver"),
                        WS_POPUP,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        None,
                        None,
                        Some(instance()),
                        None,
                    )?;
                    SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA)?;
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    let hard = Some(Hard::new(g, hwnd, (r.right - r.left) as u32, (r.bottom - r.top) as u32)?);
                    let seed = (t * 1e6) as u64 ^ ((i as u64 + 1) << 40);
                    Ok(Screen { hwnd, m: m.clone(), hard, saver: Saver::new(cfg.saver, Place::Full, seed), faults: 0 })
                }
            };
            match made() {
                Ok(s) => screens.push(s),
                Err(e) => error!("saver", "could not cover {}: {e}", m.name),
            }
        }
        let first = screens.iter().find(|s| s.m.primary).or(screens.first())?.hwnd;
        let focused = sys::take_focus(first);
        info!("saver", "{} started on {} screens (keyboard focus: {focused})", cfg.saver.name(), screens.len());
        Some(Session { screens, began: t, ending: None, alpha: 0, home: None, seen: (sys::last_input(), sys::cursor()), before, focused, last: 0.0, frames: 0 })
    }

    pub fn end(&mut self, t: f64, why: &str) {
        if self.ending.is_none() {
            let secs = t - self.began;
            info!("saver", "ended by {why} after {secs:.0}s, {:.0} frames per second, {} MB of memory", self.frames as f64 / secs.max(0.1), sys::memory());
            self.ending = Some(t);
        }
    }
    pub fn ending(&self) -> bool {
        self.ending.is_some()
    }

    /// Small bumps of the desk must not end the screensaver.
    pub fn moved(&mut self, t: f64) {
        if t - self.began < GRACE {
            return;
        }
        let p = sys::cursor();
        let h = *self.home.get_or_insert(p);
        if (p.x - h.x).abs().max((p.y - h.y).abs()) as f32 > 30.0 * self.screens[0].m.scale {
            self.end(t, "mouse");
        }
    }
    pub fn pressed(&mut self, t: f64) {
        if t - self.began > 0.25 {
            self.end(t, "key or click");
        }
    }

    pub fn frame(&mut self, g: &Rc<Gfx>, cfg: &Config, now: &Now, calm: bool, t: f64) -> Life {
        // If Windows kept another app in front, input goes there, so watch for it ourselves.
        if !self.focused && self.ending.is_none() {
            let seen = (sys::last_input(), sys::cursor());
            if seen.0 != self.seen.0 {
                if seen.1 != self.seen.1 {
                    self.moved(t);
                } else if t - self.began > GRACE {
                    self.pressed(t);
                }
                self.seen = seen;
            }
        }
        let a = match self.ending {
            Some(e) => 1.0 - (t - e) / FADE_OUT,
            None => (t - self.began) / FADE_IN,
        };
        if a <= 0.0 && self.ending.is_some() {
            return Life::Over;
        }
        let alpha = (a.clamp(0.0, 1.0) * 255.0) as u8;
        if alpha != self.alpha {
            self.alpha = alpha;
            for s in &self.screens {
                let _ = unsafe { SetLayeredWindowAttributes(s.hwnd, COLORREF(0), alpha, LWA_ALPHA) };
            }
        }
        let dt = if self.last > 0.0 { (t - self.last).min(0.1) as f32 } else { 0.033 };
        self.last = t;
        self.frames += 1;
        if self.frames == 40 && watch::REHEARSE.load(std::sync::atomic::Ordering::Relaxed) {
            loop {
                std::thread::park();
            }
        }
        for s in &mut self.screens {
            let (w, h) = ((s.m.rect.right - s.m.rect.left) as f32, (s.m.rect.bottom - s.m.rect.top) as f32);
            if s.hard.is_none() {
                match Hard::new(g, s.hwnd, w as u32, h as u32) {
                    Ok(x) => s.hard = Some(x),
                    Err(e) => warn!("saver", "graphics could not be restored on {}: {e}", s.m.name),
                }
            }
            let Some(hard) = &mut s.hard else {
                s.faults += 1;
                continue;
            };
            let k = Tick { cfg, now, t, dt, calm };
            let view = Eyepiece { scale: s.m.scale, x: 0.0, y: 0.0, w: w / s.m.scale, h: h / s.m.scale };
            match hard.pen.paint(view, Some(BLACK), |p| s.saver.frame(p, &k)) {
                Ok(()) => s.faults = 0,
                Err(e) => {
                    // Normal after a driver update, sleep, or a monitor change.
                    warn!("saver", "drawing failed on {} ({e}), starting its graphics again", s.m.name);
                    s.hard = None;
                    s.faults += 1;
                }
            }
        }
        if self.screens.iter().any(|s| s.faults > 60) {
            error!("saver", "giving up after repeated drawing failures");
            return Life::Over;
        }
        Life::Running
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let had = self.screens.iter().any(|s| s.hwnd == GetForegroundWindow());
            for s in &mut self.screens {
                s.hard = None;
                let _ = DestroyWindow(s.hwnd);
            }
            if had && !self.before.is_invalid() {
                let _ = SetForegroundWindow(self.before);
                debug!("saver", "focus returned to the previous app");
            }
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE => post(Ev::SaverMove),
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_MOUSEWHEEL | WM_KEYDOWN | WM_SYSKEYDOWN => post(Ev::SaverPress),
        WM_SETCURSOR => {
            unsafe { SetCursor(None) };
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(h), None) };
        }
        WM_CLOSE => post(Ev::SaverPress),
        WM_SYSCOMMAND if wp.0 & 0xfff0 == 0xf140 /* SC_SCREENSAVE */ => {}
        _ => return unsafe { DefWindowProcW(h, m, wp, l) },
    }
    LRESULT(0)
}

pub fn register() {
    unsafe {
        let c = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance(), lpszClassName: w!("WakeisleSaver"), ..Default::default() };
        RegisterClassW(&c);
    }
}
