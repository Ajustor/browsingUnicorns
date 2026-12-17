//! Tells the browser which link the user wants in a tab behind: one
//! middle-clicked or Ctrl/Cmd-clicked (with Shift: shown, as in Chrome),
//! or right-clicked (its "Open link in new tab" is the web
//! view's own menu, which the browser doesn't see). The new window the web
//! view then asks for, for that address, opens behind; the others (links
//! with `target="_blank"`, `window.open`) are shown. Said again on the next
//! click or key in the page: forgotten.

use super::MARKER;

/// What a page reports for a link to open behind.
pub const BACKGROUND_OP: &str = "link.background";

/// The script, in every frame.
pub fn script() -> String {
    format!(
        "{MARKER}(function () {{\n\
         const ipc = window.ipc;\n\
         if (!ipc || !ipc.postMessage) return;\n\
         const post = ipc.postMessage.bind(ipc);\n\
         let pending = false;\n\
         const send = (url) => {{\n\
         pending = url !== null;\n\
         try {{ post(JSON.stringify({{ op: {op}, url: url }})); }} catch (e) {{}}\n\
         }};\n\
         const link = (e) => {{\n\
         const path = e.composedPath ? e.composedPath() : [];\n\
         for (const n of path) {{\n\
         if (n && (n.localName === \"a\" || n.localName === \"area\") && typeof n.href === \"string\" && n.href) return n.href;\n\
         }}\n\
         return null;\n\
         }};\n\
         const forget = () => {{ if (pending) send(null); }};\n\
         window.addEventListener(\"mousedown\", (e) => {{\n\
         const behind = e.button === 1 || (e.button === 0 && (e.ctrlKey || e.metaKey) && !e.shiftKey);\n\
         const url = behind ? link(e) : null;\n\
         if (url) send(url); else forget();\n\
         }}, true);\n\
         window.addEventListener(\"contextmenu\", (e) => {{\n\
         const url = link(e);\n\
         if (url) send(url); else forget();\n\
         }}, true);\n\
         window.addEventListener(\"keydown\", forget, true);\n\
         }})();\n",
        op = serde_json::json!(BACKGROUND_OP)
    )
}

/// The link a page said to open behind (`Some(None)`: forget it), if
/// `body` is that report.
pub fn background(body: &str) -> Option<Option<String>> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    if value.get("op")?.as_str()? != BACKGROUND_OP {
        return None;
    }
    match value.get("url")? {
        serde_json::Value::Null => Some(None),
        serde_json::Value::String(url) => Some(Some(url.clone())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_reports_what_the_browser_reads() {
        let script = script();
        assert!(script.starts_with(MARKER));
        assert!(script.contains(r#"op: "link.background""#), "{script}");
        assert_eq!(
            background(r#"{"op":"link.background","url":"https://a.com/"}"#),
            Some(Some("https://a.com/".into()))
        );
        assert_eq!(
            background(r#"{"op":"link.background","url":null}"#),
            Some(None)
        );
        assert_eq!(background(r#"{"op":"link.background"}"#), None);
        assert_eq!(background(r#"{"op":"page.focused"}"#), None);
        assert_eq!(background("not json"), None);
    }
}
