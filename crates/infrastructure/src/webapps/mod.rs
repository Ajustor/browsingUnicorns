//! Sites installed as applications: what a page offers (its web app
//! manifest, or its title and icons), the files kept for each application
//! (`<profile>/webapps.json`, `<profile>/webapps/<id>.png`) and the
//! launchers made for them in the system's menus.

use std::path::PathBuf;
use std::sync::Arc;

use application::WebAppManager;
use application::ports::{AppLaunchers, AppManifests, WebAppError, WebAppIcons};
use domain::{AppManifest, IconCandidate, IconRef, ProfileId, WebApp, WebAppId};
use serde::Deserialize;

use crate::extensions::Download;
use crate::json_store::JsonRepository;

pub mod icon;
pub mod launcher;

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

/// A web app manifest's text, read; `None` when empty or not one.
pub fn parse_manifest(text: &str) -> Option<AppManifest> {
    if text.trim().is_empty() {
        return None;
    }
    let m: Manifest = serde_json::from_str(text).ok()?;
    Some(AppManifest {
        name: m.name,
        short_name: m.short_name,
        start_url: m.start_url,
        scope: m.scope,
        theme_color: m.theme_color,
        icons: m
            .icons
            .into_iter()
            .map(|i| IconRef {
                src: i.src,
                sizes: i.sizes.unwrap_or_default(),
                mime: i.mime.unwrap_or_default(),
                purpose: i.purpose.unwrap_or_default(),
            })
            .collect(),
    })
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

/// The icons kept in the profile's folder: PNG, and ICO on Windows.
pub struct FileIcons {
    pub files: WebAppFiles,
    pub download: Download,
}

impl WebAppIcons for FileIcons {
    fn store(
        &self,
        id: &WebAppId,
        icons: &[IconCandidate],
        fallback: Option<&[u8]>,
    ) -> Result<bool, WebAppError> {
        let image = match (icon::fetch_first(icons, &self.download), fallback) {
            (Some(image), _) => image,
            (None, None) => return Ok(false),
            (None, Some(fallback)) => icon::decode(fallback).ok_or_else(|| {
                WebAppError(i18n::errors::infrastructure::app_icon_unreadable().to_owned())
            })?,
        };
        icon::write_png(&image, &self.files.icon(id)).map_err(WebAppError)?;
        if cfg!(windows) {
            icon::write_ico(&image, &self.files.ico(id)).map_err(WebAppError)?;
        }
        Ok(true)
    }

    fn remove(&self, id: &WebAppId) {
        for path in [self.files.icon(id), self.files.ico(id)] {
            let _ = std::fs::remove_file(path);
        }
    }

    fn png(&self, id: &WebAppId) -> Option<Vec<u8>> {
        std::fs::read(self.files.icon(id)).ok()
    }
}

/// The launchers in the system's menus (`.desktop` files, Start menu
/// shortcuts, macOS applications).
pub struct SystemLaunchers {
    pub files: WebAppFiles,
    pub launch: Launch,
    /// Where they go (`None`: the system's own place).
    pub dir: Option<PathBuf>,
}

impl SystemLaunchers {
    fn dir(&self) -> Option<PathBuf> {
        self.dir.clone().or_else(launcher::default_dir)
    }
}

impl AppLaunchers for SystemLaunchers {
    fn create(&self, app: &WebApp) -> Result<(), WebAppError> {
        match self.dir() {
            Some(dir) => {
                launcher::create(&dir, app, &self.files, &self.launch).map_err(WebAppError)
            }
            None => Ok(()),
        }
    }

    fn remove(&self, app: &WebApp) {
        if let Some(dir) = self.dir() {
            launcher::remove(&dir, app);
        }
    }
}

/// Manifests downloaded (without the page's cookies).
pub struct DownloadedManifests(pub Download);

impl AppManifests for DownloadedManifests {
    fn fetch(&self, url: &str) -> Option<AppManifest> {
        let bytes = (self.0)(url)
            .map_err(|e| log::info!("manifest {url}: {e}"))
            .ok()?;
        parse_manifest(&String::from_utf8_lossy(&bytes))
    }
}

/// The applications of the profile in `profile_dir` on a computer: their
/// files there, launchers in the system's menus that start `launch`.
pub fn desktop_manager(
    profile_dir: impl Into<PathBuf>,
    download: Download,
    launch: Launch,
) -> WebAppManager {
    let files = WebAppFiles::new(profile_dir);
    WebAppManager::new(
        Box::new(files.list()),
        Arc::new(FileIcons {
            files: files.clone(),
            download: download.clone(),
        }),
        Some(Arc::new(SystemLaunchers {
            files,
            launch,
            dir: None,
        })),
        Some(Arc::new(DownloadedManifests(download))),
    )
}

/// The applications of the profile in `profile_dir` on Android: their
/// files there; the app pins their shortcuts itself.
pub fn mobile_manager(profile_dir: impl Into<PathBuf>, download: Download) -> WebAppManager {
    let files = WebAppFiles::new(profile_dir);
    WebAppManager::new(
        Box::new(files.list()),
        Arc::new(FileIcons { files, download }),
        None,
        None,
    )
}

#[cfg(test)]
mod tests;
