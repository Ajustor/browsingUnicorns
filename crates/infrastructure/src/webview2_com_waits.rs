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

use std::cell::Cell;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW, GetModuleHandleW,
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

#[cfg(test)]
mod tests {
    use super::*;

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
