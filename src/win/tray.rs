//! The notification area icon and its menu.

use std::rc::Rc;

use windows::core::{Result, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::gfx::{wide, Eyepiece, Gfx, Soft, Surface};
use super::{sys, WM_TRAY};
use crate::canvas::{Canvas, Color, BLACK};
use crate::warn;

pub struct Tray {
    hwnd: HWND,
    icons: [HICON; 2],
    on: bool,
}

/// The eye on a black badge, readable on light and dark taskbars.
fn icon(g: &Rc<Gfx>, size: i32, on: bool) -> Result<HICON> {
    let mut s = Surface::new(size, size)?;
    let u = size as f32;
    Soft::new(g)?.paint(&s, size, size, Eyepiece { scale: 1.0, x: 0.0, y: 0.0, w: u, h: u }, |p| {
        p.round(0.0, 0.0, u, u, u * 0.28, BLACK, 1.0);
        let c = if on { Color::hex(0xffb454) } else { Color::hex(0xc9c9cf) };
        p.eye(u / 2.0, u / 2.0 - if on { 0.0 } else { u * 0.05 }, u / 25.0, on as u8 as f32, (0.0, 0.0), c);
    })?;
    let px: Vec<u32> = s.pixels().to_vec();
    unsafe {
        let color = CreateBitmap(size, size, 1, 32, Some(px.as_ptr() as *const _));
        let mask = CreateBitmap(size, size, 1, 1, None);
        let i = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmColor: color, hbmMask: mask, ..Default::default() });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        i
    }
}

impl Tray {
    pub fn new(g: &Rc<Gfx>, hwnd: HWND) -> Result<Tray> {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let t = Tray { hwnd, icons: [icon(g, size, false)?, icon(g, size, true)?], on: false };
        t.add();
        Ok(t)
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icons[self.on as usize],
            ..Default::default()
        };
        let tip = wide(if self.on { "Wakeisle: keeping your screen on" } else { "Wakeisle: off" });
        d.szTip[..tip.len()].copy_from_slice(&tip);
        d
    }
    /// Also called when Explorer restarts and forgets every icon.
    pub fn add(&self) {
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) }.as_bool() {
            warn!("tray", "the icon could not be added");
        }
    }
    pub fn set(&mut self, on: bool) {
        self.on = on;
        if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) }.as_bool() {
            self.add();
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            for i in self.icons {
                let _ = DestroyIcon(i);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Toggle = 1,
    Panel,
    Screensaver,
    Logs,
    Report,
    Quit,
}

pub fn menu(hwnd: HWND, on: bool) -> Option<Pick> {
    use Pick::*;
    let items = [
        Some((Toggle, if on { "Stop" } else { "Keep me awake" })),
        Some((Panel, "Open panel")),
        Some((Screensaver, "Start screensaver now")),
        None,
        Some((Logs, "Open log folder")),
        Some((Report, "Report a problem")),
        None,
        Some((Quit, "Quit Wakeisle")),
    ];
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for i in &items {
            let _ = match i {
                Some((p, s)) => AppendMenuW(m, MF_STRING, *p as usize, PCWSTR(wide(s).as_ptr())),
                None => AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()),
            };
        }
        // Without this the menu would not close when clicking elsewhere.
        let _ = SetForegroundWindow(hwnd);
        let p = sys::cursor();
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None).0;
        let _ = DestroyMenu(m);
        items.iter().flatten().map(|i| i.0).find(|p| *p as i32 == n)
    }
}
