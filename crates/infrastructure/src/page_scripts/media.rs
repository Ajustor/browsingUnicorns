//! Tells the browser where a YouTube video is (at a pause, a jump, every
//! few seconds while it plays): a tab put to sleep starts it again there.

use super::MARKER;

/// What a page reports of its video.
pub const POSITION_OP: &str = "media.position";

/// The script, top frame of YouTube's pages only.
pub fn script() -> String {
    format!(
        "{MARKER}(function () {{\n\
         if (window.top !== window || !/(^|\\.)youtube\\.com$/.test(location.hostname)) return;\n\
         const ipc = window.ipc;\n\
         if (!ipc || !ipc.postMessage) return;\n\
         let last = -1, lastAt = 0;\n\
         const report = (video) => {{\n\
         if (location.pathname !== \"/watch\") return;\n\
         const seconds = Math.floor(video.currentTime || 0);\n\
         if (seconds === last) return;\n\
         last = seconds;\n\
         lastAt = Date.now();\n\
         try {{ ipc.postMessage(JSON.stringify({{ op: {op}, url: location.href, seconds: seconds }})); }} catch (e) {{}}\n\
         }};\n\
         const isVideo = (e) => e.target instanceof HTMLVideoElement;\n\
         document.addEventListener(\"timeupdate\", (e) => {{\n\
         if (isVideo(e) && Date.now() - lastAt >= 5000) report(e.target);\n\
         }}, true);\n\
         for (const type of [\"pause\", \"seeked\"]) {{\n\
         document.addEventListener(type, (e) => {{ if (isVideo(e)) report(e.target); }}, true);\n\
         }}\n\
         }})();\n",
        op = serde_json::json!(POSITION_OP),
    )
}

/// The page's address and its video's time, if `body` reports them.
pub fn position(body: &str) -> Option<(String, u32)> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    if value.get("op")?.as_str()? != POSITION_OP {
        return None;
    }
    let url = value.get("url")?.as_str()?.to_owned();
    let seconds = u32::try_from(value.get("seconds")?.as_u64()?).ok()?;
    Some((url, seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_reports_what_the_browser_reads() {
        let script = script();
        assert!(script.starts_with(MARKER));
        assert!(script.contains(r#"op: "media.position""#), "{script}");
        assert_eq!(
            position(
                r#"{"op":"media.position","url":"https://www.youtube.com/watch?v=a","seconds":42}"#
            ),
            Some(("https://www.youtube.com/watch?v=a".into(), 42))
        );
        assert_eq!(position(r#"{"op":"page.focused"}"#), None);
        assert_eq!(
            position(r#"{"op":"media.position","url":"x","seconds":-1}"#),
            None
        );
        assert_eq!(position("not json"), None);
    }
}
