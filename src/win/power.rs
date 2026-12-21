//! Keeping the screen on, through the official Windows power request. No fake input.

use std::ffi::c_void;
use std::fs;

use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DISABLED_BY_POLICY, HANDLE};
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETSCREENSAVEACTIVE, SPI_SETSCREENSAVEACTIVE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

use super::sys;
use crate::{debug, error, info, warn};

const NOT_SAVED: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);

#[derive(Default)]
pub struct Power {
    request: Option<HANDLE>,
    fallback: bool,
    paused: bool,
    /// An organisation manages this PC and runs its own screensaver, which we must respect.
    pub managed: bool,
}

impl Power {
    /// Repairs what a crash may have left behind.
    pub fn recover() {
        if sys::paused_mark().exists() {
            warn!("power", "last run ended without cleaning up, turning the Windows screensaver back on");
            if let Err(e) = windows_screensaver(true) {
                warn!("power", "that did not work: {e}");
            }
        }
    }

    pub fn hold(&mut self) {
        self.let_go();
        match request() {
            Ok(h) => self.request = Some(h),
            Err(e) => {
                warn!("power", "power request failed ({e}), using the older method");
                self.fallback = true;
                if unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) }.0 == 0 {
                    error!("power", "Windows refused both ways of keeping the screen on");
                }
            }
        }
        // The power request does not stop Windows' own screensaver, so pause that too.
        let mut on = BOOL(0);
        let _ = unsafe { SystemParametersInfoW(SPI_GETSCREENSAVEACTIVE, 0, Some(&mut on as *mut _ as *mut c_void), NOT_SAVED) };
        if on.as_bool() {
            match windows_screensaver(false) {
                Ok(()) => self.paused = true,
                Err(e) if e.code() == ERROR_ACCESS_DISABLED_BY_POLICY.to_hresult() => {
                    self.managed = true;
                    info!("power", "a group policy controls the Windows screensaver, leaving it alone");
                }
                Err(e) => warn!("power", "Windows screensaver could not be paused: {e}"),
            }
        }
        let s = state();
        if s & ES_DISPLAY_REQUIRED.0 == 0 {
            warn!("power", "Windows does not report the display as required (state {s:#x})");
        }
        info!("power", "holding the screen on (state {s:#x}, Windows screensaver paused: {})", self.paused);
    }

    pub fn let_go(&mut self) {
        if let Some(h) = self.request.take() {
            unsafe {
                for kind in [PowerRequestDisplayRequired, PowerRequestSystemRequired] {
                    if let Err(e) = PowerClearRequest(h, kind) {
                        warn!("power", "clearing a request failed: {e}");
                    }
                }
                let _ = CloseHandle(h);
            }
            info!("power", "released (state {:#x})", state());
        }
        if std::mem::take(&mut self.fallback) {
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
            info!("power", "released the older method");
        }
        if std::mem::take(&mut self.paused) {
            if let Err(e) = windows_screensaver(true) {
                error!("power", "Windows screensaver could not be turned back on: {e}");
            }
        }
    }
}

impl Drop for Power {
    fn drop(&mut self) {
        self.let_go();
    }
}

fn request() -> windows::core::Result<HANDLE> {
    let mut why = super::gfx::wide("Wakeisle is keeping the screen on");
    let ctx = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(why.as_mut_ptr()) } };
    unsafe {
        let h = PowerCreateRequest(&ctx)?;
        let set = PowerSetRequest(h, PowerRequestDisplayRequired).and_then(|_| PowerSetRequest(h, PowerRequestSystemRequired));
        if let Err(e) = set {
            let _ = CloseHandle(h);
            return Err(e);
        }
        Ok(h)
    }
}

/// What Windows currently believes is required, across all programs.
pub fn state() -> u32 {
    let mut s = 0u32;
    unsafe {
        let _ = CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut s as *mut _ as *mut c_void), 4);
    }
    s
}

/// Only changes the running session. The user's saved setting is never written.
fn windows_screensaver(on: bool) -> windows::core::Result<()> {
    let mark = sys::paused_mark();
    if !on {
        let _ = mark.parent().map(fs::create_dir_all);
        if let Err(e) = fs::write(&mark, "Wakeisle paused the Windows screensaver and will turn it back on.") {
            warn!("power", "could not write the recovery mark: {e}");
        }
    }
    let r = unsafe { SystemParametersInfoW(SPI_SETSCREENSAVEACTIVE, on as u32, None, NOT_SAVED) };
    if r.is_ok() {
        debug!("power", "Windows screensaver {}", if on { "restored" } else { "paused" });
    }
    if on || r.is_err() {
        let _ = fs::remove_file(mark);
    }
    r
}
