//! Small questions asked of Windows: monitors, idle time, clock, start-up entry.

use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{w, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Globalization::{GetDateFormatEx, ENUM_DATE_FORMATS_FLAGS};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::savers::{Battery, Now};
use crate::{info, warn};

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub rect: RECT,
    pub work: RECT,
    pub scale: f32,
    pub primary: bool,
}

impl Monitor {
    fn read(h: HMONITOR) -> Option<Monitor> {
        unsafe {
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if !GetMonitorInfoW(h, &mut i as *mut _ as *mut MONITORINFO).as_bool() {
                return None;
            }
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let end = i.szDevice.iter().position(|c| *c == 0).unwrap_or(i.szDevice.len());
            Some(Monitor {
                id: h.0 as isize,
                name: String::from_utf16_lossy(&i.szDevice[..end]).trim_start_matches(r"\\.\").to_string(),
                rect: i.monitorInfo.rcMonitor,
                work: i.monitorInfo.rcWork,
                scale: x as f32 / 96.0,
                primary: i.monitorInfo.dwFlags & 1 == 1,
            })
        }
    }
    /// Usable space in units.
    pub fn room(&self) -> (f32, f32) {
        ((self.work.right - self.work.left) as f32 / self.scale, (self.work.bottom - self.work.top) as f32 / self.scale)
    }
    pub fn at(p: POINT) -> Option<Monitor> {
        Monitor::read(unsafe { MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) })
    }
}

pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn each(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut Vec<Monitor>) };
        v.extend(Monitor::read(h));
        BOOL(1)
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

pub fn cursor() -> POINT {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

/// Megabytes that only this process uses.
pub fn memory() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS::default();
    unsafe {
        let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
    }
    m.PagefileUsage >> 20
}

/// Tick of the last keyboard, mouse or touch input.
pub fn last_input() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut i).as_bool() {
            i.dwTime
        } else {
            GetTickCount()
        }
    }
}

pub fn idle_seconds() -> f64 {
    unsafe { GetTickCount() }.wrapping_sub(last_input()) as f64 / 1000.0
}

/// Whether another app covers all of the given monitor, as games and videos do.
pub fn covered_by_app(m: &Monitor) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return false;
        }
        let mut name = [0u16; 64];
        let n = GetClassNameW(h, &mut name) as usize;
        if matches!(
            String::from_utf16_lossy(&name[..n]).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging"
        ) {
            return false;
        }
        // With an auto-hiding taskbar an ordinary maximised window also covers everything.
        if IsZoomed(h).as_bool() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        r.left <= m.rect.left && r.top <= m.rect.top && r.right >= m.rect.right && r.bottom >= m.rect.bottom
    }
}

/// The user turned off animation effects in Windows.
pub fn reduced_motion() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    !on.as_bool()
}

/// None on a desktop PC, or when Windows does not know.
fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // Flag 128 means there is no battery, 255 that nothing is known. Percent 255 is unknown too.
    if s.BatteryFlag == 255 || s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return None;
    }
    Some(Battery { percent: s.BatteryLifePercent, charging: s.BatteryFlag & 8 != 0 })
}

pub fn now() -> Now {
    unsafe {
        let t = GetLocalTime();
        let mut b = [0u16; 96];
        let n = GetDateFormatEx(PCWSTR::null(), ENUM_DATE_FORMATS_FLAGS(0), Some(&t), w!("dddd d MMMM"), Some(&mut b), PCWSTR::null());
        Now { h: t.wHour as u32, m: t.wMinute as u32, s: t.wSecond as u32, date: String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]), battery: battery() }
    }
}

fn folder(var: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Wakeisle")
}
pub fn settings_file() -> PathBuf {
    folder("APPDATA").join("settings.txt")
}
pub fn log_folder() -> PathBuf {
    folder("LOCALAPPDATA").join("logs")
}
/// Exists while Windows' own screensaver is paused, so a crash can be repaired.
pub fn paused_mark() -> PathBuf {
    folder("LOCALAPPDATA").join("windows-screensaver-paused")
}

pub fn open(what: &str) {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        warn!("app", "could not open a folder or page (code {})", r.0 as isize);
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

fn command() -> String {
    format!("\"{}\" --autostart", std::env::current_exe().unwrap_or_default().display())
}

fn reg_text(root: HKEY, key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    let e = unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as *mut c_void), Some(&mut n)) };
    e.is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

pub fn starts_with_windows() -> bool {
    let Some(v) = reg_text(HKEY_CURRENT_USER, RUN, w!("Wakeisle")) else { return false };
    if v != command() {
        info!("app", "the program was moved, updating the start-up entry");
        set_start_with_windows(true);
    }
    true
}

pub fn set_start_with_windows(on: bool) -> bool {
    unsafe {
        let mut k = HKEY::default();
        let mut e = RegOpenKeyExW(HKEY_CURRENT_USER, RUN, None, KEY_SET_VALUE, &mut k);
        if e.is_ok() {
            e = if on {
                let v = super::gfx::wide(&command());
                RegSetValueExW(k, w!("Wakeisle"), None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2)))
            } else {
                RegDeleteValueW(k, w!("Wakeisle"))
            };
            let _ = RegCloseKey(k);
        }
        if e.is_err() {
            warn!("app", "start-up entry could not be changed: {:?}", e);
        }
        e.is_ok()
    }
}

pub fn windows_version() -> String {
    const K: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let get = |n| reg_text(HKEY_LOCAL_MACHINE, K, n).unwrap_or_else(|| "?".into());
    format!("{} (build {})", get(w!("DisplayVersion")), get(w!("CurrentBuild")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn battery_reading_makes_sense() {
        let b = super::now().battery;
        println!("battery: {b:?}");
        assert!(b.is_none_or(|b| b.percent <= 100));
    }
}

/// Brings one of our windows to the front even when Windows would rather only flash it.
pub fn take_focus(h: HWND) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    unsafe {
        if SetForegroundWindow(h).as_bool() && GetForegroundWindow() == h {
            return true;
        }
        let other = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        if other != 0 && other != me && AttachThreadInput(other, me, true).as_bool() {
            let _ = SetForegroundWindow(h);
            let _ = AttachThreadInput(other, me, false);
        }
        GetForegroundWindow() == h
    }
}
