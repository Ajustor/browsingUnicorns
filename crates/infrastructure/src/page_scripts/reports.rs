//! The messages of the browser's own page scripts, read into what they
//! report; the others (extensions', user scripts') go to the hub.

use application::ports::{PageReport, PageShortcut};
use domain::WebAddress;

use super::{credentials, focus, links, media, webapp};

/// What a page script's message is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// One of the browser's reports.
    Report(PageReport),
    /// One of the browser's, with nothing to act on (a sign-in report
    /// without its token: from a frame, or forged).
    Dropped,
    /// Not one of the browser's: for the extensions' hub.
    Other,
}

/// What `body`, a page script's message, is.
pub fn read(body: &str) -> Read {
    if body.contains(webapp::INFO_OP)
        && let Some(info) = webapp::info(body)
    {
        return Read::Report(PageReport::AppInfo(Box::new(info)));
    }
    if credentials::is_report(body) {
        return match credentials::submitted(body) {
            Some((username, password)) => Read::Report(PageReport::SignIn { username, password }),
            None => Read::Dropped,
        };
    }
    if let Some(key) = focus::shortcut(body) {
        return Read::Report(PageReport::Shortcut(match key {
            'f' => PageShortcut::Find,
            _ => PageShortcut::Print,
        }));
    }
    if let Some((url, seconds)) = media::position(body) {
        return match WebAddress::parse(&url) {
            Ok(address) => Read::Report(PageReport::MediaPosition { address, seconds }),
            Err(_) => Read::Dropped,
        };
    }
    if let Some(link) = links::background(body) {
        return match link.map(|url| WebAddress::parse(&url)).transpose() {
            Ok(address) => Read::Report(PageReport::BackgroundLink(address)),
            Err(_) => Read::Dropped,
        };
    }
    if focus::focused(body) {
        return Read::Report(PageReport::Focused);
    }
    Read::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_s_reports_are_read_the_rest_left() {
        assert_eq!(
            read(r#"{"op":"page.focused"}"#),
            Read::Report(PageReport::Focused)
        );
        assert_eq!(
            read(r#"{"op":"page.shortcut","key":"p"}"#),
            Read::Report(PageReport::Shortcut(PageShortcut::Print))
        );
        assert_eq!(
            read(r#"{"op":"media.position","url":"https://y.com/w?v=1","seconds":42}"#),
            Read::Report(PageReport::MediaPosition {
                address: WebAddress::parse("https://y.com/w?v=1").unwrap(),
                seconds: 42,
            })
        );
        assert!(matches!(
            read(r#"{"op":"webapp.info","url":"https://a.com/"}"#),
            Read::Report(PageReport::AppInfo(_))
        ));
        // A sign-in report without the browser's token: dropped.
        assert_eq!(
            read(r#"{"op":"credentials.submit","username":"me","password":"pw"}"#),
            Read::Dropped
        );
        assert_eq!(
            read(r#"{"op":"link.background","url":"https://a.com/x"}"#),
            Read::Report(PageReport::BackgroundLink(Some(
                WebAddress::parse("https://a.com/x").unwrap()
            )))
        );
        assert_eq!(
            read(r#"{"op":"link.background","url":null}"#),
            Read::Report(PageReport::BackgroundLink(None))
        );
        assert_eq!(read(r#"{"op":"storage.get","keys":null}"#), Read::Other);
        assert_eq!(read("not json"), Read::Other);
    }
}
