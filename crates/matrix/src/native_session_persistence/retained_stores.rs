use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use matrix_workspace_core::RetainedMatrixAccount;

use super::{NativeSessionPersistence, draft_directory, run_blocking, write_private_file};
use crate::{
    account_artifact::AccountArtifact,
    retained_store_locator::{RetainedStoreLocator, removable_locations, retained_accounts},
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
};

const LEGACY_LOCATOR_FILE: &str = "retained-matrix-store.json";
const LOCATOR_DIRECTORY: &str = "retained-matrix-stores";

impl NativeSessionPersistence {
    pub(crate) async fn retain_store(
        &self,
        record: &SessionRecord,
    ) -> Result<(), SessionPersistenceError> {
        let locator = RetainedStoreLocator::from_record(record)?;
        let persistence = self.clone();
        run_blocking(move || persistence.with_catalog(|_| persistence.write_locator(&locator)))
            .await
    }

    pub(super) fn write_retained_store(
        &self,
        record: &SessionRecord,
    ) -> Result<(), SessionPersistenceError> {
        self.write_locator(&RetainedStoreLocator::from_record(record)?)
    }

    fn write_locator(&self, locator: &RetainedStoreLocator) -> Result<(), SessionPersistenceError> {
        let directory = self.data_root.join(LOCATOR_DIRECTORY);
        fs::create_dir_all(&directory).map_err(|_| SessionPersistenceError::Unavailable)?;
        let bytes = serde_json::to_vec(locator).map_err(|_| SessionPersistenceError::Corrupt)?;
        write_private_file(&directory, &format!("{}.json", locator.store_id()), &bytes)
    }

    pub(crate) async fn retained_accounts(
        &self,
    ) -> Result<Vec<RetainedMatrixAccount>, SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || {
            persistence.with_catalog(|catalog| {
                let locations = retained_locations(&persistence.data_root)?;
                retained_accounts(locations.iter().map(|(_, locator)| locator), catalog)
            })
        })
        .await
    }

    pub(crate) async fn remove_local_store(
        &self,
        account_key: String,
    ) -> Result<(), SessionPersistenceError> {
        let persistence = self.clone();
        run_blocking(move || {
            persistence.with_catalog(|catalog| {
                let locations = removable_locations(
                    retained_locations(&persistence.data_root)?,
                    catalog,
                    &account_key,
                )?;
                for (file, locator) in locations {
                    remove_owned_directory(
                        &persistence
                            .data_root
                            .join("matrix-sdk")
                            .join(locator.store_id()),
                    )?;
                    remove_owned_directory(&draft_directory(
                        &persistence.data_root,
                        locator.store_id(),
                    ))?;
                    remove_owned_directory(
                        &persistence
                            .data_root
                            .join(AccountArtifact::THUMBNAIL_DIRECTORY)
                            .join(locator.store_id()),
                    )?;
                    if let Err(error) = fs::remove_file(file)
                        && error.kind() != ErrorKind::NotFound
                    {
                        return Err(SessionPersistenceError::Unavailable);
                    }
                }
                Ok(())
            })
        })
        .await
    }
}

fn retained_locations(
    root: &Path,
) -> Result<Vec<(PathBuf, RetainedStoreLocator)>, SessionPersistenceError> {
    let legacy = root.join(LEGACY_LOCATOR_FILE);
    let mut locators = Vec::new();
    match fs::read(&legacy) {
        Ok(bytes) => locators.push((legacy, RetainedStoreLocator::decode(&bytes)?)),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err(SessionPersistenceError::Unavailable),
    }
    let entries = match fs::read_dir(root.join(LOCATOR_DIRECTORY)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(locators),
        Err(_) => return Err(SessionPersistenceError::Unavailable),
    };
    for entry in entries {
        let entry = entry.map_err(|_| SessionPersistenceError::Unavailable)?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let kind = entry
            .file_type()
            .map_err(|_| SessionPersistenceError::Unavailable)?;
        if !kind.is_file() {
            return Err(SessionPersistenceError::Corrupt);
        }
        let bytes = fs::read(&path).map_err(|_| SessionPersistenceError::Unavailable)?;
        let locator = RetainedStoreLocator::decode(&bytes)?;
        if path.file_stem().and_then(|name| name.to_str()) != Some(locator.store_id()) {
            return Err(SessionPersistenceError::Corrupt);
        }
        locators.push((path, locator));
    }
    Ok(locators)
}

fn remove_owned_directory(path: &Path) -> Result<(), SessionPersistenceError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(SessionPersistenceError::Corrupt)
        }
        Ok(_) => fs::remove_dir_all(path).map_err(|_| SessionPersistenceError::Unavailable),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(SessionPersistenceError::Unavailable),
    }
}
