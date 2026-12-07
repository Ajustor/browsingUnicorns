//! Sites installed as applications on Android: what the page shown offers
//! (its web app manifest, reported by the `webapp` page script, or its
//! title and icons), the installed ones (`webapps.json`, their icons in
//! `webapps/<id>.png`, as on the desktop). The app pins a shortcut for each
//! on the home screen; it opens in an activity of its own.

use std::path::Path;

use application::ports::Repository;
use domain::{TabId, WebAddress, WebApp, WebAppId, WebApps};
use infrastructure::extensions::Download;
use infrastructure::page_scripts::webapp::{self, PageAppInfo};
use infrastructure::webapps::{Proposal, WebAppFiles, icon, propose};

use crate::{MobileBrowser, MobileError, PageTarget};

/// What installing the page shown would make, before the user confirms
/// (and may rename it).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AppOffer {
    pub name: String,
    pub start_url: String,
    /// Made from a web app manifest: a Progressive Web App.
    pub pwa: bool,
    /// The application starting there is already installed.
    pub installed: bool,
}

/// An installed application.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct WebAppInfo {
    /// 16 hex digits.
    pub id: String,
    pub name: String,
    pub start_url: String,
    /// Its pages: the addresses under this one.
    pub scope_url: String,
    /// `0xRRGGBB`, when the site gave one.
    pub theme_color: Option<u32>,
    /// Its icon (PNG, 256 px), when one of the site's could be read.
    pub icon_path: Option<String>,
}

impl WebAppInfo {
    fn new(app: &WebApp, files: &WebAppFiles) -> Self {
        let icon = files.icon(&app.id);
        Self {
            id: app.id.to_string(),
            name: app.name.clone(),
            start_url: app.start.to_string(),
            scope_url: app.scope.to_string(),
            theme_color: app
                .theme_color
                .map(|[r, g, b]| u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)),
            icon_path: icon.is_file().then(|| icon.to_string_lossy().into_owned()),
        }
    }
}

/// The installed application `id` of the profile in `data_dir` (the app's
/// files dir): what its activity opens, without the browser.
#[uniffi::export]
pub fn installed_web_app(data_dir: String, id: String) -> Option<WebAppInfo> {
    let files = WebAppFiles::new(data_dir);
    let id = WebAppId::parse(&id)?;
    files
        .load()
        .get(&id)
        .map(|app| WebAppInfo::new(app, &files))
}

/// Whether `url` is one of the pages of the application whose scope is
/// `scope_url`: it stays in its window.
#[uniffi::export]
pub fn web_app_owns(scope_url: String, url: String) -> bool {
    let (Ok(scope), Ok(address)) = (WebAddress::parse(&scope_url), WebAddress::parse(&url)) else {
        return false;
    };
    address.origin().is_some()
        && address.origin() == scope.origin()
        && address.path().starts_with(scope.path())
}

impl MobileBrowser {
    /// A page's report of what it offers (`webapp.info`), kept for its tab;
    /// `false` for any other message. Private tabs install nothing.
    pub(crate) fn web_app_message(&self, from: &PageTarget, message: &str) -> bool {
        let Some(info) = webapp::info(message) else {
            return false;
        };
        if let PageTarget::Tab { tab } = from {
            let private = self
                .lock()
                .browser
                .session()
                .tabs()
                .iter()
                .any(|t| t.id().get() == *tab && t.is_private());
            if !private {
                self.app_pages_lock().insert(*tab, info);
            }
        }
        true
    }

    /// What installing `tab`'s page would make: from what the page
    /// reported when it is of the same site, else from its title.
    fn proposal(&self, tab: u64) -> Option<Proposal> {
        let (address, title) = {
            let inner = self.lock();
            let t = inner
                .browser
                .session()
                .tabs()
                .iter()
                .find(|t| t.id() == TabId::new(tab))?;
            if t.is_private() {
                return None;
            }
            (t.address()?.clone(), t.display_title().to_owned())
        };
        if !matches!(address.scheme(), "http" | "https") {
            return None;
        }
        let reported = self
            .app_pages_lock()
            .get(&tab)
            .filter(|i| WebAddress::parse(&i.url).is_ok_and(|u| u.origin() == address.origin()))
            .cloned();
        let info = match reported {
            // The page reported, then moved within its site (a single-page
            // app): its manifest still holds, its title is the tab's.
            Some(mut info) => {
                if info.url != address.as_str() {
                    info.title = title;
                }
                info
            }
            None => PageAppInfo {
                url: address.to_string(),
                title,
                ..Default::default()
            },
        };
        let manifest = info.manifest.clone();
        Some(propose(&address, &info, Some(&manifest)))
    }

    fn web_app_files(&self) -> WebAppFiles {
        WebAppFiles::new(&self.data_dir)
    }
}

#[uniffi::export]
impl MobileBrowser {
    /// What installing `tab`'s page would make; `None` for a page that
    /// can't be installed (private tab, not a web page).
    pub fn app_offer(&self, tab: u64) -> Option<AppOffer> {
        let proposal = self.proposal(tab)?;
        let installed = self
            .web_apps_lock()
            .get(&WebAppId::of(&proposal.start))
            .is_some();
        Some(AppOffer {
            name: proposal.name,
            start_url: proposal.start.to_string(),
            pwa: proposal.from_manifest,
            installed,
        })
    }

    /// Installs `tab`'s page as the application `name` (again: replaces
    /// it): its icon, the first of the site's that loads, and its entry.
    /// Blocking (network): call it off the main thread.
    pub fn install_app(&self, tab: u64, name: String) -> Result<WebAppInfo, MobileError> {
        let proposal = self
            .proposal(tab)
            .ok_or_else(|| MobileError::new(i18n::mobile::not_installable()))?;
        let app = proposal.app(&name);
        let files = self.web_app_files();
        let http = self.http.clone();
        let download: Download = std::sync::Arc::new(move |url: &str| {
            http.download(url.to_owned()).map_err(|e| e.to_string())
        });
        let icon_file = files.icon(&app.id);
        match icon::fetch_first(&proposal.icons, &download) {
            Some(image) => icon::write_png(&image, &icon_file).map_err(MobileError::new)?,
            // The app draws one (its initial on its color).
            None => remove_file(&icon_file),
        }
        let mut apps = self.web_apps_lock();
        apps.install(app.clone());
        files.list().save(&*apps).map_err(MobileError::new)?;
        Ok(WebAppInfo::new(&app, &files))
    }

    /// The installed applications, by name.
    pub fn web_apps(&self) -> Vec<WebAppInfo> {
        let files = self.web_app_files();
        self.web_apps_lock()
            .items()
            .iter()
            .map(|a| WebAppInfo::new(a, &files))
            .collect()
    }

    /// Removes application `id` (its entry and its icon).
    pub fn uninstall_app(&self, id: String) -> Result<(), MobileError> {
        let Some(id) = WebAppId::parse(&id) else {
            return Ok(());
        };
        let files = self.web_app_files();
        let mut apps = self.web_apps_lock();
        if apps.remove(&id) {
            files.list().save(&*apps).map_err(MobileError::new)?;
        }
        remove_file(&files.icon(&id));
        Ok(())
    }
}

/// The installed applications of the profile in `dir`.
pub(crate) fn load(dir: &Path) -> WebApps {
    WebAppFiles::new(dir).load()
}

fn remove_file(path: &Path) {
    let _ = std::fs::remove_file(path);
}
