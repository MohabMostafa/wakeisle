//! Joins the island to real windows, and runs everything from one thread.

use std::rc::Rc;
use std::time::{Duration, Instant};

use windows::core::{w, Result};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{BitBlt, GetDC, ReleaseDC, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, SRCCOPY};
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::edit::Edit;
use super::gfx::{shadow, Eyepiece, Gfx, Soft, Surface};
use super::power::Power;
use super::session::{Life, Session};
use super::tray::{self, Tray};
use super::watch;
use super::{drain, instance, set_hand, sys, Cmd, Ev};
use crate::config::{clean_message, Config};
use crate::island::{Act, Fx, Island, Key};
use crate::pulse::{self, Step};
use crate::{debug, error, info, logging, warn};

pub const ISSUES: &str = "https://github.com/MohabMostafa/wakeisle/issues/new/choose";
const MARGIN: f32 = 44.0;
/// How much of the screen on each side of the island decides its colour, and how often it looks.
const LOOK: (f32, f32) = (70.0, 50.0);
const LOOK_EVERY: f64 = 0.5;

pub struct App {
    g: Rc<Gfx>,
    hwnd: HWND,
    shade: HWND,
    isle: Island,
    soft: Soft,
    surf: Option<Surface>,
    shade_surf: Option<Surface>,
    /// What the shadow was last drawn for, so it is only redrawn when it changes.
    shade_key: [i32; 5],
    /// The island is loose at the top edge, where clicks pass through it, and when it was last seen there.
    out: bool,
    out_at: f64,
    mon: sys::Monitor,
    /// Where the island's corner falls between pixels.
    offset: (f32, f32),
    corner: POINT,
    visible: bool,
    tray: Tray,
    power: Power,
    session: Option<Session>,
    edit: Option<Edit>,
    zero: Instant,
    last: f64,
    pictured: f64,
    polled: f64,
    /// Time away counts from here at the earliest, so the screensaver never starts right after
    /// switching on or right after it ended.
    fresh: f64,
    locked: bool,
    covered: bool,
    pressed: bool,
    before: HWND,
    quit: bool,
    /// When it last looked at the colours behind the island, and the memory for that.
    looked: f64,
    seen: Option<Surface>,
}

fn write_settings(c: &Config) {
    let f = sys::settings_file();
    let tmp = f.with_extension("tmp");
    // Write aside, then swap, so a power cut can never leave half a file.
    let r = f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&tmp, c.to_text())).and_then(|_| std::fs::rename(&tmp, &f));
    match r {
        Ok(()) => debug!("settings", "saved"),
        Err(e) => error!("settings", "could not be saved: {e}"),
    }
}

pub fn read_settings() -> Config {
    match std::fs::read(sys::settings_file()) {
        Ok(b) => {
            let (c, bad) = Config::from_text(&String::from_utf8_lossy(&b));
            if !bad.is_empty() {
                warn!("settings", "ignored entries: {}", bad.join(", "));
            }
            info!("settings", "loaded");
            c
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            info!("settings", "none yet, using defaults");
            Config::default()
        }
        Err(e) => {
            error!("settings", "could not be read, using defaults: {e}");
            Config::default()
        }
    }
}

fn describe(m: &sys::Monitor) -> String {
    format!("{} {}x{} at {}%{}", m.name, m.rect.right - m.rect.left, m.rect.bottom - m.rect.top, (m.scale * 100.0).round(), if m.primary { " primary" } else { "" })
}

fn find_monitor(name: &str) -> Option<sys::Monitor> {
    let all = sys::monitors();
    all.iter().find(|m| m.name == name).or(all.iter().find(|m| m.primary)).or(all.first()).cloned()
}

impl App {
    pub fn new(cfg: Config) -> Result<App> {
        let g = Gfx::new()?;
        let mon = find_monitor(&cfg.monitor).ok_or_else(|| windows::core::Error::new(E_FAIL, "no monitor found"))?;
        info!("app", "monitors: {}", sys::monitors().iter().map(describe).collect::<Vec<_>>().join("; "));
        let ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let (hwnd, shade) = unsafe {
            let shade = CreateWindowExW(ex | WS_EX_TRANSPARENT, w!("WakeisleShade"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance()), None)?;
            // Owned by its shadow, so it always sits above it.
            let hwnd = CreateWindowExW(ex, w!("WakeisleIsland"), w!("Wakeisle"), WS_POPUP, 0, 0, 1, 1, Some(shade), None, Some(instance()), None)?;
            if let Err(e) = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) {
                warn!("app", "will not notice the PC being locked: {e}");
            }
            (hwnd, shade)
        };
        let calm = sys::reduced_motion();
        if calm {
            info!("app", "Windows asks for reduced motion");
        }
        let mut isle = Island::new(cfg, sys::starts_with_windows(), calm, super::seed());
        let room = mon.room();
        isle.set_room(room.0, room.1);
        isle.now = sys::now();
        info!("app", "battery: {}", if isle.now.battery.is_some() { "yes" } else { "none" });
        isle.rest();
        let soft = Soft::new(&g)?;
        let tray = Tray::new(&g, hwnd)?;
        Ok(App {
            g,
            hwnd,
            shade,
            isle,
            soft,
            surf: None,
            shade_surf: None,
            shade_key: [0; 5],
            out: false,
            out_at: -9.0,
            mon,
            offset: (0.0, 0.0),
            corner: POINT::default(),
            visible: false,
            tray,
            power: Power::default(),
            session: None,
            edit: None,
            zero: Instant::now(),
            last: 0.0,
            pictured: 0.0,
            polled: -1.0,
            fresh: 0.0,
            locked: false,
            covered: false,
            pressed: false,
            before: HWND::default(),
            quit: false,
            looked: -9.0,
            seen: None,
        })
    }

    fn time(&self) -> f64 {
        self.zero.elapsed().as_secs_f64()
    }

    pub fn command(&mut self, c: Cmd) {
        info!("app", "command: {c:?}");
        self.isle.t = self.time();
        match c {
            Cmd::Show => self.open_panel(true),
            Cmd::Start => self.isle.start(),
            Cmd::Stop => self.isle.stop("command"),
            Cmd::Screensaver => self.start_saver("command"),
            Cmd::Quit => self.quit = true,
        }
    }

    fn open_panel(&mut self, keyboard: bool) {
        self.isle.open_panel(keyboard);
        self.before = unsafe { GetForegroundWindow() };
        sys::take_focus(self.hwnd);
        // Forget clicks made before the panel was open.
        self.clicked_outside();
    }

    fn close_panel(&mut self) {
        self.finish_edit();
        self.isle.close_panel();
        self.give_back_focus();
    }

    fn give_back_focus(&mut self) {
        let b = std::mem::take(&mut self.before);
        unsafe {
            if GetForegroundWindow() == self.hwnd && !b.is_invalid() && b != self.hwnd {
                let _ = SetForegroundWindow(b);
            }
        }
    }

    fn clicked_outside(&self) -> bool {
        let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().fold(false, |d, k| d | (unsafe { GetAsyncKeyState(k.0 as i32) } != 0));
        if !down || self.pressed {
            return false;
        }
        let mut r = RECT::default();
        let p = sys::cursor();
        unsafe {
            let _ = GetWindowRect(self.hwnd, &mut r);
        }
        !(p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom)
    }

    fn start_saver(&mut self, why: &str) {
        if self.session.is_some() || self.locked {
            return;
        }
        info!("saver", "starting: {why}");
        self.close_panel();
        self.isle.set_away(true);
        watch::covered(true, self.isle.on);
        self.session = Session::new(&self.g, &self.isle.cfg, self.time());
        if self.session.is_none() {
            self.isle.set_away(false);
        }
    }

    fn stop_saver(&mut self, why: &str) {
        let t = self.time();
        if let Some(s) = &mut self.session {
            s.end(t, why);
        }
    }

    fn finish_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            self.isle.cfg.words_mut().message = clean_message(&e.value()).trim().to_string();
            drop(e);
            self.isle.editing = false;
            self.isle.dirty = true;
            write_settings(&self.isle.cfg);
            // Keep the keyboard in the panel.
            if self.isle.open {
                sys::take_focus(self.hwnd);
            }
        }
    }

    fn begin_edit(&mut self) {
        let Some(f) = self.isle.field else { return };
        if self.before.is_invalid() {
            self.before = unsafe { GetForegroundWindow() };
        }
        let s = self.mon.scale;
        let at = |x: f32, y: f32| (self.corner.x + (self.offset.0 + x * s).round() as i32, self.corner.y + (self.offset.1 + y * s).round() as i32);
        let (l, t) = at(f[0] + 10.0, f[1] + 7.0);
        let (r, b) = at(f[0] + f[2] - 8.0, f[1] + f[3] - 6.0);
        match Edit::new(self.hwnd, RECT { left: l, top: t, right: r, bottom: b }, s, &self.isle.cfg.words().message) {
            Ok(e) => self.edit = Some(e),
            Err(e) => {
                error!("edit", "the text box could not be created: {e}");
                self.isle.editing = false;
            }
        }
    }

    fn carry_out(&mut self) {
        for fx in std::mem::take(&mut self.isle.fx) {
            debug!("app", "{fx:?}");
            match fx {
                Fx::Awake => {
                    let m = self.isle.cfg.minutes();
                    info!("app", "on, {}", if m > 0 { format!("for {m} min") } else { "until stopped".into() });
                    self.fresh = self.time();
                    self.power.hold();
                    self.isle.managed = self.power.managed;
                    self.isle.dirty = true;
                    self.tray.set(true);
                }
                Fx::Asleep(why) => {
                    info!("app", "off, by {why}");
                    self.power.let_go();
                    self.tray.set(false);
                    self.stop_saver("the end of the session");
                }
                Fx::Screensaver => self.start_saver("button"),
                Fx::Save => {
                    self.isle.cfg.monitor = self.mon.name.clone();
                    write_settings(&self.isle.cfg);
                }
                Fx::EditMessage => self.begin_edit(),
                Fx::Boot(on) => {
                    if sys::set_start_with_windows(on) {
                        info!("app", "start with Windows: {on}");
                    } else {
                        self.isle.boot = !on;
                    }
                }
                Fx::Verbose(on) => {
                    logging::set_verbose(on);
                    info!("log", "detailed log: {on}");
                }
                Fx::Logs => {
                    sys::open(&sys::log_folder().to_string_lossy());
                    self.close_panel();
                }
                Fx::Quit => self.quit = true,
            }
        }
    }

    fn unit(&self, x: i32, y: i32) -> ((f32, f32), f32) {
        let s = self.mon.scale;
        let p = ((x as f32 - self.offset.0) / s, (y as f32 - self.offset.1) / s);
        (p, (self.corner.x + x - self.mon.work.left) as f32 / s)
    }

    fn event(&mut self, e: Ev) {
        let t = self.time();
        self.isle.t = t;
        match e {
            Ev::Move(x, y) => {
                if self.isle.dragging() {
                    let c = sys::cursor();
                    if let Some(m) = sys::Monitor::at(c).filter(|m| m.id != self.mon.id) {
                        debug!("app", "moved to {}", describe(&m));
                        let room = m.room();
                        self.isle.move_room(room.0, room.1, (c.x - m.work.left) as f32 / m.scale);
                        self.mon = m;
                        return;
                    }
                }
                let (p, sx) = self.unit(x, y);
                self.isle.touch(p, sx);
            }
            Ev::Leave => self.isle.pointer_leave(),
            Ev::Down(x, y) => {
                self.finish_edit();
                self.pressed = true;
                unsafe { SetCapture(self.hwnd) };
                let (p, sx) = self.unit(x, y);
                self.isle.pointer_down(p, sx);
            }
            Ev::Up(x, y) => {
                self.pressed = false;
                let _ = unsafe { ReleaseCapture() };
                let was_open = self.isle.open;
                self.isle.pointer_up(self.unit(x, y).0);
                if self.isle.open && !was_open {
                    self.clicked_outside();
                }
            }
            Ev::CaptureLost => {
                if self.pressed {
                    self.pressed = false;
                    self.isle.pointer_cancel();
                }
            }
            Ev::Wheel(n) => {
                self.finish_edit();
                self.isle.wheel(n);
            }
            Ev::Key(vk) => {
                let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                let k = match VIRTUAL_KEY(vk) {
                    VK_TAB if shift => Key::Back,
                    VK_TAB => Key::Next,
                    VK_LEFT | VK_UP => Key::Left,
                    VK_RIGHT | VK_DOWN => Key::Right,
                    VK_RETURN | VK_SPACE => Key::Press,
                    VK_ESCAPE => Key::Escape,
                    _ => return,
                };
                self.isle.key(k);
                if !self.isle.open {
                    self.give_back_focus();
                }
            }
            Ev::Tray(m) if m == WM_LBUTTONUP => {
                if self.isle.open {
                    self.close_panel();
                } else {
                    self.open_panel(false);
                }
            }
            Ev::Tray(m) if m == WM_RBUTTONUP => self.menu(),
            Ev::Tray(_) => {}
            Ev::Menu => self.menu(),
            Ev::Explorer => {
                info!("tray", "Explorer restarted, adding the icon again");
                self.tray.add();
            }
            Ev::Display => self.screens_changed(),
            Ev::Lock(on) => {
                info!("app", "PC {}", if on { "locked" } else { "unlocked" });
                self.locked = on;
                if on {
                    self.close_panel();
                    self.stop_saver("the lock screen");
                }
            }
            Ev::Sleep(on) => {
                info!("app", "PC {}", if on { "is going to sleep" } else { "woke up" });
                if !on && self.isle.on {
                    self.power.hold();
                }
            }
            Ev::EditChanged => {
                if let Some(e) = &self.edit {
                    self.isle.cfg.words_mut().message = clean_message(&e.value());
                    self.isle.dirty = true;
                }
            }
            Ev::EditDone => self.finish_edit(),
            Ev::SaverMove => {
                if let Some(s) = &mut self.session {
                    s.moved(t);
                }
            }
            Ev::SaverPress => {
                if let Some(s) = &mut self.session {
                    s.pressed(t);
                }
            }
            Ev::Command(c) => self.command(c),
        }
    }

    fn menu(&mut self) {
        self.close_panel();
        let Some(p) = tray::menu(self.hwnd, self.isle.on) else { return };
        info!("tray", "menu: {p:?}");
        self.isle.t = self.time();
        match p {
            tray::Pick::Toggle if self.isle.on => self.isle.act(Act::Stop),
            tray::Pick::Toggle => self.isle.act(Act::Start),
            tray::Pick::Panel => self.open_panel(false),
            tray::Pick::Screensaver => self.start_saver("tray"),
            tray::Pick::Logs => sys::open(&sys::log_folder().to_string_lossy()),
            tray::Pick::Report => sys::open(ISSUES),
            tray::Pick::Quit => self.quit = true,
        }
    }

    fn screens_changed(&mut self) {
        let calm = sys::reduced_motion();
        if calm != self.isle.calm {
            info!("app", "reduced motion: {calm}");
            self.isle.calm = calm;
        }
        let Some(m) = find_monitor(if self.isle.cfg.monitor.is_empty() { &self.mon.name } else { &self.isle.cfg.monitor }) else {
            warn!("app", "no monitors right now");
            return;
        };
        if m != self.mon {
            info!("app", "screen layout changed, now on {}", describe(&m));
            let room = m.room();
            self.mon = m;
            self.close_panel();
            self.isle.set_room(room.0, room.1);
            self.stop_saver("a change of screens");
        }
    }

    /// Once a second: is someone still here, and is an app using the whole screen?
    fn poll(&mut self, t: f64) {
        self.polled = t;
        let covered = sys::covered_by_app(&self.mon);
        if covered != self.covered {
            self.covered = covered;
            debug!("app", "full-screen app: {covered}");
        }
        if self.session.is_none() {
            self.isle.set_away(covered);
        }
        let limit = self.isle.cfg.idle as f64 * 60.0;
        if self.isle.on && limit > 0.0 && self.session.is_none() && !covered && !self.locked && sys::idle_seconds().min(t - self.fresh) >= limit {
            self.start_saver("nobody is here");
        }
    }

    /// Looks at the screen right beside the island, to the left and right of it, and hands the
    /// colours over. They are used at once and kept nowhere.
    fn look_behind(&mut self, t: f64) {
        self.looked = t;
        let s = self.mon.scale;
        let [x, _, w, _] = self.isle.frame();
        // Not where the island's own glow would colour what it sees.
        let gap = if self.isle.glow.x > 0.01 { MARGIN + 2.0 } else { 10.0 };
        let (wide, high) = ((LOOK.0 * s) as i32, (LOOK.1 * s) as i32);
        let at = |x: f32| self.mon.work.left + (x * s) as i32;
        let sides = [at(x - gap) - wide, at(x + w + gap)].map(|l| (l.max(self.mon.rect.left), (l + wide).min(self.mon.rect.right)));
        let top = self.mon.work.top;
        let Ok(sf) = Surface::fit(&mut self.seen, 2 * wide, high) else { return };
        let mut parts = vec![];
        unsafe {
            let screen = GetDC(None);
            for (i, (l, r)) in sides.into_iter().enumerate().filter(|(_, (l, r))| r - l > 8) {
                let to = i as i32 * wide;
                match BitBlt(sf.dc, to, 0, r - l, high, Some(screen), l, top, SRCCOPY) {
                    Ok(()) => parts.push((to as usize, (r - l) as usize)),
                    Err(e) => debug!("look", "the screen could not be read: {e}"),
                }
            }
            ReleaseDC(None, screen);
        }
        let stride = sf.w as usize;
        let px: &[u32] = sf.pixels();
        let rows = (0..high as usize).step_by(2);
        let seen = rows.flat_map(|y| parts.iter().flat_map(move |(l, n)| (y * stride + l..y * stride + l + n).step_by(2))).map(|i| px[i]);
        if let Some(c) = self.isle.behind(seen) {
            let ch = |v: f32| (v * 255.0).round() as u32;
            debug!("look", "the colour that suits what is behind the island: {:02x}{:02x}{:02x}", ch(c.0), ch(c.1), ch(c.2));
        }
    }

    fn paint(&mut self) {
        let s = self.mon.scale;
        let [x, y, w, h] = self.isle.frame();
        let (x, y) = (self.mon.work.left as f32 + x * s, self.mon.work.top as f32 + y * s);
        let a = self.isle.a.x.clamp(0.0, 1.0);
        if a <= 0.004 && self.isle.away {
            if self.visible {
                self.visible = false;
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                    let _ = ShowWindow(self.shade, SW_HIDE);
                }
            }
            return;
        }
        self.corner = POINT { x: x.floor() as i32, y: y.floor() as i32 };
        self.offset = (x - x.floor(), y - y.floor());
        let size = SIZE { cx: (w * s + self.offset.0).ceil() as i32 + 1, cy: (h * s + self.offset.1).ceil() as i32 + 1 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (a * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };

        let out = self.isle.loose();
        if out != self.out {
            self.out = out;
            unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let through = WS_EX_TRANSPARENT.0 as isize;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if out { ex | through } else { ex & !through });
                if out {
                    // A shadow and glow have no place around the drop.
                    let none = BLENDFUNCTION { SourceConstantAlpha: 0, ..blend };
                    let _ = UpdateLayeredWindow(self.shade, None, None, None, None, None, COLORREF(0), Some(&none), ULW_ALPHA);
                }
            }
        }
        let now = self.time();
        if out {
            self.out_at = now;
        }
        let back = ((now - self.out_at) / 0.3).clamp(0.0, 1.0) as f32;
        let shade_blend = BLENDFUNCTION { SourceConstantAlpha: (a * back * 255.0) as u8, ..blend };

        // Shadow first, underneath.
        let m = (MARGIN * s).round();
        let glow = self.isle.glow.x;
        let tint = self.isle.accent();
        let key = [
            (w * s) as i32,
            (h * s) as i32,
            (glow * 64.0) as i32,
            (s * 100.0) as i32,
            (tint.0 * 255.0) as i32 * 0x1_0000 + (tint.1 * 255.0) as i32 * 0x100 + (tint.2 * 255.0) as i32,
        ];
        let shade_size = SIZE { cx: (w * s + 2.0 * m).ceil() as i32, cy: (h * s + 2.0 * m).ceil() as i32 };
        let shade_at = POINT { x: (x - m).round() as i32, y: (y - m).round() as i32 };
        let mut shade = || -> Result<()> {
            let fresh = key == self.shade_key && self.shade_surf.is_some();
            let sf = Surface::fit(&mut self.shade_surf, shade_size.cx, shade_size.cy)?;
            if !fresh {
                self.shade_key = key;
                let stride = sf.w as usize;
                shadow(sf.pixels(), stride, m, (w * s, h * s), (h / 2.0).min(34.0) * s, s, if h > 60.0 { 0.42 } else { 0.24 }, glow, tint);
            }
            let zero = POINT::default();
            unsafe { UpdateLayeredWindow(self.shade, None, Some(&shade_at), Some(&shade_size), Some(sf.dc), Some(&zero), COLORREF(0), Some(&shade_blend), ULW_ALPHA) }
        };
        let shaded = if out { Ok(()) } else { shade() };
        let draw = || -> Result<()> {
            shaded?;
            let zero = POINT::default();
            let sf = Surface::fit(&mut self.surf, size.cx, size.cy)?;
            let isle = &mut self.isle;
            self.soft.paint(sf, size.cx, size.cy, Eyepiece { scale: s, x: self.offset.0, y: self.offset.1, w, h }, |p| isle.draw(p))?;
            unsafe { UpdateLayeredWindow(self.hwnd, None, Some(&self.corner), Some(&size), Some(sf.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA) }
        };
        if let Err(e) = draw() {
            error!("draw", "{e}");
            // Start again from scratch next time.
            self.surf = None;
            self.shade_surf = None;
            if let Ok(s) = Soft::new(&self.g) {
                self.soft = s;
            }
        }
        set_hand(self.isle.pointing());
        if !self.visible {
            self.visible = true;
            unsafe {
                let _ = ShowWindow(self.shade, SW_SHOWNOACTIVATE);
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// Runs until Quit.
    pub fn run(&mut self) {
        while !self.quit {
            watch::covered(self.session.is_some(), self.isle.on);
            pulse::at(Step::Messages);
            let mut m = MSG::default();
            unsafe {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            for e in drain() {
                self.event(e);
                self.carry_out();
            }
            let t = self.time();
            self.isle.t = t;
            if t - self.polled >= 1.0 {
                self.poll(t);
            }
            if self.isle.watching() {
                // Clicks pass through the goo, so look for the mouse where the island belongs.
                let (p, s) = (sys::cursor(), self.mon.scale);
                self.isle.watch((p.x - self.mon.work.left) as f32 / s, (p.y - self.mon.work.top) as f32 / s);
            }
            self.isle.tick();
            if self.isle.open && self.clicked_outside() && self.edit.is_none() {
                self.close_panel();
            } else if self.edit.is_some() && self.isle.open && self.clicked_outside() {
                self.finish_edit();
                self.close_panel();
            }
            self.carry_out();
            if self.quit {
                break;
            }

            if self.session.is_some() {
                self.saver_frame(t);
                continue;
            }
            if self.isle.dirty {
                self.isle.retarget(&mut self.soft.pen);
            }
            let look = self.isle.can_look() && !self.locked;
            if look && t - self.looked >= LOOK_EVERY {
                self.look_behind(t);
            }
            let dt = (t - self.last).clamp(0.0, 0.05) as f32;
            self.last = t;
            let busy = self.isle.step(dt);
            let live = self.isle.live();
            if busy || self.isle.redraw || live && t - self.pictured >= 0.031 {
                self.pictured = t;
                self.isle.now = sys::now();
                self.paint();
            }
            if busy || live {
                pace();
            } else {
                // Nothing moves: sleep until something happens or is due.
                self.shrink();
                let mut wait = self.isle.due().min(1.0 - (t - self.polled));
                if self.isle.open {
                    wait = wait.min(0.05);
                } else if self.isle.watching() {
                    wait = wait.min(0.03);
                }
                if look {
                    wait = wait.min(LOOK_EVERY - (t - self.looked));
                }
                let ms = (wait.max(0.0) * 1000.0).ceil() as u32;
                unsafe { MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
                self.last = self.time();
            }
        }
        info!("app", "quitting");
        self.session = None;
        self.edit = None;
        self.power.let_go();
        write_settings(&self.isle.cfg);
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DestroyWindow(self.shade);
        }
    }

    /// Gives back the panel's memory once only the small pill is left.
    fn shrink(&mut self) {
        if !self.isle.open && self.surf.as_ref().is_some_and(|s| s.w * s.h > 200_000) {
            self.surf = None;
            self.shade_surf = None;
        }
    }

    fn saver_frame(&mut self, t: f64) {
        // The pill fades out underneath while the screensaver fades in.
        if self.visible {
            if self.isle.dirty {
                self.isle.retarget(&mut self.soft.pen);
            }
            self.isle.step((t - self.last).clamp(0.0, 0.05) as f32);
            self.last = t;
            self.paint();
        }
        if t - self.pictured >= 0.031 {
            self.pictured = t;
            let now = sys::now();
            if let Some(s) = &mut self.session {
                let life = s.frame(&self.g, &self.isle.cfg, &now, self.isle.calm, t);
                if s.ending() || life == Life::Over {
                    self.isle.set_away(self.covered);
                }
                if life == Life::Over {
                    self.session = None;
                    self.last = self.time();
                    self.fresh = self.last;
                    self.isle.redraw = true;
                }
            }
        }
        pace();
    }
}

/// Waits for the next screen refresh.
fn pace() {
    pulse::at(Step::Refresh);
    let t = Instant::now();
    let ok = unsafe { DwmFlush() }.is_ok();
    // With the display off this can return at once, which would spin the processor.
    if !ok || t.elapsed() < Duration::from_millis(1) {
        std::thread::sleep(Duration::from_millis(8));
    }
}

pub fn track_leave(h: HWND) {
    let mut e = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe {
        let _ = TrackMouseEvent(&mut e);
    }
}
