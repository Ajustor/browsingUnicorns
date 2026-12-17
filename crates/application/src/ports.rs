//! Ports: what the use cases need from the outside world.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::{
    AppManifest, Bookmarks, BrowsingHistory, Credentials, DeviceId, DeviceRecord, Extension,
    ExtensionId, Extensions, IconCandidate, PageAppInfo, ProfileId, SeenCookies, SessionSnapshot,
    Settings, SiteCookie, TabId, Timestamp, UserScript, UserScriptId, UserScripts, Visit,
    WebAddress, WebApp, WebAppId,
};

/// Where pages are drawn, in physical pixels relative to the window's client
/// area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError(pub String);

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EngineError {}

/// Renders web pages: one view per tab, only one shown at a time.
///
/// What happens inside a view comes back asynchronously as [`EngineEvent`]s,
/// fed to [`crate::Browser::handle`].
pub trait WebEngine {
    /// Creates the view of `tab` and starts loading `address` in it.
    fn open_view(&mut self, tab: TabId, address: &WebAddress) -> Result<(), EngineError>;
    /// [`Self::open_view`] for a private tab: its cookies and site storage
    /// are kept apart from the others'. An error where the engine can't.
    fn open_private_view(&mut self, _tab: TabId, _address: &WebAddress) -> Result<(), EngineError> {
        Err(EngineError(
            i18n::errors::application::private_tabs_unavailable().into(),
        ))
    }
    fn close_view(&mut self, tab: TabId);
    /// Whether a view can be made now. Not when the engine waits on itself
    /// further down the stack (WebView2: the view would never come).
    fn can_open_view(&self) -> bool {
        true
    }
    /// Shows the view of `tab` (hides the others); `None` hides them all.
    /// A view already shown in [`Self::show_panes`] keeps its place.
    fn show(&mut self, tab: Option<TabId>);
    /// Shows `panes` side by side (a split view), each view in its own
    /// area (in [`Self::set_viewport`]'s coordinates), the others hidden;
    /// `focused` is the one the keyboard goes to. One pane: alone, in its
    /// area (the whole viewport, or an extension's floating window). Engines
    /// that show one view at a time show `focused` only, on the viewport.
    fn show_panes(&mut self, panes: &[(TabId, Viewport)], focused: TabId) {
        let _ = panes;
        self.show(Some(focused));
    }
    /// Prints `tab`'s page (the system's print dialog).
    fn print(&mut self, _tab: TabId) {}
    /// The user's answer to [`EngineEvent::PermissionRequested`] `id`.
    fn answer_permission(&mut self, _id: u64, _allow: bool) {}
    /// Whether [`Self::show_panes`] shows more than one view.
    fn can_split(&self) -> bool {
        false
    }
    fn navigate(&mut self, tab: TabId, address: &WebAddress) -> Result<(), EngineError>;
    fn go_back(&mut self, tab: TabId);
    fn go_forward(&mut self, tab: TabId);
    fn reload(&mut self, tab: TabId);
    /// Reloads `tab` fetching everything again, nothing from the cache.
    fn reload_bypassing_cache(&mut self, tab: TabId) {
        self.reload(tab);
    }
    fn set_viewport(&mut self, viewport: Viewport);
    /// The parts of the shown page to cut out, relative to its viewport's
    /// top-left corner: what the browser draws there (tooltips, menus)
    /// shows through. Empty: the whole page.
    fn set_page_holes(&mut self, _holes: &[Viewport]) {}

    /// How this engine runs browser extensions.
    fn extension_support(&self) -> ExtensionSupport {
        ExtensionSupport::None
    }
    /// The extensions to run from now on (installed, enabled or disabled).
    fn set_extensions(&mut self, _extensions: &Extensions) {}
    /// The user scripts to run in pages from now on.
    fn set_user_scripts(&mut self, _scripts: &UserScripts) {}
    /// Sends a message to the page scripts of `to` (answer or event).
    fn reply_to_page(&mut self, _to: &PageSource, _message: &str) {}
    /// Runs `script` in `tab`'s page (an extension's `executeScript`).
    fn run_in_tab(&mut self, _tab: TabId, _script: &str) {}
    /// Opens the web inspector of `page`.
    fn open_devtools(&mut self, _page: &PageSource) {}
    /// Shows `url` (an extension's popup) in the side panel area, or hides it.
    fn show_panel_page(&mut self, _url: Option<&str>, _area: Viewport) {}
    /// The downloads under way, where the engine tells how far they are
    /// (empty otherwise).
    fn downloads(&mut self) -> Vec<DownloadProgress> {
        Vec::new()
    }
    /// Whether [`Self::cancel_download`] works here.
    fn can_cancel_downloads(&self) -> bool {
        false
    }
    /// Stops downloading `file`.
    fn cancel_download(&mut self, _file: &std::path::Path) {}
    /// Applies this device's preferences: download folder, passwords,
    /// zoom by site.
    fn apply_device_settings(&mut self, _settings: &domain::DeviceSettings) {}
    /// Whether the browser can save the passwords typed in pages (it needs
    /// [`Self::fill_credentials`] and the pages to report their sign-ins).
    fn can_save_passwords(&self) -> bool {
        true
    }
    /// Whether [`Self::clear_site_data`] does something.
    fn can_clear_site_data(&self) -> bool {
        false
    }
    /// Removes what sites left: their cookies and storage, the cache.
    fn clear_site_data(&mut self, _cookies: bool, _cache: bool) {}
    /// Mutes `tab`'s page, or lets it play sound again.
    fn set_muted(&mut self, _tab: TabId, _muted: bool) {}
    /// Fills the sign-in form of `tab`'s page with `username` and
    /// `password`, if the page is still at `origin`.
    fn fill_credentials(&mut self, _tab: TabId, _origin: &str, _username: &str, _password: &str) {}
    /// Every cookie of the (non-private) web views; `None` where the engine
    /// can't tell.
    fn site_cookies(&mut self) -> Option<Vec<SiteCookie>> {
        None
    }
    /// Sets `cookies` in the (non-private) web views.
    fn set_site_cookies(&mut self, _cookies: &[SiteCookie]) {}
}

/// A download under way: how much of `file` arrived, of `total` when known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadProgress {
    pub file: std::path::PathBuf,
    pub received: u64,
    pub total: Option<u64>,
}

/// What an engine does with extensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionSupport {
    None,
    /// The web view runs them itself (WebView2).
    Full,
    /// What the browser applies itself: their network rules (blocking)
    /// and content scripts; no background pages.
    Partial,
}

/// Something that happened in a view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    LoadStarted {
        tab: TabId,
        address: WebAddress,
    },
    LoadFinished {
        tab: TabId,
        address: WebAddress,
    },
    TitleChanged {
        tab: TabId,
        title: String,
    },
    /// A page asked for a new window (`target="_blank"`, `window.open`,
    /// a link opened in a new tab). `opener` is its tab, when known. The
    /// new tab is shown unless `background`, or unless the page said the
    /// user asked for it behind ([`PageReport::BackgroundLink`]).
    NewTabRequested {
        opener: Option<TabId>,
        address: WebAddress,
        background: bool,
    },
    /// What one of the browser's own page scripts reported, read.
    PageReport {
        from: PageSource,
        report: PageReport,
    },
    /// A message of the scripts the browser runs in pages (extension
    /// storage, messages...), for the presentation to answer.
    PageMessage {
        from: PageSource,
        /// The address of the document that sent it, as the web view
        /// tells (not the page): `None` when it does not.
        url: Option<String>,
        body: String,
    },
    /// A page's store button ("Add to Chrome") fetched the package of
    /// extension `id`: its download was stopped, the browser installs it.
    ExtensionOffered {
        id: ExtensionId,
    },
    /// A page started downloading `url`, saved to `file`.
    DownloadStarted {
        url: String,
        file: std::path::PathBuf,
    },
    /// `tab`'s page started or stopped playing sound, or was muted.
    AudioChanged {
        tab: TabId,
        playing: bool,
        muted: bool,
    },
    /// `tab`'s page icon changed: a PNG (empty: none).
    FaviconChanged {
        tab: TabId,
        png: Vec<u8>,
    },
    /// `tab`'s page shows an element in full screen (a video), or not.
    FullScreenChanged {
        tab: TabId,
        on: bool,
    },
    /// The user zoomed `host`'s pages in or out (Ctrl+wheel, Ctrl +/-).
    ZoomChanged {
        host: String,
        percent: u32,
    },
    /// A download ended, well (`ok`) or not (failed, cancelled); `file`
    /// where the engine tells it.
    DownloadFinished {
        url: String,
        file: Option<std::path::PathBuf>,
        ok: bool,
    },
    /// The user went into `tab`'s page (clicked it): in a split view, its
    /// pane becomes the active one.
    PageFocused {
        tab: TabId,
    },
    /// `tab`'s page crashed (its renderer died); `all`: the engine itself,
    /// every page with it.
    PageCrashed {
        tab: TabId,
        all: bool,
    },
    /// `tab`'s page (at `host`) asks to use `kind`: the presentation asks
    /// the user, then [`WebEngine::answer_permission`] with `id`. Only where
    /// the web view doesn't ask itself (WebKitGTK; WebView2's notifications).
    PermissionRequested {
        id: u64,
        tab: TabId,
        host: String,
        kind: PermissionKind,
    },
}

/// What a page asks to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionKind {
    Camera,
    Microphone,
    CameraAndMicrophone,
    /// The screen (sharing it).
    Screen,
    Location,
    Notifications,
}

/// Where page scripts run: a tab, an extension's background page, the
/// extension popup shown in the side panel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PageSource {
    Tab(TabId),
    Background(ExtensionId),
    Panel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryError(pub String);

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RepositoryError {}

/// Keeps one value across runs (settings, history, bookmarks, session).
/// `Send`, so that a browser can be shared with another thread (Android).
pub trait Repository<T>: Send {
    /// The saved value, or the default one when nothing was saved yet.
    fn load(&self) -> Result<T, RepositoryError>;
    fn save(&self, value: &T) -> Result<(), RepositoryError>;
    /// Keeps what [`Self::load`] could not read (a corrupt file) out of the
    /// way of the next [`Self::save`], so that it can still be recovered.
    /// Nothing by default.
    fn set_aside(&self) -> Result<(), RepositoryError> {
        Ok(())
    }
}

pub trait Clock: Send {
    fn now(&self) -> Timestamp;
}

/// Where the user's data lives.
pub struct Profile {
    pub settings: Box<dyn Repository<Settings>>,
    pub history: Box<dyn Repository<BrowsingHistory>>,
    pub bookmarks: Box<dyn Repository<Bookmarks>>,
    pub session: Box<dyn Repository<SessionSnapshot>>,
    /// The saved sign-ins.
    pub credentials: Box<dyn Repository<Credentials>>,
    /// The cookies already shared with or taken from the other devices.
    pub seen_cookies: Box<dyn Repository<SeenCookies>>,
    pub clock: Box<dyn Clock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncError(pub String);

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SyncError {}

/// Where the devices of a sync group leave their records for each other.
/// Blocking: call it off the UI thread.
pub trait SyncStore: Send + Sync {
    /// Replaces this device's record.
    fn push(&self, record: &DeviceRecord) -> Result<(), SyncError>;
    /// Every device's record, this one's included.
    fn pull(&self) -> Result<Vec<DeviceRecord>, SyncError>;
    /// Removes this device's record (it leaves the group).
    fn leave(&self, device: &DeviceId) -> Result<(), SyncError>;
}

/// This device in a sync group, as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncGroup {
    /// What another device types to join (a secret: it reads the group's
    /// data).
    pub code: String,
    /// The same, for a QR code.
    pub qr_text: String,
    pub device: DeviceId,
    pub device_name: String,
}

/// The sync group this device belongs to: kept across runs, its key
/// secret.
pub trait SyncGroups: Send + Sync {
    /// The group joined here, if any.
    fn current(&self) -> Option<SyncGroup>;
    /// Joins the group of `code` (a new one, with a fresh key, without),
    /// as a new device of it; kept.
    fn join(&self, code: Option<&str>) -> Result<SyncGroup, SyncError>;
    /// Forgets the group here.
    fn forget(&self) -> Result<(), SyncError>;
    /// Where the devices of the group joined leave their records.
    fn store(&self) -> Option<Arc<dyn SyncStore>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionError(pub String);

impl fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExtensionError {}

/// Where an extension is installed from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionSource {
    /// Downloaded from the Chrome Web Store.
    Store(ExtensionId),
    /// A `.crx` file on this computer.
    File(PathBuf),
    /// An unpacked extension: a folder with its `manifest.json` (as Chrome's
    /// "Load unpacked"). Installed again from there to update it.
    Folder(PathBuf),
}

/// The extensions' files: fetches and unpacks packages, removes them.
/// Installing may download: callers run it off the UI thread.
pub trait ExtensionPackages: Send + Sync {
    fn install(&self, source: &ExtensionSource) -> Result<Extension, ExtensionError>;
    /// Installs the store's version of `id` when it is newer than
    /// `installed` (only for extensions that came from a store); `None`
    /// when there is nothing newer. Downloads: off the UI thread.
    fn update(
        &self,
        _id: &ExtensionId,
        _installed: &str,
    ) -> Result<Option<Extension>, ExtensionError> {
        Ok(None)
    }
    fn remove(&self, id: &ExtensionId) -> Result<(), ExtensionError>;
    /// Deletes the files of extensions that are not in `keep` (left over by
    /// a removal that could not finish).
    fn prune(&self, keep: &Extensions);
    /// The icon of extension `id`'s toolbar button (PNG), if it has one.
    fn action_icon(&self, _id: &ExtensionId) -> Option<Vec<u8>> {
        None
    }
}

/// User scripts' files: downloads a `.user.js` (and what it `@require`s),
/// keeps its code, removes it. Installing downloads: off the UI thread.
pub trait UserScriptPackages: Send + Sync {
    fn install(&self, url: &str) -> Result<UserScript, ExtensionError>;
    fn remove(&self, id: &UserScriptId) -> Result<(), ExtensionError>;
    /// Deletes the code of scripts that are not in `keep`.
    fn prune(&self, keep: &UserScripts);
}

/// The profiles' data folders.
pub trait ProfileStore: Send {
    /// Makes the empty folder of a new profile.
    fn create(&self, id: &ProfileId) -> Result<(), RepositoryError>;
    /// Deletes a profile's data.
    fn delete(&self, id: &ProfileId) -> Result<(), RepositoryError>;
    /// Whether a window runs the profile.
    fn is_open(&self, id: &ProfileId) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAppError(pub String);

impl fmt::Display for WebAppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WebAppError {}

impl From<RepositoryError> for WebAppError {
    fn from(e: RepositoryError) -> Self {
        Self(e.to_string())
    }
}

/// The icons of installed applications.
pub trait WebAppIcons: Send + Sync {
    /// Keeps the first of `icons` that loads as application `id`'s icon,
    /// else `fallback` (an image's bytes). `false` when there is none to
    /// keep; an error when `fallback` was given but could not be read.
    /// Blocking: it downloads.
    fn store(
        &self,
        id: &WebAppId,
        icons: &[IconCandidate],
        fallback: Option<&[u8]>,
    ) -> Result<bool, WebAppError>;
    fn remove(&self, id: &WebAppId);
    /// The icon kept (PNG, [`domain::APP_ICON_SIDE`] square).
    fn png(&self, id: &WebAppId) -> Option<Vec<u8>>;
}

/// The system's launchers of installed applications (menus, Start menu).
pub trait AppLaunchers: Send + Sync {
    /// Makes (again) the launcher of `app`.
    fn create(&self, app: &WebApp) -> Result<(), WebAppError>;
    fn remove(&self, app: &WebApp);
}

/// Reads a site's web app manifest when its page could not. Blocking.
pub trait AppManifests: Send + Sync {
    fn fetch(&self, url: &str) -> Option<AppManifest>;
}

/// How a browser keeps its profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFamily {
    /// Chrome, Edge, Brave, Vivaldi…
    Chromium,
    Firefox,
}

/// A browser found on this computer, whose bookmarks and history can be
/// imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSource {
    pub name: String,
    pub family: BrowserFamily,
    /// Its (default) profile folder.
    pub profile: PathBuf,
}

/// A bookmark found elsewhere, with its folder (names separated by `/`,
/// empty at the top).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    pub address: WebAddress,
    pub title: String,
    pub folder: String,
}

/// A sign-in from an exported passwords file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedLogin {
    pub address: WebAddress,
    pub username: String,
    pub password: String,
}

/// What could not be read, as the user is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError(pub String);

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImportError {}

/// What other browsers and their exported files hold. Reads files: quick
/// enough for the UI thread (as before), but not free.
pub trait BrowserImports: Send + Sync {
    /// The browsers installed here with a profile.
    fn sources(&self) -> Vec<ImportSource>;
    fn bookmarks(&self, source: &ImportSource) -> Result<Vec<ImportedBookmark>, ImportError>;
    /// Each page once, at its last visit, the most recent first, at most
    /// `limit`.
    fn history(&self, source: &ImportSource, limit: usize) -> Result<Vec<Visit>, ImportError>;
    /// Bookmarks exported as an HTML file (every browser can).
    fn bookmarks_file(&self, file: &Path) -> Result<Vec<ImportedBookmark>, ImportError>;
    /// Passwords exported as a CSV file.
    fn passwords_file(&self, file: &Path) -> Result<Vec<ImportedLogin>, ImportError>;
}

/// What the browser's own page scripts report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageReport {
    /// What the page offers to be installed as an application.
    AppInfo(Box<PageAppInfo>),
    /// A sign-in was sent (the password may be empty: a user name typed on
    /// a first step).
    SignIn { username: String, password: String },
    /// A browser shortcut typed in the page (WebKit leaves them to it).
    Shortcut(PageShortcut),
    /// Where a video is: a tab put to sleep starts it again there.
    MediaPosition { address: WebAddress, seconds: u32 },
    /// The page got the keyboard (WebKit, where the web view doesn't say).
    Focused,
    /// A link middle-clicked, Ctrl/Cmd-clicked or right-clicked (the
    /// page's menu): a new window for that address opens in a tab behind.
    /// `None`: forget it (the user clicked or typed in the page since).
    BackgroundLink(Option<WebAddress>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageShortcut {
    /// Ctrl/Cmd+F.
    Find,
    /// Ctrl/Cmd+P.
    Print,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowError(pub String);

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WindowError {}

/// Opens the browser's other windows (on the desktop, each its own
/// process).
pub trait Windows: Send + Sync {
    /// A window of `profile`.
    fn profile(&self, profile: &ProfileId) -> Result<(), WindowError>;
    /// A private window on `profile`.
    fn private(&self, profile: &ProfileId) -> Result<(), WindowError>;
    /// A window of `profile` holding the page `address` alone (a tab
    /// detached), at `geometry` (x, y, width, height).
    fn tab(
        &self,
        profile: &ProfileId,
        address: &WebAddress,
        geometry: [f32; 4],
    ) -> Result<(), WindowError>;
    /// A window of application `app`, on `address` (one of its pages) or
    /// its start.
    fn app(
        &self,
        profile: &ProfileId,
        app: &WebAppId,
        address: Option<&WebAddress>,
    ) -> Result<(), WindowError>;
    /// `address` in the browser's window of `profile` (handed to it when one
    /// runs).
    fn in_browser(&self, profile: &ProfileId, address: &WebAddress) -> Result<(), WindowError>;
}

/// The data of protected videos (DRM licenses), which a corrupt store
/// keeps from playing.
pub trait ProtectedMedia: Send + Sync {
    /// Has it reset at the next start (the web engine holds it now).
    fn reset_at_next_start(&self) -> Result<(), String>;
}

/// A key pressed with its modifiers; `key` is named like egui names it
/// (`T`, `Tab`, `Left`, `F5`...).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyPress {
    pub key: String,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What the site of a page showed of its connection (the engine tells).
/// One certificate of a site's chain (the site's own first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateInfo {
    /// Common name of the subject, or the whole name.
    pub subject: String,
    /// Organization and common name of the issuer.
    pub issuer: String,
    /// The DNS names it covers (subject alternative names).
    pub names: Vec<String>,
    /// `YYYY-MM-DD HH:MM UTC`.
    pub valid_from: String,
    pub valid_until: String,
    pub expired: bool,
    pub serial: String,
    /// SHA-256 of the DER bytes, `AB:CD:...`.
    pub sha256: String,
}

/// How a page's connection is secured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteSecurity {
    /// Protocol, key exchange and cipher (`TLS 1.3, X25519, AES_128_GCM`).
    pub connection: String,
    /// The site's certificate first, then its issuers'.
    pub chain: Vec<CertificateInfo>,
}

/// A site's security, or why it isn't known.
pub type Certificates = Result<SiteSecurity, String>;

/// What a desktop window needs of its web engine besides [`WebEngine`]:
/// running its event loop, the keys it takes from the pages, what it shows
/// of a site and of the extensions' pages.
pub trait DesktopEngine: WebEngine {
    /// Runs what the engine has waiting (GTK's events on Linux).
    fn pump(&mut self);
    /// The natural size of the extension popup shown, once known.
    fn panel_size(&self) -> Option<(u32, u32)>;
    /// The keys the engine takes from the pages for the browser.
    fn set_shortcuts(&mut self, keys: Vec<KeyPress>);
    /// The keys of [`Self::set_shortcuts`] pressed in a page since last
    /// asked.
    fn take_key_presses(&mut self) -> Vec<KeyPress>;
    /// Gives the keyboard back to the window.
    fn focus_window(&self);
    /// Moves the window with the mouse, the button held (its title bar
    /// dragged), where the UI toolkit would not: the keyboard in a page.
    fn start_window_drag(&self);
    /// Whether a page got the keyboard since last asked.
    fn take_page_focused(&mut self) -> bool;
    /// What the site of `tab` showed of its connection, where the engine
    /// tells.
    fn site_security(&self, tab: TabId) -> Option<Certificates>;
    /// What the ad blocker stopped on `tab`'s page, where the engine counts.
    fn blocked_count(&self, tab: TabId) -> Option<u32>;
    /// The extensions whose background page stopped since last asked.
    fn take_stopped_backgrounds(&mut self) -> Vec<ExtensionId>;
    /// Whether extension `id`'s background page runs (to inspect it).
    fn has_background(&self, id: &ExtensionId) -> bool;
    /// The address of `path` in extension `id`, where extensions are
    /// served.
    fn extension_url(&self, id: &ExtensionId, path: &str) -> Option<String>;
}

/// Whether this browser is the system's default one, and making it so.
pub trait DefaultBrowserSetting: Send + Sync {
    /// Whether this system lets the browser become the default one.
    fn supported(&self) -> bool;
    /// Whether it is (`None`: unknown). Blocking (it may run a program).
    fn is_default(&self) -> Option<bool>;
    /// Makes it the default browser, or opens where the user does it.
    fn make_default(&self) -> Result<(), String>;
}

/// The built-in ad blocker the engine's requests go through: its filters
/// (made from lists downloaded once a day, cached) and where it applies.
pub trait AdBlocker: Send + Sync {
    /// Whether it applies as these settings say.
    fn follows(&self, enabled: bool, allowlist: &[String]) -> bool;
    /// Applies when `enabled`, except on the hosts of `allowlist`.
    fn set_policy(&self, enabled: bool, allowlist: &[String]);
    /// Whether it has filters.
    fn has_filters(&self) -> bool;
    /// When the lists of the filters in use were downloaded.
    fn filters_updated(&self) -> Option<std::time::SystemTime>;
    /// Takes the cached filters, if any; `write`: may rebuild the cache
    /// (not a private window). Whether it did.
    fn load_cached(&self, write: bool) -> bool;
    /// Whether the lists should be downloaded again.
    fn lists_due(&self) -> bool;
    /// Downloads the lists and takes their filters. Blocking.
    fn refresh_lists(&self) -> Result<(), String>;
}
