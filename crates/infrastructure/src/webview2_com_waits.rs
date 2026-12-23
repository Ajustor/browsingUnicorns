//! Whether the UI thread runs inside one of WebView2's waits.
//!
//! WebView2 makes calls to its browser process from its own messages (a
//! tab hidden while it loads), and waits on them dispatching the window
//! messages: egui can draw a frame in there. A web view made in that frame
//! never comes (WebView2 makes it once the call it waits on is over, which
//! waits on that frame): the whole browser hangs. The waits are COM's
//! (combase, ole32) or WebView2's own (its `EmbeddedBrowserWebView.dll`,
//! loaded in the browser); making a view waits too, dispatching messages
//! (`webview2_com::wait_with_pump`).
//!
//! A new tab opened in such a frame hangs it as a woken one does, and tabs
//! were closed and shown there too (a text field of the page with the
//! keyboard makes WebView2 wait on Windows' touch keyboard, TabTip):
//! [`keep_frames_out`] draws no frame there at all.

use std::cell::Cell;

use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{RDW_INTERNALPAINT, RedrawWindow};
use windows::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW, GetModuleHandleW,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, KillTimer, SetTimer, WM_NCDESTROY, WM_PAINT, WM_TIMER,
};
use windows_core::{PCWSTR, w};

thread_local! {
    /// A view is being made further down the stack.
    static MAKING_VIEW: Cell<bool> = const { Cell::new(false) };
}

/// Marks a view being made until dropped.
pub struct MakingView(bool);

impl MakingView {
    pub fn start() -> Self {
        Self(MAKING_VIEW.replace(true))
    }
}

impl Drop for MakingView {
    fn drop(&mut self) {
        MAKING_VIEW.set(self.0);
    }
}

/// Whether a wait of COM or WebView2, or the making of a view, is under the
/// caller on the stack.
pub fn inside_com_wait() -> bool {
    if MAKING_VIEW.get() {
        return true;
    }
    let waiting: Vec<HMODULE> = [
        w!("combase.dll"),
        w!("ole32.dll"),
        w!("EmbeddedBrowserWebView.dll"),
    ]
    .into_iter()
    .filter_map(|name| unsafe { GetModuleHandleW(name) }.ok())
    .collect();
    if waiting.is_empty() {
        return false;
    }
    let mut frames = [std::ptr::null_mut(); 512];
    // Safety: the slice is the buffer, its length the number of frames.
    let count = unsafe { RtlCaptureStackBackTrace(1, &mut frames, None) };
    frames[..usize::from(count)].iter().any(|&address| {
        let mut module = HMODULE::default();
        // Safety: an address only looked up, the module's count unchanged.
        unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                PCWSTR(address.cast()),
                &mut module,
            )
        }
        .is_ok()
            && waiting.contains(&module)
    })
}

/// The subclass, and its timer, on the browser's window.
const LATER_FRAME: usize = 0x4255_4652;

/// How long after a frame kept out of a wait the window asks for it again.
const LATER_FRAME_MS: u32 = 10;

/// Draws no frame of `window` inside a wait: it comes once out of it, what
/// the window showed staying until then.
pub fn keep_frames_out(window: HWND) {
    // Safety: a window of this thread; the procedure is static and removes
    // itself with the window.
    if !unsafe { SetWindowSubclass(window, Some(later_frame), LATER_FRAME, 0) }.as_bool() {
        log::warn!("frames may be drawn inside WebView2's waits");
    }
}

unsafe extern "system" fn later_frame(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // Safety: called by Windows with the message of a live window.
    unsafe {
        match message {
            // Without a timer, drawn now rather than never.
            WM_PAINT
                if inside_com_wait()
                    && SetTimer(Some(window), LATER_FRAME, LATER_FRAME_MS, None) != 0 =>
            {
                // Marks it as painted: asked for again at once, it would
                // keep the wait busy.
                return DefWindowProcW(window, message, wparam, lparam);
            }
            WM_TIMER if wparam.0 == LATER_FRAME => {
                let _ = KillTimer(Some(window), LATER_FRAME);
                let _ = RedrawWindow(Some(window), None, None, RDW_INTERNALPAINT);
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(window, Some(later_frame), LATER_FRAME);
            }
            _ => {}
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GWLP_WNDPROC, MSG, PM_REMOVE,
        PeekMessageW, SetWindowLongPtrW, WINDOW_EX_STYLE, WS_POPUP, WS_VISIBLE,
    };

    use super::*;

    thread_local! {
        static FRAMES: Cell<u32> = const { Cell::new(0) };
    }

    unsafe extern "system" fn count_frames(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if m == WM_PAINT {
            FRAMES.set(FRAMES.get() + 1);
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    /// Dispatches the window's messages for `ms`; the frames drawn.
    fn frames_in(ms: u64) -> u32 {
        FRAMES.set(0);
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        FRAMES.get()
    }

    #[test]
    fn a_frame_asked_for_inside_a_wait_is_drawn_after_it() {
        unsafe {
            let style = WS_POPUP | WS_VISIBLE;
            let none = WINDOW_EX_STYLE::default();
            let window = CreateWindowExW(
                none,
                w!("STATIC"),
                None,
                style,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let count = count_frames as unsafe extern "system" fn(_, _, _, _) -> _;
            SetWindowLongPtrW(window, GWLP_WNDPROC, count as usize as isize);
            keep_frames_out(window);
            let _ = RedrawWindow(Some(window), None, None, RDW_INTERNALPAINT);
            assert!(frames_in(50) > 0, "drawn as usual");
            {
                let _wait = MakingView::start();
                let _ = RedrawWindow(Some(window), None, None, RDW_INTERNALPAINT);
                assert_eq!(frames_in(100), 0, "none inside the wait");
            }
            assert!(frames_in(100) > 0, "the frame kept out comes after");
            assert_eq!(frames_in(50), 0, "once");
            let _ = DestroyWindow(window);
        }
    }

    #[test]
    fn a_view_being_made_counts_as_a_wait() {
        assert!(!inside_com_wait());
        {
            let _outer = MakingView::start();
            {
                let _inner = MakingView::start();
                assert!(inside_com_wait());
            }
            assert!(inside_com_wait(), "the outer one still makes its view");
        }
        assert!(!inside_com_wait());
    }
}
