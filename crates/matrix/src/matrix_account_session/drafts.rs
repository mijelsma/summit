use matrix_workspace_core::{
    AuthenticatedAccount, ConversationDraft, ConversationDraftStore, DraftStorageError,
    LoadDraftFuture, SaveDraftFuture,
};

use super::{MatrixAccountSession, PlatformSessionPersistence, active_client};
use crate::{
    draft_cipher::{open_draft, seal_draft},
    sdk_operation::run_sdk_operation,
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
    session_store_identity::account_id,
};

impl ConversationDraftStore for MatrixAccountSession {
    fn load_draft(&self, account: AuthenticatedAccount, room_id: String) -> LoadDraftFuture {
        let client = self.authenticated_client.clone();
        let persistence = self.persistence.clone();
        let operation = async move {
            if active_client(&client, &account).is_none() {
                return Err(DraftStorageError::Unavailable);
            }
            let persistence = persistence.ok_or(DraftStorageError::Unavailable)?;
            let record = draft_record(&persistence, &account).await?;
            let bytes = persistence
                .read_draft_bytes(record.store_id(), &room_id)
                .await?;
            bytes
                .map(|bytes| {
                    open_draft(
                        record.store_passphrase(),
                        record.store_id(),
                        &room_id,
                        &bytes,
                    )
                })
                .transpose()
        };
        run_sdk_operation(operation, DraftStorageError::Unavailable)
    }

    fn save_draft(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        draft: ConversationDraft,
    ) -> SaveDraftFuture {
        let persistence = self.persistence.clone();
        let operation = async move {
            let persistence = persistence.ok_or(DraftStorageError::Unavailable)?;
            // A queued write can belong to a saved account that is no longer
            // active. Its own persisted credentials determine the location and key.
            let record = draft_record(&persistence, &account).await?;
            let bytes = if draft.is_empty() {
                None
            } else {
                Some(seal_draft(
                    record.store_passphrase(),
                    record.store_id(),
                    &room_id,
                    &draft,
                )?)
            };
            persistence
                .write_draft_bytes(&record, &room_id, bytes)
                .await
        };
        run_sdk_operation(operation, DraftStorageError::Unavailable)
    }
}

async fn draft_record(
    persistence: &PlatformSessionPersistence,
    account: &AuthenticatedAccount,
) -> Result<SessionRecord, DraftStorageError> {
    persistence
        .find(account_id(account.homeserver(), account.user_id()))
        .await
        .map_err(|error| match error {
            SessionPersistenceError::Corrupt => DraftStorageError::Corrupt,
            SessionPersistenceError::Unavailable | SessionPersistenceError::StoreInUse => {
                DraftStorageError::Unavailable
            }
        })?
        .ok_or(DraftStorageError::Unavailable)
}
