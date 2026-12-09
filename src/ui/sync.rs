//! Sync on the desktop: pairing, background rounds and their status.
//!
//! A round (push this device's record, pull the others) runs on a worker
//! thread; its result is applied to the browser on the UI thread.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use application::Browser;
use application::ports::{SyncError, SyncGroup, SyncGroups, WebEngine};
use application::sync::{SyncMembership, SyncSchedule, sync_round};
use domain::DeviceRecord;

/// The relay deployed from `relay/sync`. `BU_SYNC_RELAY` overrides it (tests).
pub const DEFAULT_RELAY: &str = "https://browsing-unicorns-sync.minecities.workers.dev";

/// The relay groups joined from here use.
pub fn relay_url() -> String {
    std::env::var("BU_SYNC_RELAY").unwrap_or_else(|_| DEFAULT_RELAY.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoundState {
    Never,
    Running,
    Done(Instant),
    Failed(String),
}

/// Runs the rounds of [`SyncSchedule`] on a worker thread.
pub struct SyncRunner {
    membership: SyncMembership,
    schedule: SyncSchedule,
    pub state: RoundState,
    repaint: Arc<dyn Fn() + Send + Sync>,
    tx: Sender<Result<Vec<DeviceRecord>, SyncError>>,
    rx: Receiver<Result<Vec<DeviceRecord>, SyncError>>,
}

impl SyncRunner {
    pub fn new(groups: Arc<dyn SyncGroups>, repaint: impl Fn() + Send + Sync + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            membership: SyncMembership::new(groups),
            schedule: SyncSchedule::new(Instant::now()),
            state: RoundState::Never,
            repaint: Arc::new(repaint),
            tx,
            rx,
        }
    }

    pub fn group(&self) -> Option<&SyncGroup> {
        self.membership.group()
    }

    /// Starts a new group with a fresh key.
    pub fn turn_on(&mut self) -> Result<(), String> {
        self.membership.turn_on().map_err(|e| e.to_string())?;
        self.joined();
        Ok(())
    }

    /// Joins the group of another device from its code.
    pub fn join(&mut self, code: &str) -> Result<(), String> {
        self.membership.join(code).map_err(|e| e.to_string())?;
        self.joined();
        Ok(())
    }

    fn joined(&mut self) {
        self.state = RoundState::Never;
        self.schedule.restart(Instant::now());
    }

    /// Leaves the group: this device's record is removed from the relay (in
    /// the background, best effort) and the key forgotten here.
    pub fn turn_off(&mut self) -> Result<(), String> {
        self.state = RoundState::Never;
        let leave = self.membership.turn_off().map_err(|e| e.to_string())?;
        if let Some(leave) = leave {
            std::thread::spawn(move || {
                if let Err(e) = leave.run() {
                    log::warn!("leaving the sync group: {e}");
                }
            });
        }
        Ok(())
    }

    /// Whether a round should start now, given unsynced local changes.
    pub fn is_due(&self, changes: bool) -> bool {
        self.membership.group().is_some() && self.schedule.is_due(Instant::now(), changes)
    }

    /// When to look again for a due round, given unsynced local changes:
    /// none while one runs (its end wakes the window).
    pub fn next_check(&self, changes: bool) -> Option<Duration> {
        self.membership.group()?;
        self.schedule.next_check(Instant::now(), changes)
    }

    /// Runs a round in the background with `browser`'s record.
    pub fn start<E: WebEngine>(&mut self, browser: &mut Browser<E>) {
        let Some((store, record)) = self.membership.round(browser) else {
            return;
        };
        self.schedule.started();
        self.state = RoundState::Running;
        let (tx, repaint) = (self.tx.clone(), self.repaint.clone());
        std::thread::spawn(move || {
            let _ = tx.send(sync_round(store.as_ref(), &record));
            repaint();
        });
    }

    /// The other devices' records once a round is over.
    pub fn poll(&mut self) -> Option<Vec<DeviceRecord>> {
        let result = self.rx.try_recv().ok()?;
        self.schedule.finished(Instant::now());
        match result {
            Ok(records) => {
                self.state = RoundState::Done(Instant::now());
                Some(records)
            }
            Err(e) => {
                log::warn!("sync: {e}");
                self.state = RoundState::Failed(e.to_string());
                None
            }
        }
    }

    /// Lets the next frame start a round right away.
    pub fn sync_now(&mut self) {
        self.schedule.now(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use infrastructure::sync::{SyncConfigFile, SyncGroupsFile, SyncKey};

    use super::*;

    fn runner(dir: &tempfile::TempDir) -> SyncRunner {
        let groups = SyncGroupsFile::over_http(
            SyncConfigFile::new(dir.path().join("sync.json")),
            "PC".into(),
            "http://127.0.0.1:9".into(),
        );
        SyncRunner::new(Arc::new(groups), || {})
    }

    #[test]
    fn off_until_turned_on_and_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = runner(&dir);
        assert!(r.group().is_none());
        assert!(!r.is_due(true));
        assert_eq!(r.next_check(true), None);
        r.turn_on().unwrap();
        assert!(r.is_due(false), "first round right away");
        let code = r.group().unwrap().code.clone();
        assert_eq!(runner(&dir).group().unwrap().code, code, "kept across runs");
        r.turn_off().unwrap();
        assert!(runner(&dir).group().is_none());
    }

    #[test]
    fn joining_needs_a_valid_code() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = runner(&dir);
        assert!(r.join("nope").is_err());
        let key = SyncKey::generate();
        r.join(&key.code().to_lowercase()).unwrap();
        assert_eq!(r.group().unwrap().code, key.code());
    }
}
