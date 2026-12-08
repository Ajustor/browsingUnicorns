//! Sites installed as applications: the list kept on disk, their icons and
//! the system's launchers. Several windows (processes) share the list: each
//! change reads it again first.

use std::sync::{Arc, Mutex};

use domain::{IconCandidate, PageAppInfo, Proposal, WebAddress, WebApp, WebAppId, WebApps};

use crate::ports::{AppLaunchers, AppManifests, Repository, WebAppError, WebAppIcons};

/// Installs, removes and lists a profile's applications. Cheap to clone:
/// installing downloads, callers run it off the UI thread.
#[derive(Clone)]
pub struct WebAppManager {
    list: Arc<Mutex<Box<dyn Repository<WebApps>>>>,
    icons: Arc<dyn WebAppIcons>,
    /// `None` where the system has none (Android: the app pins shortcuts).
    launchers: Option<Arc<dyn AppLaunchers>>,
    /// `None` where the page's report is all there is.
    manifests: Option<Arc<dyn AppManifests>>,
}

impl WebAppManager {
    pub fn new(
        list: Box<dyn Repository<WebApps>>,
        icons: Arc<dyn WebAppIcons>,
        launchers: Option<Arc<dyn AppLaunchers>>,
        manifests: Option<Arc<dyn AppManifests>>,
    ) -> Self {
        Self {
            list: Arc::new(Mutex::new(list)),
            icons,
            launchers,
            manifests,
        }
    }

    fn list(&self) -> std::sync::MutexGuard<'_, Box<dyn Repository<WebApps>>> {
        self.list
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The installed applications, as saved now (none when unreadable).
    pub fn load(&self) -> WebApps {
        self.list().load().unwrap_or_else(|e| {
            log::warn!("installed applications: {e}");
            WebApps::default()
        })
    }

    /// What installing the page at `address` would make, from what it
    /// reported; its manifest is read here when the page could not.
    /// Blocking when it is.
    pub fn propose(&self, address: &WebAddress, info: &PageAppInfo) -> Proposal {
        if info.manifest.is_none()
            && info.has_manifest()
            && let Some(manifests) = &self.manifests
        {
            let mut info = info.clone();
            info.manifest = manifests.fetch(&info.manifest_url);
            return Proposal::for_page(address, &info);
        }
        Proposal::for_page(address, info)
    }

    /// Installs `app` (a new one, or again): its icon from `icons` (the
    /// first that loads, else `fallback`), its launcher, its entry in the
    /// list. Blocking: it downloads.
    pub fn install(
        &self,
        app: &WebApp,
        icons: &[IconCandidate],
        fallback: Option<&[u8]>,
    ) -> Result<(), WebAppError> {
        if !self.icons.store(&app.id, icons, fallback)? {
            // None: the app draws one (its initial on its color).
            self.icons.remove(&app.id);
        }
        {
            let list = self.list();
            let mut apps = list.load()?;
            apps.install(app.clone());
            list.save(&apps)?;
        }
        if let Some(launchers) = &self.launchers {
            launchers.create(app)?;
        }
        Ok(())
    }

    /// Removes application `id`: its launcher, its icon, its entry. The
    /// application removed, if it was installed.
    pub fn uninstall(&self, id: &WebAppId) -> Result<Option<WebApp>, WebAppError> {
        let app = {
            let list = self.list();
            let mut apps = list.load()?;
            let app = apps.get(id).cloned();
            if apps.remove(id) {
                list.save(&apps)?;
            }
            app
        };
        if let (Some(launchers), Some(app)) = (&self.launchers, &app) {
            launchers.remove(app);
        }
        self.icons.remove(id);
        Ok(app)
    }

    /// Writes the launchers of `apps` again (the browser moved: an AppImage
    /// downloaded again elsewhere). Failures are logged.
    pub fn refresh_launchers(&self, apps: &WebApps) {
        let Some(launchers) = &self.launchers else {
            return;
        };
        for app in apps.items() {
            if let Err(e) = launchers.create(app) {
                log::warn!("launcher of {}: {e}", app.name);
            }
        }
    }

    /// The icon of application `id` (PNG).
    pub fn icon_png(&self, id: &WebAppId) -> Option<Vec<u8>> {
        self.icons.png(id)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use domain::AppManifest;

    use super::*;
    use crate::ports::RepositoryError;

    #[derive(Default, Clone)]
    struct Memory(Arc<Mutex<WebApps>>);

    impl Repository<WebApps> for Memory {
        fn load(&self) -> Result<WebApps, RepositoryError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, value: &WebApps) -> Result<(), RepositoryError> {
            *self.0.lock().unwrap() = value.clone();
            Ok(())
        }
    }

    /// Icons that "load" when their address ends with `good.png`.
    #[derive(Default)]
    struct Icons(Mutex<HashMap<WebAppId, Vec<u8>>>);

    impl WebAppIcons for Icons {
        fn store(
            &self,
            id: &WebAppId,
            icons: &[IconCandidate],
            fallback: Option<&[u8]>,
        ) -> Result<bool, WebAppError> {
            let bytes = if icons.iter().any(|i| i.url.as_str().ends_with("good.png")) {
                b"site".to_vec()
            } else if let Some(fallback) = fallback {
                if fallback.is_empty() {
                    return Err(WebAppError("unreadable".into()));
                }
                fallback.to_vec()
            } else {
                return Ok(false);
            };
            self.0.lock().unwrap().insert(id.clone(), bytes);
            Ok(true)
        }
        fn remove(&self, id: &WebAppId) {
            self.0.lock().unwrap().remove(id);
        }
        fn png(&self, id: &WebAppId) -> Option<Vec<u8>> {
            self.0.lock().unwrap().get(id).cloned()
        }
    }

    #[derive(Default)]
    struct Launchers(Mutex<Vec<String>>);

    impl AppLaunchers for Launchers {
        fn create(&self, app: &WebApp) -> Result<(), WebAppError> {
            let mut made = self.0.lock().unwrap();
            if !made.contains(&app.name) {
                made.push(app.name.clone());
            }
            Ok(())
        }
        fn remove(&self, app: &WebApp) {
            self.0.lock().unwrap().retain(|n| n != &app.name);
        }
    }

    struct Manifests;

    impl AppManifests for Manifests {
        fn fetch(&self, _: &str) -> Option<AppManifest> {
            Some(AppManifest {
                name: Some("Fetched".into()),
                ..AppManifest::default()
            })
        }
    }

    fn addr(s: &str) -> WebAddress {
        WebAddress::parse(s).unwrap()
    }

    fn manager(launchers: Option<Arc<Launchers>>) -> (WebAppManager, Arc<Icons>) {
        let icons = Arc::new(Icons::default());
        let manager = WebAppManager::new(
            Box::new(Memory::default()),
            icons.clone(),
            launchers.map(|l| l as Arc<dyn AppLaunchers>),
            Some(Arc::new(Manifests)),
        );
        (manager, icons)
    }

    #[test]
    fn installed_then_removed() {
        let launchers = Arc::new(Launchers::default());
        let (apps, icons) = manager(Some(launchers.clone()));
        let app = WebApp::new("Mail", addr("https://a.com/"), None, None);
        let good = IconCandidate::new(addr("https://a.com/good.png"), "", "", "");
        apps.install(&app, &[good], None).unwrap();
        assert_eq!(apps.load().get(&app.id), Some(&app));
        assert_eq!(apps.icon_png(&app.id), Some(b"site".to_vec()));
        assert_eq!(*launchers.0.lock().unwrap(), ["Mail"]);
        apps.refresh_launchers(&apps.load());
        assert_eq!(apps.uninstall(&app.id).unwrap(), Some(app.clone()));
        assert!(apps.load().items().is_empty());
        assert!(icons.0.lock().unwrap().is_empty());
        assert!(launchers.0.lock().unwrap().is_empty());
        assert_eq!(apps.uninstall(&app.id).unwrap(), None);
    }

    #[test]
    fn without_an_icon_the_fallback_none_or_an_error() {
        let (apps, icons) = manager(None);
        let a = WebApp::new("A", addr("https://a.com/"), None, None);
        apps.install(&a, &[], Some(b"browser")).unwrap();
        assert_eq!(apps.icon_png(&a.id), Some(b"browser".to_vec()));
        // Without a fallback (Android): installed, without an icon.
        icons
            .0
            .lock()
            .unwrap()
            .insert(a.id.clone(), b"old".to_vec());
        apps.install(&a, &[], None).unwrap();
        assert_eq!(apps.icon_png(&a.id), None);
        let b = WebApp::new("B", addr("https://b.com/"), None, None);
        assert!(apps.install(&b, &[], Some(b"")).is_err());
        assert_eq!(apps.load().get(&b.id), None);
    }

    #[test]
    fn a_manifest_the_page_could_not_read_is_fetched() {
        let (apps, _) = manager(None);
        let info = PageAppInfo {
            url: "https://a.com/".into(),
            manifest_url: "https://a.com/m.json".into(),
            ..PageAppInfo::default()
        };
        let p = apps.propose(&addr("https://a.com/"), &info);
        assert!(p.from_manifest);
        assert_eq!(p.name, "Fetched");
        let p = apps.propose(&addr("https://a.com/"), &PageAppInfo::default());
        assert!(!p.from_manifest);
    }
}
