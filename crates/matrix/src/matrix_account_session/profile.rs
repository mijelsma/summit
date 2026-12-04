use matrix_workspace_core::{
    AccountProfile, AuthenticatedAccount, DisplayNameEdit, LoadDisplayNameFuture,
    LoadWorkspaceThumbnailFuture, ProfileError, ProfilePictureEdit, ProfilePictureOperation,
    SaveDisplayNameFuture, SaveProfilePictureFuture, WorkspaceThumbnail, WorkspaceThumbnailWriter,
};

use super::{
    MatrixAccountSession, active_client, select_active_client,
    workspace_thumbnail::SavedWorkspaceThumbnail,
};
use crate::{
    account_artifact::AccountArtifact,
    account_profile::{
        load_display_name, load_profile_picture, save_display_name, save_profile_picture,
    },
    sdk_operation::run_sdk_operation,
    session_persistence_error::SessionPersistenceError,
    session_store_identity::account_id,
    workspace_thumbnail_record,
};

impl AccountProfile for MatrixAccountSession {
    fn load_display_name(&self, account: AuthenticatedAccount) -> LoadDisplayNameFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(ProfileError::AccountUnavailable)?;
            load_display_name(client).await
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
    }

    fn save_display_name(
        &self,
        account: AuthenticatedAccount,
        update: DisplayNameEdit,
    ) -> SaveDisplayNameFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(ProfileError::AccountUnavailable)?;
            save_display_name(client, update).await
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
    }

    fn load_profile_picture(&self, account: AuthenticatedAccount) -> ProfilePictureOperation {
        let (client, thumbnail) = self.picture_context(account);
        let thumbnail: Option<WorkspaceThumbnailWriter> = thumbnail.and_then(|cache| {
            let version = cache.refresh_version()?;
            Some(Box::new(move |thumbnail| {
                let cache = cache.clone();
                run_sdk_operation(
                    async move {
                        cache
                            .write(thumbnail, version)
                            .await
                            .map_err(|_| ProfileError::RequestFailed)
                    },
                    ProfileError::RequestFailed,
                )
            }) as WorkspaceThumbnailWriter)
        });
        let request = run_sdk_operation(
            async move {
                let client = client.ok_or(ProfileError::AccountUnavailable)?;
                load_profile_picture(client).await
            },
            ProfileError::RequestFailed,
        );
        ProfilePictureOperation { request, thumbnail }
    }

    fn save_profile_picture(
        &self,
        account: AuthenticatedAccount,
        update: ProfilePictureEdit,
        thumbnail: Option<WorkspaceThumbnail>,
    ) -> SaveProfilePictureFuture {
        let (client, cache) = self.picture_context(account);
        run_sdk_operation(
            async move {
                let client = client.ok_or(ProfileError::AccountUnavailable)?;
                let Some(cache) = cache else {
                    return save_profile_picture(client, update).await;
                };
                let (_edit, version) = cache.begin_edit().await;
                cache
                    .invalidate(version)
                    .await
                    .map_err(|_| ProfileError::CachedPictureUnavailable)?;
                save_profile_picture(client, update).await?;
                if let Some(thumbnail) = thumbnail {
                    // Invalidation already succeeded. Cache warming cannot
                    // turn a confirmed Matrix edit into a failed operation.
                    let _ = cache.write(Some(thumbnail), version).await;
                }
                Ok(())
            },
            ProfileError::RequestFailed,
        )
    }

    fn load_workspace_thumbnail(
        &self,
        account: AuthenticatedAccount,
    ) -> LoadWorkspaceThumbnailFuture {
        let persistence = self.persistence.clone();
        let operation = async move {
            let Some(persistence) = persistence else {
                return Ok(None);
            };
            let Some(record) = persistence
                .find(account_id(account.homeserver(), account.user_id()))
                .await?
            else {
                return Ok(None);
            };
            let bytes = persistence
                .read_account_artifact(record.store_id(), AccountArtifact::WorkspaceThumbnail)
                .await?;
            Ok(bytes.and_then(|bytes| {
                workspace_thumbnail_record::restore(
                    bytes,
                    workspace_thumbnail_record::unix_seconds(),
                )
            }))
        };
        let request = run_sdk_operation(operation, SessionPersistenceError::Unavailable);
        Box::pin(async move { request.await.ok().flatten() })
    }
}

impl MatrixAccountSession {
    fn picture_context(
        &self,
        account: AuthenticatedAccount,
    ) -> (Option<matrix_sdk::Client>, Option<SavedWorkspaceThumbnail>) {
        let Some((client, store_id)) =
            select_active_client(&self.authenticated_client, &account, |active| {
                (active.client().clone(), active.store_id.clone())
            })
        else {
            return (None, None);
        };
        let account_id = account_id(account.homeserver(), account.user_id());
        (Some(client), self.saved_thumbnail(account_id, store_id))
    }

    pub(super) fn saved_thumbnail(
        &self,
        account_id: String,
        store_id: String,
    ) -> Option<SavedWorkspaceThumbnail> {
        Some(
            self.thumbnail_edits
                .for_store(self.persistence.clone()?, account_id, store_id),
        )
    }
}
