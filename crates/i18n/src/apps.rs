//! Sites installed as applications (src/ui/webapps.rs): installing one, the
//! Apps view of the side panel, an application's window.

messages! {
    // Installing.

    /// Toolbar button's tooltip on a page that is not a Progressive Web App.
    fn install_page() { en: "Install this site as an app", fr: "Installer ce site comme application" }
    /// Toolbar button's tooltip on a Progressive Web App.
    fn install_pwa() { en: "Install this app", fr: "Installer cette application" }
    /// Title of the install window.
    fn install_title() { en: "Install as an app", fr: "Installer comme application" }
    /// While the site's manifest is read, before the install window can show it.
    fn reading_site() { en: "Reading the site…", fr: "Lecture du site…" }
    /// Above the name field of the install window.
    fn name_label() { en: "Name", fr: "Nom" }
    /// What installing does, in the install window.
    fn install_explained() {
        en: "It opens in its own window, without tabs nor address bar, from your applications menu. You stay signed in as in the browser.",
        fr: "Elle s’ouvre dans sa propre fenêtre, sans onglets ni barre d’adresse, depuis le menu des applications. Vous restez connecté comme dans le navigateur.",
    }
    /// In the install window, when the site is a Progressive Web App.
    fn made_to_be_installed() { en: "This site is made to be installed (Progressive Web App).", fr: "Ce site est conçu pour être installé (application web progressive)." }
    /// The install window's button.
    fn install() { en: "Install", fr: "Installer" }
    /// The install window's other button.
    fn cancel() { en: "Cancel", fr: "Annuler" }
    /// While it installs (icon download, launcher).
    fn installing() { en: "Installing…", fr: "Installation…" }
    /// Installed.
    fn installed(name: &str) { en: "{name} is installed: find it in your applications.", fr: "{name} est installée : retrouvez-la dans vos applications." }
    /// Installing failed.
    fn install_failed(e: &dyn std::fmt::Display) { en: "Could not install the app: {e}", fr: "Installation impossible : {e}" }
    /// Removed.
    fn uninstalled(name: &str) { en: "{name} is uninstalled.", fr: "{name} est désinstallée." }
    /// Removing failed.
    fn uninstall_failed(e: &dyn std::fmt::Display) { en: "Could not uninstall the app: {e}", fr: "Désinstallation impossible : {e}" }
    /// An application's window could not start.
    fn open_failed(e: &dyn std::fmt::Display) { en: "Could not open the app: {e}", fr: "Impossible d’ouvrir l’application : {e}" }

    // The Apps view of the side panel.

    /// Its pill.
    fn apps_pill() { en: "Apps", fr: "Applications" }
    /// Its button that installs the active page.
    fn install_current() { en: "Install the current site", fr: "Installer le site actuel" }
    /// Without any installed application.
    fn no_apps(glyph: &str) {
        en: "No site installed yet. Open a site (mail, chat, calendar…), then {glyph} in the toolbar: it gets its own window and launcher.",
        fr: "Aucun site installé. Ouvrez un site (messagerie, chat, agenda…), puis {glyph} dans la barre d’outils : il aura sa propre fenêtre et son lanceur.",
    }
    /// Opens an installed application.
    fn open() { en: "Open", fr: "Ouvrir" }
    /// Removes an installed application.
    fn uninstall() { en: "Uninstall", fr: "Désinstaller" }

    // An application's window.

    /// Its menu's tooltip.
    fn menu() { en: "Menu", fr: "Menu" }
    /// Opens the page in the browser.
    fn open_in_browser() { en: "Open in the browser", fr: "Ouvrir dans le navigateur" }
    /// Copies the page's address.
    fn copy_address() { en: "Copy the address", fr: "Copier l’adresse" }
    /// Finds in the page.
    fn find() { en: "Find in the page (Ctrl+F)", fr: "Rechercher dans la page (Ctrl+F)" }
    /// Prints the page.
    fn print() { en: "Print (Ctrl+P)", fr: "Imprimer (Ctrl+P)" }
    /// Removes this application (its window closes).
    fn uninstall_this(name: &str) { en: "Uninstall {name}", fr: "Désinstaller {name}" }
    /// The page is out of the application's own pages (a sign-in…).
    fn outside_app(host: &str) { en: "Outside the app: {host}", fr: "Hors de l’application : {host}" }
}
