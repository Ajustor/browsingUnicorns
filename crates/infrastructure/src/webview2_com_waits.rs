//! Whether the UI thread runs inside a COM wait.
//!
//! WebView2 makes calls to its browser process from its own messages (a
//! tab hidden while it loads), and waits on them dispatching the window
//! messages: egui can draw a frame in there. A web view made in that frame
//! never comes (WebView2 makes it once the call it waits on is over, which
//! waits on that frame): the whole browser hangs.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleHandleExW, GetModuleHandleW,
};
use windows_core::{PCWSTR, w};

/// Whether a COM wait (combase's, ole32's) is under the caller on the stack.
pub fn inside_com_wait() -> bool {
    let com: Vec<HMODULE> = [w!("combase.dll"), w!("ole32.dll")]
        .into_iter()
        .filter_map(|name| unsafe { GetModuleHandleW(name) }.ok())
        .collect();
    if com.is_empty() {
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
            && com.contains(&module)
    })
}
