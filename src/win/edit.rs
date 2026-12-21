//! The message field. A real Windows text box placed exactly over the drawn one, so typing,
//! right-to-left scripts, input methods, clipboard and undo all behave as expected.

use std::cell::Cell;

use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{EM_LIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::{instance, post, sys, Ev};
use crate::config::MAX_MESSAGE;

const BACK: COLORREF = COLORREF(0x1e1b1b);
const INK: COLORREF = COLORREF(0xf7f5f5);

thread_local! {
    static OLD: Cell<WNDPROC> = const { Cell::new(None) };
    static BRUSH: HBRUSH = unsafe { CreateSolidBrush(BACK) };
}

pub struct Edit {
    host: HWND,
    text: HWND,
    font: HFONT,
}

impl Edit {
    pub fn new(owner: HWND, r: RECT, scale: f32, value: &str) -> Result<Edit> {
        unsafe {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let host = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                w!("WakeisleEdit"),
                w!("Wakeisle message"),
                WS_POPUP,
                r.left,
                r.top,
                w,
                h,
                Some(owner),
                None,
                Some(instance()),
                None,
            )?;
            let text = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("EDIT"),
                &HSTRING::from(value),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                w,
                h,
                Some(host),
                None,
                Some(instance()),
                None,
            )?;
            let font =
                CreateFontW(-(13.0 * scale).round() as i32, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            SendMessageW(text, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(0)));
            SendMessageW(text, EM_LIMITTEXT, Some(WPARAM(MAX_MESSAGE)), None);
            SendMessageW(text, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
            let old = SetWindowLongPtrW(text, GWLP_WNDPROC, keys as *const () as isize);
            OLD.set(std::mem::transmute::<isize, WNDPROC>(old));
            let _ = ShowWindow(host, SW_SHOW);
            sys::take_focus(host);
            let _ = SetFocus(Some(text));
            Ok(Edit { host, text, font })
        }
    }
    pub fn value(&self) -> String {
        let mut b = [0u16; 256];
        let n = unsafe { GetWindowTextW(self.text, &mut b) } as usize;
        String::from_utf16_lossy(&b[..n])
    }
}

impl Drop for Edit {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.host);
            let _ = DeleteObject(self.font.into());
        }
    }
}

unsafe extern "system" fn keys(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match (m, wp.0) {
        (WM_KEYDOWN, 9 | 13 | 27) => {
            post(Ev::EditDone);
            LRESULT(0)
        }
        // Swallow the characters too, or Windows beeps.
        (WM_CHAR, 9 | 13 | 27) => LRESULT(0),
        _ => unsafe { CallWindowProcW(OLD.get(), h, m, wp, l) },
    }
}

unsafe extern "system" fn host(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CTLCOLOREDIT => unsafe {
            let dc = HDC(wp.0 as *mut _);
            SetTextColor(dc, INK);
            SetBkColor(dc, BACK);
            LRESULT(BRUSH.with(|b| b.0) as isize)
        },
        WM_COMMAND => {
            match (wp.0 >> 16) as u32 {
                EN_CHANGE => post(Ev::EditChanged),
                EN_KILLFOCUS => post(Ev::EditDone),
                _ => {}
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, wp, l) },
    }
}

pub fn register() {
    unsafe {
        let c = WNDCLASSW {
            lpfnWndProc: Some(host),
            hInstance: instance(),
            lpszClassName: w!("WakeisleEdit"),
            hbrBackground: BRUSH.with(|b| *b),
            hCursor: LoadCursorW(None, IDC_IBEAM).unwrap_or_default(),
            lpszMenuName: PCWSTR::null(),
            ..Default::default()
        };
        RegisterClassW(&c);
    }
}
