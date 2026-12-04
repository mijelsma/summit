use std::collections::HashSet;

use matrix_workspace_core::AuthenticatedAccount;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use zeroize::Zeroizing;

use crate::{
    session_credential_storage::{LEGACY_SESSION_KEY, SESSION_INDEX_KEY, SessionCredentialStorage},
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
    session_store_identity::is_sha256_id,
};

const INDEX_VERSION: u8 = 1;

pub(crate) struct SessionCatalog<'a> {
    storage: &'a dyn SessionCredentialStorage,
}

impl<'a> SessionCatalog<'a> {
    pub(crate) fn new(storage: &'a dyn SessionCredentialStorage) -> Self {
        Self { storage }
    }

    pub(crate) fn active(&self) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        match self.index()?.active {
            Some(id) => self.required_record(&id).map(Some),
            None => Ok(None),
        }
    }

    pub(crate) fn find(
        &self,
        account_id: &str,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        if self.index()?.accounts.iter().any(|id| id == account_id) {
            return self.required_record(account_id).map(Some);
        }
        Ok(None)
    }

    pub(crate) fn accounts(&self) -> Result<Vec<AuthenticatedAccount>, SessionPersistenceError> {
        self.index()?
            .accounts
            .iter()
            .map(|id| self.required_record(id).map(|record| record.account()))
            .collect()
    }

    pub(crate) fn save_and_select(
        &self,
        record: &SessionRecord,
        retain_previous: impl FnOnce(&SessionRecord) -> Result<(), SessionPersistenceError>,
    ) -> Result<(), SessionPersistenceError> {
        if !record.is_valid() {
            return Err(SessionPersistenceError::Corrupt);
        }
        let mut index = self.index()?;
        let id = record.account_id();
        let key = record_key(id);
        let previous = index
            .accounts
            .iter()
            .any(|existing| existing == id)
            .then(|| self.required_record(id))
            .transpose()?;
        if let Some(previous) = &previous
            && previous.store_id() != record.store_id()
        {
            retain_previous(previous)?;
        }
        self.write(&key, record)?;
        if index.active.as_deref() == Some(id) {
            return Ok(());
        }
        if previous.is_none() {
            index.accounts.push(id.to_owned());
        }
        index.active = Some(id.to_owned());
        if let Err(error) = self.write(SESSION_INDEX_KEY, &index) {
            // Until the index changes, a failed activation must leave the
            // original account record and its store available to the user.
            match previous {
                Some(previous) => self.write(&key, &previous)?,
                None => self.storage.delete(&key)?,
            }
            return Err(error);
        }
        Ok(())
    }

    pub(crate) fn select(&self, account_id: &str) -> Result<(), SessionPersistenceError> {
        let mut index = self.index()?;
        if !index.accounts.iter().any(|id| id == account_id) {
            return Err(SessionPersistenceError::Corrupt);
        }
        if index.active.as_deref() != Some(account_id) {
            index.active = Some(account_id.to_owned());
            self.write(SESSION_INDEX_KEY, &index)?;
        }
        Ok(())
    }

    pub(crate) fn remove(&self, account_id: &str) -> Result<(), SessionPersistenceError> {
        let before = self.index()?;
        if !before.accounts.iter().any(|id| id == account_id) {
            return Ok(());
        }
        let mut after = before.clone();
        after.accounts.retain(|account| account != account_id);
        if after.active.as_deref() == Some(account_id) {
            after.active = None;
        }
        self.write(SESSION_INDEX_KEY, &after)?;
        let removal = self.storage.delete(&record_key(account_id));
        if removal.is_err() {
            self.write(SESSION_INDEX_KEY, &before)?;
        }
        removal
    }

    pub(crate) fn load_credentials(
        &self,
        account_id: &str,
    ) -> Result<Option<SessionRecord>, SessionPersistenceError> {
        let record: Option<SessionRecord> = self.read(&record_key(account_id))?;
        if record
            .as_ref()
            .is_some_and(|record| !record.is_valid() || record.account_id() != account_id)
        {
            return Err(SessionPersistenceError::Corrupt);
        }
        Ok(record)
    }

    pub(crate) fn update_credentials(
        &self,
        account_id: &str,
        update: impl FnOnce(&mut SessionRecord) -> bool,
    ) -> Result<bool, SessionPersistenceError> {
        let Some(mut record) = self.load_credentials(account_id)? else {
            return Ok(false);
        };
        if !update(&mut record) {
            return Ok(false);
        }
        self.write(&record_key(account_id), &record)?;
        Ok(true)
    }

    fn index(&self) -> Result<SessionIndex, SessionPersistenceError> {
        let mut index = if let Some(index) = self.read::<SessionIndex>(SESSION_INDEX_KEY)? {
            if !index.is_valid() {
                return Err(SessionPersistenceError::Corrupt);
            }
            index
        } else {
            let mut index = SessionIndex::default();
            if let Some(legacy) = self.read::<SessionRecord>(LEGACY_SESSION_KEY)? {
                if !legacy.is_valid() {
                    return Err(SessionPersistenceError::Corrupt);
                }
                let id = legacy.account_id().to_owned();
                self.write(&record_key(&id), &legacy)?;
                index.accounts.push(id.clone());
                index.active = Some(id);
                // Remember an interrupted migration until the old secret has
                // been removed. The SDK store stays at its original location.
                index.remove_legacy = true;
                self.write(SESSION_INDEX_KEY, &index)?;
            }
            index
        };
        if index.remove_legacy {
            self.storage.delete(LEGACY_SESSION_KEY)?;
            index.remove_legacy = false;
            self.write(SESSION_INDEX_KEY, &index)?;
        }
        Ok(index)
    }

    fn required_record(&self, account_id: &str) -> Result<SessionRecord, SessionPersistenceError> {
        self.load_credentials(account_id)?
            .ok_or(SessionPersistenceError::Corrupt)
    }

    fn read<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, SessionPersistenceError> {
        self.storage
            .read(key)?
            .map(|bytes| {
                serde_json::from_slice(&bytes).map_err(|_| SessionPersistenceError::Corrupt)
            })
            .transpose()
    }

    fn write<T: Serialize>(&self, key: &str, item: &T) -> Result<(), SessionPersistenceError> {
        let bytes =
            Zeroizing::new(serde_json::to_vec(item).map_err(|_| SessionPersistenceError::Corrupt)?);
        self.storage.write(key, &bytes)
    }
}

fn record_key(account_id: &str) -> String {
    format!("account.{account_id}")
}

#[derive(Clone, Deserialize, Serialize)]
struct SessionIndex {
    version: u8,
    accounts: Vec<String>,
    active: Option<String>,
    remove_legacy: bool,
}

impl Default for SessionIndex {
    fn default() -> Self {
        Self {
            version: INDEX_VERSION,
            accounts: Vec::new(),
            active: None,
            remove_legacy: false,
        }
    }
}

impl SessionIndex {
    fn is_valid(&self) -> bool {
        let mut unique = HashSet::new();
        self.version == INDEX_VERSION
            && self
                .accounts
                .iter()
                .all(|id| is_sha256_id(id) && unique.insert(id.as_str()))
            && self.active.as_deref().is_none_or(|id| unique.contains(id))
    }
}
