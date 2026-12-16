//! Sync: this device's membership of a group, when rounds run, and one
//! round (run off the UI thread).

use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::{DeviceId, DeviceRecord};

use crate::Browser;
use crate::ports::{SyncError, SyncGroup, SyncGroups, SyncStore, WebEngine};

/// This device's sync group: turning sync on, joining, leaving.
pub struct SyncMembership {
    groups: Arc<dyn SyncGroups>,
    group: Option<SyncGroup>,
}

/// Telling the relay this device left (blocking, best effort: the relay
/// drops a silent device's record later anyway).
pub struct Leave {
    store: Arc<dyn SyncStore>,
    device: DeviceId,
}

impl Leave {
    pub fn run(self) -> Result<(), SyncError> {
        self.store.leave(&self.device)
    }
}

impl SyncMembership {
    pub fn new(groups: Arc<dyn SyncGroups>) -> Self {
        let group = groups.current();
        Self { groups, group }
    }

    /// The group joined, if sync is on.
    pub fn group(&self) -> Option<&SyncGroup> {
        self.group.as_ref()
    }

    /// Starts a new group, with a fresh key.
    pub fn turn_on(&mut self) -> Result<(), SyncError> {
        self.group = Some(self.groups.join(None)?);
        Ok(())
    }

    /// Joins another device's group from its code.
    pub fn join(&mut self, code: &str) -> Result<(), SyncError> {
        self.group = Some(self.groups.join(Some(code))?);
        Ok(())
    }

    /// Leaves the group: forgotten here at once; what tells the relay, to
    /// run (blocking).
    pub fn turn_off(&mut self) -> Result<Option<Leave>, SyncError> {
        let leave = self
            .group
            .take()
            .and_then(|g| Some((self.groups.store()?, g.device)))
            .map(|(store, device)| Leave { store, device });
        self.groups.forget()?;
        Ok(leave)
    }

    /// What a round needs: where to sync, and this device's record now.
    pub fn round<E: WebEngine>(
        &self,
        browser: &mut Browser<E>,
    ) -> Option<(Arc<dyn SyncStore>, DeviceRecord)> {
        let group = self.group.as_ref()?;
        let store = self.groups.store()?;
        Some((
            store,
            browser.sync_record(group.device.clone(), &group.device_name),
        ))
    }
}

/// When rounds run: soon after a local change, at least every few
/// minutes, one at a time, not right at start-up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncSchedule {
    last_round: Option<Instant>,
    /// No round before this (lets the restored tabs load at start-up).
    not_before: Instant,
    running: bool,
}

impl SyncSchedule {
    /// Rounds run this long after a local change (every page visited is
    /// one: the relay's free tier allows 1000 writes and lists a day)...
    pub const AFTER_CHANGE: Duration = Duration::from_secs(2 * 60);
    /// ...and at least this often otherwise.
    pub const EVERY: Duration = Duration::from_secs(15 * 60);
    /// The first round waits this long after start-up.
    pub const STARTUP_DELAY: Duration = Duration::from_secs(5);

    /// At start-up (`now`).
    pub fn new(now: Instant) -> Self {
        Self {
            last_round: None,
            not_before: now + Self::STARTUP_DELAY,
            running: false,
        }
    }

    /// Whether a round should start at `now`, given unsynced local changes.
    pub fn is_due(&self, now: Instant, changes: bool) -> bool {
        if self.running || now < self.not_before {
            return false;
        }
        match self.last_round {
            None => true,
            Some(t) => {
                let since = now.saturating_duration_since(t);
                since >= Self::EVERY || (changes && since >= Self::AFTER_CHANGE)
            }
        }
    }

    /// When to look again for a due round, given unsynced local changes:
    /// none while one runs (its end tells).
    pub fn next_check(&self, now: Instant, changes: bool) -> Option<Duration> {
        if self.running {
            return None;
        }
        let wait = match self.last_round {
            Some(last) => {
                let after = if changes {
                    Self::AFTER_CHANGE
                } else {
                    Self::EVERY
                };
                after.saturating_sub(now.saturating_duration_since(last))
            }
            None => self.not_before.saturating_duration_since(now),
        };
        Some(wait.max(Duration::from_secs(1)))
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn started(&mut self) {
        self.running = true;
    }

    pub fn finished(&mut self, now: Instant) {
        self.running = false;
        self.last_round = Some(now);
    }

    /// The next round may start right away (asked for), once the one
    /// running is over.
    pub fn now(&mut self, now: Instant) {
        self.last_round = None;
        self.not_before = now;
    }

    /// A new group: its first round right away, whatever the old group's
    /// round still running does.
    pub fn restart(&mut self, now: Instant) {
        self.now(now);
        self.running = false;
    }
}

/// Publishes `own`, then returns the other devices' records, to hand to
/// [`crate::Browser::apply_remote`]. `own` is not sent when the relay has it
/// already, unchanged and recent (see [`DeviceRecord::REFRESH_AFTER`]): the
/// relay's writes are few (free tier), its reads plenty.
pub fn sync_round(
    store: &dyn SyncStore,
    own: &DeviceRecord,
) -> Result<Vec<DeviceRecord>, SyncError> {
    let mut all = store.pull()?;
    let up_to_date = all.iter().any(|r| {
        r.device == own.device
            && own.updated_at.saturating_sub(r.updated_at) < DeviceRecord::REFRESH_AFTER
            && r.same_content(own)
    });
    if !up_to_date {
        store.push(own)?;
    }
    all.retain(|r| r.device != own.device);
    Ok(all)
}

/// What the user sees of another device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteDevice {
    pub id: DeviceId,
    pub name: String,
    pub updated_at: domain::Timestamp,
    pub tabs: Vec<domain::RemoteTab>,
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use domain::{Bookmarks, Settings};

    use super::*;

    #[derive(Default)]
    struct MemoryStore(Mutex<Vec<DeviceRecord>>, Mutex<usize>);

    impl SyncStore for MemoryStore {
        fn push(&self, record: &DeviceRecord) -> Result<(), SyncError> {
            *self.1.lock().unwrap() += 1;
            let mut all = self.0.lock().unwrap();
            all.retain(|r| r.device != record.device);
            all.push(record.clone());
            Ok(())
        }
        fn pull(&self) -> Result<Vec<DeviceRecord>, SyncError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn leave(&self, device: &DeviceId) -> Result<(), SyncError> {
            self.0.lock().unwrap().retain(|r| &r.device != device);
            Ok(())
        }
    }

    fn record(id: &str) -> DeviceRecord {
        DeviceRecord {
            device: DeviceId::new(id).unwrap(),
            name: id.into(),
            updated_at: 1,
            bookmarks: Bookmarks::default(),
            history: vec![],
            tabs: vec![],
            settings: Settings::default(),
            credentials: Default::default(),
            cookies: vec![],
        }
    }

    #[test]
    fn rounds_are_spaced_out() {
        let start = Instant::now();
        let mut s = SyncSchedule::new(start);
        assert!(!s.is_due(start, true), "not right at start-up");
        let t = start + SyncSchedule::STARTUP_DELAY;
        assert!(s.is_due(t, false), "then the first round");
        s.started();
        assert!(!s.is_due(t, true), "one round at a time");
        assert_eq!(s.next_check(t, true), None, "its end tells");
        s.finished(t);
        assert!(!s.is_due(t, false));
        assert!(!s.is_due(t, true), "changes wait a little");
        assert!(s.is_due(t + SyncSchedule::AFTER_CHANGE, true));
        assert!(!s.is_due(t + SyncSchedule::AFTER_CHANGE, false));
        assert!(s.is_due(t + SyncSchedule::EVERY, false));
        let later = t + SyncSchedule::AFTER_CHANGE * 2;
        let wait = s.next_check(later, false).unwrap();
        assert!(wait > SyncSchedule::EVERY - SyncSchedule::AFTER_CHANGE * 3);
        assert_eq!(s.next_check(later, true), Some(Duration::from_secs(1)));
        s.now(t);
        assert!(s.is_due(t, false));
        s.started();
        s.now(t);
        assert!(!s.is_due(t, false), "asked for: after the one running");
        s.restart(t);
        assert!(s.is_due(t, false), "a new group: right away");
    }

    /// A group kept in memory; its store is `store`.
    struct Groups {
        group: Mutex<Option<SyncGroup>>,
        store: Arc<MemoryStore>,
    }

    impl SyncGroups for Groups {
        fn current(&self) -> Option<SyncGroup> {
            self.group.lock().unwrap().clone()
        }
        fn join(&self, code: Option<&str>) -> Result<SyncGroup, SyncError> {
            let code = match code {
                Some("bad") => return Err(SyncError("invalid code".into())),
                Some(code) => code.to_owned(),
                None => "NEW".to_owned(),
            };
            let group = SyncGroup {
                qr_text: format!("qr:{code}"),
                code,
                device: DeviceId::new("dev").unwrap(),
                device_name: "PC".into(),
            };
            *self.group.lock().unwrap() = Some(group.clone());
            Ok(group)
        }
        fn forget(&self) -> Result<(), SyncError> {
            *self.group.lock().unwrap() = None;
            Ok(())
        }
        fn store(&self) -> Option<Arc<dyn SyncStore>> {
            self.group
                .lock()
                .unwrap()
                .is_some()
                .then(|| self.store.clone() as Arc<dyn SyncStore>)
        }
    }

    #[test]
    fn turned_on_joined_and_left() {
        let store = Arc::new(MemoryStore::default());
        let groups = Arc::new(Groups {
            group: Mutex::new(None),
            store: store.clone(),
        });
        let mut m = SyncMembership::new(groups.clone());
        assert!(m.group().is_none());
        assert!(m.turn_off().unwrap().is_none());
        m.turn_on().unwrap();
        assert_eq!(m.group().unwrap().code, "NEW");
        assert!(m.join("bad").is_err());
        assert_eq!(m.group().unwrap().code, "NEW", "a bad code changes nothing");
        m.join("ABC").unwrap();
        assert_eq!(
            SyncMembership::new(groups.clone()).group().unwrap().code,
            "ABC",
            "kept"
        );
        store.push(&record("dev")).unwrap();
        let leave = m.turn_off().unwrap().unwrap();
        assert!(m.group().is_none());
        assert!(groups.current().is_none(), "forgotten at once");
        leave.run().unwrap();
        assert!(store.pull().unwrap().is_empty(), "its record removed");
    }

    #[test]
    fn a_round_publishes_and_returns_the_others_only() {
        let store = MemoryStore::default();
        assert!(sync_round(&store, &record("desktop")).unwrap().is_empty());
        let others = sync_round(&store, &record("phone")).unwrap();
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].device.as_str(), "desktop");
        store.leave(&DeviceId::new("desktop").unwrap()).unwrap();
        assert!(sync_round(&store, &record("phone")).unwrap().is_empty());
    }

    #[test]
    fn an_unchanged_record_is_sent_again_only_once_old() {
        let store = MemoryStore::default();
        let pushes = || *store.1.lock().unwrap();
        let mut own = record("desktop");
        sync_round(&store, &own).unwrap();
        assert_eq!(pushes(), 1);
        own.updated_at = 60;
        sync_round(&store, &own).unwrap();
        assert_eq!(pushes(), 1, "unchanged");
        own.name = "Desktop".into();
        sync_round(&store, &own).unwrap();
        assert_eq!(pushes(), 2, "changed");
        own.updated_at = 1 + DeviceRecord::REFRESH_AFTER;
        sync_round(&store, &own).unwrap();
        assert_eq!(pushes(), 2, "the relay has it since 60");
        own.updated_at = 60 + DeviceRecord::REFRESH_AFTER;
        sync_round(&store, &own).unwrap();
        assert_eq!(pushes(), 3, "refreshed");
    }
}
