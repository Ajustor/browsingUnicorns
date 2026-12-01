use std::fmt;
use std::str::FromStr;

use url::Url;

/// An absolute address the browser is allowed to load.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WebAddress(Url);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressError {
    Invalid(String),
    UnsupportedScheme(String),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(raw) => f.write_str(&i18n::errors::domain::invalid_address(raw)),
            Self::UnsupportedScheme(scheme) => {
                f.write_str(&i18n::errors::domain::unsupported_scheme(scheme))
            }
        }
    }
}

impl std::error::Error for AddressError {}

impl WebAddress {
    /// Schemes a page may be loaded from.
    pub const SCHEMES: &'static [&'static str] = &[
        "http",
        "https",
        "file",
        "about",
        "chrome-extension",
        "bu-ext",
    ];

    pub fn parse(raw: &str) -> Result<Self, AddressError> {
        let url = Url::parse(raw.trim()).map_err(|_| AddressError::Invalid(raw.to_owned()))?;
        if !Self::SCHEMES.contains(&url.scheme()) {
            return Err(AddressError::UnsupportedScheme(url.scheme().to_owned()));
        }
        Ok(Self(url))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub fn scheme(&self) -> &str {
        self.0.scheme()
    }

    /// A site as typed in a setting: a full address, or a host name
    /// (`example.com`, `localhost:3000`).
    pub fn parse_site(text: &str) -> Option<Self> {
        let text = text.trim();
        Self::parse(text)
            .ok()
            .or_else(|| Self::parse(&format!("https://{text}")).ok())
            .filter(|a| {
                a.host()
                    .is_some_and(|h| h.contains('.') || h == "localhost")
            })
    }

    pub fn host(&self) -> Option<&str> {
        self.0.host_str()
    }

    pub fn path(&self) -> &str {
        self.0.path()
    }

    /// The value of the query parameter `key`, if any.
    pub fn query_value(&self, key: &str) -> Option<String> {
        self.0
            .query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    }

    /// This address with its query parameter `key` set to `value` (in
    /// place of the ones it had).
    pub fn with_query_value(&self, key: &str, value: &str) -> Self {
        let mut url = self.0.clone();
        let kept: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(k, _)| k != key)
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        url.query_pairs_mut()
            .clear()
            .extend_pairs(kept)
            .append_pair(key, value);
        Self(url)
    }

    pub fn is_secure(&self) -> bool {
        self.0.scheme() == "https"
    }

    /// `scheme://host[:port]` of a web page (http, https), else `None`.
    pub fn origin(&self) -> Option<String> {
        matches!(self.scheme(), "http" | "https")
            .then(|| self.0.origin().ascii_serialization())
            .filter(|o| o != "null")
    }
}

impl FromStr for WebAddress {
    type Err = AddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl fmt::Display for WebAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_and_https() {
        let a = WebAddress::parse("https://example.com/a?b=c").unwrap();
        assert_eq!(a.host(), Some("example.com"));
        assert!(a.is_secure());
        assert!(!WebAddress::parse("http://example.com").unwrap().is_secure());
    }

    #[test]
    fn accepts_about_and_file() {
        assert!(WebAddress::parse("about:blank").is_ok());
        assert!(WebAddress::parse("file:///C:/index.html").is_ok());
    }

    #[test]
    fn rejects_other_schemes() {
        assert_eq!(
            WebAddress::parse("javascript:alert(1)"),
            Err(AddressError::UnsupportedScheme("javascript".into()))
        );
        assert!(matches!(
            WebAddress::parse("not a url"),
            Err(AddressError::Invalid(_))
        ));
    }

    #[test]
    fn errors_speak_the_language_they_are_shown_in() {
        let e = AddressError::UnsupportedScheme("javascript".into());
        assert_eq!(
            i18n::with_lang(i18n::Lang::En, || e.to_string()),
            "unsupported scheme: javascript"
        );
        assert_eq!(
            i18n::with_lang(i18n::Lang::Fr, || e.to_string()),
            "protocole non pris en charge\u{a0}: javascript"
        );
    }
}
