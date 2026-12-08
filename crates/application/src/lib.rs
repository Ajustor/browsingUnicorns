//! Application layer: the browser's use cases.
//!
//! [`Browser`] drives the domain and talks to the outside world only through
//! the ports in [`ports`], which the infrastructure implements. Nothing here
//! knows about a window, a web engine or a file format.

pub mod blocker;
mod browser;
mod error;
pub mod extensions;
pub mod ports;
pub mod profiles;
pub mod sync;
pub mod user_scripts;
pub mod webapps;

pub use browser::{Browser, BrowserImport, CredentialAnswer, PendingCredential, Target};
pub use error::BrowserError;
pub use extensions::ExtensionManager;
pub use profiles::{ProfileManager, ProfilesError};
pub use user_scripts::UserScriptManager;
pub use webapps::WebAppManager;
