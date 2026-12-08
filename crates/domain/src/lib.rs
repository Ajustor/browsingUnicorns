//! Domain layer: the browser's business rules.
//!
//! Pure Rust, no I/O, no UI, no web engine. Every other layer depends on this
//! one; this one depends only on `i18n`, for the messages it makes.

// Its errors' messages (i18n::errors::domain), coming.
use i18n as _;

mod address;
mod app_proposal;
mod bookmarks;
mod content_rules;
mod credentials;
mod extensions;
mod history;
mod omnibox;
mod page_scripts;
mod profiles;
mod search;
mod session;
mod settings;
mod suggestions;
mod sync;
mod tab;
mod tab_group;
mod tab_search;
mod visits;
mod webapps;

pub use address::{AddressError, WebAddress};
pub use app_proposal::{
    APP_ICON_SIDE, AppManifest, IconCandidate, IconRef, PageAppInfo, Proposal, best_icons_first,
};
pub use bookmarks::{Bookmark, Bookmarks, Removal};
pub use content_rules::{
    DomainType, NetworkRule, Request, ResourceType, RuleAction, RuleSet, UrlFilter, Verdict,
};
pub use credentials::{
    Credential, CredentialRemoval, Credentials, Offer, SeenCookies, SiteCookie, cookies_to_import,
    cookies_to_share,
};
pub use extensions::{Extension, ExtensionId, Extensions, is_newer_version};
pub use history::History;
pub use omnibox::resolve_omnibox;
pub use page_scripts::{RunAt, UrlPattern, UserScript, UserScriptId, UserScriptMeta, UserScripts};
pub use profiles::{PROFILE_COLORS, Profile, ProfileError, ProfileId, Profiles};
pub use search::SearchEngine;
pub use session::{SPLIT_RATIO, SavedGroup, SavedSplit, Session, SessionSnapshot, Split};
pub use settings::{
    DeviceSettings, LanguageChoice, SIDE_TABS_WIDTH, Settings, TabPosition, allowlisted,
};
pub use suggestions::{Suggestion, suggest};
pub use sync::{DeviceId, DeviceRecord, RemoteTab};
pub use tab::{LoadState, Tab, TabId};
pub use tab_group::{GroupColor, GroupId, TabGroup};
pub use tab_search::{TabMatch, search_tabs};
pub use visits::{BrowsingHistory, Timestamp, Visit};
pub use webapps::{WebApp, WebAppId, WebApps, parse_hex_color};
