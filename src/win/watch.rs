//! Notices when a screensaver hangs. It covers every screen, so the whole PC would seem frozen.

use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use super::sys;
use crate::{error, logging, pulse, warn};

/// Seconds without any progress. Restarting the graphics after sleep may take a few.
const LIMIT: u32 = 8;

/// A screensaver covers the screens, and the screen is being kept on.
static COVERED: AtomicBool = AtomicBool::new(false);
static AWAKE: AtomicBool = AtomicBool::new(false);
/// Hang on purpose, to test all this.
pub static REHEARSE: AtomicBool = AtomicBool::new(false);

pub fn covered(on: bool, awake: bool) {
    COVERED.store(on, Ordering::Relaxed);
    AWAKE.store(awake, Ordering::Relaxed);
}

/// Starts watching. Both threads exist from the beginning, as a process that hangs may be unable to
/// start new ones.
pub fn begin() {
    let (ask, asked) = channel::<()>();
    let (tell, told) = channel::<()>();
    let restart = move || {
        if asked.recv().is_ok() {
            start_again();
            let _ = tell.send(());
        }
    };
    let watch = move || {
        let (mut last, mut still) = (0, 0);
        loop {
            // Counting naps instead of reading a clock: while the PC sleeps, this does too.
            std::thread::sleep(Duration::from_secs(1));
            let (beat, step) = pulse::read();
            still = if beat == last && COVERED.load(Ordering::Relaxed) { still + 1 } else { 0 };
            last = beat;
            if still < LIMIT {
                continue;
            }
            error!("watch", "the screensaver hung for {still}s while {step} ({} MB of memory), starting Wakeisle again", sys::memory());
            let _ = ask.send(());
            let _ = told.recv_timeout(Duration::from_secs(3));
            // An ordinary exit would wait for the locks of the thread that hangs.
            unsafe {
                let _ = TerminateProcess(GetCurrentProcess(), 1);
            }
        }
    };
    for r in [std::thread::Builder::new().name("restart".into()).spawn(restart), std::thread::Builder::new().name("watch".into()).spawn(watch)] {
        if let Err(e) = r {
            warn!("watch", "nobody will notice if the screensaver hangs: {e}");
        }
    }
}

fn start_again() {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(exe);
    c.arg("--recovered");
    if AWAKE.load(Ordering::Relaxed) {
        c.arg("--start");
    }
    if logging::verbose() {
        c.arg("--debug");
    }
    const DETACHED_PROCESS: u32 = 8;
    if let Err(e) = c.creation_flags(DETACHED_PROCESS).spawn() {
        warn!("watch", "Wakeisle could not start again: {e}");
    }
}
