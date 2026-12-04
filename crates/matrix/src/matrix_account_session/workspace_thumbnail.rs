use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

use matrix_workspace_core::WorkspaceThumbnail;

use super::PlatformSessionPersistence;
use crate::{
    account_artifact::AccountArtifact, session_persistence_error::SessionPersistenceError,
    workspace_thumbnail_record,
};

#[derive(Default)]
pub(super) struct ThumbnailEdits(Mutex<HashMap<String, Weak<EditOrder>>>);

#[derive(Default)]
struct EditOrder {
    version: AtomicU64,
    edits: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub(super) struct SavedWorkspaceThumbnail {
    persistence: PlatformSessionPersistence,
    account_id: String,
    store_id: String,
    order: Arc<EditOrder>,
}

impl ThumbnailEdits {
    pub(super) fn for_store(
        &self,
        persistence: PlatformSessionPersistence,
        account_id: String,
        store_id: String,
    ) -> SavedWorkspaceThumbnail {
        // A refresh retains its order even if the same store is deactivated and reopened.
        let mut stores = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        stores.retain(|_, order| order.strong_count() > 0);
        let entry = stores.entry(store_id.clone()).or_default();
        let order = entry.upgrade().unwrap_or_else(|| {
            let order = Arc::new(EditOrder::default());
            *entry = Arc::downgrade(&order);
            order
        });
        SavedWorkspaceThumbnail {
            persistence,
            account_id,
            store_id,
            order,
        }
    }
}

impl SavedWorkspaceThumbnail {
    pub(super) fn refresh_version(&self) -> Option<u64> {
        let _edit = self.order.edits.try_lock().ok()?;
        Some(self.order.version.load(Ordering::Acquire))
    }

    pub(super) async fn begin_edit(&self) -> (tokio::sync::MutexGuard<'_, ()>, u64) {
        let guard = self.order.edits.lock().await;
        let version = self
            .order
            .version
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        (guard, version)
    }

    pub(super) async fn invalidate(&self, version: u64) -> Result<(), SessionPersistenceError> {
        let Err(remove_error) = self.write(None, version).await else {
            return Ok(());
        };
        // A read proving there is no restorable photo lets Matrix proceed
        // even if the cache cannot be changed.
        let stored = self
            .persistence
            .read_account_artifact(&self.store_id, AccountArtifact::WorkspaceThumbnail)
            .await;
        let usable = match stored {
            Ok(bytes) => bytes
                .and_then(|bytes| {
                    workspace_thumbnail_record::restore(
                        bytes,
                        workspace_thumbnail_record::unix_seconds(),
                    )
                })
                .is_some(),
            Err(SessionPersistenceError::Corrupt) => false,
            Err(_) => true,
        };
        if usable {
            return Err(remove_error);
        }
        Ok(())
    }

    pub(super) async fn write(
        &self,
        thumbnail: Option<WorkspaceThumbnail>,
        version: u64,
    ) -> Result<(), SessionPersistenceError> {
        let Some(record) = self
            .persistence
            .find(self.account_id.clone())
            .await?
            .filter(|record| record.store_id() == self.store_id)
        else {
            return Err(SessionPersistenceError::Unavailable);
        };
        let bytes = thumbnail.map(|thumb| {
            workspace_thumbnail_record::store(thumb, workspace_thumbnail_record::unix_seconds())
        });
        let order = self.order.clone();
        // Check under the native catalog lock so a cancelled async call cannot
        // outlive a newer edit and then commit an old refresh from its worker.
        self.persistence
            .write_account_artifact(
                &record,
                AccountArtifact::WorkspaceThumbnail,
                bytes,
                move || order.version.load(Ordering::Acquire) == version,
            )
            .await
    }
}
