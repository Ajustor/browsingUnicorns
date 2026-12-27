//! The browser core for the Android app.
//!
//! The same domain and application layers as the desktop; the app implements
//! the engine ([`WebViewHost`], Android WebViews) and the HTTP client
//! ([`SyncHttp`]) in Kotlin. Exposed with UniFFI: Kotlin calls
//! [`MobileBrowser`], which is safe to use from any thread.

// MSVC prints "creating library ….lib" for the host build of the cdylib.
#![allow(linker_messages)]

mod credentials;
mod extensions;
mod host;
mod webapps;

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use application::blocker::{follow_settings, update_filters};
use application::ports::AdBlocker as _;
use application::sync::{SyncMembership, sync_round};
use application::{Browser, ExtensionManager, Target, UserScriptManager};
use domain::{PageAppInfo, RuleSet, Settings, TabId, WebAddress, WebApps, allowlisted};
use infrastructure::blocker::{BlockerHandle, BlockerLists, BlockerService};
use infrastructure::extension_hub::{BrowserHub, Hub};
use infrastructure::extension_server::{ExtensionServer, Origins};
use infrastructure::extensions::ExtensionFolder;
use infrastructure::page_scripts::Bridge;
use infrastructure::script_storage::{ScriptStorage, new_token};
use infrastructure::sync::{EncryptedSyncStore, SyncConfigFile, SyncGroupsFile};
use infrastructure::user_scripts::{UserScriptFolder, UserScriptRepository};
use infrastructure::{
    CredentialsRepository, JsonRepository, MergingRepository, SeenCookiesRepository, SystemClock,
    TomlSettingsRepository,
};

pub use credentials::{CookieInfo, CredentialChoice, CredentialOffer, SavedCredential};
pub use extensions::{ExtensionInfo, ExtensionResource, Interception, UserScriptInfo};
pub use host::{BackgroundPage, PageTarget, SyncHttp, WebViewHost};
use host::{HostEngine, HostTransport};
pub use webapps::{AppOffer, WebAppInfo, installed_web_app, web_app_owns};

uniffi::setup_scaffolding!();

/// The language of the messages made here (errors…): the app's resolved
/// locale, as a tag (`fr`, `fr-FR`…). French for French, English
/// otherwise. Callable before any browser exists; Kotlin calls it at start
/// and on every locale change. Never from tests (see the `i18n` crate).
#[uniffi::export]
pub fn set_language(tag: String) {
    i18n::set(i18n::Lang::from_locale(&tag));
}

/// The relay deployed from `relay/sync` (same as the desktop's).
pub const DEFAULT_RELAY: &str = "https://browsing-unicorns-sync.minecities.workers.dev";

#[derive(Debug, uniffi::Error)]
pub enum MobileError {
    Failed { reason: String },
}

impl fmt::Display for MobileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Failed { reason } => f.write_str(reason),
        }
    }
}

impl std::error::Error for MobileError {}

impl MobileError {
    fn new(message: impl fmt::Display) -> Self {
        Self::Failed {
            reason: message.to_string(),
        }
    }
}

impl From<uniffi::UnexpectedUniFFICallbackError> for MobileError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::new(e.reason)
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct TabInfo {
    pub id: u64,
    pub title: String,
    pub url: Option<String>,
    pub loading: bool,
    /// Kept out of the history, the session and sync; its WebView has its
    /// own cookies and storage.
    pub private: bool,
    /// Asleep: no WebView, its page loads once shown.
    pub asleep: bool,
}

/// What the browser screen shows.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BrowserState {
    pub tabs: Vec<TabInfo>,
    pub active: Option<u64>,
    pub active_url: Option<String>,
    pub active_secure: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub bookmarked: bool,
    /// A closed tab can be reopened.
    pub can_reopen_closed_tab: bool,
    /// The active tab's page crashed: it waits to be reloaded.
    pub active_crashed: bool,
}

/// The settings screen's general part.
#[derive(Debug, Clone, uniffi::Record)]
pub struct GeneralSettings {
    pub home_page: String,
    pub search_engine: String,
    pub engines: Vec<String>,
    /// Offer to save the passwords typed in pages, and fill them in.
    pub save_passwords: bool,
    /// Share the sites' cookies with the other devices of the sync group.
    pub sync_cookies: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PageLink {
    pub url: String,
    pub title: String,
}

/// A past search (`search`, `text` its terms) or a page of the history
/// (`text` its title) the address bar proposes.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SuggestionInfo {
    pub search: bool,
    pub text: String,
    pub url: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct VisitInfo {
    pub url: String,
    pub title: String,
    pub at: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct DeviceInfo {
    pub name: String,
    pub updated_at: u64,
    pub tabs: Vec<PageLink>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct SyncInfo {
    pub enabled: bool,
    /// The pairing code (secret).
    pub code: Option<String>,
    /// What the pairing QR code holds.
    pub qr_text: Option<String>,
    pub device_name: Option<String>,
    pub last_sync_at: Option<u64>,
    pub last_error: Option<String>,
    pub devices: Vec<DeviceInfo>,
}

/// The ad blocker's state for a tab, for its shield.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BlockerInfo {
    /// The ad blocker is on.
    pub enabled: bool,
    /// The tab's site is allowlisted: the blocker is off there.
    pub site_allowed: bool,
    /// What it stopped on the tab's page.
    pub blocked: u32,
    /// When the lists were downloaded (unix seconds); `None` before they
    /// first arrive.
    pub lists_updated: Option<i64>,
}

struct Inner {
    browser: Browser<HostEngine>,
    sync: SyncMembership,
    last_sync_at: Option<u64>,
    last_error: Option<String>,
}

#[derive(uniffi::Object)]
pub struct MobileBrowser {
    inner: Mutex<Inner>,
    /// Locked before `inner` when both are.
    extensions: Mutex<ExtensionManager>,
    /// Locked before `inner` when both are.
    user_scripts: Mutex<UserScriptManager>,
    /// The browser side of the extension APIs (storage, messages, tabs).
    /// Locked before `inner`, after `extensions`.
    hub: Mutex<Hub>,
    /// Serves the extensions' files.
    server: Arc<ExtensionServer>,
    /// The extensions' network rules, read for every request.
    rules: Arc<RwLock<RuleSet>>,
    /// The built-in ad blocker, read for every request after the rules.
    blocker: BlockerHandle,
    /// Its filters and policy, as the use cases see them.
    blocker_service: BlockerService,
    /// The lists are being loaded or downloaded.
    blocker_busy: AtomicBool,
    /// What the ad blocker stopped on each tab's page.
    blocked: Mutex<HashMap<u64, u32>>,
    extensions_dir: PathBuf,
    /// The profile's folder (the app's files dir).
    data_dir: PathBuf,
    /// What each tab's page offers to install, as it reported it. Never
    /// held while taking another lock.
    app_pages: Mutex<HashMap<u64, PageAppInfo>>,
    /// The installed applications. Never held while taking another lock.
    web_apps: Mutex<WebApps>,
    web_app_manager: application::WebAppManager,
}

fn parse(url: &str) -> Result<WebAddress, MobileError> {
    WebAddress::parse(url).map_err(MobileError::new)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl MobileBrowser {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn extensions_lock(&self) -> MutexGuard<'_, ExtensionManager> {
        self.extensions.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn user_scripts_lock(&self) -> MutexGuard<'_, UserScriptManager> {
        self.user_scripts.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn hub_lock(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Never held while taking another lock.
    fn blocked_lock(&self) -> MutexGuard<'_, HashMap<u64, u32>> {
        self.blocked.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn app_pages_lock(&self) -> MutexGuard<'_, HashMap<u64, PageAppInfo>> {
        self.app_pages.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn web_apps_lock(&self) -> MutexGuard<'_, WebApps> {
        self.web_apps.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The WebViews' cookies, when sync shares them, read with the browser
    /// unlocked (the UI thread would freeze meanwhile).
    fn read_cookies(&self) -> Option<Vec<CookieInfo>> {
        let host = {
            let inner = self.lock();
            if inner.sync.group().is_none() || !inner.browser.settings().device.sync_cookies {
                return None;
            }
            inner.browser.engine().host.clone()
        };
        host.cookies()
    }

    /// Changes the settings, then hands the ad blocker its new policy.
    fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), MobileError> {
        let mut inner = self.lock();
        let mut settings = inner.browser.settings().clone();
        change(&mut settings);
        inner
            .browser
            .update_settings(settings)
            .map_err(MobileError::new)?;
        follow_settings(&self.blocker_service, inner.browser.settings());
        Ok(())
    }

    /// Changes this device's own settings (not synced) and applies them.
    fn change_device_settings(
        &self,
        change: impl FnOnce(&mut domain::DeviceSettings),
    ) -> Result<(), MobileError> {
        use application::ports::WebEngine as _;
        let mut inner = self.lock();
        let mut device = inner.browser.settings().device.clone();
        change(&mut device);
        inner.browser.engine_mut().apply_device_settings(&device);
        inner
            .browser
            .update_device_settings(device)
            .map_err(MobileError::new)
    }

    /// `tabs.on*` events for the extensions, after the tabs changed.
    fn hub_tick(&self) {
        let extensions = self.extensions_lock().extensions().clone();
        let mut hub = self.hub_lock();
        let mut inner = self.lock();
        hub.tabs_changed(&mut BrowserHub {
            browser: &mut inner.browser,
            extensions: &extensions,
        });
    }
}

#[uniffi::export]
impl MobileBrowser {
    /// The browser on the profile kept in `data_dir` (the app's files dir).
    /// No tab is open: call [`Self::restore_session`] once the WebViews can
    /// be created. `relay_url` overrides the sync relay (tests).
    #[uniffi::constructor]
    pub fn new(
        data_dir: String,
        device_name: String,
        relay_url: Option<String>,
        host: Arc<dyn WebViewHost>,
        http: Arc<dyn SyncHttp>,
    ) -> Arc<Self> {
        let dir = PathBuf::from(data_dir);
        let settings = TomlSettingsRepository::new(dir.join("settings.toml"));
        let profile = application::ports::Profile {
            settings: Box::new(TomlSettingsRepository::new(dir.join("settings.toml"))),
            history: Box::new(JsonRepository::new(dir.join("history.json"))),
            bookmarks: Box::new(JsonRepository::new(dir.join("bookmarks.json"))),
            session: Box::new(JsonRepository::new(dir.join("session.json"))),
            // The app's private storage: not sealed further.
            credentials: Box::new(MergingRepository::new(CredentialsRepository::new(
                dir.join("credentials.json"),
            ))),
            seen_cookies: Box::new(SeenCookiesRepository::new(dir.join("shared-cookies.json"))),
            clock: Box::new(SystemClock),
        };
        let initial = application::ports::Repository::load(&settings).unwrap_or_default();
        let blocker = BlockerHandle::default();
        let blocker_http = http.clone();
        let blocker_service = BlockerService::new(
            blocker.clone(),
            Some(BlockerLists::new(
                dir.join("blocker"),
                Arc::new(move |url: &str| {
                    blocker_http
                        .download(url.to_owned())
                        .map_err(|e| e.to_string())
                }),
            )),
        );
        follow_settings(&blocker_service, &initial);
        let rules = Arc::new(RwLock::new(RuleSet::default()));
        let extensions_dir = dir.join("extensions");
        let user_scripts_dir = dir.join("userscripts");
        let page_token = new_token();
        let state_dir = dir.join("extension-state");
        let server = ExtensionServer::new(
            dir.join("extensions"),
            state_dir.join("versions.json"),
            page_token.clone(),
            Origins::Android,
            Bridge::Android,
        );
        let engine = HostEngine {
            host,
            rules: rules.clone(),
            extensions_dir: extensions_dir.clone(),
            state_dir: state_dir.clone(),
            user_scripts_dir: user_scripts_dir.clone(),
            page_token: page_token.clone(),
            extensions: Default::default(),
            user_scripts: Default::default(),
            server: server.clone(),
            credentials: initial.device.save_passwords,
            cookies_read: None,
            cookies_to_set: Vec::new(),
        };
        let mut browser = Browser::new(engine, initial, profile);
        let _ = browser.load_profile();
        let download_http = http.clone();
        let packages = Arc::new(ExtensionFolder::new(
            extensions_dir.clone(),
            Arc::new(move |url: &str| {
                download_http
                    .download(url.to_owned())
                    .map_err(|e| e.to_string())
            }),
        ));
        let repository = Box::new(JsonRepository::new(dir.join("extensions.json")));
        let extensions = ExtensionManager::load(repository, packages.clone()).unwrap_or_else(|e| {
            eprintln!("extensions: {e}");
            ExtensionManager::load(
                Box::new(JsonRepository::new(dir.join("extensions.json.unreadable"))),
                packages,
            )
            .expect("an empty list loads")
        });
        application::ports::WebEngine::set_extensions(
            browser.engine_mut(),
            extensions.extensions(),
        );
        let download_scripts = http.clone();
        let script_packages = Arc::new(UserScriptFolder::new(
            user_scripts_dir.clone(),
            Arc::new(move |url: &str| {
                download_scripts
                    .download(url.to_owned())
                    .map_err(|e| e.to_string())
            }),
        ));
        let script_list = || {
            Box::new(UserScriptRepository::new(
                dir.join("userscripts.json"),
                user_scripts_dir.clone(),
            ))
        };
        let user_scripts = UserScriptManager::load(script_list(), script_packages.clone())
            .unwrap_or_else(|e| {
                eprintln!("user scripts: {e}");
                UserScriptManager::load(
                    Box::new(UserScriptRepository::new(
                        dir.join("userscripts.json.unreadable"),
                        user_scripts_dir.clone(),
                    )),
                    script_packages,
                )
                .expect("an empty list loads")
            });
        application::ports::WebEngine::set_user_scripts(
            browser.engine_mut(),
            user_scripts.scripts(),
        );
        let mut hub = Hub::new(
            ScriptStorage::new(dir.join("script-storage"), page_token),
            Bridge::Android,
            extensions_dir.clone(),
            state_dir,
        );
        hub.set_blocker(blocker.clone());
        let store_http = http.clone();
        let sync = SyncMembership::new(Arc::new(SyncGroupsFile::new(
            SyncConfigFile::new(dir.join("sync.json")),
            device_name,
            relay_url.unwrap_or_else(|| DEFAULT_RELAY.to_owned()),
            Arc::new(move |key, relay| {
                Arc::new(EncryptedSyncStore::new(
                    key,
                    HostTransport {
                        http: store_http.clone(),
                        base: relay.to_owned(),
                    },
                ))
            }),
        )));
        let web_app_manager = webapps::manager(&dir, http.clone());
        Arc::new(Self {
            inner: Mutex::new(Inner {
                browser,
                sync,
                last_sync_at: None,
                last_error: None,
            }),
            extensions: Mutex::new(extensions),
            user_scripts: Mutex::new(user_scripts),
            hub: Mutex::new(hub),
            server,
            rules,
            blocker,
            blocker_service,
            blocker_busy: AtomicBool::new(false),
            blocked: Mutex::default(),
            extensions_dir,
            web_apps: Mutex::new(webapps::load(&web_app_manager)),
            web_app_manager,
            data_dir: dir,
            app_pages: Mutex::default(),
        })
    }

    pub fn restore_session(&self) -> Result<(), MobileError> {
        self.lock()
            .browser
            .restore_session()
            .map(|_| ())
            .map_err(MobileError::new)
    }

    pub fn state(&self) -> BrowserState {
        let inner = self.lock();
        let b = &inner.browser;
        let session = b.session();
        let active = session.active();
        BrowserState {
            tabs: session
                .tabs()
                .iter()
                .map(|t| TabInfo {
                    id: t.id().get(),
                    title: t.display_title().to_owned(),
                    url: t.address().map(ToString::to_string),
                    loading: t.is_loading(),
                    private: t.is_private(),
                    asleep: t.is_discarded(),
                })
                .collect(),
            active: session.active_id().map(TabId::get),
            active_url: active.and_then(|t| t.address()).map(ToString::to_string),
            active_secure: active
                .and_then(|t| t.address())
                .is_some_and(WebAddress::is_secure),
            can_go_back: active.is_some_and(|t| t.history().can_go_back()),
            can_go_forward: active.is_some_and(|t| t.history().can_go_forward()),
            bookmarked: b.is_active_bookmarked(),
            can_reopen_closed_tab: b.can_reopen_closed_tab(),
            active_crashed: session.active_id().is_some_and(|t| b.is_crashed(t)),
        }
    }

    // --- Tabs and navigation ---------------------------------------------

    /// Opens a tab on `url` (the home page when `None`), private or not.
    pub fn open_tab(&self, url: Option<String>, private: bool) -> Result<u64, MobileError> {
        let address = url.as_deref().map(parse).transpose()?;
        self.lock()
            .browser
            .open_tab_in(address, private)
            .map(TabId::get)
            .map_err(MobileError::new)
    }

    /// Closes every private tab.
    pub fn close_private_tabs(&self) {
        let closed = self.lock().browser.close_private_tabs();
        let mut blocked = self.blocked_lock();
        for id in &closed {
            blocked.remove(&id.get());
        }
        drop(blocked);
        let mut pages = self.app_pages_lock();
        for id in closed {
            pages.remove(&id.get());
        }
        drop(pages);
        self.hub_tick();
    }

    pub fn close_tab(&self, id: u64) {
        self.lock().browser.close_tab(TabId::new(id));
        self.blocked_lock().remove(&id);
        self.app_pages_lock().remove(&id);
        self.hub_tick();
    }

    /// Reopens the last tab closed where it was, shown.
    pub fn reopen_closed_tab(&self) -> Result<(), MobileError> {
        self.lock()
            .browser
            .reopen_closed_tab()
            .map(drop)
            .map_err(MobileError::new)?;
        self.hub_tick();
        Ok(())
    }

    /// Moves tab `id` to index `to` of all the tabs (private ones included).
    pub fn move_tab(&self, id: u64, to: u32) {
        self.lock().browser.move_tab(TabId::new(id), to as usize);
        self.hub_tick();
    }

    /// What the address bar proposes for `input`: past searches, then
    /// pages of the history.
    pub fn suggest(&self, input: String, limit: u32) -> Vec<SuggestionInfo> {
        self.lock()
            .browser
            .suggest(&input, limit as usize)
            .into_iter()
            .map(|s| match s {
                domain::Suggestion::Search { terms, address } => SuggestionInfo {
                    search: true,
                    text: terms,
                    url: address.to_string(),
                },
                domain::Suggestion::Page { title, address } => SuggestionInfo {
                    search: false,
                    text: title,
                    url: address.to_string(),
                },
            })
            .collect()
    }

    pub fn activate(&self, id: u64) {
        self.lock().browser.activate(TabId::new(id));
        self.hub_tick();
    }

    /// What was typed in the address bar: address, host name or search.
    pub fn submit(&self, input: String, new_tab: bool) -> Result<(), MobileError> {
        let target = if new_tab {
            Target::NewTab
        } else {
            Target::ActiveTab
        };
        self.lock()
            .browser
            .submit(&input, target)
            .map(|_| ())
            .map_err(MobileError::new)
    }

    pub fn open(&self, url: String, new_tab: bool) -> Result<(), MobileError> {
        let target = if new_tab {
            Target::NewTab
        } else {
            Target::ActiveTab
        };
        self.lock()
            .browser
            .load(parse(&url)?, target)
            .map_err(MobileError::new)
    }

    pub fn go_back(&self) {
        self.lock().browser.go_back();
    }

    pub fn go_forward(&self) {
        self.lock().browser.go_forward();
    }

    pub fn reload(&self) {
        self.lock().browser.reload();
    }

    pub fn go_home(&self) -> Result<(), MobileError> {
        self.lock().browser.go_home().map_err(MobileError::new)
    }

    // --- Events from the WebViews ----------------------------------------

    pub fn on_load_started(&self, tab: u64, url: String) {
        self.event(
            |tab_id, address| application::ports::EngineEvent::LoadStarted {
                tab: tab_id,
                address,
            },
            tab,
            &url,
        );
    }

    pub fn on_load_finished(&self, tab: u64, url: String) {
        self.event(
            |tab_id, address| application::ports::EngineEvent::LoadFinished {
                tab: tab_id,
                address,
            },
            tab,
            &url,
        );
    }

    pub fn on_title_changed(&self, tab: u64, title: String) {
        let _ = self
            .lock()
            .browser
            .handle(application::ports::EngineEvent::TitleChanged {
                tab: TabId::new(tab),
                title,
            });
        self.hub_tick();
    }

    /// The page of `tab` asked for a new window: a tab next to it, `tab`
    /// staying shown.
    pub fn on_new_window(&self, tab: u64, url: String) -> Result<(), MobileError> {
        let address = parse(&url)?;
        self.lock()
            .browser
            .handle(application::ports::EngineEvent::NewTabRequested {
                opener: Some(TabId::new(tab)),
                address,
                background: true,
            })
            .map_err(MobileError::new)?;
        self.hub_tick();
        Ok(())
    }

    /// The page of `tab` died (`onRenderProcessGone`: crashed, or its
    /// renderer killed by Android for memory): its WebView goes, the tab
    /// waits to be reloaded.
    pub fn on_page_crashed(&self, tab: u64) {
        let _ = self
            .lock()
            .browser
            .handle(application::ports::EngineEvent::PageCrashed {
                tab: TabId::new(tab),
                all: false,
            });
    }

    /// Puts the tabs not seen for `idle_seconds` to sleep (their WebView
    /// destroyed; 0: all but the one shown, Android short of memory), but
    /// those of `keep` (playing music...). Returns how many went to sleep.
    pub fn sleep_idle_tabs(&self, idle_seconds: u64, keep: Vec<u64>) -> u32 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let keep: Vec<TabId> = keep.into_iter().map(TabId::new).collect();
        self.lock()
            .browser
            .discard_idle(now, idle_seconds, &keep)
            .len() as u32
    }

    /// Saves history and open tabs (call when the app goes to background).
    pub fn persist(&self) -> Result<(), MobileError> {
        self.lock().browser.persist().map_err(MobileError::new)
    }

    // --- Bookmarks and history -------------------------------------------

    pub fn toggle_bookmark(&self) -> Result<bool, MobileError> {
        self.lock()
            .browser
            .toggle_bookmark()
            .map_err(MobileError::new)
    }

    pub fn bookmarks(&self) -> Vec<PageLink> {
        self.lock()
            .browser
            .bookmarks()
            .items()
            .iter()
            .map(|b| PageLink {
                url: b.address.to_string(),
                title: b.label().to_owned(),
            })
            .collect()
    }

    pub fn remove_bookmark(&self, url: String) -> Result<(), MobileError> {
        let address = parse(&url)?;
        self.lock()
            .browser
            .remove_bookmark(&address)
            .map_err(MobileError::new)
    }

    /// Latest visit of each page matching `query`, newest first.
    pub fn history(&self, query: String, limit: u32) -> Vec<VisitInfo> {
        self.lock()
            .browser
            .history()
            .search(&query, limit as usize)
            .into_iter()
            .map(|v| VisitInfo {
                url: v.address.to_string(),
                title: v.title.clone(),
                at: v.at,
            })
            .collect()
    }

    pub fn clear_history(&self) -> Result<(), MobileError> {
        self.lock()
            .browser
            .clear_history()
            .map_err(MobileError::new)
    }

    // --- Sync ----------------------------------------------------------

    pub fn sync_info(&self) -> SyncInfo {
        let inner = self.lock();
        let config = inner.sync.group();
        SyncInfo {
            enabled: config.is_some(),
            code: config.map(|c| c.code.clone()),
            qr_text: config.map(|c| c.qr_text.clone()),
            device_name: config.map(|c| c.device_name.clone()),
            last_sync_at: inner.last_sync_at,
            last_error: inner.last_error.clone(),
            devices: inner
                .browser
                .remote_devices()
                .iter()
                .map(|d| DeviceInfo {
                    name: d.name.clone(),
                    updated_at: d.updated_at,
                    tabs: d
                        .tabs
                        .iter()
                        .map(|t| PageLink {
                            url: t.address.to_string(),
                            title: t.title.clone(),
                        })
                        .collect(),
                })
                .collect(),
        }
    }

    /// Starts a new sync group with a fresh key.
    pub fn sync_turn_on(&self) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.sync.turn_on().map_err(MobileError::new)?;
        inner.last_sync_at = None;
        inner.last_error = None;
        Ok(())
    }

    /// Joins another device's group from its code (typed or scanned).
    pub fn sync_join(&self, code: String) -> Result<(), MobileError> {
        let mut inner = self.lock();
        inner.sync.join(&code).map_err(MobileError::new)?;
        inner.last_sync_at = None;
        inner.last_error = None;
        Ok(())
    }

    /// Leaves the group. Blocking (network): call it off the main thread.
    pub fn sync_turn_off(&self) -> Result<(), MobileError> {
        let leave = self.lock().sync.turn_off().map_err(MobileError::new)?;
        if let Some(leave) = leave
            && let Err(e) = leave.run()
        {
            // The key is forgotten anyway; the relay drops the record later.
            self.lock().last_error = Some(e.to_string());
        }
        Ok(())
    }

    /// Whether something changed since the last sync.
    pub fn has_unsynced_changes(&self) -> bool {
        self.lock().browser.has_unsynced_changes()
    }

    /// One sync round. Blocking (network): call it off the main thread.
    /// Does nothing while sync is off.
    pub fn sync_now(&self) -> Result<(), MobileError> {
        let cookies = self.read_cookies();
        let (store, record) = {
            let mut inner = self.lock();
            let inner = &mut *inner;
            inner.browser.engine_mut().cookies_read = cookies;
            let Some(round) = inner.sync.round(&mut inner.browser) else {
                return Ok(());
            };
            round
        };
        // The lock is not held during the network round.
        let result = sync_round(store.as_ref(), &record);
        let cookies = match &result {
            Ok(records) if records.iter().any(|r| !r.cookies.is_empty()) => self.read_cookies(),
            _ => None,
        };
        let mut inner = self.lock();
        match result {
            Ok(records) => {
                inner.last_sync_at = Some(now());
                inner.last_error = None;
                inner.browser.mark_synced();
                inner.browser.engine_mut().cookies_read = cookies;
                let applied = inner
                    .browser
                    .apply_remote(&records)
                    .map_err(MobileError::new);
                // Another device's settings may have come along.
                follow_settings(&self.blocker_service, inner.browser.settings());
                let engine = inner.browser.engine_mut();
                engine.cookies_read = None;
                let import = std::mem::take(&mut engine.cookies_to_set);
                let host = engine.host.clone();
                drop(inner);
                if !import.is_empty() {
                    host.set_cookies(import);
                }
                applied
            }
            Err(e) => {
                inner.last_error = Some(e.to_string());
                Err(MobileError::new(e))
            }
        }
    }

    // --- Ad blocker ----------------------------------------------------

    /// Loads the cached lists when none is loaded, then downloads them when
    /// due (once a day). Blocking (network): call it off the main thread,
    /// at start and when the app comes back. True when it set a new engine
    /// (what the app derived from the old one, its scriptlets, goes).
    pub fn update_blocker_lists(&self) -> bool {
        if self.blocker_busy.swap(true, Ordering::AcqRel) {
            return false;
        }
        let changed = update_filters(
            &self.blocker_service,
            !self.blocker_service.has_filters(),
            true,
            &|| (),
        );
        self.blocker_busy.store(false, Ordering::Release);
        changed
    }

    /// The ad blocker's state for `tab`'s page.
    pub fn blocker_info(&self, tab: u64) -> BlockerInfo {
        let inner = self.lock();
        let settings = inner.browser.settings();
        let host = inner
            .browser
            .session()
            .tabs()
            .iter()
            .find(|t| t.id().get() == tab)
            .and_then(|t| t.address())
            .and_then(|a| a.host())
            .map(str::to_owned);
        BlockerInfo {
            enabled: settings.blocker,
            site_allowed: host
                .as_deref()
                .is_some_and(|h| allowlisted(&settings.blocker_allowlist, h)),
            blocked: self.blocked_lock().get(&tab).copied().unwrap_or(0),
            lists_updated: self.blocker_service.filters_updated().map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64)
            }),
        }
    }

    /// The home page and the search engine, and the engines to choose from.
    pub fn general_settings(&self) -> GeneralSettings {
        let inner = self.lock();
        let s = inner.browser.settings();
        GeneralSettings {
            home_page: s.home_page.to_string(),
            search_engine: s.search_engine.name.clone(),
            engines: domain::SearchEngine::well_known()
                .into_iter()
                .map(|e| e.name)
                .collect(),
            save_passwords: s.device.save_passwords,
            sync_cookies: s.device.sync_cookies,
        }
    }

    /// Sets the home page: a full address or a host name.
    pub fn set_home_page(&self, input: String) -> Result<(), MobileError> {
        let address = WebAddress::parse_site(&input)
            .ok_or_else(|| MobileError::new(i18n::mobile::not_a_web_address(&input)))?;
        self.change_settings(|s| s.home_page = address)
    }

    /// Searches with the engine named `name` (one of the well known ones).
    pub fn set_search_engine(&self, name: String) -> Result<(), MobileError> {
        let engine = domain::SearchEngine::well_known()
            .into_iter()
            .find(|e| e.name == name)
            .ok_or_else(|| MobileError::new(i18n::mobile::unknown_search_engine(&name)))?;
        self.change_settings(|s| s.search_engine = engine)
    }

    /// Turns the ad blocker on or off (reload the page to apply it).
    pub fn set_blocker(&self, enabled: bool) -> Result<(), MobileError> {
        self.change_settings(|s| s.blocker = enabled)
    }

    /// Turns the ad blocker on or off for `host` and its subdomains (reload
    /// the page to apply it).
    pub fn set_blocker_for_site(&self, host: String, enabled: bool) -> Result<(), MobileError> {
        self.change_settings(|s| s.set_blocks_on(&host, enabled))
    }
}

impl MobileBrowser {
    fn event(
        &self,
        make: impl FnOnce(TabId, WebAddress) -> application::ports::EngineEvent,
        tab: u64,
        url: &str,
    ) {
        // Pages the domain does not track (data:, blob:...) are ignored.
        if let Ok(address) = WebAddress::parse(url) {
            let _ = self.lock().browser.handle(make(TabId::new(tab), address));
        }
        self.hub_tick();
    }
}

#[cfg(test)]
mod tests;
