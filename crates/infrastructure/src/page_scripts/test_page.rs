//! Runs the browser's scripts in pages as the tests see them, with node.

/// Runs `code` in node, with the pages of `test_page.js`. Without node,
/// nothing is checked.
pub fn in_node(code: &str) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.js");
    let page = include_str!("test_page.js");
    std::fs::write(&file, format!("{page}\n(async () => {{ {code}\n}})();")).unwrap();
    if let Ok(out) = std::process::Command::new("node").arg(&file).output() {
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
