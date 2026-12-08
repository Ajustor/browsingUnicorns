//! Tells the browser what a page offers to be installed as an application:
//! its web app manifest (fetched by the page, with its cookies), its title,
//! its icons and its `theme-color`. Top frame of web pages only, once the
//! page has loaded and again a little later (a page that adds its manifest
//! late), and only when that changed.

use domain::{IconRef, PageAppInfo};
use serde::Deserialize;

use super::{Bridge, MARKER};

/// What a page reports.
pub const INFO_OP: &str = "webapp.info";

/// A manifest bigger than this is not sent (they are a few kilobytes).
const MAX_MANIFEST: usize = 200_000;

/// The script, in every frame (it returns at once out of the top one).
/// `bridge`: wry's `window.ipc`, or the Android app's `BUBridge`.
pub fn script(bridge: Bridge) -> String {
    let channel = match bridge {
        Bridge::Ipc => {
            "const ipc = window.ipc;\nif (!ipc || !ipc.postMessage) return;\nconst post = (m) => ipc.postMessage(m);\n"
        }
        Bridge::Android => {
            "const bu = window.BUBridge;\nif (!bu || !bu.call) return;\nconst post = (m) => bu.call(m);\n"
        }
    };
    format!(
        "{MARKER}(function () {{\n\
         if (window.top !== window || !/^https?:$/.test(location.protocol)) return;\n\
         {channel}\
         let sent = \"\";\n\
         const attr = (el, name) => (el && el.getAttribute(name)) || \"\";\n\
         const report = async () => {{\n\
         try {{\n\
         const link = document.querySelector('link[rel~=\"manifest\"]');\n\
         const manifestUrl = link ? link.href : \"\";\n\
         const icons = Array.from(document.querySelectorAll('link[rel~=\"icon\"], link[rel~=\"apple-touch-icon\"]'))\n\
         .slice(0, 20).map((l) => ({{ src: l.href, sizes: attr(l, \"sizes\"), type: attr(l, \"type\") }}));\n\
         const theme = attr(document.querySelector('meta[name=\"theme-color\"]'), \"content\");\n\
         const key = location.href + \"\\n\" + manifestUrl + \"\\n\" + document.title + \"\\n\" + icons.length;\n\
         if (key === sent) return;\n\
         sent = key;\n\
         let manifest = \"\";\n\
         if (manifestUrl) {{\n\
         try {{\n\
         const credentials = attr(link, \"crossorigin\") === \"use-credentials\" ? \"include\" : \"same-origin\";\n\
         const response = await fetch(manifestUrl, {{ credentials: credentials }});\n\
         if (response.ok) manifest = await response.text();\n\
         }} catch (e) {{}}\n\
         }}\n\
         if (manifest.length > {MAX_MANIFEST}) manifest = \"\";\n\
         post(JSON.stringify({{ op: {op}, url: location.href, title: document.title,\n\
         manifestUrl: manifestUrl, manifest: manifest, icons: icons, theme: theme }}));\n\
         }} catch (e) {{}}\n\
         }};\n\
         if (document.readyState === \"complete\") report(); else window.addEventListener(\"load\", report);\n\
         setTimeout(report, 4000);\n\
         }})();\n",
        op = serde_json::json!(INFO_OP),
    )
}

/// An icon a page links to (`<link rel="icon">`, `apple-touch-icon`).
#[derive(Deserialize, Default)]
struct LinkedIcon {
    src: String,
    #[serde(default)]
    sizes: String,
    #[serde(default, rename = "type")]
    mime: String,
}

/// What a page reported, as sent.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Report {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    manifest_url: String,
    /// The manifest's text, empty when the page could not fetch it.
    #[serde(default)]
    manifest: String,
    #[serde(default)]
    icons: Vec<LinkedIcon>,
    #[serde(default)]
    theme: String,
}

/// What a page reported, if `body` is that.
pub fn info(body: &str) -> Option<PageAppInfo> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    if value.get("op")?.as_str()? != INFO_OP {
        return None;
    }
    let report: Report = serde_json::from_value(value).ok()?;
    Some(PageAppInfo {
        url: report.url,
        title: report.title,
        manifest: crate::webapps::parse_manifest(&report.manifest),
        manifest_url: report.manifest_url,
        icons: report
            .icons
            .into_iter()
            .map(|i| IconRef {
                src: i.src,
                sizes: i.sizes,
                mime: i.mime,
                purpose: String::new(),
            })
            .collect(),
        theme: report.theme,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_reports_what_the_browser_reads() {
        let script = script(Bridge::Ipc);
        assert!(script.starts_with(MARKER));
        assert!(script.contains(r#"op: "webapp.info""#), "{script}");
        assert!(script.contains("window.ipc"), "{script}");
        assert!(super::script(Bridge::Android).contains("window.BUBridge"));
        let body = r##"{"op":"webapp.info","url":"https://a.com/","title":"A","manifestUrl":"https://a.com/m.json","manifest":"{\"name\":\"A\"}","icons":[{"src":"https://a.com/i.png","sizes":"192x192","type":"image/png"}],"theme":"#fff"}"##;
        let read = info(body).unwrap();
        assert!(read.has_manifest());
        assert_eq!(read.manifest.unwrap().name.as_deref(), Some("A"));
        assert_eq!(read.icons[0].sizes, "192x192");
        assert_eq!(read.icons[0].mime, "image/png");
        assert_eq!(read.theme, "#fff");
        assert_eq!(info(r#"{"op":"page.focused"}"#), None);
        assert_eq!(info("not json"), None);
        let bare = info(r#"{"op":"webapp.info","url":"https://a.com/"}"#).unwrap();
        assert!(!bare.has_manifest());
    }
}
