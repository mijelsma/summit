use matrix_workspace_core::RetainedMatrixAccount;

use super::{BrowserSessionPersistence, artifact_key, draft_prefix};
use crate::{
    account_artifact::AccountArtifact,
    retained_store_locator::{RetainedStoreLocator, removable_locations, retained_accounts},
    session_catalog::SessionCatalog,
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
};

const LEGACY_LOCATOR_KEY: &str = "matrix-workspace-client.retained-store.v1";
const LOCATOR_PREFIX: &str = "matrix-workspace-client.retained-store.v2.";

impl BrowserSessionPersistence {
    pub(crate) fn retain_store(
        &self,
        record: &SessionRecord,
    ) -> Result<(), SessionPersistenceError> {
        let locator = RetainedStoreLocator::from_record(record)?;
        let key = format!("{LOCATOR_PREFIX}{}", locator.store_id());
        let value =
            serde_json::to_string(&locator).map_err(|_| SessionPersistenceError::Corrupt)?;
        // Each store has its own entry so sign-outs of different accounts in separate
        // tabs cannot overwrite one another's retained store locators.
        self.storage.save(&key, &value)
    }

    pub(crate) fn retained_accounts(
        &self,
    ) -> Result<Vec<RetainedMatrixAccount>, SessionPersistenceError> {
        let locations = self.retained_locations()?;
        retained_accounts(
            locations.iter().map(|(_, locator)| locator),
            &SessionCatalog::new(self),
        )
    }

    pub(crate) async fn remove_local_store(
        &self,
        account_key: String,
    ) -> Result<(), SessionPersistenceError> {
        let locations = removable_locations(
            self.retained_locations()?,
            &SessionCatalog::new(self),
            &account_key,
        )?;
        for (key, locator) in locations {
            // After credentials are removed, a fresh sign-in gets a new store ID.
            // The async IndexedDB deletes therefore remain scoped even across tabs.
            for name in matrix_database_names(locator.store_id()) {
                self.database_deleter.delete(name).await?;
            }
            for key in self
                .storage
                .keys_with_prefix(&draft_prefix(locator.store_id()))?
            {
                self.storage.remove(&key)?;
            }
            self.storage.remove(&artifact_key(
                locator.store_id(),
                AccountArtifact::WorkspaceThumbnail,
            ))?;
            self.storage.remove(&key)?;
        }
        Ok(())
    }

    fn retained_locations(
        &self,
    ) -> Result<Vec<(String, RetainedStoreLocator)>, SessionPersistenceError> {
        let mut locations = Vec::new();
        if let Some(value) = self.storage.load(LEGACY_LOCATOR_KEY)? {
            locations.push((
                LEGACY_LOCATOR_KEY.into(),
                RetainedStoreLocator::decode(value.as_bytes())?,
            ));
        }
        for key in self.storage.keys_with_prefix(LOCATOR_PREFIX)? {
            if let Some(value) = self.storage.load(&key)? {
                let locator = RetainedStoreLocator::decode(value.as_bytes())?;
                if key.strip_prefix(LOCATOR_PREFIX) != Some(locator.store_id()) {
                    return Err(SessionPersistenceError::Corrupt);
                }
                locations.push((key, locator));
            }
        }
        Ok(locations)
    }
}

pub(super) fn matrix_database_names(store_id: &str) -> [String; 6] {
    // Matrix SDK 0.20 has no public production deletion API. Keep its exact
    // IndexedDB naming scheme centralized here and reverify it on SDK updates.
    [
        store_id.to_owned(),
        format!("{store_id}::matrix-sdk-state"),
        format!("{store_id}::matrix-sdk-crypto-meta"),
        format!("{store_id}::matrix-sdk-crypto"),
        format!("{store_id}::event_cache"),
        format!("{store_id}::media"),
    ]
}
