use std::sync::Arc;

use domain::{ProfileId, WebAddress, WebAppId};

use super::launcher::{desktop_entry, file_name, info_plist, launch_script, window_class};
use super::*;
use crate::page_scripts::webapp::LinkedIcon;

fn addr(s: &str) -> WebAddress {
    WebAddress::parse(s).unwrap()
}

fn page(manifest_url: &str) -> PageAppInfo {
    PageAppInfo {
        url: "https://mail.example.com/u/0/inbox".into(),
        title: "Inbox - Mail".into(),
        manifest_url: manifest_url.into(),
        manifest: String::new(),
        icons: vec![LinkedIcon {
            src: "https://mail.example.com/favicon-32.png".into(),
            sizes: "32x32".into(),
            mime: "image/png".into(),
        }],
        theme: "#202124".into(),
    }
}

const MANIFEST: &str = r##"{
  "name": "Example Mail, the mail of the example company",
  "short_name": "Mail",
  "start_url": "/u/0/?source=pwa",
  "scope": "/u/",
  "theme_color": "#1a73e8",
  "icons": [
    {"src": "icons/96.png", "sizes": "96x96", "type": "image/png"},
    {"src": "icons/192.png", "sizes": "192x192", "type": "image/png"},
    {"src": "icons/512-maskable.png", "sizes": "512x512", "type": "image/png", "purpose": "maskable"},
    {"src": "icons/logo.svg", "sizes": "any", "type": "image/svg+xml"},
    {"src": "icons/256.png", "sizes": "256x256", "purpose": "any maskable"}
  ]
}"##;

#[test]
fn a_manifest_gives_the_name_start_scope_color_and_icons() {
    let info = page("https://mail.example.com/static/manifest.json");
    let p = propose(&addr(&info.url), &info, Some(MANIFEST));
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
    let info = page("https://mail.example.com/manifest.json");
    let manifest = r#"{"name": "M", "start_url": "https://evil.example.net/"}"#;
    let p = propose(&addr(&info.url), &info, Some(manifest));
    assert_eq!(p.start.as_str(), info.url);
}

#[test]
fn without_a_manifest_the_page_itself() {
    let info = page("");
    let p = propose(&addr(&info.url), &info, None);
    assert!(!p.from_manifest);
    assert_eq!(p.name, "Inbox - Mail");
    assert_eq!(p.start.as_str(), info.url);
    assert_eq!(p.scope, None);
    assert_eq!(p.theme_color, Some([0x20, 0x21, 0x24]));
    assert_eq!(p.icons.len(), 2);
    // An unreadable manifest counts as none.
    let p = propose(
        &addr(&info.url),
        &page("https://mail.example.com/m.json"),
        Some("<html>"),
    );
    assert!(!p.from_manifest);
    let p = propose(&addr("https://a.com/"), &PageAppInfo::default(), None);
    assert_eq!(p.name, "a.com");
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

#[test]
fn installed_then_removed() {
    let dir = tempfile::tempdir().unwrap();
    let launchers = dir.path().join("launchers");
    let served = png();
    let installer = Installer {
        files: WebAppFiles::new(dir.path().join("profile")),
        launch: Launch {
            exe: test_exe(),
            profile: ProfileId::default_profile(),
        },
        download: Arc::new(move |url: &str| {
            if url.ends_with("/good.png") {
                Ok(served.clone())
            } else {
                Err("404".into())
            }
        }),
        launchers: Some(launchers.clone()),
    };
    let info = page("");
    let mut p = propose(&addr(&info.url), &info, None);
    p.icons.insert(
        0,
        icon::Candidate::new(addr("https://a.com/good.png"), "", "", ""),
    );
    p.icons.insert(
        0,
        icon::Candidate::new(addr("https://a.com/bad.png"), "512x512", "", ""),
    );
    let app = p.app("Mail");
    installer.install(&app, &p.icons, &[]).unwrap();
    let apps = installer.files.load();
    assert_eq!(apps.get(&app.id), Some(&app));
    let icon = image::open(installer.files.icon(&app.id)).unwrap();
    assert_eq!((icon.width(), icon.height()), (icon::SIDE, icon::SIDE));
    // Not square: centered on transparent.
    assert_eq!(icon.to_rgba8().get_pixel(128, 5)[3], 0);
    assert_eq!(icon.to_rgba8().get_pixel(128, 128)[0], 255);
    if cfg!(all(unix, not(target_os = "macos"))) {
        let entry =
            std::fs::read_to_string(launchers.join(format!("{}.desktop", window_class(&app.id))))
                .unwrap();
        assert!(entry.contains("Name=Mail\n"));
    }
    installer.refresh(&apps);
    installer.uninstall(&app.id).unwrap();
    assert!(installer.files.load().items().is_empty());
    assert!(!installer.files.icon(&app.id).exists());
    assert_eq!(std::fs::read_dir(&launchers).unwrap().count(), 0);
}

#[test]
fn without_any_icon_the_fallback_then_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let installer = Installer {
        files: WebAppFiles::new(dir.path()),
        launch: Launch {
            exe: test_exe(),
            profile: ProfileId::default_profile(),
        },
        download: Arc::new(|_: &str| Err("offline".into())),
        launchers: Some(dir.path().join("l")),
    };
    let app = WebApp::new("A", addr("https://a.com/"), None, None);
    installer.install(&app, &[], &png()).unwrap();
    assert!(installer.files.icon(&app.id).exists());
    let other = WebApp::new("B", addr("https://b.com/"), None, None);
    assert!(installer.install(&other, &[], b"not an image").is_err());
    assert_eq!(
        installer
            .files
            .load()
            .get(&WebAppId::of(&addr("https://b.com/"))),
        None
    );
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
