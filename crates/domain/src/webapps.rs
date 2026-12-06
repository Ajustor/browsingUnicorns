//! Sites installed as applications (Progressive Web Apps, or any page): each
//! opens in a window of its own, without tabs nor address bar, from a
//! launcher of the system.

use std::fmt;

use crate::WebAddress;

/// An installed application's id: the same site installed twice (from the
/// same start address) gets the same one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WebAppId(String);

impl WebAppId {
    /// The id of the application that starts at `start`: 16 hex digits
    /// (FNV-1a), safe in a file name, a window class and a command line.
    pub fn of(start: &WebAddress) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in start.as_str().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        Self(format!("{hash:016x}"))
    }

    /// `text` when it is an id (16 lowercase hex digits).
    pub fn parse(text: &str) -> Option<Self> {
        (text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WebAppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A site installed as an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebApp {
    pub id: WebAppId,
    /// As the launcher and the window's title show it.
    pub name: String,
    /// Where its window opens.
    pub start: WebAddress,
    /// Its pages: the addresses under this one (same origin, path starting
    /// with its path). The others it opens go to the browser.
    pub scope: WebAddress,
    /// The color of its title bar (`theme_color`), if it gave one.
    pub theme_color: Option<[u8; 3]>,
}

impl WebApp {
    /// An application starting at `start`, its scope `scope` when given and
    /// valid (same origin as `start`, which it contains), else `start`'s
    /// folder.
    pub fn new(
        name: &str,
        start: WebAddress,
        scope: Option<WebAddress>,
        theme_color: Option<[u8; 3]>,
    ) -> Self {
        let scope = scope
            .filter(|s| s.origin() == start.origin() && start.path().starts_with(s.path()))
            .unwrap_or_else(|| folder_of(&start));
        let name = name.trim();
        let name = if name.is_empty() {
            start.host().unwrap_or(start.as_str())
        } else {
            name
        };
        Self {
            id: WebAppId::of(&start),
            name: name.chars().take(MAX_NAME).collect(),
            start,
            scope,
            theme_color,
        }
    }

    /// Whether `address` is one of its pages: it stays in its window.
    pub fn in_scope(&self, address: &WebAddress) -> bool {
        address.origin().is_some()
            && address.origin() == self.scope.origin()
            && address.path().starts_with(self.scope.path())
    }
}

/// A name longer than this is cut (a launcher shows a few words).
const MAX_NAME: usize = 60;

/// `address` up to the last `/` of its path, without query nor fragment:
/// `https://a.com/mail/u/0` → `https://a.com/mail/u/`.
fn folder_of(address: &WebAddress) -> WebAddress {
    let path = address.path();
    let folder = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    let origin = address.origin().unwrap_or_default();
    WebAddress::parse(&format!("{origin}{folder}")).unwrap_or_else(|_| address.clone())
}

/// `#rgb` or `#rrggbb` (a manifest's or a page's `theme_color`); other CSS
/// colors are not read.
pub fn parse_hex_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#')?;
    let digit = |i: usize, n: usize| u8::from_str_radix(hex.get(i..i + n)?, 16).ok();
    match hex.len() {
        3 => Some([digit(0, 1)? * 17, digit(1, 1)? * 17, digit(2, 1)? * 17]),
        6 => Some([digit(0, 2)?, digit(2, 2)?, digit(4, 2)?]),
        _ => None,
    }
}

/// The installed applications of a profile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebApps {
    items: Vec<WebApp>,
}

impl WebApps {
    pub fn from_items(items: Vec<WebApp>) -> Self {
        let mut apps = Self::default();
        for app in items {
            apps.install(app);
        }
        apps
    }

    pub fn items(&self) -> &[WebApp] {
        &self.items
    }

    pub fn get(&self, id: &WebAppId) -> Option<&WebApp> {
        self.items.iter().find(|a| &a.id == id)
    }

    /// Adds `app`, or replaces the one with its id (installed again).
    pub fn install(&mut self, app: WebApp) {
        match self.items.iter_mut().find(|a| a.id == app.id) {
            Some(existing) => *existing = app,
            None => self.items.push(app),
        }
        self.items
            .sort_by_key(|a| (a.name.to_lowercase(), a.id.clone()));
    }

    /// Removes the application `id`; whether it was there.
    pub fn remove(&mut self, id: &WebAppId) -> bool {
        let before = self.items.len();
        self.items.retain(|a| &a.id != id);
        self.items.len() != before
    }

    /// The application whose pages hold `address` (the longest scope when
    /// several do).
    pub fn for_address(&self, address: &WebAddress) -> Option<&WebApp> {
        self.items
            .iter()
            .filter(|a| a.in_scope(address))
            .max_by_key(|a| a.scope.path().len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(s: &str) -> WebAddress {
        WebAddress::parse(s).unwrap()
    }

    #[test]
    fn the_id_follows_the_start_address() {
        let a = WebAppId::of(&addr("https://mail.example.com/"));
        assert_eq!(a, WebAppId::of(&addr("https://mail.example.com/")));
        assert_ne!(a, WebAppId::of(&addr("https://chat.example.com/")));
        assert_eq!(a.as_str().len(), 16);
        assert_eq!(WebAppId::parse(a.as_str()), Some(a));
        assert_eq!(WebAppId::parse("../../etc"), None);
        assert_eq!(WebAppId::parse("ABCDEF0123456789"), None);
    }

    #[test]
    fn the_scope_defaults_to_the_start_folder() {
        let app = WebApp::new("Mail", addr("https://a.com/mail/u/0?x=1"), None, None);
        assert_eq!(app.scope.as_str(), "https://a.com/mail/u/");
        assert!(app.in_scope(&addr("https://a.com/mail/u/1")));
        assert!(!app.in_scope(&addr("https://a.com/docs")));
        assert!(!app.in_scope(&addr("https://b.com/mail/u/0")));
    }

    #[test]
    fn a_scope_of_another_site_or_not_holding_the_start_is_ignored() {
        let start = addr("https://a.com/app/");
        let other = WebApp::new("A", start.clone(), Some(addr("https://b.com/")), None);
        assert_eq!(other.scope.as_str(), "https://a.com/app/");
        let narrow = WebApp::new("A", start.clone(), Some(addr("https://a.com/app/x/")), None);
        assert_eq!(narrow.scope.as_str(), "https://a.com/app/");
        let wide = WebApp::new("A", start, Some(addr("https://a.com/")), None);
        assert_eq!(wide.scope.as_str(), "https://a.com/");
    }

    #[test]
    fn an_empty_name_becomes_the_host() {
        let app = WebApp::new("  ", addr("https://chat.a.com/"), None, None);
        assert_eq!(app.name, "chat.a.com");
        let long = WebApp::new(&"x".repeat(200), addr("https://a.com/"), None, None);
        assert_eq!(long.name.chars().count(), MAX_NAME);
    }

    #[test]
    fn colors_in_hex() {
        assert_eq!(parse_hex_color("#1a73e8"), Some([0x1a, 0x73, 0xe8]));
        assert_eq!(parse_hex_color(" #fff "), Some([255, 255, 255]));
        assert_eq!(parse_hex_color("red"), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#gggggg"), None);
    }

    #[test]
    fn installed_again_replaces_and_the_longest_scope_wins() {
        let mut apps = WebApps::default();
        apps.install(WebApp::new("Site", addr("https://a.com/"), None, None));
        apps.install(WebApp::new("Mail", addr("https://a.com/mail/"), None, None));
        apps.install(WebApp::new(
            "Mail 2",
            addr("https://a.com/mail/"),
            None,
            None,
        ));
        assert_eq!(apps.items().len(), 2);
        assert_eq!(
            apps.for_address(&addr("https://a.com/mail/inbox"))
                .map(|a| a.name.as_str()),
            Some("Mail 2")
        );
        assert_eq!(
            apps.for_address(&addr("https://a.com/x"))
                .map(|a| a.name.as_str()),
            Some("Site")
        );
        let id = WebAppId::of(&addr("https://a.com/"));
        assert!(apps.remove(&id));
        assert!(!apps.remove(&id));
        assert_eq!(apps.for_address(&addr("https://a.com/x")), None);
    }
}
