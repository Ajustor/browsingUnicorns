//! Browsing Unicorns: a light and fast web browser.
//!
//! This crate is the presentation layer (egui) and the composition root that
//! wires the infrastructure adapters into the application use cases.
//!
//! Usage: `browsingUnicorns [--profile <id>] [--private | --tab-window |
//! --app <id>] [--geometry=x,y,w,h] [address or search]`

// No console window on Windows, debug builds included. Launched from a
// terminal (`cargo run`), the inherited handles still show the logs.
#![windows_subsystem = "windows"]

mod bootstrap;
mod cli_link;
mod engine;
mod ui;

use updater::AppInfo;

/// What the self-updater needs to know about this app.
pub static APP: AppInfo = AppInfo {
    name: "browsingUnicorns",
    version: env!("CARGO_PKG_VERSION"),
    manifest_url: "https://ajustor.github.io/browsingUnicorns/latest.json",
};

fn main() -> eframe::Result<()> {
    // First, while the process has a single thread (the environment changes).
    let x11 = use_x11();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    updater::cleanup_stale_staging(&APP);

    let mut args = Args::parse(std::env::args().skip(1));
    if args.private {
        args.app = None;
    }
    if bootstrap::hand_over(&args) {
        return Ok(());
    }
    // An installed site's own window; not installed (anymore): the browser.
    let app = bootstrap::web_app(&args);
    if app.is_none() {
        args.app = None;
    }
    // The .app / AppImage puts `browsingUnicorns` on the PATH.
    cli_link::install_in_background();
    // Before the window: every message follows it.
    ui::apply_language(ui::device_language(&bootstrap::language_store()));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(ui::APP_NAME)
        .with_app_id("browsingUnicorns")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([480.0, 320.0])
        .with_icon(window_icon());
    // Its own name, icon and identity: the system groups its windows
    // under its launcher, not the browser's.
    if let Some((app, icon)) = &app {
        infrastructure::webapps::launcher::set_process_app_id(&app.id);
        viewport = viewport
            .with_title(app.name.clone())
            .with_app_id(infrastructure::webapps::launcher::window_class(&app.id))
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([320.0, 240.0]);
        if let Some(icon) = icon
            .as_deref()
            .and_then(|png| eframe::icon_data::from_png_bytes(png).ok())
        {
            viewport = viewport.with_icon(icon);
        }
    }
    // The tab strip is the title bar: it draws the window's buttons (macOS
    // keeps its own, over the strip).
    viewport = if cfg!(target_os = "macos") {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
    } else {
        viewport.with_decorations(false)
    };
    if let Some([x, y, w, h]) = args.geometry {
        viewport = viewport.with_position([x, y]).with_inner_size([w, h]);
    }
    let options = eframe::NativeOptions {
        viewport,
        event_loop_builder: x11_event_loop(x11),
        ..Default::default()
    };
    // A relaunch (an update, a DRM reset) opens the same profile.
    let relaunch_args: Vec<String> = args
        .profile
        .iter()
        .flat_map(|id| ["--profile".to_owned(), id.clone()])
        .chain(
            args.app
                .iter()
                .flat_map(|id| ["--app".to_owned(), id.clone()]),
        )
        .collect();
    let app = app.map(|(app, _)| app);
    let exit_slot = ui::ExitSlot::default();
    let slot = exit_slot.clone();
    eframe::run_native(
        ui::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(bootstrap::build(cc, slot, args, app)?))),
    )?;

    // The window is gone: apply a downloaded update if one was scheduled.
    let action = exit_slot
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some(action) = action
        && let Err(e) = updater::run_exit_action(
            &action,
            &relaunch_args.iter().map(String::as_str).collect::<Vec<_>>(),
        )
    {
        log::error!("could not apply the update ({action:?}): {e}");
    }
    Ok(())
}

/// The command line.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    /// `--profile <id>`: the profile to run (the default one otherwise).
    pub profile: Option<String>,
    /// `--private`: a private window, which leaves nothing behind.
    pub private: bool,
    /// `--tab-window`: a tab moved to its own window, the profile being
    /// open in another one.
    pub tab_window: bool,
    /// `--app <id>`: an installed site's own window (its launcher's), the
    /// profile being open in another one or not.
    pub app: Option<String>,
    /// `--geometry=x,y,w,h`: where the window opens, in points.
    pub geometry: Option<[f32; 4]>,
    /// An address or a search to open (a terminal, the OS opening a link).
    pub start_page: Option<String>,
}

impl Args {
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut args = args.peekable();
        let mut parsed = Self::default();
        while let Some(arg) = args.next() {
            if arg == "--profile" {
                // Without a value (the next option, or nothing): none.
                parsed.profile = args.next_if(|value| !value.starts_with("--"));
                if parsed.profile.is_none() {
                    log::warn!("--profile without a profile: ignored");
                }
            } else if let Some(id) = arg.strip_prefix("--profile=") {
                parsed.profile = Some(id.to_owned());
            } else if arg == "--app" {
                parsed.app = args.next_if(|value| !value.starts_with("--"));
            } else if let Some(id) = arg.strip_prefix("--app=") {
                parsed.app = Some(id.to_owned());
            } else if arg == "--private" {
                parsed.private = true;
            } else if arg == "--tab-window" {
                parsed.tab_window = true;
            } else if let Some(g) = arg.strip_prefix("--geometry=") {
                parsed.geometry = parse_geometry(g);
            } else if arg.starts_with("--") {
                // An option of another version, or mistyped: not a search.
                log::warn!("unknown option {arg}: ignored");
            } else if parsed.start_page.is_none() {
                parsed.start_page = Some(arg);
            }
        }
        parsed
    }
}

/// `x,y,w,h`; `None` unless four numbers with a positive size.
fn parse_geometry(text: &str) -> Option<[f32; 4]> {
    let values: Vec<f32> = text
        .split(',')
        .map(|v| v.trim().parse().ok())
        .collect::<Option<_>>()?;
    let geometry: [f32; 4] = values.try_into().ok()?;
    (geometry[2] > 0.0 && geometry[3] > 0.0).then_some(geometry)
}

/// Title bar and taskbar icon (the .exe's own icon comes from build.rs).
/// Linux: the web view (WebKitGTK through wry) attaches only to an X11
/// window, so under Wayland the window opens on XWayland and GTK follows.
/// Without an X server (no `DISPLAY`), it stays on the default.
fn use_x11() -> bool {
    if !cfg!(target_os = "linux") || std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    if std::env::var_os("GDK_BACKEND").is_none() {
        // SAFETY: called first thing in `main`, before any other thread.
        unsafe { std::env::set_var("GDK_BACKEND", "x11") };
    }
    true
}

/// The window on X11 (see [`use_x11`]); `None`: winit's own choice.
#[cfg(target_os = "linux")]
fn x11_event_loop(x11: bool) -> Option<eframe::EventLoopBuilderHook> {
    x11.then(|| -> eframe::EventLoopBuilderHook {
        Box::new(|builder| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11();
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn x11_event_loop(_x11: bool) -> Option<eframe::EventLoopBuilderHook> {
    None
}

fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("assets/icon.png is a valid PNG")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Args {
        Args::parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn profile_and_address() {
        assert_eq!(parse(&[]), Args::default());
        assert_eq!(
            parse(&["https://example.com/"]).start_page.as_deref(),
            Some("https://example.com/")
        );
        let args = parse(&["--profile", "work", "example.com"]);
        assert_eq!(args.profile.as_deref(), Some("work"));
        assert_eq!(args.start_page.as_deref(), Some("example.com"));
        assert_eq!(parse(&["--profile=home"]).profile.as_deref(), Some("home"));
    }

    #[test]
    fn tab_window() {
        let args = parse(&["--tab-window", "--geometry=10,-20,800,600", "a.com"]);
        assert!(args.tab_window && !args.private);
        assert_eq!(args.geometry, Some([10.0, -20.0, 800.0, 600.0]));
        assert_eq!(args.start_page.as_deref(), Some("a.com"));
        assert_eq!(parse(&["--geometry=1,2,0,4"]).geometry, None);
        assert_eq!(parse(&["--geometry=1,2,3"]).geometry, None);
    }

    #[test]
    fn app_window() {
        let args = parse(&["--profile", "work", "--app", "0123456789abcdef"]);
        assert_eq!(args.app.as_deref(), Some("0123456789abcdef"));
        assert_eq!(args.profile.as_deref(), Some("work"));
        assert_eq!(args.start_page, None);
        let args = parse(&["--app=0123456789abcdef", "https://a.com/x"]);
        assert_eq!(args.app.as_deref(), Some("0123456789abcdef"));
        assert_eq!(args.start_page.as_deref(), Some("https://a.com/x"));
        assert_eq!(parse(&["--app", "--private"]).app, None);
    }

    #[test]
    fn private_window() {
        assert!(!parse(&["example.com"]).private);
        let args = parse(&["--profile", "work", "--private", "example.com"]);
        assert!(args.private);
        assert_eq!(args.profile.as_deref(), Some("work"));
        assert_eq!(args.start_page.as_deref(), Some("example.com"));
    }

    #[test]
    fn unknown_options_are_not_searched() {
        assert_eq!(parse(&["--foo"]), Args::default());
        assert_eq!(
            parse(&["--foo", "a.com"]).start_page.as_deref(),
            Some("a.com")
        );
        let args = parse(&["--profile", "--private"]);
        assert_eq!(args.profile, None);
        assert!(args.private);
        assert_eq!(parse(&["--profile"]), Args::default());
    }
}
