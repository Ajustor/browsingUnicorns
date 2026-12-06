//! Whether the desktop asks for dark colors, handed to the pages
//! (`prefers-color-scheme`) and to the window's own panels.
//!
//! WebView2 and WKWebView follow the system by themselves. WebKitGTK only
//! reads GTK's settings (a theme named `…-dark`, or
//! `gtk-application-prefer-dark-theme`), which GNOME's and KDE's dark
//! mode no longer set: the desktop says it through the XDG portal's
//! `org.freedesktop.appearance color-scheme`. And winit tells no theme on
//! X11, where the window is. On Linux the portal is read here, GTK is told,
//! and the window reads [`dark`].

use std::sync::atomic::{AtomicU8, Ordering};

/// 0: not known; 1: light; 2: dark.
static STATE: AtomicU8 = AtomicU8::new(0);

fn store(dark: Option<bool>) {
    STATE.store(
        match dark {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        },
        Ordering::Relaxed,
    );
}

/// Whether the desktop asks for dark colors, as read by [`follow`]
/// (`None`: not known here, the window follows its toolkit).
pub fn dark() -> Option<bool> {
    match STATE.load(Ordering::Relaxed) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// The portal's `color-scheme` (1: prefers dark, 2: prefers light, 0: no
/// preference), else the GTK theme's name.
#[cfg_attr(not(all(target_os = "linux", feature = "desktop")), allow(dead_code))]
fn dark_of(scheme: Option<u32>, theme_name: Option<&str>) -> Option<bool> {
    match scheme {
        Some(1) => Some(true),
        Some(2) => Some(false),
        _ => theme_name.map(|name| name.to_ascii_lowercase().ends_with("-dark")),
    }
}

/// Reads the desktop's preference, tells GTK (the pages follow), and
/// follows its changes. On GTK's thread, once GTK is initialised.
#[cfg(all(target_os = "linux", feature = "desktop"))]
pub fn follow() {
    use gtk::gio::{self, BusType, DBusCallFlags, DBusSignalFlags};
    use gtk::glib::{self, ToVariant};
    use gtk::prelude::*;

    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    /// The number in a value, however deep the portal wrapped it (older
    /// ones answer `Read` with a variant in a variant).
    fn number(value: &glib::Variant) -> Option<u32> {
        let mut value = value.clone();
        for _ in 0..4 {
            if let Some(n) = value.get::<u32>() {
                return Some(n);
            }
            value = match value.as_variant() {
                Some(inner) => inner,
                None if value.n_children() == 1 => value.child_value(0),
                None => return None,
            };
        }
        None
    }

    fn apply(scheme: Option<u32>) {
        let Some(settings) = gtk::Settings::default() else {
            return;
        };
        // Our own setting aside: the theme's name says what the user chose.
        let name = settings.gtk_theme_name();
        let dark = dark_of(scheme, name.as_deref());
        log::info!("desktop colors: {dark:?} (portal {scheme:?}, theme {name:?})");
        store(dark);
        // Without the portal, GTK's own settings stay as the user made them.
        if scheme.is_some() {
            settings.set_gtk_application_prefer_dark_theme(dark == Some(true));
        }
    }

    let bus = match gio::bus_get_sync(BusType::Session, gio::Cancellable::NONE) {
        Ok(bus) => bus,
        Err(e) => {
            log::info!("desktop colors: no session bus ({e})");
            return apply(None);
        }
    };
    let read = bus.call_sync(
        Some(PORTAL),
        PATH,
        SETTINGS,
        "Read",
        Some(&(NAMESPACE, KEY).to_variant()),
        None,
        DBusCallFlags::NONE,
        1000,
        gio::Cancellable::NONE,
    );
    apply(read.ok().as_ref().and_then(number));
    bus.signal_subscribe(
        Some(PORTAL),
        Some(SETTINGS),
        Some("SettingChanged"),
        Some(PATH),
        Some(NAMESPACE),
        DBusSignalFlags::NONE,
        |_, _, _, _, _, parameters| {
            // (namespace, key, value)
            if parameters.n_children() == 3
                && parameters.child_value(1).get::<String>().as_deref() == Some(KEY)
            {
                apply(number(&parameters.child_value(2)));
            }
        },
    );
}

/// The system's own web views follow it by themselves.
#[cfg(not(all(target_os = "linux", feature = "desktop")))]
pub fn follow() {
    store(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_portal_first_then_the_theme_name() {
        assert_eq!(dark_of(Some(1), Some("Adwaita")), Some(true));
        assert_eq!(dark_of(Some(2), Some("Adwaita-dark")), Some(false));
        assert_eq!(dark_of(Some(0), Some("Adwaita-dark")), Some(true));
        assert_eq!(dark_of(None, Some("Breeze")), Some(false));
        assert_eq!(dark_of(Some(0), None), None);
    }
}
