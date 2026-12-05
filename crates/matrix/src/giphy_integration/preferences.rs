use matrix_workspace_core::{GifError, GifPreferenceChange, GifPreferences};
use zeroize::Zeroizing;

use crate::{
    session_credential_storage::SessionCredentialStorage,
    session_persistence_error::SessionPersistenceError,
};

#[cfg(not(target_family = "wasm"))]
use crate::native_session_persistence::{NativeSessionPersistence, run_blocking};
#[cfg(target_family = "wasm")]
use crate::{BrowserStorageLocks, browser_session_persistence::BrowserSessionPersistence};

const STORAGE_KEY: &str = "online-gifs.giphy.v1";
const KEY_LIMIT: usize = 256;

#[derive(Default)]
pub(super) struct StoredPreferences {
    enabled: bool,
    key: Zeroizing<String>,
}

impl StoredPreferences {
    pub(super) fn status(&self) -> GifPreferences {
        GifPreferences {
            enabled: self.enabled,
            has_key: !self.key.is_empty(),
        }
    }

    pub(super) fn into_key(self) -> Result<Zeroizing<String>, GifError> {
        self.status()
            .available()
            .then_some(self.key)
            .ok_or(GifError::Disabled)
    }

    fn read(store: &dyn SessionCredentialStorage) -> Result<Self, SessionPersistenceError> {
        let Some(bytes) = store.read(STORAGE_KEY)? else {
            return Ok(Self::default());
        };
        let Some((flag, key)) = bytes.split_first() else {
            return Err(SessionPersistenceError::Corrupt);
        };
        if !matches!(flag, b'0' | b'1') || key.len() > KEY_LIMIT {
            return Err(SessionPersistenceError::Corrupt);
        }
        let key = std::str::from_utf8(key).map_err(|_| SessionPersistenceError::Corrupt)?;
        if !valid_key_chars(key) {
            return Err(SessionPersistenceError::Corrupt);
        }
        Ok(Self {
            enabled: *flag == b'1',
            key: Zeroizing::new(key.to_owned()),
        })
    }

    fn write(&self, store: &dyn SessionCredentialStorage) -> Result<(), SessionPersistenceError> {
        let mut bytes = Zeroizing::new(vec![if self.enabled { b'1' } else { b'0' }]);
        bytes.extend(self.key.as_bytes());
        store.write(STORAGE_KEY, &bytes)
    }

    fn change(&mut self, change: GifPreferenceChange) {
        match change {
            GifPreferenceChange::Enable(enabled) => self.enabled = enabled,
            GifPreferenceChange::SaveKey(key) => self.key = key,
            GifPreferenceChange::RemoveKey => self.key = Zeroizing::new(String::new()),
        }
    }
}

fn valid_key_chars(key: &str) -> bool {
    key.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(super) async fn load(
    mut change: Option<GifPreferenceChange>,
) -> Result<StoredPreferences, GifError> {
    if let Some(GifPreferenceChange::SaveKey(key)) = &mut change {
        let trimmed = Zeroizing::new(key.trim().to_owned());
        if trimmed.is_empty() || trimmed.len() > KEY_LIMIT || !valid_key_chars(&trimmed) {
            return Err(GifError::InvalidKey);
        }
        *key = trimmed;
    }
    platform_load(change)
        .await
        .map_err(|_| GifError::PreferencesUnavailable)
}

fn load_from(
    store: &dyn SessionCredentialStorage,
    change: Option<GifPreferenceChange>,
) -> Result<StoredPreferences, SessionPersistenceError> {
    let mut record = StoredPreferences::read(store)?;
    if let Some(change) = change {
        record.change(change);
        record.write(store)?;
    }
    Ok(record)
}

#[cfg(not(target_family = "wasm"))]
async fn platform_load(
    change: Option<GifPreferenceChange>,
) -> Result<StoredPreferences, SessionPersistenceError> {
    run_blocking(move || {
        let store =
            NativeSessionPersistence::system().ok_or(SessionPersistenceError::Unavailable)?;
        if change.is_some() {
            store.with_credential_lock(|store| load_from(store, change))
        } else {
            load_from(&store, None)
        }
    })
    .await
}

#[cfg(target_family = "wasm")]
async fn platform_load(
    change: Option<GifPreferenceChange>,
) -> Result<StoredPreferences, SessionPersistenceError> {
    if change.is_none() {
        return load_from(&BrowserSessionPersistence::system()?, None);
    }
    BrowserStorageLocks::available()
        .ok_or(SessionPersistenceError::Unavailable)?
        .write(STORAGE_KEY, move || {
            load_from(&BrowserSessionPersistence::system()?, change)
        })
        .await
        .ok_or(SessionPersistenceError::Unavailable)?
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;
    use crate::test_secret_store::MemorySecretStore;
    use std::sync::Arc;

    #[test]
    fn separate_instances_do_not_bring_back_a_removed_key() {
        let dir = tempfile::tempdir().unwrap();
        let shared = Arc::new(MemorySecretStore::default());
        let first = NativeSessionPersistence::new(dir.path().into(), shared.clone());
        let second = NativeSessionPersistence::new(dir.path().into(), shared);
        load_from(
            &first,
            Some(GifPreferenceChange::save_key("fixture-key".into())),
        )
        .unwrap();
        std::thread::scope(|scope| {
            let removed = scope.spawn(|| {
                first
                    .with_credential_lock(|store| {
                        load_from(store, Some(GifPreferenceChange::RemoveKey))
                    })
                    .unwrap()
            });
            let enabled = scope.spawn(|| {
                second
                    .with_credential_lock(|store| {
                        load_from(store, Some(GifPreferenceChange::Enable(true)))
                    })
                    .unwrap()
            });
            removed.join().unwrap();
            enabled.join().unwrap();
        });
        assert_eq!(
            load_from(&first, None).unwrap().status(),
            GifPreferences {
                enabled: true,
                has_key: false
            }
        );
    }

    #[test]
    fn preferences_are_opt_in_and_replace_or_remove_the_key_in_the_existing_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = NativeSessionPersistence::new(
            dir.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        assert_eq!(
            load_from(&store, None).unwrap().status(),
            GifPreferences::default()
        );
        assert!(
            !load_from(&store, Some(GifPreferenceChange::Enable(true)))
                .unwrap()
                .status()
                .available()
        );
        for value in ["fixture-first", "fixture-second"] {
            let state = load_from(
                &store,
                Some(GifPreferenceChange::SaveKey(Zeroizing::new(value.into()))),
            )
            .unwrap();
            assert!(state.status().available());
            assert!(
                load_from(&store, None)
                    .unwrap()
                    .into_key()
                    .unwrap()
                    .as_str()
                    == value
            );
        }
        assert!(
            !load_from(&store, Some(GifPreferenceChange::RemoveKey))
                .unwrap()
                .status()
                .available()
        );
        assert!(matches!(
            load_from(&store, None).unwrap().into_key(),
            Err(GifError::Disabled)
        ));
    }
}
