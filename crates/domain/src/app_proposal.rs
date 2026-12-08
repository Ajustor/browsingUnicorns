//! What installing a page as an application would make: from its web app
//! manifest (a Progressive Web App), or from the page itself (its title and
//! icons). The manifest and the page's report arrive here already read.

use crate::{WebAddress, WebApp, parse_hex_color};

/// The side of an application's icon, in pixels.
pub const APP_ICON_SIDE: u32 = 256;

/// An icon as a manifest or a page declares it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IconRef {
    /// Its address, relative to the manifest's or absolute (a page's).
    pub src: String,
    /// `sizes`: `"192x192"`, `"any"`, several, or empty.
    pub sizes: String,
    /// `type`: `"image/png"`…, or empty.
    pub mime: String,
    /// `purpose`: `"maskable"`, `"any maskable"`…, or empty.
    pub purpose: String,
}

/// What a web app manifest says (the members read here).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppManifest {
    pub name: Option<String>,
    pub short_name: Option<String>,
    pub start_url: Option<String>,
    pub scope: Option<String>,
    pub theme_color: Option<String>,
    pub icons: Vec<IconRef>,
}

/// What a page reported about itself (its page script).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageAppInfo {
    /// The page's address when it reported.
    pub url: String,
    pub title: String,
    /// Its `<link rel="manifest">`, empty without one.
    pub manifest_url: String,
    /// The manifest, when the page could fetch and it could be read.
    pub manifest: Option<AppManifest>,
    /// The icons it links (`<link rel="icon">`, `apple-touch-icon`).
    pub icons: Vec<IconRef>,
    /// Its `<meta name="theme-color">`.
    pub theme: String,
}

impl PageAppInfo {
    /// Whether the page links a manifest: a Progressive Web App.
    pub fn has_manifest(&self) -> bool {
        !self.manifest_url.is_empty()
    }
}

/// An icon a site offers, as ranked for an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconCandidate {
    pub url: WebAddress,
    /// Its biggest declared side (`sizes`), 0 when not said (`any`, none).
    pub size: u32,
    /// Made to be cut to a shape (`purpose: maskable` only): its edges are
    /// padding.
    pub maskable: bool,
    /// SVG, which is not drawn.
    pub svg: bool,
}

impl IconCandidate {
    pub fn new(url: WebAddress, sizes: &str, mime: &str, purpose: &str) -> Self {
        let size = sizes
            .split_whitespace()
            .filter_map(|s| {
                let (w, h) = s
                    .to_ascii_lowercase()
                    .split_once('x')
                    .map(|(w, h)| (w.to_owned(), h.to_owned()))?;
                Some(w.parse::<u32>().ok()?.max(h.parse::<u32>().ok()?))
            })
            .max()
            .unwrap_or(0);
        let purposes: Vec<&str> = purpose.split_whitespace().collect();
        let maskable = !purposes.is_empty() && !purposes.contains(&"any");
        let svg = mime.contains("svg") || url.path().to_ascii_lowercase().ends_with(".svg");
        Self {
            url,
            size,
            maskable,
            svg,
        }
    }

    /// `/favicon.ico` of the site of `address`: the last resort.
    pub fn favicon_of(address: &WebAddress) -> Option<Self> {
        let url = WebAddress::parse(&format!("{}/favicon.ico", address.origin()?)).ok()?;
        Some(Self::new(url, "", "", ""))
    }

    /// How good it is: drawable, not cut, big enough, near [`APP_ICON_SIDE`].
    fn rank(&self) -> (bool, bool, bool, u32) {
        let size = if self.size == 0 { 64 } else { self.size };
        (
            !self.svg,
            !self.maskable,
            size >= 128,
            u32::MAX - size.abs_diff(APP_ICON_SIDE),
        )
    }
}

/// `icons` best first, each address once.
pub fn best_icons_first(mut icons: Vec<IconCandidate>) -> Vec<IconCandidate> {
    let mut seen = std::collections::HashSet::new();
    icons.retain(|i| seen.insert(i.url.as_str().to_owned()));
    // Stable: among equals, the manifest's order.
    icons.sort_by_key(|i| std::cmp::Reverse(i.rank()));
    icons
}

/// What installing the page would make, before the user confirms (and may
/// rename it).
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub name: String,
    pub start: WebAddress,
    pub scope: Option<WebAddress>,
    pub theme_color: Option<[u8; 3]>,
    /// The icons to try, best first.
    pub icons: Vec<IconCandidate>,
    /// Made from a web app manifest (a Progressive Web App), not only from
    /// the page.
    pub from_manifest: bool,
}

impl Proposal {
    /// What installing the page at `address` would make, from what it
    /// reported: its manifest when it has one, else its title and icons.
    pub fn for_page(address: &WebAddress, info: &PageAppInfo) -> Self {
        let base = if info.manifest_url.is_empty() {
            address.as_str()
        } else {
            info.manifest_url.as_str()
        };
        let page_theme = parse_hex_color(&info.theme);
        let title = info.title.trim();
        let mut icons = Vec::new();
        let Some(manifest) = &info.manifest else {
            icons.extend(page_icons(info));
            icons.extend(IconCandidate::favicon_of(address));
            return Self {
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
                icons.push(IconCandidate::new(url, &i.sizes, &i.mime, &i.purpose));
            }
        }
        icons.extend(page_icons(info));
        icons.extend(IconCandidate::favicon_of(address));
        Self {
            name,
            start,
            scope,
            theme_color: manifest
                .theme_color
                .as_deref()
                .and_then(parse_hex_color)
                .or(page_theme),
            icons: best_icons_first(icons),
            from_manifest: true,
        }
    }

    /// The application, named `name`.
    pub fn app(&self, name: &str) -> WebApp {
        WebApp::new(
            name,
            self.start.clone(),
            self.scope.clone(),
            self.theme_color,
        )
    }
}

/// `relative` against `base`, as a web page's address.
fn resolve(base: &str, relative: &str) -> Option<WebAddress> {
    let url = url::Url::parse(base).ok()?.join(relative.trim()).ok()?;
    WebAddress::parse(url.as_str())
        .ok()
        .filter(|a| a.origin().is_some())
}

fn page_icons(info: &PageAppInfo) -> Vec<IconCandidate> {
    info.icons
        .iter()
        .filter_map(|i| {
            let url = WebAddress::parse(&i.src).ok()?;
            Some(IconCandidate::new(url, &i.sizes, &i.mime, ""))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(s: &str) -> WebAddress {
        WebAddress::parse(s).unwrap()
    }

    fn page(manifest_url: &str, manifest: Option<AppManifest>) -> PageAppInfo {
        PageAppInfo {
            url: "https://mail.example.com/u/0/inbox".into(),
            title: "Inbox - Mail".into(),
            manifest_url: manifest_url.into(),
            manifest,
            icons: vec![IconRef {
                src: "https://mail.example.com/favicon-32.png".into(),
                sizes: "32x32".into(),
                mime: "image/png".into(),
                purpose: String::new(),
            }],
            theme: "#202124".into(),
        }
    }

    fn icon(src: &str, sizes: &str, mime: &str, purpose: &str) -> IconRef {
        IconRef {
            src: src.into(),
            sizes: sizes.into(),
            mime: mime.into(),
            purpose: purpose.into(),
        }
    }

    fn mail_manifest() -> AppManifest {
        AppManifest {
            name: Some("Example Mail, the mail of the example company".into()),
            short_name: Some("Mail".into()),
            start_url: Some("/u/0/?source=pwa".into()),
            scope: Some("/u/".into()),
            theme_color: Some("#1a73e8".into()),
            icons: vec![
                icon("icons/96.png", "96x96", "image/png", ""),
                icon("icons/192.png", "192x192", "image/png", ""),
                icon("icons/512-maskable.png", "512x512", "image/png", "maskable"),
                icon("icons/logo.svg", "any", "image/svg+xml", ""),
                icon("icons/256.png", "256x256", "", "any maskable"),
            ],
        }
    }

    #[test]
    fn a_manifest_gives_the_name_start_scope_color_and_icons() {
        let info = page(
            "https://mail.example.com/static/manifest.json",
            Some(mail_manifest()),
        );
        let p = Proposal::for_page(&addr(&info.url), &info);
        assert!(p.from_manifest);
        // The name is long: the short one.
        assert_eq!(p.name, "Mail");
        assert_eq!(p.start.as_str(), "https://mail.example.com/u/0/?source=pwa");
        assert_eq!(
            p.scope.as_ref().unwrap().as_str(),
            "https://mail.example.com/u/"
        );
        assert_eq!(p.theme_color, Some([0x1a, 0x73, 0xe8]));
        let order: Vec<&str> = p.icons.iter().map(|i| i.url.path()).collect();
        assert_eq!(
            order,
            [
                "/static/icons/256.png",
                "/static/icons/192.png",
                "/static/icons/96.png",
                // Its size not said: counted as 64 px.
                "/favicon.ico",
                "/favicon-32.png",
                "/static/icons/512-maskable.png",
                "/static/icons/logo.svg",
            ]
        );
        let app = p.app("Mail");
        assert!(app.in_scope(&addr("https://mail.example.com/u/1/")));
        assert!(!app.in_scope(&addr("https://accounts.example.com/")));
    }

    #[test]
    fn a_start_on_another_site_is_not_taken() {
        let manifest = AppManifest {
            name: Some("M".into()),
            start_url: Some("https://evil.example.net/".into()),
            ..AppManifest::default()
        };
        let info = page("https://mail.example.com/manifest.json", Some(manifest));
        let p = Proposal::for_page(&addr(&info.url), &info);
        assert_eq!(p.start.as_str(), info.url);
    }

    #[test]
    fn without_a_manifest_the_page_itself() {
        let info = page("", None);
        let p = Proposal::for_page(&addr(&info.url), &info);
        assert!(!p.from_manifest);
        assert_eq!(p.name, "Inbox - Mail");
        assert_eq!(p.start.as_str(), info.url);
        assert_eq!(p.scope, None);
        assert_eq!(p.theme_color, Some([0x20, 0x21, 0x24]));
        assert_eq!(p.icons.len(), 2);
        // A manifest linked but not read counts as none.
        let p = Proposal::for_page(
            &addr(&info.url),
            &page("https://mail.example.com/m.json", None),
        );
        assert!(!p.from_manifest);
        let p = Proposal::for_page(&addr("https://a.com/"), &PageAppInfo::default());
        assert_eq!(p.name, "a.com");
    }
}
