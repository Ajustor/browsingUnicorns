//! An application's launcher in the system's menus, so it starts like any
//! other program:
//!
//! - Linux: `~/.local/share/applications/browsingUnicorns-<id>.desktop`,
//!   its window grouped under it by `StartupWMClass` (the window's class is
//!   [`window_class`]).
//! - Windows: a shortcut in the Start menu, with the application's
//!   AppUserModelID ([`app_user_model_id`]): its window is its own on the
//!   taskbar, and pins as itself.
//! - macOS: `~/Applications/<name>.app`, a bundle that starts the browser
//!   on the application.

use std::path::{Path, PathBuf};

use domain::{WebApp, WebAppId};

use super::{Launch, WebAppFiles};

/// The window class of application `id` (Linux), its launcher's
/// `StartupWMClass`.
pub fn window_class(id: &WebAppId) -> String {
    format!("browsingUnicorns-{id}")
}

/// The AppUserModelID of application `id` (Windows): its windows and its
/// shortcut share it.
pub fn app_user_model_id(id: &WebAppId) -> String {
    format!("Ajustor.browsingUnicorns.App.{id}")
}

/// Where the launchers go on this system, if it has such a place.
pub fn default_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        dirs::home_dir().map(|h| h.join("Applications"))
    } else if cfg!(windows) {
        // %APPDATA%\Microsoft\Windows\Start Menu\Programs
        dirs::data_dir().map(|d| {
            d.join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
        })
    } else {
        dirs::data_dir().map(|d| d.join("applications"))
    }
}

/// A name usable as a file name everywhere: no separator, no character
/// Windows refuses, not empty.
pub fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = cleaned.trim_matches('.').trim();
    if cleaned.is_empty() {
        "App".to_owned()
    } else {
        cleaned.to_owned()
    }
}

/// Writes (or rewrites) the launcher of `app` in `dir`.
pub fn create(
    dir: &Path,
    app: &WebApp,
    files: &WebAppFiles,
    launch: &Launch,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    imp::create(dir, app, files, launch)
}

/// Removes the launcher of `app` from `dir`.
pub fn remove(dir: &Path, app: &WebApp) {
    imp::remove(dir, app);
}

/// The desktop entry of `app` (Linux).
pub fn desktop_entry(app: &WebApp, icon: &Path, launch: &Launch) -> String {
    let mut exec = vec![desktop_arg(&launch.exe.to_string_lossy())];
    exec.extend(launch.args(&app.id).iter().map(|a| desktop_arg(a)));
    let one_line = |s: &str| s.replace(['\n', '\r'], " ");
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={name}\n\
         Comment={url}\n\
         Exec={exec}\n\
         Icon={icon}\n\
         Terminal=false\n\
         Categories=Network;\n\
         StartupWMClass={class}\n\
         X-browsingUnicorns-App={id}\n",
        name = one_line(&app.name),
        url = one_line(app.start.as_str()),
        exec = exec.join(" "),
        icon = one_line(&icon.to_string_lossy()),
        class = window_class(&app.id),
        id = app.id,
    )
}

/// An argument of a desktop entry's `Exec`: quoted when it must be, `%`
/// doubled (the spec's field codes).
fn desktop_arg(arg: &str) -> String {
    let arg = arg.replace('%', "%%");
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./=+,@".contains(c));
    if plain {
        return arg;
    }
    let mut quoted = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

/// The `Info.plist` of `app`'s bundle (macOS).
pub fn info_plist(app: &WebApp) -> String {
    let xml = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         <key>CFBundleName</key><string>{name}</string>\n\
         <key>CFBundleDisplayName</key><string>{name}</string>\n\
         <key>CFBundleIdentifier</key><string>io.github.ajustor.browsingunicorns.app.{id}</string>\n\
         <key>CFBundleExecutable</key><string>launch</string>\n\
         <key>CFBundleIconFile</key><string>icon.icns</string>\n\
         <key>CFBundlePackageType</key><string>APPL</string>\n\
         <key>CFBundleVersion</key><string>1</string>\n\
         <key>LSMinimumSystemVersion</key><string>11.0</string>\n\
         </dict>\n</plist>\n",
        name = xml(&app.name),
        id = app.id,
    )
}

/// The script that starts the browser on `app` (macOS bundle).
pub fn launch_script(app: &WebApp, launch: &Launch) -> String {
    let sh = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    let mut words = vec![sh(&launch.exe.to_string_lossy())];
    words.extend(launch.args(&app.id).iter().map(|a| sh(a)));
    format!("#!/bin/sh\nexec {}\n", words.join(" "))
}

/// Writes `contents` to `path` unless it already holds them; whether it
/// wrote.
#[cfg(unix)]
fn write_if_changed(path: &Path, contents: &[u8]) -> Result<bool, String> {
    if std::fs::read(path).is_ok_and(|old| old == contents) {
        return Ok(false);
    }
    std::fs::write(path, contents).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use super::*;

    fn path(dir: &Path, app: &WebApp) -> PathBuf {
        dir.join(format!("{}.desktop", window_class(&app.id)))
    }

    pub fn create(
        dir: &Path,
        app: &WebApp,
        files: &WebAppFiles,
        launch: &Launch,
    ) -> Result<(), String> {
        let entry = desktop_entry(app, &files.icon(&app.id), launch);
        let path = path(dir, app);
        if write_if_changed(&path, entry.as_bytes())? {
            use std::os::unix::fs::PermissionsExt as _;
            // Some desktops only trust an executable entry.
            // (Menus watch the folder: no cache to update, the entries
            // declare no file types.)
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        Ok(())
    }

    pub fn remove(dir: &Path, app: &WebApp) {
        let _ = std::fs::remove_file(path(dir, app));
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    fn path(dir: &Path, app: &WebApp) -> PathBuf {
        dir.join(format!("{}.app", file_name(&app.name)))
    }

    /// The bundles of `app` in `dir` (one per name it had).
    fn bundles(dir: &Path, app: &WebApp) -> Vec<PathBuf> {
        let marker = format!("io.github.ajustor.browsingunicorns.app.{}<", app.id);
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                std::fs::read_to_string(p.join("Contents").join("Info.plist"))
                    .is_ok_and(|plist| plist.contains(&marker))
            })
            .collect()
    }

    pub fn create(
        dir: &Path,
        app: &WebApp,
        files: &WebAppFiles,
        launch: &Launch,
    ) -> Result<(), String> {
        let bundle = path(dir, app);
        // Renamed: the old bundle goes.
        for old in bundles(dir, app) {
            if old != bundle {
                let _ = std::fs::remove_dir_all(old);
            }
        }
        let contents = bundle.join("Contents");
        let macos = contents.join("MacOS");
        let resources = contents.join("Resources");
        for d in [&macos, &resources] {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        write_if_changed(&contents.join("Info.plist"), info_plist(app).as_bytes())?;
        let script = macos.join("launch");
        write_if_changed(&script, launch_script(app, launch).as_bytes())?;
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("{}: {e}", script.display()))?;
        let png = std::fs::read(files.icon(&app.id)).map_err(|e| e.to_string())?;
        if let Some(image) = super::super::icon::decode(&png) {
            write_if_changed(
                &resources.join("icon.icns"),
                &super::super::icon::icns(&image)?,
            )?;
        }
        Ok(())
    }

    pub fn remove(dir: &Path, app: &WebApp) {
        for bundle in bundles(dir, app) {
            let _ = std::fs::remove_dir_all(bundle);
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;

    fn path(dir: &Path, app: &WebApp) -> PathBuf {
        dir.join(format!("{}.lnk", file_name(&app.name)))
    }

    /// Where the shortcut of `app` was written last (it is named after the
    /// application, which can be renamed).
    fn record(files: &WebAppFiles, app: &WebApp) -> PathBuf {
        files.icon(&app.id).with_extension("lnk-path")
    }

    pub fn create(
        dir: &Path,
        app: &WebApp,
        files: &WebAppFiles,
        launch: &Launch,
    ) -> Result<(), String> {
        let lnk = path(dir, app);
        let record = record(files, app);
        if let Ok(old) = std::fs::read_to_string(&record)
            && Path::new(old.trim()) != lnk
        {
            let _ = std::fs::remove_file(old.trim());
        }
        crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let args = launch
            .args(&app.id)
            .iter()
            .map(|a| format!("\"{a}\""))
            .collect::<Vec<_>>()
            .join(" ");
        shortcut::write(
            &lnk,
            &launch.exe,
            &args,
            &files.ico(&app.id),
            app.start.as_str(),
            &app_user_model_id(&app.id),
        )?;
        let _ = std::fs::write(record, lnk.to_string_lossy().as_bytes());
        Ok(())
    }

    pub fn remove(dir: &Path, app: &WebApp) {
        let _ = std::fs::remove_file(path(dir, app));
    }

    /// Without `desktop` (the Android core built on Windows), no `windows`
    /// crate: no shortcut.
    #[cfg(not(feature = "desktop"))]
    mod shortcut {
        use std::path::Path;

        pub fn write(
            lnk: &Path,
            _: &Path,
            _: &str,
            _: &Path,
            _: &str,
            _: &str,
        ) -> Result<(), String> {
            Err(format!(
                "{}: no shortcuts without the desktop feature",
                lnk.display()
            ))
        }
    }

    #[cfg(feature = "desktop")]
    mod shortcut {
        use std::path::Path;

        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::System::Com::StructuredStorage::{
            PROPVAR_CHANGE_FLAGS, PROPVARIANT, PropVariantChangeType,
        };
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            IPersistFile,
        };
        use windows::Win32::System::Variant::VT_LPWSTR;
        use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{GUID, HSTRING, Interface as _};

        /// System.AppUserModel.ID.
        const APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
            fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
            pid: 5,
        };

        pub fn write(
            lnk: &Path,
            exe: &Path,
            args: &str,
            icon: &Path,
            description: &str,
            app_id: &str,
        ) -> Result<(), String> {
            let at = |step: &'static str| {
                move |e: windows::core::Error| format!("{} ({step}): {e}", lnk.display())
            };
            // Safety: plain COM calls on interfaces created here; the thread
            // may already be initialised (S_FALSE, or another model: the
            // calls still work in-process).
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                    .map_err(at("ShellLink"))?;
                link.SetPath(&HSTRING::from(exe.as_os_str()))
                    .map_err(at("SetPath"))?;
                link.SetArguments(&HSTRING::from(args))
                    .map_err(at("SetArguments"))?;
                link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)
                    .map_err(at("SetIconLocation"))?;
                let description: String = description.chars().take(250).collect();
                link.SetDescription(&HSTRING::from(description))
                    .map_err(at("SetDescription"))?;
                let store: IPropertyStore = link.cast().map_err(at("IPropertyStore"))?;
                let mut value = PROPVARIANT::default();
                PropVariantChangeType(
                    &mut value,
                    &PROPVARIANT::from(app_id),
                    PROPVAR_CHANGE_FLAGS(0),
                    VT_LPWSTR,
                )
                .map_err(at("PropVariantChangeType"))?;
                store
                    .SetValue(&APP_USER_MODEL_ID, &value)
                    .map_err(at("AppUserModelID"))?;
                store.Commit().map_err(at("Commit"))?;
                let file: IPersistFile = link.cast().map_err(at("IPersistFile"))?;
                file.Save(&HSTRING::from(lnk.as_os_str()), true)
                    .map_err(at("Save"))?;
            }
            Ok(())
        }
    }
}

/// The AppUserModelID of this process, application `id`'s (Windows): its
/// window groups with its shortcut on the taskbar, not with the browser.
pub fn set_process_app_id(id: &WebAppId) {
    #[cfg(all(windows, feature = "desktop"))]
    // Safety: a plain call, before any window is made.
    unsafe {
        let id = windows::core::HSTRING::from(app_user_model_id(id));
        if let Err(e) = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&id) {
            log::warn!("AppUserModelID: {e}");
        }
    }
    #[cfg(not(all(windows, feature = "desktop")))]
    let _ = id;
}
