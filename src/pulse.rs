//! What the app is doing right now, for the watch that notices when it hangs.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Step {
    Messages,
    Scene,
    World,
    Present,
    Refresh,
}

static STEP: AtomicU8 = AtomicU8::new(0);
static BEATS: AtomicU32 = AtomicU32::new(0);

/// Called whenever the next step begins.
pub fn at(s: Step) {
    STEP.store(s as u8, Ordering::Relaxed);
    BEATS.fetch_add(1, Ordering::Relaxed);
}

/// A number that keeps changing while all is well, and what was begun last.
pub fn read() -> (u32, &'static str) {
    let what = ["handling messages", "drawing the scene", "building the world", "handing the picture to the graphics card", "waiting for the next screen refresh"];
    (BEATS.load(Ordering::Relaxed), what[STEP.load(Ordering::Relaxed) as usize % what.len()])
}
