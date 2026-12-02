//! Windows: notifications. WebView2 asks the user itself for the camera,
//! the microphone or the location, but refuses notifications without a
//! word unless the browser answers: the user is asked, through the
//! presentation, and the answer kept for the site for this run.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use application::ports::{EngineEvent, PermissionKind};
use domain::{TabId, WebAddress};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY, ICoreWebView2Deferral,
    ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2PermissionRequestedEventArgs3,
};
use webview2_com::{PermissionRequestedEventHandler, take_pwstr};
use windows_core::{Interface, PWSTR};
use wry::{WebView, WebViewExtWindows};

type Waiting = (
    ICoreWebView2PermissionRequestedEventArgs,
    ICoreWebView2Deferral,
    String,
    PermissionKind,
);

/// The requests waiting for the user, and the answers given, by site.
#[derive(Default)]
pub struct Permissions {
    next: u64,
    waiting: HashMap<u64, Waiting>,
    answered: HashMap<(String, PermissionKind), bool>,
}

impl Permissions {
    pub fn answer(&mut self, id: u64, allow: bool) {
        let Some((args, deferral, host, kind)) = self.waiting.remove(&id) else {
            return;
        };
        if let Err(e) =
            unsafe { settle(&args, allow) }.and_then(|()| unsafe { deferral.Complete() })
        {
            log::warn!("permission answer: {e}");
        }
        self.answered.insert((host, kind), allow);
    }
}

unsafe fn settle(
    args: &ICoreWebView2PermissionRequestedEventArgs,
    allow: bool,
) -> windows_core::Result<()> {
    // Kept for this run only, as the bar says: not in the profile.
    if let Ok(args) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
        let _ = unsafe { args.SetSavesInProfile(false) };
    }
    unsafe {
        args.SetState(if allow {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        })
    }
}

/// Asks the user, through `emit`, before `tab`'s page shows notifications.
pub fn attach(
    view: &WebView,
    tab: TabId,
    permissions: Rc<RefCell<Permissions>>,
    emit: impl Fn(EngineEvent) + 'static,
) -> windows_core::Result<()> {
    let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
        unsafe { args.PermissionKind(&mut kind)? };
        // The others: WebView2's own prompt.
        if kind != COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
            return Ok(());
        }
        let kind = PermissionKind::Notifications;
        let mut uri = PWSTR::null();
        unsafe { args.Uri(&mut uri)? };
        let host = WebAddress::parse(&take_pwstr(uri))
            .ok()
            .and_then(|a| a.host().map(str::to_owned))
            .unwrap_or_default();
        let mut state = permissions.borrow_mut();
        if let Some(&allow) = state.answered.get(&(host.clone(), kind)) {
            return unsafe { settle(&args, allow) };
        }
        let deferral = unsafe { args.GetDeferral()? };
        state.next += 1;
        let id = state.next;
        state
            .waiting
            .insert(id, (args, deferral, host.clone(), kind));
        drop(state);
        emit(EngineEvent::PermissionRequested {
            id,
            tab,
            host,
            kind,
        });
        Ok(())
    }));
    let mut token = 0;
    unsafe { view.webview().add_PermissionRequested(&handler, &mut token) }
}
