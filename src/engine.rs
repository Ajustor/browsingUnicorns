//! The desktop's web engine (wry: WebView2, WebKit).

/// The engine the window runs; the window uses it through
/// [`application::ports::WebEngine`] and
/// [`application::ports::DesktopEngine`].
pub type Engine = infrastructure::WryEngine;
