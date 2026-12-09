use std::sync::Arc;

use application::WebAppManager;
use domain::{IconCandidate, PageAppInfo, ProfileId, Proposal, WebAddress, WebAppId};

use super::launcher::{desktop_entry, file_name, info_plist, launch_script, window_class};
use super::*;

fn addr(s: &str) -> WebAddress {
    WebAddress::parse(s).unwrap()
}

const MANIFEST: &str = r##"{
  "name": "Example Mail",
  "short_name": "Mail",
  "start_url": "/u/0/?source=pwa",
  "theme_color": "#1a73e8",
  "icons": [
    {"src": "icons/192.png", "sizes": "192x192", "type": "image/png"},
    {"src": "icons/256.png", "purpose": "any maskable"}
  ]
}"##;

#[test]
fn a_manifest_is_read_into_what_the_proposal_takes() {
    let m = parse_manifest(MANIFEST).unwrap();
    assert_eq!(m.name.as_deref(), Some("Example Mail"));
    assert_eq!(m.short_name.as_deref(), Some("Mail"));
    assert_eq!(m.start_url.as_deref(), Some("/u/0/?source=pwa"));
    assert_eq!(m.scope, None);
    assert_eq!(m.icons[0].sizes, "192x192");
    assert_eq!(m.icons[0].mime, "image/png");
    assert_eq!(m.icons[1].sizes, "");
    assert_eq!(m.icons[1].purpose, "any maskable");
    // Not a manifest: none.
    assert_eq!(parse_manifest("<html>"), None);
    assert_eq!(parse_manifest("  "), None);
}

#[test]
fn launchers_quote_what_they_must() {
    let app = WebApp::new("Mail\nNew", addr("https://a.com/"), None, None);
    let launch = Launch {
        exe: "/home/me/Apps/browsing Unicorns 100%.AppImage".into(),
        profile: ProfileId::default_profile(),
    };
    let entry = desktop_entry(&app, std::path::Path::new("/p/icon.png"), &launch);
    assert!(entry.contains("Name=Mail New\n"), "{entry}");
    assert!(
        entry.contains(&format!(
            "Exec=\"/home/me/Apps/browsing Unicorns 100%%.AppImage\" --profile {} --app {}\n",
            ProfileId::default_profile().as_str(),
            app.id
        )),
        "{entry}"
    );
    assert!(entry.contains(&format!("StartupWMClass={}\n", window_class(&app.id))));
    let script = launch_script(
        &app,
        &Launch {
            exe: "/A/it's.app/x".into(),
            ..launch
        },
    );
    assert!(
        script.starts_with("#!/bin/sh\nexec '/A/it'\\''s.app/x' '--profile'"),
        "{script}"
    );
    let plist = info_plist(&WebApp::new("A & <B>", addr("https://a.com/"), None, None));
    assert!(plist.contains("<string>A &amp; &lt;B&gt;</string>"));
    assert_eq!(file_name("a/b: c?"), "a b c");
    assert_eq!(file_name(" .. "), "App");
}

/// Where the browser would be: a path of the system's own form (Windows'
/// shortcuts refuse a path they cannot read).
fn test_exe() -> std::path::PathBuf {
    if cfg!(windows) {
        r"C:\Program Files\browsingUnicorns\browsingUnicorns.exe".into()
    } else {
        "/opt/browsingUnicorns".into()
    }
}

/// A 300×200 red PNG.
fn png() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(300, 200, image::Rgba([255, 0, 0, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}

/// The applications of a profile in `dir`, their launchers in
/// `dir/launchers`, the icons served by `download`.
fn apps(dir: &std::path::Path, download: Download) -> (WebAppManager, WebAppFiles) {
    let files = WebAppFiles::new(dir.join("profile"));
    let manager = WebAppManager::new(
        Box::new(files.list()),
        Arc::new(FileIcons {
            files: files.clone(),
            download,
        }),
        Some(Arc::new(SystemLaunchers {
            files: files.clone(),
            launch: Launch {
                exe: test_exe(),
                profile: ProfileId::default_profile(),
            },
            dir: Some(dir.join("launchers")),
        })),
        None,
    );
    (manager, files)
}

#[test]
fn installed_then_removed() {
    let dir = tempfile::tempdir().unwrap();
    let launchers = dir.path().join("launchers");
    let served = png();
    let (manager, files) = apps(
        dir.path(),
        Arc::new(move |url: &str| {
            if url.ends_with("/good.png") {
                Ok(served.clone())
            } else {
                Err("404".into())
            }
        }),
    );
    let info = PageAppInfo {
        url: "https://a.com/".into(),
        ..PageAppInfo::default()
    };
    let mut p = Proposal::for_page(&addr(&info.url), &info);
    p.icons.insert(
        0,
        IconCandidate::new(addr("https://a.com/good.png"), "", "", ""),
    );
    p.icons.insert(
        0,
        IconCandidate::new(addr("https://a.com/bad.png"), "512x512", "", ""),
    );
    let app = p.app("Mail");
    manager.install(&app, &p.icons, Some(&[])).unwrap();
    let installed = manager.load();
    assert_eq!(installed.get(&app.id), Some(&app));
    let icon = image::open(files.icon(&app.id)).unwrap();
    assert_eq!((icon.width(), icon.height()), (icon::SIDE, icon::SIDE));
    // Not square: centered on transparent.
    assert_eq!(icon.to_rgba8().get_pixel(128, 5)[3], 0);
    assert_eq!(icon.to_rgba8().get_pixel(128, 128)[0], 255);
    assert_eq!(manager.icon_png(&app.id).map(|b| b.is_empty()), Some(false));
    if cfg!(all(unix, not(target_os = "macos"))) {
        let entry =
            std::fs::read_to_string(launchers.join(format!("{}.desktop", window_class(&app.id))))
                .unwrap();
        assert!(entry.contains(
            "Name=Mail
"
        ));
    }
    manager.refresh_launchers(&installed);
    manager.uninstall(&app.id).unwrap();
    assert!(manager.load().items().is_empty());
    assert!(!files.icon(&app.id).exists());
    assert_eq!(std::fs::read_dir(&launchers).unwrap().count(), 0);
}

#[test]
fn without_any_icon_the_fallback_then_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, files) = apps(dir.path(), Arc::new(|_: &str| Err("offline".into())));
    let app = WebApp::new("A", addr("https://a.com/"), None, None);
    manager.install(&app, &[], Some(&png())).unwrap();
    assert!(files.icon(&app.id).exists());
    let other = WebApp::new("B", addr("https://b.com/"), None, None);
    assert!(manager.install(&other, &[], Some(b"not an image")).is_err());
    assert_eq!(
        manager.load().get(&WebAppId::of(&addr("https://b.com/"))),
        None
    );
    // Without a fallback (Android, which has no launchers): installed,
    // without an icon.
    let android = mobile_manager(
        dir.path().join("profile"),
        Arc::new(|_: &str| Err("offline".into())),
    );
    android.install(&other, &[], None).unwrap();
    assert!(manager.load().get(&other.id).is_some());
    assert!(!files.icon(&other.id).exists());
}

#[test]
fn ico_and_icns_hold_the_icon() {
    let image = icon::decode(&png()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let ico = dir.path().join("a.ico");
    icon::write_ico(&image, &ico).unwrap();
    let read = image::open(&ico).unwrap();
    assert_eq!(read.width(), 256);
    let icns = icon::icns(&image).unwrap();
    assert_eq!(&icns[..4], b"icns");
    assert_eq!(
        u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize,
        icns.len()
    );
    assert_eq!(&icns[8..12], b"ic08");
}
