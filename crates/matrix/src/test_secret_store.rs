use std::{collections::HashMap, sync::Mutex};

use crate::{
    native_session_persistence::NativeSessionSecretStore,
    session_persistence_error::SessionPersistenceError,
};

#[derive(Default)]
pub(crate) struct MemorySecretStore {
    records: Mutex<HashMap<String, Vec<u8>>>,
    fail_removal: bool,
}

impl MemorySecretStore {
    pub(crate) fn with_removal_failure() -> Self {
        Self {
            fail_removal: true,
            ..Self::default()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.records
            .lock()
            .expect("lock fixture credentials")
            .is_empty()
    }
}

impl NativeSessionSecretStore for MemorySecretStore {
    fn load(&self, key: &str) -> Result<Option<Vec<u8>>, SessionPersistenceError> {
        Ok(self
            .records
            .lock()
            .expect("lock fixture credentials")
            .get(key)
            .cloned())
    }

    fn save(&self, key: &str, secret: &[u8]) -> Result<(), SessionPersistenceError> {
        self.records
            .lock()
            .expect("lock fixture credentials")
            .insert(key.into(), secret.to_vec());
        Ok(())
    }

    fn remove(&self, key: &str) -> Result<(), SessionPersistenceError> {
        if self.fail_removal {
            return Err(SessionPersistenceError::Unavailable);
        }
        self.records
            .lock()
            .expect("lock fixture credentials")
            .remove(key);
        Ok(())
    }
}
