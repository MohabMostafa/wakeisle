//! Everything specific to Windows: start-up, windows and messages.

mod app;
mod edit;
mod gfx;
mod power;
mod session;
mod snapshot;
mod sys;
mod tray;
mod watch;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::OnceLock;

use windows::core::{w, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ValidateRect;
use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{error, info, logging, warn};

pub const WM_TRAY: u32 = WM_APP + 1;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    Show,
    Start,
    Stop,
    Screensaver,
    Quit,
}
const CMDS: [Cmd; 5] = [Cmd::Show, Cmd::Start, Cmd::Stop, Cmd::Screensaver, Cmd::Quit];

/// Window messages become events in a queue, and are handled after the message returns. That way
/// Windows can call into us at any moment without the app being caught half way through a change.
#[derive(Clone, Copy, Debug)]
pub enum Ev {
    Move(i32, i32),
    Leave,
    Down(i32, i32),
    Up(i32, i32),
    CaptureLost,
    Wheel(f32),
    Key(u16),
    Tray(u32),
    Menu,
    Explorer,
    Display,
    Lock(bool),
    Sleep(bool),
    EditChanged,
    EditDone,
    SaverMove,
    SaverPress,
    Command(Cmd),
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static HAND: Cell<bool> = const { Cell::new(false) };
}
static MESSAGES: OnceLock<(u32, u32)> = OnceLock::new();

pub fn post(e: Ev) {
    QUEUE.with_borrow_mut(|q| {
        // Only the latest position matters.
        if let (Ev::Move(..), Some(Ev::Move(..))) = (e, q.back()) {
            q.pop_back();
        }
        q.push_back(e)
    });
}
pub fn drain() -> VecDeque<Ev> {
    QUEUE.take()
}
pub fn set_hand(on: bool) {
    HAND.set(on);
}
pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None) }.unwrap_or_default().into()
}
pub fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

unsafe extern "system" fn island(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    let xy = || ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
    let (command, explorer) = *MESSAGES.get().unwrap_or(&(0, 0));
    match m {
        WM_MOUSEMOVE => {
            app::track_leave(h);
            let p = xy();
            post(Ev::Move(p.0, p.1));
        }
        WM_MOUSELEAVE => post(Ev::Leave),
        WM_LBUTTONDOWN => {
            let p = xy();
            post(Ev::Down(p.0, p.1));
        }
        WM_LBUTTONUP => {
            let p = xy();
            post(Ev::Up(p.0, p.1));
        }
        WM_CAPTURECHANGED => post(Ev::CaptureLost),
        WM_RBUTTONUP => post(Ev::Menu),
        WM_MOUSEWHEEL => post(Ev::Wheel((wp.0 >> 16) as i16 as f32 / 120.0)),
        WM_KEYDOWN => post(Ev::Key(wp.0 as u16)),
        // Clicking the island must never take focus from the app in front.
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => unsafe {
            SetCursor(LoadCursorW(None, if HAND.get() { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        },
        WM_TRAY => post(Ev::Tray(l.0 as u32)),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => post(Ev::Display),
        WM_WTSSESSION_CHANGE => match wp.0 as u32 {
            7 => post(Ev::Lock(true)),
            8 => post(Ev::Lock(false)),
            _ => {}
        },
        WM_POWERBROADCAST => {
            match wp.0 as u32 {
                4 => post(Ev::Sleep(true)),
                18 => post(Ev::Sleep(false)),
                _ => {}
            }
            return LRESULT(1);
        }
        WM_ENDSESSION if wp.0 != 0 => {
            info!("app", "Windows is signing out or shutting down");
            let _ = std::fs::remove_file(sys::paused_mark());
        }
        WM_CLOSE => post(Ev::Command(Cmd::Quit)),
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(h), None) };
        }
        _ if m == command && m != 0 => post(Ev::Command(*CMDS.get(wp.0).unwrap_or(&Cmd::Show))),
        _ if m == explorer && m != 0 => post(Ev::Explorer),
        _ => return unsafe { DefWindowProcW(h, m, wp, l) },
    }
    LRESULT(0)
}

unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, wp, l) }
}

unsafe extern "system" fn crashed(p: *const EXCEPTION_POINTERS) -> i32 {
    unsafe {
        if let Some(r) = p.as_ref().and_then(|p| p.ExceptionRecord.as_ref()) {
            let base = instance().0 as usize;
            // The offset can be turned into a source line with the symbols of that release.
            error!("crash", "code {:#010x} at offset {:#x}", r.ExceptionCode.0, (r.ExceptionAddress as usize).wrapping_sub(base));
        }
    }
    0
}

fn on_panic(i: &std::panic::PanicHookInfo) {
    let at = i.location().map_or("?".into(), |l| format!("{}:{}", l.file(), l.line()));
    let what = i.payload().downcast_ref::<&str>().map(|s| s.to_string()).or(i.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
    error!("crash", "{what} at {at}");
    let text = format!(
        "Wakeisle ran into a problem and has to close.\n\nDetails were saved in:\n{}\n\nPlease attach that file when you report it.",
        sys::log_folder().join(logging::FILE).display()
    );
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), w!("Wakeisle"), MB_OK | MB_ICONERROR);
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a == s);
    if let Some(i) = args.iter().position(|a| a == "--snapshot") {
        if let Err(e) = snapshot::run(args.get(i + 1).map_or(".", |s| s)) {
            let _ = std::fs::write(format!("{}/error.txt", args.get(i + 1).map_or(".", |s| s)), e.to_string());
            std::process::exit(1);
        }
        return;
    }
    let cmd = [("--start", Cmd::Start), ("--stop", Cmd::Stop), ("--screensaver", Cmd::Screensaver), ("--quit", Cmd::Quit)].into_iter().find(|c| has(c.0)).map(|c| c.1);

    unsafe {
        let ids = (RegisterWindowMessageW(w!("WakeisleCommand")), RegisterWindowMessageW(w!("TaskbarCreated")));
        let _ = MESSAGES.set(ids);
        // Only one Wakeisle runs. A second start hands its request to the first and leaves.
        let mut mutex = CreateMutexW(None, false, w!("Local\\WakeisleRunning"));
        let mut other = mutex.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS;
        // After a hang, the one that hung is still about to go.
        for _ in 0..if has("--recovered") { 100 } else { 0 } {
            if !other {
                break;
            }
            if let Ok(m) = mutex {
                let _ = CloseHandle(m);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            mutex = CreateMutexW(None, false, w!("Local\\WakeisleRunning"));
            other = mutex.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS;
        }
        if other {
            if let Ok(h) = FindWindowW(w!("WakeisleIsland"), None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let n = CMDS.iter().position(|c| *c == cmd.unwrap_or(Cmd::Show)).unwrap_or(0);
                let _ = PostMessageW(Some(h), ids.0, WPARAM(n), LPARAM(0));
            }
            return;
        }
    }
    if matches!(cmd, Some(Cmd::Stop | Cmd::Quit)) {
        return;
    }

    let logs = sys::log_folder();
    let logged = logging::init(&logs);
    std::panic::set_hook(Box::new(on_panic));
    unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
    info!(
        "app",
        "---- Wakeisle {} ({}) on Windows {}{} ----",
        env!("CARGO_PKG_VERSION"),
        env!("WAKEISLE_COMMIT"),
        sys::windows_version(),
        if has("--autostart") {
            ", started with Windows"
        } else if has("--recovered") {
            ", started again after a hang"
        } else {
            ""
        }
    );
    let _ = logged;
    let cfg = app::read_settings();
    logging::set_verbose(cfg.verbose || has("--debug"));
    power::Power::recover();
    watch::REHEARSE.store(has("--test-hang"), std::sync::atomic::Ordering::Relaxed);
    watch::begin();

    unsafe {
        for (name, f) in [(w!("WakeisleIsland"), island as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("WakeisleShade"), plain)] {
            let c = WNDCLASSW { lpfnWndProc: Some(f), hInstance: instance(), lpszClassName: name, ..Default::default() };
            if RegisterClassW(&c) == 0 {
                warn!("app", "a window class was not registered: {:?}", GetLastError());
            }
        }
    }
    edit::register();
    session::register();

    match app::App::new(cfg) {
        Ok(mut a) => {
            if let Some(c) = cmd {
                a.command(c);
            }
            a.run();
            info!("app", "bye");
        }
        Err(e) => {
            error!("app", "could not start: {e}");
            let text = format!("Wakeisle could not start.\n\n{e}\n\nDetails are in:\n{}", logs.join(logging::FILE).display());
            unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Wakeisle"), MB_OK | MB_ICONERROR) };
            std::process::exit(1);
        }
    }
}
