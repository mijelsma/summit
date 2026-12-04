use std::collections::BTreeMap;

use matrix_workspace_core::{AuthenticatedAccount, RetainedMatrixAccount};
use serde::{Deserialize, Serialize};

use crate::{
    session_catalog::SessionCatalog,
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
    session_store_identity::{account_id, is_sha256_id, is_store_id},
};

#[derive(Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct RetainedStoreLocator {
    version: u8,
    account_id: String,
    store_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    identity: Option<RetainedIdentity>,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
struct RetainedIdentity {
    user_id: String,
    homeserver: String,
}

impl RetainedStoreLocator {
    pub(crate) fn from_record(record: &SessionRecord) -> Result<Self, SessionPersistenceError> {
        if !record.is_valid() {
            return Err(SessionPersistenceError::Corrupt);
        }
        Ok(Self {
            version: 2,
            account_id: record.account_id().into(),
            store_id: record.store_id().into(),
            identity: Some(RetainedIdentity {
                user_id: record.session().meta.user_id.to_string(),
                homeserver: record.homeserver().into(),
            }),
        })
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, SessionPersistenceError> {
        let locator: Self =
            serde_json::from_slice(bytes).map_err(|_| SessionPersistenceError::Corrupt)?;
        let valid_identity = match (locator.version, &locator.identity) {
            (1, None) => true,
            (2, Some(identity)) => {
                !identity.user_id.is_empty()
                    && !identity.homeserver.is_empty()
                    && account_id(&identity.homeserver, &identity.user_id) == locator.account_id
            }
            _ => false,
        };
        if !valid_identity
            || !is_sha256_id(&locator.account_id)
            || !is_store_id(&locator.store_id, &locator.account_id)
        {
            return Err(SessionPersistenceError::Corrupt);
        }
        Ok(locator)
    }

    pub(crate) fn store_id(&self) -> &str {
        &self.store_id
    }

    pub(crate) fn belongs_to(&self, account_key: &str) -> bool {
        self.account_id == account_key
    }

    pub(crate) fn store_is_saved(
        &self,
        catalog: &SessionCatalog<'_>,
    ) -> Result<bool, SessionPersistenceError> {
        // The catalog lookup also migrates a saved session from the old single-entry format.
        let record = match catalog.find(&self.account_id)? {
            Some(record) => Some(record),
            None => catalog.load_credentials(&self.account_id)?,
        };
        Ok(record.is_some_and(|record| record.store_id() == self.store_id))
    }
}

pub(crate) fn removable_locations<Location>(
    locations: Vec<(Location, RetainedStoreLocator)>,
    catalog: &SessionCatalog<'_>,
    account_key: &str,
) -> Result<Vec<(Location, RetainedStoreLocator)>, SessionPersistenceError> {
    let mut removable = Vec::new();
    let mut store_in_use = false;
    for (location, locator) in locations
        .into_iter()
        .filter(|(_, locator)| locator.belongs_to(account_key))
    {
        if locator.store_is_saved(catalog)? {
            store_in_use = true;
        } else {
            removable.push((location, locator));
        }
    }
    if store_in_use && removable.is_empty() {
        return Err(SessionPersistenceError::StoreInUse);
    }
    Ok(removable)
}

pub(crate) fn retained_accounts<'a>(
    locators: impl IntoIterator<Item = &'a RetainedStoreLocator>,
    catalog: &SessionCatalog<'_>,
) -> Result<Vec<RetainedMatrixAccount>, SessionPersistenceError> {
    let mut accounts = BTreeMap::<String, RetainedMatrixAccount>::new();
    for locator in locators {
        if locator.store_is_saved(catalog)? {
            continue;
        }
        let identity = locator.identity.as_ref().map(|identity| {
            AuthenticatedAccount::new(identity.user_id.clone(), identity.homeserver.clone())
        });
        if identity.is_some() || !accounts.contains_key(&locator.account_id) {
            let key = locator.account_id.clone();
            accounts.insert(key.clone(), RetainedMatrixAccount::new(key, identity));
        }
    }
    let mut accounts: Vec<_> = accounts.into_values().collect();
    accounts.sort_by(|left, right| {
        let left = left
            .identity()
            .map(|identity| (identity.user_id(), identity.homeserver()));
        let right = right
            .identity()
            .map(|identity| (identity.user_id(), identity.homeserver()));
        left.cmp(&right)
    });
    Ok(accounts)
}
