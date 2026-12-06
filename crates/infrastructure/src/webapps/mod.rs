//! Sites installed as applications: what a page offers (its web app
//! manifest, or its title and icons), the files kept for each application
//! (`<profile>/webapps.json`, `<profile>/webapps/<id>.png`) and the
//! launchers made for them in the system's menus.

use std::path::{Path, PathBuf};

use application::ports::Repository;
use domain::{ProfileId, WebAddress, WebApp, WebAppId, WebApps, parse_hex_color};
use serde::Deserialize;

use crate::extensions::Download;
use crate::json_store::JsonRepository;
use crate::page_scripts::webapp::PageAppInfo;

pub mod icon;
pub mod launcher;

/// What installing the page would make, before the user confirms (and may
/// rename it).
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub name: String,
    pub start: WebAddress,
    pub scope: Option<WebAddress>,
    pub theme_color: Option<[u8; 3]>,
    /// The icons to try, best first.
    pub icons: Vec<icon::Candidate>,
    /// Made from a web app manifest (a Progressive Web App), not only from
    /// the page.
    pub from_manifest: bool,
}

impl Proposal {
    pub fn app(&self, name: &str) -> WebApp {
        WebApp::new(
            name,
            self.start.clone(),
            self.scope.clone(),
            self.theme_color,
        )
    }
}

#[derive(Debug, Default, Deserialize)]
struct Manifest {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    short_name: Option<String>,
    #[serde(default)]
    start_url: Option<String>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    theme_color: Option<String>,
    #[serde(default)]
    icons: Vec<ManifestIcon>,
}

#[derive(Debug, Default, Deserialize)]
struct ManifestIcon {
    #[serde(default)]
    src: String,
    #[serde(default)]
    sizes: Option<String>,
    #[serde(default, rename = "type")]
    mime: Option<String>,
    #[serde(default)]
    purpose: Option<String>,
}

/// `relative` against `base`, as a web page's address.
fn resolve(base: &str, relative: &str) -> Option<WebAddress> {
    let url = url::Url::parse(base).ok()?.join(relative.trim()).ok()?;
    WebAddress::parse(url.as_str())
        .ok()
        .filter(|a| a.origin().is_some())
}

/// What installing the page at `address` would make. `manifest`: the text of
/// its manifest, when the page reported one (`info.manifest`, or fetched
/// since); without one, the page's title and icons.
pub fn propose(address: &WebAddress, info: &PageAppInfo, manifest: Option<&str>) -> Proposal {
    let manifest: Option<Manifest> = manifest
        .filter(|m| !m.trim().is_empty())
        .and_then(|m| serde_json::from_str(m).ok());
    let base = if info.manifest_url.is_empty() {
        address.as_str()
    } else {
        info.manifest_url.as_str()
    };
    let page_theme = parse_hex_color(&info.theme);
    let title = info.title.trim();
    let mut icons = Vec::new();
    let Some(manifest) = manifest else {
        icons.extend(page_icons(info));
        icons.extend(icon::Candidate::favicon_of(address));
        return Proposal {
            name: if title.is_empty() {
                address.host().unwrap_or_default().to_owned()
            } else {
                title.to_owned()
            },
            start: address.clone(),
            scope: None,
            theme_color: page_theme,
            icons,
            from_manifest: false,
        };
    };
    // The start must be one of the page's own site's (as the spec asks).
    let start = manifest
        .start_url
        .as_deref()
        .and_then(|s| resolve(base, s))
        .filter(|s| s.origin() == address.origin())
        .unwrap_or_else(|| address.clone());
    let scope = manifest.scope.as_deref().and_then(|s| resolve(base, s));
    let pick = |s: &Option<String>| {
        s.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let name = match (pick(&manifest.name), pick(&manifest.short_name)) {
        // A launcher shows a few words: the short name when the name is long.
        (Some(name), Some(short)) if name.chars().count() > 30 => short,
        (Some(name), _) => name,
        (None, Some(short)) => short,
        (None, None) if !title.is_empty() => title.to_owned(),
        (None, None) => address.host().unwrap_or_default().to_owned(),
    };
    for i in &manifest.icons {
        if let Some(url) = resolve(base, &i.src) {
            icons.push(icon::Candidate::new(
                url,
                i.sizes.as_deref().unwrap_or(""),
                i.mime.as_deref().unwrap_or(""),
                i.purpose.as_deref().unwrap_or(""),
            ));
        }
    }
    icons.extend(page_icons(info));
    icons.extend(icon::Candidate::favicon_of(address));
    Proposal {
        name,
        start,
        scope,
        theme_color: manifest
            .theme_color
            .as_deref()
            .and_then(parse_hex_color)
            .or(page_theme),
        icons: icon::best_first(icons),
        from_manifest: true,
    }
}

fn page_icons(info: &PageAppInfo) -> Vec<icon::Candidate> {
    info.icons
        .iter()
        .filter_map(|i| {
            let url = WebAddress::parse(&i.src).ok()?;
            Some(icon::Candidate::new(url, &i.sizes, &i.mime, ""))
        })
        .collect()
}

/// The files of a profile's applications.
#[derive(Debug, Clone)]
pub struct WebAppFiles {
    profile_dir: PathBuf,
}

impl WebAppFiles {
    pub fn new(profile_dir: impl Into<PathBuf>) -> Self {
        Self {
            profile_dir: profile_dir.into(),
        }
    }

    pub fn list(&self) -> JsonRepository {
        JsonRepository::new(self.profile_dir.join("webapps.json"))
    }

    pub fn load(&self) -> WebApps {
        self.list().load().unwrap_or_else(|e| {
            log::warn!("installed applications: {e}");
            WebApps::default()
        })
    }

    fn dir(&self) -> PathBuf {
        self.profile_dir.join("webapps")
    }

    /// The application's icon (PNG, 256 px).
    pub fn icon(&self, id: &WebAppId) -> PathBuf {
        self.dir().join(format!("{id}.png"))
    }

    /// The same icon for Windows' shortcuts (ICO).
    pub fn ico(&self, id: &WebAppId) -> PathBuf {
        self.dir().join(format!("{id}.ico"))
    }
}

/// How the system starts an application: the browser's executable (the
/// AppImage on Linux when it runs from one) on the profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub exe: PathBuf,
    pub profile: ProfileId,
}

impl Launch {
    /// The arguments that open application `id`.
    pub fn args(&self, id: &WebAppId) -> Vec<String> {
        vec![
            "--profile".into(),
            self.profile.as_str().into(),
            "--app".into(),
            id.as_str().into(),
        ]
    }
}

/// Installs, removes and refreshes a profile's applications.
pub struct Installer {
    pub files: WebAppFiles,
    pub launch: Launch,
    pub download: Download,
    /// Where the system's launchers go (`None`: the system's own place).
    pub launchers: Option<PathBuf>,
}

impl Installer {
    fn launcher_dir(&self) -> Option<PathBuf> {
        self.launchers.clone().or_else(launcher::default_dir)
    }

    /// Installs `app` (a new one, or again): its icon from `icons` (the
    /// first that loads, else `fallback`, a PNG), its launcher, its entry in
    /// the list. Blocking: it downloads.
    pub fn install(
        &self,
        app: &WebApp,
        icons: &[icon::Candidate],
        fallback: &[u8],
    ) -> Result<(), String> {
        let image = icon::fetch_first(icons, &self.download)
            .or_else(|| icon::decode(fallback))
            .ok_or_else(|| i18n::errors::infrastructure::app_icon_unreadable().to_owned())?;
        let png = self.files.icon(&app.id);
        icon::write_png(&image, &png)?;
        if cfg!(windows) {
            icon::write_ico(&image, &self.files.ico(&app.id))?;
        }
        let list = self.files.list();
        let mut apps: WebApps = list.load().map_err(|e| e.to_string())?;
        apps.install(app.clone());
        list.save(&apps).map_err(|e| e.to_string())?;
        if let Some(dir) = self.launcher_dir() {
            launcher::create(&dir, app, &self.files, &self.launch)?;
        }
        Ok(())
    }

    /// Removes application `id`: its launcher, its icon, its entry.
    pub fn uninstall(&self, id: &WebAppId) -> Result<(), String> {
        let list = self.files.list();
        let mut apps: WebApps = list.load().map_err(|e| e.to_string())?;
        let app = apps.get(id).cloned();
        apps.remove(id);
        list.save(&apps).map_err(|e| e.to_string())?;
        if let (Some(dir), Some(app)) = (self.launcher_dir(), app) {
            launcher::remove(&dir, &app);
        }
        for path in [self.files.icon(id), self.files.ico(id)] {
            let _ = std::fs::remove_file(path);
        }
        Ok(())
    }

    /// Writes the launchers again where they changed (the browser moved:
    /// an AppImage downloaded again elsewhere).
    pub fn refresh(&self, apps: &WebApps) {
        let Some(dir) = self.launcher_dir() else {
            return;
        };
        for app in apps.items() {
            if let Err(e) = launcher::create(&dir, app, &self.files, &self.launch) {
                log::warn!("launcher of {}: {e}", app.name);
            }
        }
    }
}

/// The PNG of application `id` from `dir` (the profile's folder), for its
/// window's icon.
pub fn icon_png(profile_dir: &Path, id: &WebAppId) -> Option<Vec<u8>> {
    std::fs::read(WebAppFiles::new(profile_dir).icon(id)).ok()
}

#[cfg(test)]
mod tests;
