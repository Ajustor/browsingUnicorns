//! Sites installed as applications: the install window, the Apps view of
//! the side panel, and the slim title bar of an application's window
//! (`--app <id>`: its own process, without tabs nor address bar, on the
//! profile's cookies).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use application::Target;
use domain::{ProfileId, Session, Tab, TabId, WebAddress, WebApp, WebAppId, WebApps};
use egui::{Color32, RichText};
use egui_phosphor::regular as icon;
use infrastructure::page_scripts::webapp::{self, PageAppInfo};
use infrastructure::profiles::ProfileDirs;
use infrastructure::webapps::{Installer, Launch, Proposal, WebAppFiles, propose};

use super::command::Command;
use super::panel_kit::{self, empty_state, icon_button, list_row, primary_button};
use super::updates::Notice;
use super::{tab_common, theme};

/// The browser's own icon: an application's when its site offers none.
const FALLBACK_ICON: &[u8] = include_bytes!("../../assets/icon.png");

/// The install window, from reading the site to the end of the install.
enum Dialog {
    /// The site's manifest is being read (downloaded when the page could
    /// not).
    Reading(Receiver<Proposal>),
    /// The user chooses the name.
    Ready {
        proposal: Box<Proposal>,
        name: String,
    },
    /// The icon downloads, the launcher is made.
    Installing {
        name: String,
        done: Receiver<Result<WebApp, String>>,
    },
}

/// Installed applications, as this window knows them.
pub struct WebAppsUi {
    /// The application this window is (`--app`); `None` in the browser.
    pub app: Option<WebApp>,
    profile: ProfileId,
    profile_dir: PathBuf,
    dirs: Option<ProfileDirs>,
    /// Off in a private window.
    enabled: bool,
    installed: WebApps,
    /// What each tab's page said it offers.
    pages: HashMap<TabId, PageAppInfo>,
    /// Their icons, loaded once (`None`: none could be).
    icons: HashMap<WebAppId, Option<egui::TextureHandle>>,
    dialog: Option<Dialog>,
}

impl WebAppsUi {
    pub fn new(
        app: Option<WebApp>,
        profile: ProfileId,
        profile_dir: PathBuf,
        dirs: Option<ProfileDirs>,
        enabled: bool,
    ) -> Self {
        let installed = if enabled {
            WebAppFiles::new(&profile_dir).load()
        } else {
            WebApps::default()
        };
        Self {
            app,
            profile,
            profile_dir,
            dirs,
            enabled,
            installed,
            pages: HashMap::new(),
            icons: HashMap::new(),
            dialog: None,
        }
    }

    /// Reads the list again (another window installed or removed one).
    pub fn reload(&mut self) {
        if self.enabled {
            self.installed = WebAppFiles::new(&self.profile_dir).load();
            self.icons.clear();
        }
    }

    fn installer(&self) -> Installer {
        Installer {
            files: WebAppFiles::new(&self.profile_dir),
            launch: Launch {
                exe: infrastructure::profiles::self_exe().unwrap_or_default(),
                profile: self.profile.clone(),
            },
            download: infrastructure::extensions::ureq_download(),
            launchers: None,
        }
    }

    /// Writes the launchers again where the browser moved (the profile's
    /// window, at start), off the window's thread.
    pub fn refresh_launchers(&self) {
        if !self.enabled || self.installed.items().is_empty() {
            return;
        }
        let installer = self.installer();
        let apps = self.installed.clone();
        std::thread::spawn(move || installer.refresh(&apps));
    }

    /// A page's report (its page script's message), when `body` is one.
    /// True when it was.
    pub fn page_message(&mut self, from: TabId, body: &str) -> bool {
        if !body.contains(webapp::INFO_OP) {
            return false;
        }
        let Some(info) = webapp::info(body) else {
            return false;
        };
        self.pages.insert(from, info);
        true
    }

    /// Forgets the pages of the tabs closed.
    pub fn forget_closed(&mut self, session: &Session) {
        if self.pages.len() > session.len() {
            self.pages.retain(|tab, _| session.tab(*tab).is_some());
        }
    }

    /// What the page of `tab` said, if it is still the page shown.
    fn page(&self, tab: &Tab) -> Option<&PageAppInfo> {
        let info = self.pages.get(&tab.id())?;
        let address = tab.address()?;
        (same_page(&info.url, address)).then_some(info)
    }

    /// Whether the toolbar offers to install the page of `tab`: `Some(true)`
    /// for a Progressive Web App (made to be), `Some(false)` for another
    /// site, `None` when not offered.
    pub fn offer_for(&self, tab: Option<&Tab>) -> Option<bool> {
        let tab = tab?;
        let address = tab.address()?;
        if !self.enabled || self.app.is_some() || address.origin().is_none() {
            return None;
        }
        if self.installed.for_address(address).is_some() {
            return None;
        }
        Some(self.page(tab).is_some_and(PageAppInfo::has_manifest))
    }

    /// Opens the install window for the page of `tab`.
    pub fn offer(&mut self, tab: Option<&Tab>) {
        let Some(tab) = tab else { return };
        let Some(address) = tab.address().filter(|a| a.origin().is_some()).cloned() else {
            return;
        };
        let info = self.page(tab).cloned().unwrap_or_else(|| PageAppInfo {
            url: address.as_str().to_owned(),
            title: tab.display_title().to_owned(),
            ..PageAppInfo::default()
        });
        let download = infrastructure::extensions::ureq_download();
        let (send, receive) = channel();
        std::thread::spawn(move || {
            // The page could not fetch its manifest (refused by its own
            // rules): downloaded here, without its cookies.
            let fetched = if info.manifest.is_empty() && info.has_manifest() {
                download(&info.manifest_url)
                    .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                    .map_err(|e| log::info!("manifest {}: {e}", info.manifest_url))
                    .ok()
            } else {
                None
            };
            let manifest = fetched.as_deref().or(Some(info.manifest.as_str()));
            let _ = send.send(propose(&address, &info, manifest));
        });
        self.dialog = Some(Dialog::Reading(receive));
    }

    /// Whether the install window is open (the pages are hidden under it:
    /// their native views would cover it).
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// The install window; what to tell the user once it is done.
    pub fn dialog(&mut self, ctx: &egui::Context) -> Option<Notice> {
        let dialog = self.dialog.take()?;
        let (next, notice) = match dialog {
            Dialog::Reading(receive) => match receive.try_recv() {
                Ok(proposal) => {
                    let name = proposal.name.clone();
                    (
                        Some(Dialog::Ready {
                            proposal: Box::new(proposal),
                            name,
                        }),
                        None,
                    )
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    let cancel = modal(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(i18n::apps::reading_site());
                        });
                        ui.add_space(12.0);
                        ui.button(i18n::apps::cancel()).clicked()
                    });
                    ((!cancel).then_some(Dialog::Reading(receive)), None)
                }
                Err(TryRecvError::Disconnected) => (None, None),
            },
            Dialog::Ready { proposal, mut name } => {
                let mut answer = None;
                let closed = modal(ctx, |ui| {
                    answer = ready(ui, &proposal, &mut name);
                    answer == Some(false)
                });
                // Escape, a click beside it: cancelled.
                if closed && answer.is_none() {
                    answer = Some(false);
                }
                match answer {
                    Some(true) => (Some(self.install(&proposal, &name)), None),
                    Some(false) => (None, None),
                    None => (Some(Dialog::Ready { proposal, name }), None),
                }
            }
            Dialog::Installing { name, done } => match done.try_recv() {
                Ok(Ok(app)) => {
                    self.reload();
                    // Opened at once, as an installed app is.
                    if let Err(e) =
                        infrastructure::profiles::open_app_window(&self.profile, &app.id, None)
                    {
                        log::warn!("{}", i18n::apps::open_failed(&e));
                    }
                    (
                        None,
                        Some(Notice {
                            error: false,
                            text: i18n::apps::installed(&app.name),
                        }),
                    )
                }
                Ok(Err(e)) => (
                    None,
                    Some(Notice {
                        error: true,
                        text: i18n::apps::install_failed(&e),
                    }),
                ),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    modal(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("{}  {name}", i18n::apps::installing()));
                        });
                        false
                    });
                    (Some(Dialog::Installing { name, done }), None)
                }
                Err(TryRecvError::Disconnected) => (None, None),
            },
        };
        self.dialog = next;
        notice
    }

    fn install(&self, proposal: &Proposal, name: &str) -> Dialog {
        let app = proposal.app(name);
        let icons = proposal.icons.clone();
        let installer = self.installer();
        let (send, done) = channel();
        let name = app.name.clone();
        std::thread::spawn(move || {
            let result = installer.install(&app, &icons, FALLBACK_ICON).map(|()| app);
            let _ = send.send(result);
        });
        Dialog::Installing { name, done }
    }

    /// Removes application `id`; its name.
    pub fn uninstall(&mut self, id: &WebAppId) -> Result<String, String> {
        let name = self
            .installed
            .get(id)
            .or(self.app.as_ref().filter(|a| &a.id == id))
            .map(|a| a.name.clone())
            .unwrap_or_default();
        self.installer()
            .uninstall(id)
            .map_err(|e| i18n::apps::uninstall_failed(&e))?;
        self.reload();
        Ok(name)
    }

    /// Opens application `id` in its window.
    pub fn open(&self, id: &WebAppId) -> Result<(), String> {
        infrastructure::profiles::open_app_window(&self.profile, id, None)
            .map_err(|e| i18n::apps::open_failed(&e))
    }

    /// Opens `address` in the browser's window of the profile (an
    /// application's link out of it).
    pub fn open_in_browser(&self, address: &WebAddress) -> Result<(), String> {
        let Some(dirs) = &self.dirs else {
            return Ok(());
        };
        infrastructure::profiles::open_in_browser(dirs, &self.profile, address.as_str())
            .map_err(|e| i18n::notices::new_window_failed(&e))
    }

    /// In an application's window, a page asked for a new window: its own
    /// pages open in another of its windows, the others in the browser.
    pub fn new_window(&self, address: &WebAddress) -> Result<(), String> {
        let Some(app) = &self.app else {
            return Ok(());
        };
        if app.in_scope(address) {
            infrastructure::profiles::open_app_window(
                &self.profile,
                &app.id,
                Some(address.as_str()),
            )
            .map_err(|e| i18n::apps::open_failed(&e))
        } else {
            self.open_in_browser(address)
        }
    }

    /// The icon of application `id`.
    pub fn icon(&mut self, ctx: &egui::Context, id: &WebAppId) -> Option<egui::TextureId> {
        let dir = &self.profile_dir;
        self.icons
            .entry(id.clone())
            .or_insert_with(|| {
                let png = infrastructure::webapps::icon_png(dir, id)?;
                let icon = eframe::icon_data::from_png_bytes(&png).ok()?;
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                );
                Some(ctx.load_texture(format!("app {id}"), image, egui::TextureOptions::LINEAR))
            })
            .as_ref()
            .map(egui::TextureHandle::id)
    }

    /// The Apps view of the side panel: install the current site, the
    /// installed ones (open, uninstall).
    pub fn library(
        &mut self,
        ui: &mut egui::Ui,
        active: Option<&Tab>,
        commands: &mut Vec<Command>,
    ) {
        let can_install = self.offer_for(active).is_some();
        if primary_button(
            ui,
            format!(
                "{}  {}",
                icon::DOWNLOAD_SIMPLE,
                i18n::apps::install_current()
            ),
            can_install,
        )
        .clicked()
        {
            commands.push(Command::OfferInstallApp);
        }
        ui.add_space(10.0);
        if self.installed.items().is_empty() {
            empty_state(
                ui,
                icon::APP_WINDOW,
                &i18n::apps::no_apps(icon::DOWNLOAD_SIMPLE),
            );
            return;
        }
        let apps: Vec<WebApp> = self.installed.items().to_vec();
        for app in apps {
            let texture = self.icon(ui.ctx(), &app.id);
            list_row(ui, |ui| {
                match texture {
                    Some(t) => {
                        ui.add(egui::Image::new((t, egui::vec2(24.0, 24.0))));
                    }
                    None => panel_kit::site_badge(ui, app.start.host().unwrap_or(""), 24.0),
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new(&app.name).strong());
                    ui.label(RichText::new(app.start.host().unwrap_or("")).small().weak());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, icon::TRASH, i18n::apps::uninstall()).clicked() {
                        commands.push(Command::UninstallApp(app.id.clone()));
                    }
                    if icon_button(ui, icon::ARROW_SQUARE_OUT, i18n::apps::open()).clicked() {
                        commands.push(Command::OpenApp(app.id.clone()));
                    }
                });
            });
        }
    }
}

/// Whether `url` (what a page reported) is the page at `address`, the
/// fragment aside.
fn same_page(url: &str, address: &WebAddress) -> bool {
    let strip = |s: &str| s.split('#').next().unwrap_or("").to_owned();
    strip(url) == strip(address.as_str())
}

/// The install window's frame around `body`; `body` returns whether it
/// closes (Escape, a click beside it close it too).
fn modal(ctx: &egui::Context, body: impl FnOnce(&mut egui::Ui) -> bool) -> bool {
    let panel = if ctx.style().visuals.dark_mode {
        theme::dark::PANEL
    } else {
        theme::light::PANEL
    };
    let frame = egui::Frame::NONE
        .fill(panel)
        .corner_radius(16)
        .inner_margin(egui::Margin::same(20))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(120),
        });
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("install app"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(150))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.spacing_mut().button_padding = egui::vec2(14.0, 7.0);
            close = body(ui);
        });
    close || response.should_close()
}

/// The name to give, Install or Cancel: `Some(true)` to install,
/// `Some(false)` to cancel.
fn ready(ui: &mut egui::Ui, proposal: &Proposal, name: &mut String) -> Option<bool> {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(icon::APP_WINDOW)
                .size(28.0)
                .color(panel_kit::accent_text(ui)),
        );
        ui.vertical(|ui| {
            ui.label(
                RichText::new(i18n::apps::install_title())
                    .size(18.0)
                    .strong(),
            );
            ui.label(RichText::new(proposal.start.host().unwrap_or("")).weak());
        });
    });
    ui.add_space(12.0);
    if proposal.from_manifest {
        ui.label(
            RichText::new(format!(
                "{}  {}",
                icon::SEAL_CHECK,
                i18n::apps::made_to_be_installed()
            ))
            .color(panel_kit::cyan_text(ui)),
        );
        ui.add_space(6.0);
    }
    ui.label(i18n::apps::name_label());
    let field = ui.add(
        panel_kit::field(name, "")
            .char_limit(60)
            .desired_width(f32::INFINITY),
    );
    if !field.has_focus() && ui.memory(|m| m.focused().is_none()) {
        field.request_focus();
    }
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(8.0);
    ui.label(
        RichText::new(i18n::apps::install_explained())
            .small()
            .weak(),
    );
    ui.add_space(14.0);
    let valid = !name.trim().is_empty();
    let mut answer = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if primary_button(ui, i18n::apps::install(), valid).clicked() {
            answer = Some(true);
        }
        if ui.button(i18n::apps::cancel()).clicked() {
            answer = Some(false);
        }
    });
    if entered && valid {
        answer = Some(true);
    }
    answer
}

/// A command of the browser, as an application's window runs it: no tabs
/// to open, no address bar, no side panel; Home is the application's start.
pub fn in_app(app: &WebApp, command: Command) -> Option<Command> {
    match command {
        Command::NewTab
        | Command::ReopenClosedTab
        | Command::FocusOmnibox
        | Command::ToggleTabSearch
        | Command::ToggleLibrary(_)
        | Command::SplitWithNewTab
        | Command::SplitWithActive(_)
        | Command::CycleTabs(_)
        | Command::DetachTab(..)
        | Command::ToggleSiteInfo
        | Command::ToggleShield
        | Command::ToggleBookmark
        | Command::OfferInstallApp => None,
        Command::Home => Some(Command::Open(app.start.clone(), Target::ActiveTab)),
        other => Some(other),
    }
}

/// Dark text on a light color, white on a dark one.
fn ink_on(fill: Color32) -> Color32 {
    let luminance =
        0.2126 * f32::from(fill.r()) + 0.7152 * f32::from(fill.g()) + 0.0722 * f32::from(fill.b());
    if luminance > 150.0 {
        Color32::from_rgb(0x1f, 0x1f, 0x24)
    } else {
        Color32::WHITE
    }
}

/// The height of an application's title bar.
pub const BAR_HEIGHT: f32 = 36.0;

/// An application's title bar: its icon (back to its start), back,
/// reload, the page's title (its host, out of the application), its menu
/// and the window's buttons, in the application's color.
pub fn app_bar(
    ctx: &egui::Context,
    app: &WebApp,
    icon_texture: Option<egui::TextureId>,
    tab: Option<&Tab>,
    commands: &mut Vec<Command>,
) {
    let fill = app
        .theme_color
        .map_or(theme::NIGHT, |[r, g, b]| Color32::from_rgb(r, g, b));
    let ink = ink_on(fill);
    let address = tab.and_then(Tab::address);
    let outside = address.filter(|a| !app.in_scope(a));
    egui::TopBottomPanel::top("app bar")
        .exact_height(BAR_HEIGHT)
        .frame(egui::Frame::NONE.fill(fill))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let v = ui.visuals_mut();
            v.override_text_color = Some(ink);
            v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
            v.widgets.noninteractive.fg_stroke.color = ink;
            tab_common::drag_window_by(ui, ui.max_rect());
            ui.horizontal_centered(|ui| {
                if cfg!(target_os = "macos") {
                    ui.add_space(tab_common::MACOS_BUTTONS);
                } else {
                    ui.add_space(8.0);
                }
                let home = match icon_texture {
                    Some(t) => ui.add(
                        egui::Image::new((t, egui::vec2(18.0, 18.0))).sense(egui::Sense::click()),
                    ),
                    None => ui.add(
                        egui::Label::new(RichText::new(icon::APP_WINDOW).size(16.0))
                            .sense(egui::Sense::click()),
                    ),
                };
                if home.on_hover_text(&app.name).clicked() {
                    commands.push(Command::Open(app.start.clone(), Target::ActiveTab));
                }
                ui.add_space(4.0);
                let can_back = tab.is_some_and(|t| t.history().can_go_back());
                if bar_button(ui, icon::ARROW_LEFT, i18n::toolbar::back(), can_back) {
                    commands.push(Command::Back);
                }
                if bar_button(
                    ui,
                    icon::ARROW_CLOCKWISE,
                    i18n::toolbar::reload(),
                    tab.is_some(),
                ) {
                    commands.push(Command::Reload);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !cfg!(target_os = "macos") {
                        ui.scope(|ui| tab_common::window_buttons_in(ui, ink));
                        ui.add_space(4.0);
                    }
                    menu(ui, app, address, commands);
                    if let Some(address) = outside
                        && bar_button(
                            ui,
                            icon::ARROW_SQUARE_OUT,
                            i18n::apps::open_in_browser(),
                            true,
                        )
                    {
                        commands.push(Command::OpenInBrowser(address.clone()));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let title = match (outside, tab) {
                            (Some(a), _) => {
                                let glyph = if a.is_secure() {
                                    icon::LOCK_SIMPLE
                                } else {
                                    icon::GLOBE_SIMPLE
                                };
                                format!(
                                    "{glyph} {}",
                                    i18n::apps::outside_app(a.host().unwrap_or(a.as_str()))
                                )
                            }
                            (None, Some(t)) if !t.display_title().is_empty() => {
                                t.display_title().to_owned()
                            }
                            _ => app.name.clone(),
                        };
                        ui.add(
                            egui::Label::new(RichText::new(title).color(ink))
                                .truncate()
                                .selectable(false),
                        );
                    });
                });
            });
        });
}

fn bar_button(ui: &mut egui::Ui, glyph: &str, tip: &str, enabled: bool) -> bool {
    theme::hover_fill(ui, |ui| {
        ui.add_enabled(
            enabled,
            egui::Button::new(RichText::new(glyph).size(16.0)).frame(false),
        )
    })
    .on_hover_text(tip)
    .clicked()
}

/// The application's menu: open in the browser, copy the address, find,
/// print, uninstall.
fn menu(
    ui: &mut egui::Ui,
    app: &WebApp,
    address: Option<&WebAddress>,
    commands: &mut Vec<Command>,
) {
    let button =
        egui::Button::new(RichText::new(icon::DOTS_THREE_VERTICAL).size(16.0)).frame(false);
    egui::menu::menu_custom_button(ui, button, |ui| {
        // The menu has the panel's colors, not the bar's.
        ui.visuals_mut().override_text_color = None;
        ui.set_min_width(220.0);
        let item = |ui: &mut egui::Ui, glyph: &str, text: &str, enabled: bool| {
            ui.add_enabled(
                enabled,
                egui::Button::new(format!("{glyph}  {text}")).frame(false),
            )
            .clicked()
        };
        if let Some(address) = address {
            if item(
                ui,
                icon::ARROW_SQUARE_OUT,
                i18n::apps::open_in_browser(),
                true,
            ) {
                commands.push(Command::OpenInBrowser(address.clone()));
                ui.close_menu();
            }
            if item(ui, icon::COPY, i18n::apps::copy_address(), true) {
                ui.ctx().copy_text(address.as_str().to_owned());
                ui.close_menu();
            }
        }
        if item(
            ui,
            icon::MAGNIFYING_GLASS,
            i18n::apps::find(),
            address.is_some(),
        ) {
            commands.push(Command::OpenFind);
            ui.close_menu();
        }
        if item(ui, icon::PRINTER, i18n::apps::print(), address.is_some()) {
            commands.push(Command::Print);
            ui.close_menu();
        }
        ui.separator();
        if item(
            ui,
            icon::TRASH,
            &i18n::apps::uninstall_this(&app.name),
            true,
        ) {
            commands.push(Command::UninstallApp(app.id.clone()));
            ui.close_menu();
        }
    })
    .response
    .on_hover_text(i18n::apps::menu());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> WebApp {
        WebApp::new(
            "Mail",
            WebAddress::parse("https://mail.example.com/u/0/").unwrap(),
            Some(WebAddress::parse("https://mail.example.com/u/").unwrap()),
            None,
        )
    }

    #[test]
    fn an_app_window_opens_no_tab_and_goes_home_to_its_start() {
        let app = app();
        assert_eq!(in_app(&app, Command::NewTab), None);
        assert_eq!(in_app(&app, Command::FocusOmnibox), None);
        assert_eq!(
            in_app(&app, Command::Home),
            Some(Command::Open(app.start.clone(), Target::ActiveTab))
        );
        assert_eq!(in_app(&app, Command::Reload), Some(Command::Reload));
    }

    #[test]
    fn text_reads_on_the_color() {
        assert_eq!(ink_on(Color32::WHITE), Color32::from_rgb(0x1f, 0x1f, 0x24));
        assert_eq!(ink_on(Color32::from_rgb(0x1a, 0x73, 0xe8)), Color32::WHITE);
        assert_eq!(ink_on(theme::NIGHT), Color32::WHITE);
    }

    #[test]
    fn a_report_is_of_the_page_shown_whatever_its_fragment() {
        let address = WebAddress::parse("https://a.com/x#inbox").unwrap();
        assert!(same_page("https://a.com/x#sent", &address));
        assert!(same_page("https://a.com/x", &address));
        assert!(!same_page("https://a.com/y", &address));
    }

    #[test]
    fn reports_are_read_from_the_page_messages() {
        let mut ui = WebAppsUi::new(
            None,
            ProfileId::default_profile(),
            PathBuf::new(),
            None,
            false,
        );
        let tab = TabId::new(1);
        assert!(!ui.page_message(tab, r#"{"op":"page.focused"}"#));
        assert!(ui.page_message(tab, r#"{"op":"webapp.info","url":"https://a.com/"}"#));
        assert_eq!(ui.pages[&tab].url, "https://a.com/");
    }
}
