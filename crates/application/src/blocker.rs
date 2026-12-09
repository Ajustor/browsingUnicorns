//! The built-in ad blocker: where it applies (the settings), and its
//! filters kept up to date.

use domain::Settings;

use crate::ports::AdBlocker;

/// Has `blocker` apply as `settings` say (here or synced).
pub fn follow_settings(blocker: &dyn AdBlocker, settings: &Settings) {
    if !blocker.follows(settings.blocker, &settings.blocker_allowlist) {
        blocker.set_policy(settings.blocker, &settings.blocker_allowlist);
    }
}

/// Takes the cached filters (when `load_cache`), then downloads the lists
/// when due and `refresh` lets it (not a private window, which only reads
/// the cache). Blocking; `changed` is called each time the filters change.
/// Whether they did.
pub fn update_filters(
    blocker: &dyn AdBlocker,
    load_cache: bool,
    refresh: bool,
    changed: &dyn Fn(),
) -> bool {
    let mut any = false;
    if load_cache && blocker.load_cached(refresh) {
        changed();
        any = true;
    }
    if refresh && blocker.lists_due() {
        match blocker.refresh_lists() {
            Ok(()) => {
                changed();
                any = true;
            }
            Err(e) => log::warn!("ad blocker lists: {e}"),
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::SystemTime;

    use super::*;

    #[derive(Default)]
    struct Fake {
        policy: Mutex<(bool, Vec<String>)>,
        policies_set: Mutex<usize>,
        cached: bool,
        due: bool,
        offline: bool,
        calls: Mutex<Vec<String>>,
    }

    impl AdBlocker for Fake {
        fn follows(&self, enabled: bool, allowlist: &[String]) -> bool {
            *self.policy.lock().unwrap() == (enabled, allowlist.to_vec())
        }
        fn set_policy(&self, enabled: bool, allowlist: &[String]) {
            *self.policy.lock().unwrap() = (enabled, allowlist.to_vec());
            *self.policies_set.lock().unwrap() += 1;
        }
        fn has_filters(&self) -> bool {
            false
        }
        fn filters_updated(&self) -> Option<SystemTime> {
            None
        }
        fn load_cached(&self, write: bool) -> bool {
            self.calls.lock().unwrap().push(format!("cache {write}"));
            self.cached
        }
        fn lists_due(&self) -> bool {
            self.due
        }
        fn refresh_lists(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("download".into());
            if self.offline {
                Err("offline".into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn the_policy_follows_the_settings_once_each_change() {
        let blocker = Fake::default();
        let mut settings = Settings::default();
        follow_settings(&blocker, &settings);
        follow_settings(&blocker, &settings);
        assert_eq!(*blocker.policies_set.lock().unwrap(), 1);
        settings.blocker_allowlist.push("a.com".into());
        follow_settings(&blocker, &settings);
        assert_eq!(*blocker.policies_set.lock().unwrap(), 2);
    }

    #[test]
    fn the_cache_then_the_lists_when_due() {
        let fresh = Fake {
            cached: true,
            ..Fake::default()
        };
        assert!(update_filters(&fresh, true, true, &|| ()));
        assert_eq!(*fresh.calls.lock().unwrap(), ["cache true"]);
        let due = Fake {
            due: true,
            ..Fake::default()
        };
        assert!(update_filters(&due, false, true, &|| ()));
        assert_eq!(*due.calls.lock().unwrap(), ["download"]);
        // A private window: the cache read, nothing downloaded nor written.
        let private = Fake {
            due: true,
            cached: true,
            ..Fake::default()
        };
        assert!(update_filters(&private, true, false, &|| ()));
        assert_eq!(*private.calls.lock().unwrap(), ["cache false"]);
        let offline = Fake {
            due: true,
            offline: true,
            ..Fake::default()
        };
        assert!(!update_filters(&offline, false, true, &|| ()));
    }
}
