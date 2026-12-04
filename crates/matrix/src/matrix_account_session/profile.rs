use matrix_workspace_core::{
    AccountProfile, AuthenticatedAccount, DisplayNameEdit, LoadDisplayNameFuture,
    LoadProfilePictureFuture, LoadWorkspaceThumbnailFuture, ProfileError, ProfilePictureEdit,
    ProfilePictureOperation, SaveDisplayNameFuture, SaveProfilePictureFuture,
    WorkspaceThumbnailWriter,
};

use super::{MatrixAccountSession, active_client, select_active_client};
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

    fn load_profile_picture(
        &self,
        account: AuthenticatedAccount,
    ) -> ProfilePictureOperation<LoadProfilePictureFuture> {
        let (client, thumbnail) = self.picture_context(account);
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
    ) -> ProfilePictureOperation<SaveProfilePictureFuture> {
        let (client, thumbnail) = self.picture_context(account);
        let request = run_sdk_operation(
            async move {
                let client = client.ok_or(ProfileError::AccountUnavailable)?;
                save_profile_picture(client, update).await
            },
            ProfileError::RequestFailed,
        );
        ProfilePictureOperation { request, thumbnail }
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
    ) -> (Option<matrix_sdk::Client>, Option<WorkspaceThumbnailWriter>) {
        let Some((client, store_id)) =
            select_active_client(&self.authenticated_client, &account, |active| {
                (active.client().clone(), active.store_id.clone())
            })
        else {
            return (None, None);
        };
        let account_id = account_id(account.homeserver(), account.user_id());
        (Some(client), self.thumbnail_writer(account_id, store_id))
    }

    pub(super) fn thumbnail_writer(
        &self,
        account_id: String,
        store_id: String,
    ) -> Option<WorkspaceThumbnailWriter> {
        let persistence = self.persistence.clone()?;
        Some(Box::new(move |thumbnail| {
            let persistence = persistence.clone();
            let account_id = account_id.clone();
            let store_id = store_id.clone();
            let operation = async move {
                let persist = async {
                    let record = persistence
                        .find(account_id)
                        .await?
                        .filter(|record| record.store_id() == store_id)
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
        }))
    }
}
