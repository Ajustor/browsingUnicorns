//! The sync group of this device, kept in `sync.json` (its key sealed).

use std::sync::{Arc, Mutex, PoisonError};

use application::ports::{SyncError, SyncGroup, SyncGroups, SyncStore};

use super::{SyncConfig, SyncConfigFile, SyncKey, new_device_id};

/// Makes the store of a group from its key and its relay's address.
pub type StoreFor = Arc<dyn Fn(SyncKey, &str) -> Arc<dyn SyncStore> + Send + Sync>;

/// The group joined, in its file; groups joined from here get this
/// device's name and relay.
pub struct SyncGroupsFile {
    file: SyncConfigFile,
    device_name: String,
    relay_url: String,
    store_for: StoreFor,
    /// The group joined, and its store (made once).
    joined: Mutex<Option<Joined>>,
}

struct Joined {
    config: SyncConfig,
    store: Arc<dyn SyncStore>,
}

impl SyncGroupsFile {
    pub fn new(
        file: SyncConfigFile,
        device_name: String,
        relay_url: String,
        store_for: StoreFor,
    ) -> Self {
        let joined = file.load().map(|config| Joined {
            store: store_for(config.key.clone(), &config.relay_url),
            config,
        });
        Self {
            file,
            device_name,
            relay_url,
            store_for,
            joined: Mutex::new(joined),
        }
    }

    /// Its groups' stores reached over HTTP (the desktop).
    #[cfg(feature = "desktop")]
    pub fn over_http(file: SyncConfigFile, device_name: String, relay_url: String) -> Self {
        Self::new(
            file,
            device_name,
            relay_url,
            Arc::new(|key, relay| {
                Arc::new(super::EncryptedSyncStore::new(
                    key,
                    super::HttpTransport::new(relay),
                ))
            }),
        )
    }

    fn joined(&self) -> std::sync::MutexGuard<'_, Option<Joined>> {
        self.joined.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn group(config: &SyncConfig) -> SyncGroup {
    SyncGroup {
        code: config.key.code(),
        qr_text: config.key.qr_text(),
        device: config.device.clone(),
        device_name: config.device_name.clone(),
    }
}

impl SyncGroups for SyncGroupsFile {
    fn current(&self) -> Option<SyncGroup> {
        self.joined().as_ref().map(|j| group(&j.config))
    }

    fn join(&self, code: Option<&str>) -> Result<SyncGroup, SyncError> {
        let key = match code {
            Some(code) => SyncKey::from_code(code)
                .ok_or_else(|| SyncError(i18n::sync::invalid_code().to_owned()))?,
            None => SyncKey::generate(),
        };
        let config = SyncConfig {
            key,
            device: new_device_id(),
            device_name: self.device_name.clone(),
            relay_url: self.relay_url.clone(),
        };
        self.file
            .save(&config)
            .map_err(|e| SyncError(e.to_string()))?;
        let joined = group(&config);
        *self.joined() = Some(Joined {
            store: (self.store_for)(config.key.clone(), &config.relay_url),
            config,
        });
        Ok(joined)
    }

    fn forget(&self) -> Result<(), SyncError> {
        *self.joined() = None;
        self.file.delete().map_err(|e| SyncError(e.to_string()))
    }

    fn store(&self) -> Option<Arc<dyn SyncStore>> {
        self.joined().as_ref().map(|j| j.store.clone())
    }
}

#[cfg(test)]
mod tests {
    use domain::{DeviceId, DeviceRecord};

    use super::*;

    struct NoStore;

    impl SyncStore for NoStore {
        fn push(&self, _: &DeviceRecord) -> Result<(), SyncError> {
            Ok(())
        }
        fn pull(&self) -> Result<Vec<DeviceRecord>, SyncError> {
            Ok(Vec::new())
        }
        fn leave(&self, _: &DeviceId) -> Result<(), SyncError> {
            Ok(())
        }
    }

    fn groups(dir: &tempfile::TempDir) -> SyncGroupsFile {
        SyncGroupsFile::new(
            SyncConfigFile::new(dir.path().join("sync.json")),
            "PC".into(),
            "https://relay.example".into(),
            Arc::new(|_, _| Arc::new(NoStore)),
        )
    }

    #[test]
    fn a_group_is_kept_until_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let g = groups(&dir);
        assert_eq!(g.current(), None);
        assert!(g.store().is_none());
        let joined = g.join(None).unwrap();
        assert_eq!(joined.device_name, "PC");
        assert_eq!(groups(&dir).current(), Some(joined.clone()), "kept");
        assert!(g.store().is_some());
        let key = SyncKey::generate();
        let other = g.join(Some(&key.code().to_lowercase())).unwrap();
        assert_eq!(other.code, key.code());
        assert!(g.join(Some("nope")).is_err());
        g.forget().unwrap();
        assert_eq!(groups(&dir).current(), None);
    }
}
