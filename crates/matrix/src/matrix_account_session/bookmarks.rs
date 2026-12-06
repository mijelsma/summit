use matrix_sdk::ruma::EventId;
use matrix_workspace_core::{
    AuthenticatedAccount, BookmarkStorageError, BookmarkStorageFuture, ConversationBookmarkStore,
};

use super::{MatrixAccountSession, PlatformSessionPersistence, active_client};
use crate::{
    account_artifact::AccountArtifact, sdk_operation::run_sdk_operation,
    session_record::SessionRecord, session_store_identity::account_id,
};

impl ConversationBookmarkStore for MatrixAccountSession {
    fn load_bookmarks(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> BookmarkStorageFuture<Vec<String>> {
        let client = self.authenticated_client.clone();
        let persistence = self.persistence.clone();
        run_sdk_operation(
            async move {
                active_client(&client, &account).ok_or(BookmarkStorageError)?;
                let persistence = persistence.ok_or(BookmarkStorageError)?;
                let record = bookmark_record(&persistence, &account).await?;
                let entries = persistence
                    .read_bookmark_records(record.store_id(), &room_id)
                    .await
                    .map_err(|_| BookmarkStorageError)?;
                let mut bookmarks = Vec::new();
                for (name, bytes) in entries {
                    let id = String::from_utf8(bytes).map_err(|_| BookmarkStorageError)?;
                    let artifact = AccountArtifact::Bookmark {
                        room: &room_id,
                        event: &id,
                    };
                    if EventId::parse(&id).is_err() || artifact.file_name() != name {
                        return Err(BookmarkStorageError);
                    }
                    bookmarks.push(id);
                }
                bookmarks.sort_unstable();
                Ok(bookmarks)
            },
            BookmarkStorageError,
        )
    }

    fn set_bookmark(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        bookmarked: bool,
    ) -> BookmarkStorageFuture<()> {
        let client = self.authenticated_client.clone();
        let persistence = self.persistence.clone();
        run_sdk_operation(
            async move {
                EventId::parse(&event_id).map_err(|_| BookmarkStorageError)?;
                active_client(&client, &account).ok_or(BookmarkStorageError)?;
                let persistence = persistence.ok_or(BookmarkStorageError)?;
                let record = bookmark_record(&persistence, &account).await?;
                let artifact = AccountArtifact::Bookmark {
                    room: &room_id,
                    event: &event_id,
                };
                if event_id.len() > artifact.byte_limit() {
                    return Err(BookmarkStorageError);
                }
                persistence
                    .write_account_artifact(
                        &record,
                        artifact,
                        bookmarked.then(|| event_id.as_bytes().to_vec()),
                        || true,
                    )
                    .await
                    .map_err(|_| BookmarkStorageError)
            },
            BookmarkStorageError,
        )
    }
}

async fn bookmark_record(
    persistence: &PlatformSessionPersistence,
    account: &AuthenticatedAccount,
) -> Result<SessionRecord, BookmarkStorageError> {
    persistence
        .find(account_id(account.homeserver(), account.user_id()))
        .await
        .map_err(|_| BookmarkStorageError)?
        .ok_or(BookmarkStorageError)
}
