use matrix_workspace_core::{
    AccountProfile, AuthenticatedAccount, DisplayNameEdit, LoadDisplayNameFuture,
    LoadProfilePictureFuture, LoadWorkspaceThumbnailFuture, ProfileError, ProfilePictureEdit,
    SaveDisplayNameFuture, SaveProfilePictureFuture, WorkspaceThumbnail,
};

use super::{MatrixAccountSession, active_client};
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

    fn load_profile_picture(&self, account: AuthenticatedAccount) -> LoadProfilePictureFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(ProfileError::AccountUnavailable)?;
            load_profile_picture(client).await
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
    }

    fn save_profile_picture(
        &self,
        account: AuthenticatedAccount,
        update: ProfilePictureEdit,
    ) -> SaveProfilePictureFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(ProfileError::AccountUnavailable)?;
            save_profile_picture(client, update).await
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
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

    fn cache_workspace_thumbnail(
        &self,
        account: AuthenticatedAccount,
        thumbnail: Option<WorkspaceThumbnail>,
    ) -> SaveProfilePictureFuture {
        let persistence = self.persistence.clone();
        let operation = async move {
            let persist = async {
                let Some(persistence) = persistence else {
                    return Ok(());
                };
                let record = persistence
                    .find(account_id(account.homeserver(), account.user_id()))
                    .await?
                    .ok_or(SessionPersistenceError::Unavailable)?;
                let bytes = thumbnail.map(|thumb| {
                    workspace_thumbnail_record::store(
                        thumb,
                        workspace_thumbnail_record::unix_seconds(),
                    )
                });
                persistence
                    .write_account_artifact(&record, AccountArtifact::WorkspaceThumbnail, bytes)
                    .await
            };
            persist.await.map_err(|_| ProfileError::RequestFailed)
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
    }
}
