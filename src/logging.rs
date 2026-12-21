//! A small rotating log file.
//!
//! Every line reads "2026-12-21 14:03:22.120 INFO  power: ..." so problems can be traced from a
//! single file sent by a user. Never log personal content: no messages, window titles or names.

use std::fmt::Arguments;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const FILE: &str = "wakeisle.log";
const MAX_BYTES: u64 = 512 * 1024;
const KEEP: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

struct Logger {
    dir: PathBuf,
    file: Option<File>,
    size: u64,
    max: u64,
    last: String,
    repeats: u32,
}

static LOGGER: Mutex<Option<Logger>> = Mutex::new(None);
static VERBOSE: AtomicBool = AtomicBool::new(false);

impl Logger {
    fn open(dir: &Path, max: u64) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new().create(true).append(true).open(dir.join(FILE))?;
        let size = file.metadata()?.len();
        Ok(Logger { dir: dir.into(), file: Some(file), size, max, last: String::new(), repeats: 0 })
    }
    fn old(&self, n: usize) -> PathBuf {
        self.dir.join(format!("wakeisle.{n}.log"))
    }
    fn rotate(&mut self) {
        self.file = None;
        let _ = fs::remove_file(self.old(KEEP));
        for n in (1..KEEP).rev() {
            let _ = fs::rename(self.old(n), self.old(n + 1));
        }
        let _ = fs::rename(self.dir.join(FILE), self.old(1));
        self.file = OpenOptions::new().create(true).append(true).open(self.dir.join(FILE)).ok();
        self.size = 0;
    }
    fn raw(&mut self, line: &str) {
        if self.size > self.max {
            self.rotate();
        }
        if let Some(f) = &mut self.file {
            let _ = f.write_all(line.as_bytes());
            self.size += line.len() as u64;
        }
    }
    fn write(&mut self, stamp: &str, level: Level, area: &str, text: &str) {
        // A fault that repeats every frame must not flood the file.
        let body = format!("{area}: {text}");
        if body == self.last {
            self.repeats += 1;
            return;
        }
        if self.repeats > 0 {
            let n = std::mem::take(&mut self.repeats);
            self.raw(&format!("{stamp} INFO  log: previous line repeated {n} more times\r\n"));
        }
        let tag = match level {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
        };
        self.raw(&format!("{stamp} {tag} {body}\r\n"));
        self.last = body;
    }
}

pub fn init(dir: &Path) -> std::io::Result<()> {
    let l = Logger::open(dir, MAX_BYTES)?;
    *LOGGER.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    Ok(())
}

pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::Relaxed);
}

pub fn verbose() -> bool {
    VERBOSE.load(Ordering::Relaxed)
}

pub fn write(level: Level, area: &str, args: Arguments) {
    if level == Level::Debug && !verbose() {
        return;
    }
    // try_lock: the crash handler may run while a line is being written.
    if let Ok(mut g) = LOGGER.try_lock() {
        if let Some(l) = g.as_mut() {
            l.write(&stamp(), level, area, &args.to_string());
        }
    }
}

#[cfg(windows)]
fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}
#[cfg(not(windows))]
fn stamp() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{}.{:03}", d.as_secs(), d.subsec_millis())
}

#[macro_export]
macro_rules! error { ($area:expr, $($a:tt)*) => { $crate::logging::write($crate::logging::Level::Error, $area, format_args!($($a)*)) } }
#[macro_export]
macro_rules! warn { ($area:expr, $($a:tt)*) => { $crate::logging::write($crate::logging::Level::Warn, $area, format_args!($($a)*)) } }
#[macro_export]
macro_rules! info { ($area:expr, $($a:tt)*) => { $crate::logging::write($crate::logging::Level::Info, $area, format_args!($($a)*)) } }
#[macro_export]
macro_rules! debug { ($area:expr, $($a:tt)*) => { $crate::logging::write($crate::logging::Level::Debug, $area, format_args!($($a)*)) } }

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wakeisle-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }
    #[test]
    fn rotates_and_keeps_a_limited_history() {
        let d = temp("rotate");
        let mut l = Logger::open(&d, 200).unwrap();
        for i in 0..200 {
            l.write("t", Level::Info, "test", &format!("line {i}"));
        }
        assert!(d.join(FILE).exists());
        assert_eq!(fs::read_dir(&d).unwrap().count(), KEEP + 1);
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn collapses_repeats() {
        let d = temp("repeat");
        let mut l = Logger::open(&d, 10_000).unwrap();
        for _ in 0..500 {
            l.write("t", Level::Error, "draw", "device lost");
        }
        l.write("t", Level::Info, "draw", "recovered");
        let s = fs::read_to_string(d.join(FILE)).unwrap();
        assert_eq!(s.lines().count(), 3);
        assert!(s.contains("repeated 499 more times"));
        let _ = fs::remove_dir_all(&d);
    }
}
