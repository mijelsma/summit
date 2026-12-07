mod bookmarks;
#[cfg(target_family = "wasm")]
mod browser_sso;
mod drafts;
#[cfg(not(target_family = "wasm"))]
mod native_sso;
mod presence;
mod profile;
mod room_access;
mod room_notification_rules;
mod sso_callback;
mod workspace_thumbnail;

#[cfg(target_family = "wasm")]
use std::rc::Rc as Shared;
#[cfg(not(target_family = "wasm"))]
use std::sync::Arc as Shared;
use std::sync::Mutex;

use futures_util::StreamExt as _;
use matrix_sdk::{Client, ClientBuildError, Error, timeout::timeout};
#[cfg(target_family = "wasm")]
use matrix_workspace_core::SsoSignInError;
use matrix_workspace_core::{
    AccountActivationFuture, AccountDevices, AccountDirectory, AuthenticatedAccount,
    DeviceChangeFuture, DeviceListFuture, DeviceName, DeviceRequestError, DeviceRevocation,
    DeviceRevocationAuthorization, DeviceRevocationChallenge, DeviceRevocationError,
    DeviceRevocationFuture, DeviceVerificationAttempt, DeviceVerificationDecision,
    DeviceVerificationDecisionFuture, DeviceVerificationError, DeviceVerificationNoticeFuture,
    DeviceVerificationProgress, DeviceVerificationProgressFuture, DeviceVerifier,
    EncryptionRecovery, HistoryRecoveryError, HistoryRecoveryFuture, HistoryRecoveryRequest,
    LoadProfilePictureFuture, LocalMatrixData, LocalMatrixDataError, LocalMatrixDataFuture,
    MemberAvatar, MemberAvatars, PasswordAuthenticator, PasswordSignInError, PasswordSignInFuture,
    PasswordSignInRequest, ProfileError, RemoteSignOutStatus, RetainedMatrixAccount,
    RetainedMatrixAccountsFuture, SavedAccountsFuture, SessionRestoreError, SessionRestoreFuture,
    SessionRestorer, SessionSignOut, SignInAttempt, SignOutError, SignOutFuture, SignOutOutcome,
    StartDeviceVerificationFuture,
};

#[cfg(target_family = "wasm")]
use crate::BrowserSessionPersistence as PlatformSessionPersistence;
#[cfg(not(target_family = "wasm"))]
use crate::NativeSessionPersistence as PlatformSessionPersistence;
use crate::{
    PersistentClientError, PersistentMatrixClient,
    account_devices::{list_devices, rename_current_device, revoke_device},
    account_profile::download_profile_thumbnail,
    active_matrix_client::ActiveMatrixClient,
    device_verification::{
        accept_device_verification, decide_device_verification, device_verification_progress,
        start_device_verification,
    },
    homeserver_input::validate_homeserver_input,
    matrix_data_source::CACHE_FALLBACK_DEADLINE,
    open_persistent_client,
    recover_account_history::recover_account_history,
    room_directory::joined_room,
    sdk_operation::run_sdk_operation,
    session_persistence_error::SessionPersistenceError,
    session_record::SessionRecord,
    session_refresh::{SessionRefresh, session_was_rejected},
    session_store_identity::account_id,
};

/// Owns the active Matrix SDK client across authentication and restoration.
///
/// Authentication completes after the session is attached to its encrypted
/// SDK store and the platform credential store.
#[derive(Clone)]
pub struct MatrixAccountSession {
    authenticated_client: Shared<Mutex<Option<ActiveMatrixClient>>>,
    persistence: Option<PlatformSessionPersistence>,
    thumbnail_edits: Shared<workspace_thumbnail::ThumbnailEdits>,
    pin_writes: Shared<tokio::sync::Mutex<()>>,
}

const DEVICE_DISPLAY_NAME: &str = "Summit";

impl Default for MatrixAccountSession {
    fn default() -> Self {
        Self {
            authenticated_client: Shared::default(),
            thumbnail_edits: Shared::default(),
            pin_writes: Shared::default(),
            #[cfg(target_family = "wasm")]
            persistence: PlatformSessionPersistence::system().ok(),
            #[cfg(not(target_family = "wasm"))]
            persistence: PlatformSessionPersistence::system(),
        }
    }
}

impl PasswordAuthenticator for MatrixAccountSession {
    fn authenticate(&self, request: PasswordSignInRequest) -> PasswordSignInFuture {
        let account_session = self.clone();
        let operation = async move {
            let attempt = request.attempt().clone();
            let (homeserver, username, password) = request.into_parts();
            let transient_client = build_sign_in_client(&homeserver).await?;
            transient_client
                .matrix_auth()
                .login_username(username, &password)
                .initial_device_display_name(DEVICE_DISPLAY_NAME)
                .request_refresh_token()
                .send()
                .await
                .map_err(map_login_error)?;

            account_session
                .activate_session(transient_client, &attempt)
                .await
        };
        run_sdk_operation(operation, PasswordSignInError::Unexpected)
    }
}

async fn build_sign_in_client(homeserver: &str) -> Result<Client, PasswordSignInError> {
    let homeserver = validate_homeserver_input(homeserver)
        .map_err(|_| PasswordSignInError::UnsupportedServer)?;
    Client::builder()
        .server_name_or_homeserver_url(homeserver)
        .build()
        .await
        .map_err(map_build_error)
}

impl MatrixAccountSession {
    async fn activate_session(
        &self,
        transient_client: Client,
        attempt: &SignInAttempt,
    ) -> Result<AuthenticatedAccount, PasswordSignInError> {
        let session = transient_client
            .matrix_auth()
            .session()
            .ok_or(PasswordSignInError::Unexpected)?;
        let homeserver = transient_client.homeserver().to_string();

        let persistence = self
            .persistence
            .as_ref()
            .ok_or(PasswordSignInError::Unexpected)?;
        let existing = persistence
            .find(account_id(&homeserver, session.meta.user_id.as_str()))
            .await
            .map_err(map_persistence_sign_in_error)?;
        let mut record = SessionRecord::for_account(homeserver, session, existing)
            .map_err(|_| PasswordSignInError::Unexpected)?;
        let persistent = open_record(persistence, &record)
            .await
            .map_err(map_persistent_sign_in_error)?;
        persistent
            .restore_session(record.session().clone())
            .await
            .map_err(map_login_error)?;
        let client = persistent.client();
        let account = authenticated_account(client).ok_or(PasswordSignInError::Unexpected)?;
        record.replace_session(
            client
                .matrix_auth()
                .session()
                .ok_or(PasswordSignInError::Unexpected)?,
        );
        if !attempt.try_commit() {
            return Err(PasswordSignInError::Unexpected);
        }
        let record = persistence
            .save(record)
            .await
            .map_err(map_persistence_sign_in_error)?;
        SessionRefresh::install(client, persistence, &record)
            .map_err(|_| PasswordSignInError::Unexpected)?;

        self.set_active_client(persistent, &record);
        Ok(account)
    }

    fn set_active_client(&self, client: PersistentMatrixClient, record: &SessionRecord) {
        let active = ActiveMatrixClient::new(client, record.store_id().to_owned());
        *self.authenticated_client.lock().expect("active client") = Some(active);
    }
}

async fn open_record(
    _persistence: &PlatformSessionPersistence,
    record: &SessionRecord,
) -> Result<PersistentMatrixClient, PersistentClientError> {
    #[cfg(target_family = "wasm")]
    let store = record.store_id();

    #[cfg(not(target_family = "wasm"))]
    let store = _persistence
        .store_path(record)
        .map_err(|_| PersistentClientError::StoreUnavailable)?;

    open_persistent_client(record.homeserver(), store, Some(record.store_passphrase())).await
}

async fn restore_record(
    persistence: &PlatformSessionPersistence,
    record: &SessionRecord,
) -> Result<PersistentMatrixClient, SessionRestoreError> {
    let persistent_client = open_record(persistence, record)
        .await
        .map_err(|_| SessionRestoreError::MatrixStoreUnavailable)?;
    let refresh = SessionRefresh::install(persistent_client.client(), persistence, record)
        .map_err(|_| SessionRestoreError::RestoreFailed)?;
    persistent_client
        .restore_session(record.session().clone())
        .await
        .map_err(|_| SessionRestoreError::RestoreFailed)?;
    let client = persistent_client.client();
    validate_restored_account(client, record.session().meta.user_id.as_str()).await?;
    if !refresh.is_persisted(client) {
        return Err(SessionRestoreError::CredentialStoreUnavailable);
    }
    Ok(persistent_client)
}

impl SessionRestorer for MatrixAccountSession {
    fn restore(&self) -> SessionRestoreFuture {
        let session = self.clone();
        let operation = async move {
            #[cfg(target_family = "wasm")]
            let without_saved_session = match session.resume_browser_sso().await {
                Ok(Some(account)) => return Ok(Some(account)),
                Ok(None) => Ok(None),
                // A stale callback must not hide an already signed-in workspace.
                Err(error @ (SsoSignInError::InvalidCallback | SsoSignInError::TimedOut)) => {
                    Err(SessionRestoreError::BrowserSignInFailed(error))
                }
                Err(error) => return Err(SessionRestoreError::BrowserSignInFailed(error)),
            };
            #[cfg(not(target_family = "wasm"))]
            let without_saved_session = Ok(None);
            let persistence = session
                .persistence
                .as_ref()
                .ok_or(SessionRestoreError::CredentialStoreUnavailable)?;
            let Some(record) = persistence.load().await.map_err(map_restore_error)? else {
                return without_saved_session;
            };
            let client = restore_record(persistence, &record).await?;
            let account =
                authenticated_account(client.client()).ok_or(SessionRestoreError::RestoreFailed)?;
            session.set_active_client(client, &record);
            Ok(Some(account))
        };
        run_sdk_operation(operation, SessionRestoreError::RestoreFailed)
    }
}

impl AccountDirectory for MatrixAccountSession {
    fn saved_accounts(&self) -> SavedAccountsFuture {
        let persistence = self.persistence.clone();
        let operation = async move {
            persistence
                .ok_or(SessionRestoreError::CredentialStoreUnavailable)?
                .accounts()
                .await
                .map_err(map_restore_error)
        };
        run_sdk_operation(operation, SessionRestoreError::CredentialStoreUnavailable)
    }

    fn activate_account(&self, account: AuthenticatedAccount) -> AccountActivationFuture {
        let session = self.clone();
        let operation = async move {
            let persistence = session
                .persistence
                .as_ref()
                .ok_or(SessionRestoreError::CredentialStoreUnavailable)?;
            if active_client(&session.authenticated_client, &account).is_some() {
                return Ok(account);
            }
            let key = account_id(account.homeserver(), account.user_id());
            let record = persistence
                .find(key.clone())
                .await
                .map_err(map_restore_error)?
                .ok_or(SessionRestoreError::RestoreFailed)?;
            let client = restore_record(persistence, &record).await?;
            let account =
                authenticated_account(client.client()).ok_or(SessionRestoreError::RestoreFailed)?;
            persistence.select(key).await.map_err(map_restore_error)?;
            session.set_active_client(client, &record);
            Ok(account)
        };
        run_sdk_operation(operation, SessionRestoreError::RestoreFailed)
    }
}

impl AccountDevices for MatrixAccountSession {
    fn list_devices(&self, account: AuthenticatedAccount) -> DeviceListFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(DeviceRequestError::AccountUnavailable)?;
            list_devices(client).await
        };
        run_sdk_operation(operation, DeviceRequestError::RequestFailed)
    }

    fn rename_current_device(
        &self,
        account: AuthenticatedAccount,
        expected_device_id: String,
        name: DeviceName,
    ) -> DeviceChangeFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(DeviceRequestError::AccountUnavailable)?;
            rename_current_device(client, &expected_device_id, name).await
        };
        run_sdk_operation(operation, DeviceRequestError::RequestFailed)
    }

    fn begin_device_revocation(&self, request: DeviceRevocation) -> DeviceRevocationFuture {
        self.revoke_device(request, None)
    }

    fn continue_device_revocation(
        &self,
        challenge: &DeviceRevocationChallenge,
        authorization: DeviceRevocationAuthorization,
    ) -> DeviceRevocationFuture {
        self.revoke_device(
            challenge.revocation().clone(),
            Some((challenge.clone(), authorization)),
        )
    }
}

impl MatrixAccountSession {
    fn revoke_device(
        &self,
        request: DeviceRevocation,
        continuation: Option<(DeviceRevocationChallenge, DeviceRevocationAuthorization)>,
    ) -> DeviceRevocationFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, request.account()).ok_or(
                DeviceRevocationError::Request(DeviceRequestError::AccountUnavailable),
            )?;
            revoke_device(client, request, continuation).await
        };
        run_sdk_operation(
            operation,
            DeviceRevocationError::Request(DeviceRequestError::RequestFailed),
        )
    }
}

impl DeviceVerifier for MatrixAccountSession {
    fn wait_for_verification_notice(
        &self,
        account: AuthenticatedAccount,
    ) -> DeviceVerificationNoticeFuture {
        let inbox = select_active_client(&self.authenticated_client, &account, |active| {
            active.verification_inbox.notices()
        });
        let operation = async move {
            let inbox = inbox.ok_or(DeviceVerificationError::AccountUnavailable)?;
            inbox
                .lock()
                .await
                .next()
                .await
                .ok_or(DeviceVerificationError::AccountUnavailable)
        };
        run_sdk_operation(operation, DeviceVerificationError::VerificationUnavailable)
    }

    fn start_verification(
        &self,
        account: AuthenticatedAccount,
        device_id: String,
    ) -> StartDeviceVerificationFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(DeviceVerificationError::AccountUnavailable)?;
            start_device_verification(client, account, device_id).await
        };
        run_sdk_operation(operation, DeviceVerificationError::RequestFailed)
    }

    fn verification_progress(
        &self,
        attempt: DeviceVerificationAttempt,
        previous: Option<DeviceVerificationProgress>,
    ) -> DeviceVerificationProgressFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &attempt.account)
                .ok_or(DeviceVerificationError::AccountUnavailable)?;
            device_verification_progress(client, attempt, previous).await
        };
        run_sdk_operation(operation, DeviceVerificationError::RequestFailed)
    }

    fn accept_verification(
        &self,
        attempt: DeviceVerificationAttempt,
    ) -> StartDeviceVerificationFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &attempt.account)
                .ok_or(DeviceVerificationError::AccountUnavailable)?;
            accept_device_verification(client, attempt).await
        };
        run_sdk_operation(operation, DeviceVerificationError::RequestFailed)
    }

    fn decide_verification(
        &self,
        attempt: DeviceVerificationAttempt,
        decision: DeviceVerificationDecision,
    ) -> DeviceVerificationDecisionFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &attempt.account)
                .ok_or(DeviceVerificationError::AccountUnavailable)?;
            decide_device_verification(client, attempt, decision).await
        };
        run_sdk_operation(operation, DeviceVerificationError::RequestFailed)
    }
}

impl MemberAvatars for MatrixAccountSession {
    fn load_member_avatar(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        source: MemberAvatar,
    ) -> LoadProfilePictureFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = active_client(&authenticated_client, &account)
                .ok_or(ProfileError::AccountUnavailable)?;
            if joined_room(&client, &room_id).is_none() {
                return Err(ProfileError::PermissionDenied);
            }
            Ok(download_profile_thumbnail(&client, source.as_mxc().into()).await)
        };
        run_sdk_operation(operation, ProfileError::RequestFailed)
    }
}

impl EncryptionRecovery for MatrixAccountSession {
    fn recover_account_history(
        &self,
        account: AuthenticatedAccount,
        request: HistoryRecoveryRequest,
    ) -> HistoryRecoveryFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            let client = select_active_client(&authenticated_client, &account, |active| {
                active.persistent.clone()
            })
            .ok_or(HistoryRecoveryError::SessionChanged)?;
            recover_account_history(client, request).await
        };
        run_sdk_operation(operation, HistoryRecoveryError::RequestFailed)
    }
}

impl SessionSignOut for MatrixAccountSession {
    fn sign_out(&self) -> SignOutFuture {
        let authenticated_client = self.authenticated_client.clone();
        let client = self
            .authenticated_client
            .lock()
            .expect("active client")
            .as_ref()
            .map(|active| active.client().clone());
        let persistence = self.persistence.clone();
        let operation = async move {
            let client = client.ok_or(SignOutError::NoActiveSession)?;
            let account = authenticated_account(&client).ok_or(SignOutError::NoActiveSession)?;
            let key = account_id(account.homeserver(), account.user_id());
            let persistence = persistence.ok_or(SignOutError::LocalDataRetentionFailed)?;
            let record = persistence
                .find(key.clone())
                .await
                .map_err(|_| SignOutError::LocalDataRetentionFailed)?
                .ok_or(SignOutError::LocalDataRetentionFailed)?;
            if client.device_id() != Some(record.session().meta.device_id.as_ref()) {
                return Err(SignOutError::LocalDataRetentionFailed);
            }
            let retained = persistence.retain_store(&record);
            #[cfg(not(target_family = "wasm"))]
            let retained = retained.await;
            retained.map_err(|_| SignOutError::LocalDataRetentionFailed)?;

            let remote_status = if client.logout().await.is_ok() {
                RemoteSignOutStatus::Confirmed
            } else {
                RemoteSignOutStatus::NotConfirmed
            };
            persistence
                .remove_credentials(key)
                .await
                .map_err(|_| SignOutError::LocalCredentialRemovalFailed)?;

            let mut active = authenticated_client.lock().expect("active client");
            if active.as_ref().is_some_and(|active| {
                session_matches(active.client(), &account)
                    && active.client().device_id() == client.device_id()
            }) {
                *active = None;
            }
            Ok(SignOutOutcome::new(remote_status))
        };
        run_sdk_operation(operation, SignOutError::LocalCredentialRemovalFailed)
    }
}

impl LocalMatrixData for MatrixAccountSession {
    fn retained_accounts(&self) -> RetainedMatrixAccountsFuture {
        let persistence = self.persistence.clone();
        Box::pin(async move {
            let persistence = persistence.ok_or(LocalMatrixDataError::StorageUnavailable)?;
            let accounts = persistence.retained_accounts();
            #[cfg(not(target_family = "wasm"))]
            let accounts = accounts.await;
            accounts.map_err(map_local_data_error)
        })
    }

    fn remove(&self, account: RetainedMatrixAccount) -> LocalMatrixDataFuture {
        let persistence = self.persistence.clone();
        Box::pin(async move {
            persistence
                .ok_or(LocalMatrixDataError::StorageUnavailable)?
                .remove_local_store(account.key().to_owned())
                .await
                .map_err(map_local_data_error)
        })
    }

    fn clear_cached_messages(&self, account: AuthenticatedAccount) -> LocalMatrixDataFuture {
        let authenticated_client = self.authenticated_client.clone();
        let operation = async move {
            #[cfg(not(target_family = "wasm"))]
            let index = select_active_client(&authenticated_client, &account, |active| {
                active.history_index.clone()
            })
            .ok_or(LocalMatrixDataError::AccountUnavailable)?;
            #[cfg(not(target_family = "wasm"))]
            let mut index = index.lock().await;
            #[cfg(not(target_family = "wasm"))]
            index.stop().await;
            let client = active_client(&authenticated_client, &account)
                .ok_or(LocalMatrixDataError::AccountUnavailable)?;
            let cache = client
                .event_cache()
                .ok_or(LocalMatrixDataError::StorageUnavailable)?;
            cache
                .clear_all_rooms()
                .await
                .map_err(|_| LocalMatrixDataError::StorageUnavailable)?;
            #[cfg(not(target_family = "wasm"))]
            client
                .search_index()
                .clear()
                .await
                .map_err(|_| LocalMatrixDataError::StorageUnavailable)?;
            Ok(())
        };
        run_sdk_operation(operation, LocalMatrixDataError::StorageUnavailable)
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
impl MatrixAccountSession {
    pub(crate) fn with_native_persistence(persistence: PlatformSessionPersistence) -> Self {
        Self {
            authenticated_client: Shared::default(),
            persistence: Some(persistence),
            thumbnail_edits: Shared::default(),
            pin_writes: Shared::default(),
        }
    }
}

fn authenticated_account(client: &Client) -> Option<AuthenticatedAccount> {
    Some(AuthenticatedAccount::new(
        client.user_id()?.to_string(),
        client.homeserver().to_string(),
    ))
}

fn active_client(
    client: &Mutex<Option<ActiveMatrixClient>>,
    account: &AuthenticatedAccount,
) -> Option<Client> {
    select_active_client(client, account, |active| active.client().clone())
}

fn select_active_client<T>(
    client: &Mutex<Option<ActiveMatrixClient>>,
    account: &AuthenticatedAccount,
    select: impl FnOnce(&ActiveMatrixClient) -> T,
) -> Option<T> {
    client
        .lock()
        .expect("active client")
        .as_ref()
        .filter(|active| session_matches(active.client(), account))
        .map(select)
}

fn session_matches(client: &Client, account: &AuthenticatedAccount) -> bool {
    client
        .user_id()
        .is_some_and(|id| id.as_str() == account.user_id())
        && client.homeserver().as_str() == account.homeserver()
}

async fn validate_restored_account(
    client: &Client,
    expected_user_id: &str,
) -> Result<(), SessionRestoreError> {
    match timeout(client.whoami(), CACHE_FALLBACK_DEADLINE).await {
        Ok(Ok(response)) if response.user_id.as_str() == expected_user_id => Ok(()),
        Ok(Ok(_)) => Err(SessionRestoreError::RestoreFailed),
        Ok(Err(error)) if session_was_rejected(&error) => Err(SessionRestoreError::RestoreFailed),
        // A transport failure leaves the locally restored session intact. Sync
        // owns reconnecting and will later surface a rejected access token.
        Ok(Err(_)) | Err(_) => Ok(()),
    }
}

fn map_build_error(error: ClientBuildError) -> PasswordSignInError {
    match PersistentClientError::from(error) {
        PersistentClientError::ConnectionFailed => PasswordSignInError::ConnectionFailed,
        PersistentClientError::InvalidInput
        | PersistentClientError::DiscoveryFailed
        | PersistentClientError::UnsupportedConfiguration => PasswordSignInError::UnsupportedServer,
        PersistentClientError::StoreUnavailable => PasswordSignInError::Unexpected,
    }
}

fn map_login_error(error: Error) -> PasswordSignInError {
    if error
        .as_client_api_error()
        .is_some_and(|error| error.status_code.as_u16() == 403)
    {
        return PasswordSignInError::InvalidCredentials;
    }

    match error {
        Error::Http(_) | Error::Io(_) | Error::Timeout => PasswordSignInError::ConnectionFailed,
        _ => PasswordSignInError::Unexpected,
    }
}

fn map_persistent_sign_in_error(error: PersistentClientError) -> PasswordSignInError {
    match error {
        PersistentClientError::InvalidInput
        | PersistentClientError::DiscoveryFailed
        | PersistentClientError::UnsupportedConfiguration => PasswordSignInError::UnsupportedServer,
        PersistentClientError::ConnectionFailed => PasswordSignInError::ConnectionFailed,
        PersistentClientError::StoreUnavailable => PasswordSignInError::Unexpected,
    }
}

fn map_persistence_sign_in_error(_: SessionPersistenceError) -> PasswordSignInError {
    PasswordSignInError::Unexpected
}

fn map_restore_error(error: SessionPersistenceError) -> SessionRestoreError {
    match error {
        SessionPersistenceError::Unavailable | SessionPersistenceError::StoreInUse => {
            SessionRestoreError::CredentialStoreUnavailable
        }
        SessionPersistenceError::Corrupt => SessionRestoreError::CorruptSession,
    }
}

fn map_local_data_error(error: SessionPersistenceError) -> LocalMatrixDataError {
    match error {
        SessionPersistenceError::Unavailable => LocalMatrixDataError::StorageUnavailable,
        SessionPersistenceError::Corrupt => LocalMatrixDataError::CorruptRecord,
        SessionPersistenceError::StoreInUse => LocalMatrixDataError::ActiveSession,
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use matrix_workspace_core::{
        AccountProfile, ChannelCreationError, ChannelJoinError, ConversationDraft,
        ConversationDraftStore, DirectChatError, DisplayNameEdit, DraftStorageError,
        GroupCreationError, OutgoingText, ProfilePictureEdit, RoomAccess, RoomDirectoryError,
        RoomHistoryError, RoomHistoryRequest, RoomNotificationError,
        RoomNotificationMode as NotifyMode, RoomNotificationRules, WorkspaceThumbnail,
    };
    use std::{env, process::Command, sync::Arc};

    use tempfile::TempDir;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{bearer_token, body_partial_json, method, path},
    };

    use super::*;
    use crate::{
        NativeSessionPersistence,
        account_artifact::AccountArtifact,
        native_session_persistence::NativeSessionSecretStore,
        session_credential_storage::{LEGACY_SESSION_KEY, SESSION_INDEX_KEY},
        test_secret_store::MemorySecretStore,
    };

    #[tokio::test]
    async fn first_markdown_heading_survives_sending_editing_and_history() {
        use matrix_workspace_core::{ConversationTimeline, OutgoingMessageEdit};
        use serde_json::json;
        use std::sync::Mutex;
        use wiremock::{
            Request,
            matchers::{path_regex, query_param},
        };

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!heading:example.org";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"headings", "rooms":{"join":{(room_id):{}}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        session.load_room_directory(account.clone()).await.unwrap();
        Mock::given(method("GET"))
            .and(path_regex(
                r"/_matrix/client/v3/rooms/[^/]+/state/m\.room\.encryption/?$",
            ))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "errcode":"M_NOT_FOUND", "error":"Unencrypted synthetic room"
            })))
            .mount(&server)
            .await;

        let original =
            "# 01-02-2030\n\n## Weekly update\n### Previous week\n- First task\n  - Follow-up";
        let revised = original.replacen("# 01-02-2030", "#\u{00a0}08-02-2030", 1);
        let send = OutgoingText::new(room_id.into(), original.into()).unwrap();
        let edit =
            OutgoingMessageEdit::new(room_id.into(), "$weekly".into(), revised.clone()).unwrap();
        let stored_events = Arc::new(Mutex::new(Vec::new()));
        for (request, (id, ts)) in [
            (send.transaction_id(), ("$weekly", 1)),
            (edit.text().transaction_id(), ("$revised", 2)),
        ] {
            let put_events = stored_events.clone();
            Mock::given(method("PUT"))
                .and(path_regex(format!(
                    r"/_matrix/client/v3/rooms/[^/]+/send/m\.room\.message/{request}$"
                )))
                .respond_with(move |request: &Request| {
                    let content: serde_json::Value = request.body_json().unwrap();
                    put_events.lock().unwrap().push(json!({
                        "type":"m.room.message", "sender":"@alice:example.org", "room_id":room_id,
                        "event_id":id, "origin_server_ts":ts, "content":content
                    }));
                    ResponseTemplate::new(200).set_body_json(json!({"event_id":id}))
                })
                .expect(1)
                .mount(&server)
                .await;
            let get_events = stored_events.clone();
            Mock::given(method("GET"))
                .and(path_regex(format!(
                    r"/_matrix/client/v3/rooms/[^/]+/event/(%24|\$){}$",
                    &id[1..]
                )))
                .respond_with(move |_: &Request| {
                    let events = get_events.lock().unwrap();
                    ResponseTemplate::new(200)
                        .set_body_json(events.iter().find(|event| event["event_id"] == id).unwrap())
                })
                .mount(&server)
                .await;
        }
        let assert_outline = |html: &str, date: &str| {
            assert!(html.starts_with(&format!("<h1>{date}</h1>")), "{html}");
            assert!(html.contains("<h2>Weekly update</h2>"));
            assert!(html.contains("<h3>Previous week</h3>"));
            assert!(html.contains("<li>First task\n<ul>\n<li>Follow-up</li>"));
        };
        let sent = session.send_text(account.clone(), send).await.unwrap();
        assert_outline(sent.formatted_body().unwrap().html(), "01-02-2030");
        let edited = session.edit_message(account.clone(), edit).await.unwrap();
        assert_eq!(edited.body, revised);
        assert_outline(edited.formatted.unwrap().html(), "08-02-2030");

        let saved = stored_events.lock().unwrap().clone();
        assert_outline(
            saved[0]["content"]["formatted_body"].as_str().unwrap(),
            "01-02-2030",
        );
        assert_outline(
            saved[1]["content"]["m.new_content"]["formatted_body"]
                .as_str()
                .unwrap(),
            "08-02-2030",
        );
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(query_param("since", "headings"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"headings-edited",
                "rooms":{"join":{(room_id):{"timeline":{"events":[saved[1]],"limited":false}}}}
            })))
            .with_priority(1)
            .expect(1)
            .mount(&server)
            .await;
        let update = session.sync_room_updates(account.clone()).await.unwrap();
        let [timeline] = update.timelines.as_slice() else {
            panic!("expected the room update carrying the edit");
        };
        let [edit] = timeline.timeline.edits.as_slice() else {
            panic!("expected the replacement from sync");
        };
        assert_outline(edit.formatted.as_ref().unwrap().html(), "08-02-2030");

        Mock::given(method("GET"))
            .and(path_regex(r"/_matrix/client/v3/rooms/[^/]+/messages$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "start":"current", "chunk":[saved[1], saved[0]]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let history = session
            .load_room_history(account, room_id.into(), RoomHistoryRequest::Recent)
            .await
            .unwrap();
        let mut timeline = ConversationTimeline::default();
        timeline.append(history.timeline);
        let [message] = timeline.messages() else {
            panic!("expected one edited message")
        };
        assert_eq!(message.body(), revised);
        assert_outline(message.formatted_body().unwrap().html(), "08-02-2030");
    }

    #[tokio::test]
    async fn searches_room_scoped_server_pages_without_loading_timeline_history() {
        use serde_json::json;
        use wiremock::matchers::query_param;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let session = MatrixAccountSession::default();
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let room = "!search:example.org";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"search-sync", "rooms":{"join":{(room):{}}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!(
                "/_matrix/client/v3/rooms/{room}/state/m.room.encryption/"
            )))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "errcode":"M_NOT_FOUND", "error":"Unencrypted fixture"
            })))
            .mount(&server)
            .await;
        session.sync_room_updates(account.clone()).await.unwrap();
        let hit = |room_id, id, time| {
            json!({"rank":1.0, "result":{
                "room_id":room_id, "event_id":id, "sender":"@alice:example.org",
                "type":"m.room.message", "origin_server_ts":time,
                "content":{"msgtype":"m.text","body":"Synthetic lighthouse"}
            }})
        };
        for (cursor, next, results) in [
            (
                None,
                Some("older"),
                vec![
                    hit(room, "$recent", 2),
                    hit("!other:example.org", "$other", 3),
                ],
            ),
            (Some("older"), None, vec![hit(room, "$older", 1)]),
        ] {
            let mut request = Mock::given(method("POST"))
                .and(path("/_matrix/client/v3/search"))
                .and(bearer_token("synthetic-access-token"))
                .and(body_partial_json(
                    json!({"search_categories":{"room_events":{
                        "search_term":"lighthouse", "filter":{"rooms":[room],"limit":10},
                        "order_by":"recent"
                    }}}),
                ));
            if let Some(cursor) = cursor {
                request = request.and(query_param("next_batch", cursor));
            }
            request
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "search_categories":{"room_events":{"results":results,"next_batch":next}}
                })))
                .expect(1)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        let first = session
            .search_conversation(account.clone(), room.into(), "lighthouse".into(), None)
            .await
            .unwrap();
        assert_eq!(first.messages.len(), 1);
        assert_eq!(first.messages[0].id, "$recent");
        assert_eq!(first.next.as_deref(), Some("older"));
        let second = session
            .search_conversation(account, room.into(), "lighthouse".into(), first.next)
            .await
            .unwrap();
        assert_eq!(second.messages[0].id, "$older");
        assert_eq!(second.next, None);
        let requests = server.received_requests().await.unwrap();
        assert!(
            !requests
                .iter()
                .any(|request| request.url.path().ends_with("/messages"))
        );
    }

    #[tokio::test]
    async fn search_finds_older_megolm_history_and_clears_it() {
        use matrix_sdk::ruma::room_id;
        use matrix_sdk_crypto::{
            encrypt_room_key_export,
            olm::{InboundGroupSession, SenderData},
            types::EventEncryptionAlgorithm,
            vodozemac::{
                megolm::{GroupSession, SessionConfig},
                olm::Account,
            },
        };
        use serde_json::json;
        use std::time::Duration;
        use wiremock::matchers::query_param;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let room = room_id!("!search:example.org");
        let sender = Account::new();
        let mut group = GroupSession::new(SessionConfig::version_1());
        let inbound = InboundGroupSession::new(
            sender.curve25519_key(),
            sender.ed25519_key(),
            room,
            &group.session_key(),
            SenderData::unknown(),
            None,
            EventEncryptionAlgorithm::MegolmV1AesSha2,
            None,
            false,
        )
        .unwrap();
        let export = directory.path().join("synthetic-search-key.txt");
        std::fs::write(
            &export,
            encrypt_room_key_export(&[inbound.export().await], "fixture", 10).unwrap(),
        )
        .unwrap();
        let client = active_client(&session.authenticated_client, &account).unwrap();
        assert_eq!(
            client
                .encryption()
                .import_room_keys(export.clone(), "fixture")
                .await
                .unwrap()
                .imported_count,
            1
        );
        std::fs::remove_file(export).unwrap();
        drop(client);

        let encryption = json!({
            "type":"m.room.encryption", "state_key":"", "sender":"@alice:example.org",
            "event_id":"$encryption", "origin_server_ts":0,
            "content":{"algorithm":"m.megolm.v1.aes-sha2"}
        });
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"search-sync",
                "rooms":{"join":{(room.as_str()):{
                    "state":{"events":[encryption]},
                    "timeline":{"events":[{
                        "type":"m.room.message", "sender":"@alice:example.org", "event_id":"$recent",
                        "origin_server_ts":900, "content":{"msgtype":"m.text","body":"Synthetic recent message"}
                    }],"limited":true,"prev_batch":"before-index"}
                }}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        let ciphertext = group.encrypt(
            json!({
                "type":"m.room.message","room_id":room,
                "content":{"msgtype":"m.text","body":"Synthetic pinecone in encrypted history"}
            })
            .to_string(),
        );
        Mock::given(method("GET"))
            .and(path(format!("/_matrix/client/v3/rooms/{room}/messages")))
            .and(query_param("from", "before-index"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "start":"before-index","chunk":[{
                    "type":"m.room.encrypted", "sender":"@bob:example.org", "event_id":"$encrypted-hit",
                    "origin_server_ts":700, "room_id":room,
                    "content":{"algorithm":"m.megolm.v1.aes-sha2","session_id":inbound.session_id(),
                        "sender_key":sender.curve25519_key().to_base64(), "device_id":"FIXTURE",
                        "ciphertext":ciphertext.to_base64()}
                }]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/search"))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .mount(&server)
            .await;

        session.sync_room_updates(account.clone()).await.unwrap();
        let search = |session: &MatrixAccountSession| {
            session.search_conversation(account.clone(), room.to_string(), "pinecone".into(), None)
        };
        let results = tokio::time::timeout(Duration::from_secs(8), async {
            loop {
                let page = search(&session).await.unwrap();
                if !page.messages.is_empty() {
                    break page;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("background search index contains the older encrypted event");
        assert_eq!(results.messages[0].id, "$encrypted-hit");
        assert_eq!(
            results.messages[0].body(),
            "Synthetic pinecone in encrypted history"
        );

        drop(session);
        let restored = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(restored.restore().await.unwrap(), Some(account.clone()));
        assert_eq!(
            search(&restored).await.unwrap().messages[0].id,
            "$encrypted-hit"
        );
        restored
            .clear_cached_messages(account.clone())
            .await
            .unwrap();
        assert!(search(&restored).await.unwrap().messages.is_empty());
    }

    #[tokio::test]
    async fn formats_message_links_from_local_matrix_state() {
        use matrix_sdk::ruma::{EventId, MatrixToUri, RoomId, ServerName};
        use matrix_workspace_core::MessagePermalinkError;
        use serde_json::json;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!studio-hash";
        let event_id = "$hash/with+slash";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch": "permalink-state",
                "rooms": {"join": {(room_id): {"state": {"events": [
                    {"type":"m.room.member", "state_key":"@alice:example.org", "sender":"@alice:example.org", "origin_server_ts":0, "event_id":"$join", "content":{"membership":"join"}}
                ]}}}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        session.load_room_directory(account.clone()).await.unwrap();
        let requests_before = server.received_requests().await.unwrap().len();
        let link = session
            .message_permalink(account.clone(), room_id.into(), event_id.into())
            .await
            .unwrap();
        let link = MatrixToUri::parse(&link).unwrap();
        let room = RoomId::parse(room_id).unwrap();
        let event = EventId::parse(event_id).unwrap();
        let via = ServerName::parse("example.org").unwrap();
        assert_eq!(link, room.matrix_to_event_uri_via(event, vec![via]));
        assert_eq!(
            session
                .message_permalink(
                    account.clone(),
                    "!missing:example.org".into(),
                    event_id.into()
                )
                .await,
            Err(MessagePermalinkError::Unavailable)
        );
        let inactive = AuthenticatedAccount::new("@inactive:example.org".into(), server.uri());
        assert_eq!(
            session
                .message_permalink(inactive, room_id.into(), event_id.into())
                .await,
            Err(MessagePermalinkError::SessionChanged)
        );
        assert_eq!(
            server.received_requests().await.unwrap().len(),
            requests_before
        );
    }

    #[tokio::test]
    async fn favorites_project_cached_tags_and_write_only_the_favorite_tag() {
        use matrix_workspace_core::RoomFavorite;
        use serde_json::json;
        use wiremock::matchers::path_regex;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!favorite-room:example.org";
        let sync = |batch: &str, tags: serde_json::Value| {
            json!({
                "next_batch": batch,
                "rooms": {"join": {(room_id): {
                    "state": {"events": [
                        {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$favorite-name","content":{"name":"Favorite room"}}
                    ]},
                    "account_data": {"events": [{"type":"m.tag","content":{"tags":tags}}]}
                }}}
            })
        };
        for (batch, tags) in [
            (
                "favorite-initial",
                json!({"m.favourite":{"order":0.4},"m.lowpriority":{},"u.work":{}}),
            ),
            ("favorite-removed", json!({"m.lowpriority":{},"u.work":{}})),
            (
                "favorite-added",
                json!({"m.favourite":{},"m.lowpriority":{},"u.work":{}}),
            ),
        ] {
            Mock::given(method("GET"))
                .and(path("/_matrix/client/v3/sync"))
                .respond_with(ResponseTemplate::new(200).set_body_json(sync(batch, tags)))
                .up_to_n_times(1)
                .expect(1)
                .mount(&server)
                .await;
        }
        let directory = session.load_room_directory(account.clone()).await.unwrap();
        assert_eq!(
            directory.joined[0].favorite,
            Some(RoomFavorite::new(Some(0.4)))
        );
        session
            .set_room_favorite(account.clone(), room_id.into(), true)
            .await
            .unwrap();
        let tag_path = r"/_matrix/client/v3/user/[^/]+/rooms/[^/]+/tags/m\.favourite$";
        Mock::given(method("DELETE"))
            .and(path_regex(tag_path))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path_regex(tag_path))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
            .expect(1)
            .mount(&server)
            .await;
        session
            .set_room_favorite(account.clone(), room_id.into(), false)
            .await
            .unwrap();
        let removed = session.sync_room_updates(account.clone()).await.unwrap();
        assert_eq!(removed.favorite_updates.get(room_id), Some(&None));
        session
            .set_room_favorite(account.clone(), room_id.into(), true)
            .await
            .unwrap();
        let added = session.sync_room_updates(account).await.unwrap();
        assert_eq!(
            added.favorite_updates.get(room_id),
            Some(&Some(RoomFavorite::default()))
        );
        let requests = server.received_requests().await.unwrap();
        let tag_requests: Vec<_> = requests
            .iter()
            .filter(|request| request.url.path().contains("/tags/"))
            .collect();
        assert_eq!(tag_requests.len(), 2);
        assert!(
            tag_requests
                .iter()
                .all(|request| request.url.path().ends_with("/m.favourite"))
        );
    }

    #[tokio::test]
    async fn changes_pins_using_fresh_room_state_and_respects_power_levels() {
        use matrix_workspace_core::PinChangeError;
        use serde_json::json;
        use wiremock::matchers::{body_json, path_regex};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!managed:example.org";
        let state = |kind, id, content| {
            json!({
                "type": kind, "state_key": "", "event_id": id,
                "sender": "@alice:example.org", "origin_server_ts": 1, "content": content,
            })
        };
        let powers = |id, level| {
            state(
                "m.room.power_levels",
                id,
                json!({
                    "users": {"@alice:example.org": level}, "events": {"m.room.pinned_events": 50}
                }),
            )
        };
        for (next_batch, events) in [
            (
                "pins-can-edit",
                vec![
                    state(
                        "m.room.create",
                        "$created",
                        json!({"creator":"@alice:example.org", "room_version":"11"}),
                    ),
                    state(
                        "m.room.pinned_events",
                        "$pins-stale",
                        json!({"pinned":["$cached-only"]}),
                    ),
                    powers("$admin", 50),
                ],
            ),
            ("pins-cannot-edit", vec![powers("$member", 0)]),
        ] {
            Mock::given(method("GET"))
                .and(path("/_matrix/client/v3/sync"))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "next_batch": next_batch, "rooms":{"join":{(room_id):{"state":{"events":events}}}}
                })))
                .expect(1).up_to_n_times(1).mount(&server).await;
        }
        let directory = session.load_room_directory(account.clone()).await.unwrap();
        assert!(directory.joined[0].can_manage_pins());
        assert_eq!(directory.joined[0].pinned_event_ids(), ["$cached-only"]);

        let pin_path = r"/_matrix/client/v3/rooms/[^/]+/state/m\.room\.pinned_events/?$";
        for current in [
            vec!["$first", "$fresh"],
            vec!["$first", "$fresh", "$chosen"],
            vec!["$first", "$fresh", "$chosen", "$later"],
            vec!["$first", "$fresh", "$later"],
        ] {
            Mock::given(method("GET"))
                .and(path_regex(pin_path))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({"pinned":current})))
                .expect(1)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        for (updated, response) in [
            (
                vec!["$first", "$fresh", "$chosen"],
                ResponseTemplate::new(200).set_body_json(json!({"event_id":"$pinned"})),
            ),
            (
                vec!["$first", "$fresh", "$later"],
                ResponseTemplate::new(200).set_body_json(json!({"event_id":"$unpinned"})),
            ),
            (
                vec!["$first", "$fresh", "$later", "$denied"],
                ResponseTemplate::new(403)
                    .set_body_json(json!({"errcode":"M_FORBIDDEN", "error":"synthetic denial"})),
            ),
        ] {
            Mock::given(method("PUT"))
                .and(path_regex(pin_path))
                .and(body_json(json!({"pinned":updated})))
                .respond_with(response)
                .expect(1)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        for pinned in [true, true, false] {
            session
                .set_message_pinned(account.clone(), room_id.into(), "$chosen".into(), pinned)
                .await
                .unwrap();
        }
        assert_eq!(
            session
                .set_message_pinned(account.clone(), room_id.into(), "$denied".into(), true)
                .await,
            Err(PinChangeError::PermissionDenied)
        );
        let updates = session.sync_room_updates(account.clone()).await.unwrap();
        assert!(!updates.directory.unwrap().joined[0].can_manage_pins());
        assert_eq!(
            session
                .set_message_pinned(account, room_id.into(), "$chosen".into(), true)
                .await,
            Err(PinChangeError::PermissionDenied)
        );
        let writes = server
            .received_requests()
            .await
            .unwrap()
            .into_iter()
            .filter(|request| {
                request.method.as_str() == "PUT"
                    && request.url.path().contains("m.room.pinned_events")
            })
            .count();
        assert_eq!(writes, 3);
    }

    #[tokio::test]
    async fn message_thread_pages_only_direct_relations_and_keeps_fallback_out_of_the_body() {
        use serde_json::json;
        use wiremock::matchers::{path_regex, query_param};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!threads:example.org";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"start", "rooms":{"join":{(room_id):{"state":{"events":[{
                    "type":"m.room.name", "state_key":"", "event_id":"$name",
                    "origin_server_ts":0, "sender":"@alice:example.org", "content":{"name":"Threads"}
                }]}}}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        session.load_room_directory(account.clone()).await.unwrap();
        let event = |id, timestamp, content| {
            json!({
                "type":"m.room.message", "sender":"@alice:example.org", "origin_server_ts":timestamp,
                "event_id":id, "room_id":room_id, "content":content
            })
        };
        let reply = |id, timestamp, root, target, fallback| {
            event(
                id,
                timestamp,
                json!({
                    "msgtype":"m.text", "body":"> <@alice:example.org> Quoted text\n\nSynthetic reply",
                    "m.relates_to":{"rel_type":"m.thread","event_id":root,
                        "m.in_reply_to":{"event_id":target},"is_falling_back":fallback}
                }),
            )
        };
        Mock::given(method("GET"))
            .and(path_regex(
                r"/_matrix/client/v3/rooms/[^/]+/event/(%24|\$)root$",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(event(
                "$root",
                0,
                json!({"msgtype":"m.text","body":"Synthetic root"}),
            )))
            .expect(1)
            .mount(&server)
            .await;
        let relations = r"/_matrix/client/v1/rooms/[^/]+/relations/(%24|\$)root/m\.thread$";
        Mock::given(method("GET"))
            .and(path_regex(relations))
            .and(query_param("from", "older"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "chunk":[reply("$old", 1, "$root", "$root", true)]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(relations))
            .and(query_param("limit", "30"))
            .and(|request: &wiremock::Request| {
                !request.url.query_pairs().any(|(name, _)| name == "from")
            })
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "chunk":[reply("$third", 3, "$root", "$second", false),
                         reply("$malformed", 3, "$unrelated", "$second", true),
                         reply("$second", 2, "$root", "$old", true)],
                "next_batch":"older"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let page = session
            .load_message_thread(account.clone(), room_id.into(), "$root".into(), None)
            .await
            .unwrap();
        assert_eq!(page.root.unwrap().unwrap().body(), "Synthetic root");
        assert_eq!(
            page.replies
                .iter()
                .map(|message| message.id.as_str())
                .collect::<Vec<_>>(),
            ["$second", "$third"]
        );
        assert_eq!(page.replies[0].body(), "Synthetic reply");
        assert_eq!(page.replies[0].reply_to(), None);
        assert_eq!(page.replies[1].reply_to(), Some("$second"));
        let older = session
            .load_message_thread(account, room_id.into(), "$root".into(), page.older)
            .await
            .unwrap();
        assert!(older.root.is_none());
        assert_eq!(older.replies[0].id, "$old");
        assert!(older.older.is_none());
    }

    #[tokio::test]
    async fn pinned_messages_project_room_state_and_fetch_only_current_pins() {
        use matrix_workspace_core::{MessageReferenceError, MessageReferenceSource};
        use serde_json::json;
        use wiremock::matchers::path_regex;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!pins:example.org";
        let pin_state = |event_id, pinned| {
            json!({
                "type":"m.room.pinned_events", "state_key":"", "sender":"@alice:example.org",
                "origin_server_ts":0, "event_id":event_id, "content":{"pinned":pinned}
            })
        };
        let sync = |batch, state| {
            json!({
                "next_batch":batch, "rooms":{"join":{(room_id):{"state":{"events":state}}}}
            })
        };
        for (batch, state) in [
            (
                "pins-start",
                vec![
                    json!({"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$pins-name","content":{"name":"Pins"}}),
                    pin_state("$pins-first", vec!["$older", "$forbidden", "$deleted"]),
                ],
            ),
            (
                "pins-updated",
                vec![pin_state("$pins-second", vec!["$forbidden"])],
            ),
        ] {
            Mock::given(method("GET"))
                .and(path("/_matrix/client/v3/sync"))
                .respond_with(ResponseTemplate::new(200).set_body_json(sync(batch, state)))
                .up_to_n_times(1)
                .expect(1)
                .mount(&server)
                .await;
        }
        let directory = session.load_room_directory(account.clone()).await.unwrap();
        assert_eq!(
            directory.joined[0].pinned_event_ids(),
            ["$older", "$forbidden", "$deleted"]
        );
        let event_json = |id, content: serde_json::Value| {
            json!({
                "type":"m.room.message", "sender":"@alice:example.org", "origin_server_ts":0,
                "event_id":id, "room_id":room_id, "content":content,
            })
        };
        let mut removed = event_json("$deleted", json!({}));
        removed["unsigned"]["redacted_because"] = json!({
            "type":"m.room.redaction", "event_id":"$remove", "sender":"@alice:example.org",
            "origin_server_ts":1, "room_id":room_id, "redacts":"$deleted", "content":{}
        });
        for (id, response) in [
            (
                "older",
                ResponseTemplate::new(200).set_body_json(event_json(
                    "$older",
                    json!({"msgtype":"m.text","body":"Older synthetic pin"}),
                )),
            ),
            ("deleted", ResponseTemplate::new(200).set_body_json(removed)),
            (
                "forbidden",
                ResponseTemplate::new(403)
                    .set_body_json(json!({"errcode":"M_FORBIDDEN","error":"redacted test error"})),
            ),
        ] {
            Mock::given(method("GET"))
                .and(path_regex(format!(
                    r"/_matrix/client/v3/rooms/[^/]+/event/(%24|\$){id}$"
                )))
                .respond_with(response)
                .expect(1)
                .mount(&server)
                .await;
        }
        let pins = session
            .load_message_references(
                account.clone(),
                room_id.into(),
                ["$older", "$forbidden", "$deleted", "$not-pinned"]
                    .map(str::to_owned)
                    .into(),
                MessageReferenceSource::Pins,
            )
            .await
            .unwrap();
        assert_eq!(
            pins["$older"].as_ref().unwrap().body(),
            "Older synthetic pin"
        );
        assert_eq!(pins["$forbidden"], Err(MessageReferenceError::Unavailable));
        assert_eq!(pins["$deleted"], Err(MessageReferenceError::Deleted));
        assert_eq!(pins["$not-pinned"], Err(MessageReferenceError::Unavailable));
        let sync = session.sync_room_updates(account.clone()).await.unwrap();
        assert_eq!(sync.pin_updates[room_id], ["$forbidden"]);
        let now_unpinned = session
            .load_message_references(
                account,
                room_id.into(),
                vec!["$older".into()],
                MessageReferenceSource::Pins,
            )
            .await
            .unwrap();
        assert_eq!(
            now_unpinned["$older"],
            Err(MessageReferenceError::Unavailable)
        );
        let requests = server.received_requests().await.unwrap();
        assert_eq!(
            requests
                .iter()
                .filter(|request| request.url.path().contains("/event/"))
                .count(),
            3
        );
    }

    #[tokio::test]
    async fn loads_message_context_in_conversation_order() {
        use matrix_workspace_core::MessageReferenceError;
        use serde_json::json;
        use wiremock::matchers::{path_regex, query_param};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let local = TempDir::new().unwrap();
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            local.path().into(),
            Arc::new(MemorySecretStore::default()),
        ));
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!context:example.org";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "next_batch":"context-start", "rooms":{"join":{(room_id):{}}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        session.load_room_directory(account.clone()).await.unwrap();

        let message = |id, time, body| {
            json!({
                "type":"m.room.message", "sender":"@alice:example.org", "origin_server_ts":time,
                "event_id":id, "room_id":room_id, "content":{"msgtype":"m.text","body":body}
            })
        };
        let mut edit = message("$edit", 6, "* Updated target");
        edit["content"]["m.new_content"] = json!({"msgtype":"m.text","body":"Updated target"});
        edit["content"]["m.relates_to"] = json!({"rel_type":"m.replace","event_id":"$target"});
        Mock::given(method("GET"))
            .and(path_regex(
                r"/_matrix/client/v3/rooms/[^/]+/context/(%24|\$)target$",
            ))
            .and(query_param("limit", "20"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "event": message("$target", 3, "Original target"),
                "events_before": [message("$two", 2, "Two"), message("$one", 1, "One")],
                "events_after": [message("$four", 4, "Four"), message("$five", 5, "Five"), edit],
                "state": [],
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path_regex(
                r"/_matrix/client/v3/rooms/[^/]+/context/(%24|\$)unavailable$",
            ))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "errcode": "M_NOT_FOUND", "error": "Synthetic absent event"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let context = session
            .load_message_context(account.clone(), room_id.into(), "$target".into())
            .await
            .unwrap();
        assert_eq!(
            context
                .messages
                .iter()
                .map(|message| message.body())
                .collect::<Vec<_>>(),
            ["One", "Two", "Updated target", "Four", "Five"]
        );
        assert!(!context.missing_keys);
        assert!(matches!(
            session
                .load_message_context(account, room_id.into(), "$unavailable".into())
                .await,
            Err(MessageReferenceError::Unavailable)
        ));
    }

    #[tokio::test]
    async fn updates_room_notification_rules_without_losing_a_previous_write_before_sync() {
        use wiremock::matchers::{path_regex, query_param};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let account = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room_id = "!notification-room:example.org";
        let rules = |actions: serde_json::Value| {
            let user = matrix_sdk::ruma::UserId::parse(account.user_id()).unwrap();
            let mut global =
                serde_json::to_value(matrix_sdk::ruma::push::Ruleset::server_default(&user))
                    .unwrap();
            global["room"] = serde_json::json!([{"rule_id":room_id,"default":false,"enabled":true,"actions":actions}]);
            serde_json::json!({"type":"m.push_rules","content":{"global":global}})
        };
        Mock::given(method("GET")).and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "next_batch":"notification-initial",
                "account_data":{"events":[rules(serde_json::json!(["notify"]))]},
                "rooms":{"join":{(room_id):{"state":{"events":[
                    {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$notification-name","content":{"name":"Notifications"}}
                ]}}}}
            })))
            .up_to_n_times(1).expect(1).mount(&server).await;
        session.load_room_directory(account.clone()).await.unwrap();
        let other = AuthenticatedAccount::new("@other:example.org".into(), server.uri());
        assert_eq!(
            session.room_notification_mode(other, room_id.into()).await,
            Err(RoomNotificationError::SessionChanged)
        );
        assert_eq!(
            session
                .room_notification_mode(account.clone(), "!missing:example.org".into())
                .await,
            Err(RoomNotificationError::ConversationUnavailable)
        );
        assert_eq!(
            session
                .room_notification_mode(account.clone(), room_id.into())
                .await,
            Ok(NotifyMode::AllMessages)
        );

        let room_rule = r"/_matrix/client/v3/pushrules/global/room/.*notification-room.*/?$";
        let mute_rule = r"/_matrix/client/v3/pushrules/global/override/.*notification-room.*/?$";
        for (verb, pattern, body) in [
            ("PUT", room_rule, Some(serde_json::json!({"actions":[]}))),
            (
                "PUT",
                mute_rule,
                Some(
                    serde_json::json!({"actions":[],"conditions":[{"kind":"event_match","key":"room_id","pattern":room_id}]}),
                ),
            ),
            ("DELETE", room_rule, None),
            (
                "PUT",
                room_rule,
                Some(serde_json::json!({"actions":["notify"]})),
            ),
            ("DELETE", mute_rule, None),
        ] {
            let mut request = Mock::given(method(verb))
                .and(path_regex(pattern))
                .and(bearer_token("synthetic-access-token"));
            if let Some(body) = body {
                request = request.and(body_partial_json(body));
            }
            request
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
                .expect(1)
                .up_to_n_times(1)
                .mount(&server)
                .await;
        }
        for mode in [
            NotifyMode::MentionsOnly,
            NotifyMode::Mute,
            NotifyMode::AllMessages,
        ] {
            assert_eq!(
                session
                    .set_room_notification_mode(account.clone(), room_id.into(), mode)
                    .await,
                Ok(mode)
            );
            assert_eq!(
                session
                    .room_notification_mode(account.clone(), room_id.into())
                    .await,
                Ok(mode)
            );
        }
        Mock::given(method("GET")).and(path("/_matrix/client/v3/sync"))
            .and(query_param("since", "notification-initial"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "next_batch":"notification-external", "account_data":{"events":[rules(serde_json::json!([]))]}
            }))).expect(1).mount(&server).await;
        assert!(
            session
                .sync_room_updates(account.clone())
                .await
                .unwrap()
                .notification_rules_changed
        );
        assert_eq!(
            session
                .room_notification_mode(account.clone(), room_id.into())
                .await,
            Ok(NotifyMode::MentionsOnly)
        );
        drop(session);
        mock_whoami(&server, 200, successful_whoami()).await;
        let restored = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(restored.restore().await.unwrap(), Some(account.clone()));
        assert_eq!(
            restored
                .room_notification_mode(account, room_id.into())
                .await,
            Ok(NotifyMode::MentionsOnly)
        );
    }

    #[tokio::test]
    async fn cancelled_sign_in_cannot_save_or_activate_an_account() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        assert!(request.attempt().try_cancel());

        assert!(session.authenticate(request).await.is_err());
        assert!(session.saved_accounts().await.unwrap().is_empty());
        assert!(session.authenticated_client.lock().unwrap().is_none());
        let restarted = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(restarted.restore().await.unwrap(), None);
    }

    #[tokio::test]
    async fn authenticates_persists_and_restores_the_same_sdk_store() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let first = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");

        let account = first
            .authenticate(request)
            .await
            .expect("mock login should persist");
        assert_eq!(account.user_id(), "@alice:example.org");
        assert!(
            first
                .authenticated_client
                .lock()
                .expect("active client")
                .is_some()
        );
        drop(first);

        let restored = MatrixAccountSession::with_native_persistence(persistence)
            .restore()
            .await
            .expect("saved session should restore")
            .expect("saved session should exist");
        assert_eq!(restored.user_id(), "@alice:example.org");
        assert!(!secrets.is_empty());
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[tokio::test]
    async fn switches_and_restores_the_selected_account_across_homeservers() {
        let alpha = matrix_homeserver().await;
        let beta = matrix_homeserver().await;
        for server in [&alpha, &beta] {
            mock_login(server, 200, successful_login()).await;
            mock_whoami(server, 200, successful_whoami()).await;
        }
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let mut accounts = Vec::new();
        for server in [&alpha, &beta] {
            let request = PasswordSignInRequest::new(
                server.uri(),
                "alice".into(),
                "synthetic-password".into(),
            )
            .expect("test request should be complete");
            accounts.push(
                session
                    .authenticate(request)
                    .await
                    .expect("sign in to each server"),
            );
        }
        let [first, second] = accounts.as_slice() else {
            panic!("two isolated accounts were signed in");
        };
        assert_eq!(first.user_id(), second.user_id());
        assert_ne!(first.homeserver(), second.homeserver());
        assert_eq!(session.saved_accounts().await.unwrap(), accounts);
        let room = "!same:example.org";
        let first_draft = ConversationDraft::new(
            "Synthetic first account draft".into(),
            Some("$parent".into()),
        );
        let second_draft = ConversationDraft::new("Synthetic second account draft".into(), None);
        session
            .save_draft(first.clone(), room.into(), first_draft.clone())
            .await
            .unwrap();
        session
            .save_draft(second.clone(), room.into(), second_draft.clone())
            .await
            .unwrap();
        assert_eq!(
            session.load_draft(first.clone(), room.into()).await,
            Err(DraftStorageError::Unavailable)
        );
        assert_eq!(
            session
                .load_draft(second.clone(), room.into())
                .await
                .unwrap(),
            Some(second_draft.clone())
        );
        assert_eq!(
            session.load_room_directory(first.clone()).await,
            Err(RoomDirectoryError::SessionChanged)
        );

        let previous_directory_request = session.load_room_directory(second.clone());
        assert_eq!(
            session.activate_account(first.clone()).await.unwrap(),
            *first
        );
        assert_eq!(
            previous_directory_request.await,
            Err(RoomDirectoryError::SessionChanged)
        );
        drop(session);

        let reopened = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(reopened.restore().await.unwrap().as_ref(), Some(first));
        assert_eq!(reopened.saved_accounts().await.unwrap(), accounts);
        assert_eq!(
            reopened
                .load_draft(first.clone(), room.into())
                .await
                .unwrap(),
            Some(first_draft)
        );
        reopened
            .save_draft(first.clone(), room.into(), ConversationDraft::default())
            .await
            .unwrap();
        assert_eq!(
            reopened
                .load_draft(first.clone(), room.into())
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            reopened.activate_account(second.clone()).await.unwrap(),
            *second
        );
        assert_eq!(
            reopened
                .load_draft(second.clone(), room.into())
                .await
                .unwrap(),
            Some(second_draft)
        );
    }

    #[tokio::test]
    async fn migrates_the_old_secure_entry_without_replacing_device_or_store() {
        let server = matrix_homeserver().await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let login = serde_json::from_str(successful_login()).unwrap();
        let legacy = SessionRecord::for_account(format!("{}/", server.uri()), login, None).unwrap();
        let serialized = zeroize::Zeroizing::new(serde_json::to_vec(&legacy).unwrap());
        secrets.save(LEGACY_SESSION_KEY, &serialized).unwrap();
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());

        assert_eq!(session.restore().await.unwrap(), Some(legacy.account()));
        assert!(secrets.load(LEGACY_SESSION_KEY).unwrap().is_none());
        let current = persistence.load().await.unwrap().unwrap();
        assert_eq!(current.store_id(), legacy.store_id());
        assert!(current.store_passphrase() == legacy.store_passphrase());
        assert_eq!(current.session().meta, legacy.session().meta);
        assert!(persistence.store_path(&legacy).unwrap().is_dir());
    }

    #[tokio::test]
    async fn persists_rotated_credentials_before_restoring_the_same_device() {
        let server = refresh_fixture_server().await;
        let login = mount_refreshable_login(&server).await;
        let refreshed_access = zeroize::Zeroizing::new(fixture_token());
        let refreshed_refresh = zeroize::Zeroizing::new(fixture_token());
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/account/whoami"))
            .and(bearer_token(
                login["access_token"].as_str().expect("access token"),
            ))
            .respond_with(unknown_token(401))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/account/whoami"))
            .and(bearer_token(refreshed_access.as_str()))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(successful_whoami(), "application/json"),
            )
            .expect(2)
            .mount(&server)
            .await;
        mount_refresh(
            &server,
            login["refresh_token"].as_str().expect("refresh token"),
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": refreshed_access.as_str(),
                "refresh_token": refreshed_refresh.as_str(),
            })),
        )
        .await;

        let directory = TempDir::new().expect("isolated Matrix data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        sign_in_for_refresh_test(&server, &persistence).await;
        let before = persistence.load().await.unwrap().unwrap();

        for _ in 0..2 {
            let account = MatrixAccountSession::with_native_persistence(persistence.clone())
                .restore()
                .await
                .expect("session with a refresh token restores")
                .expect("saved session is present");
            assert_eq!(account.user_id(), "@alice:example.org");
        }
        let after = persistence.load().await.unwrap().unwrap();
        assert_eq!(after.store_id(), before.store_id());
        assert_eq!(after.session().meta, before.session().meta);
        assert!(after.session().tokens.access_token == *refreshed_access);
        assert!(
            after.session().tokens.refresh_token.as_deref() == Some(refreshed_refresh.as_str())
        );
    }

    #[tokio::test]
    async fn rejected_refresh_keeps_the_encrypted_store_for_sign_in() {
        let server = refresh_fixture_server().await;
        let login = mount_refreshable_login(&server).await;
        mock_whoami(
            &server,
            401,
            r#"{"errcode":"M_UNKNOWN_TOKEN","error":"expired fixture session"}"#,
        )
        .await;
        mount_refresh(
            &server,
            login["refresh_token"].as_str().expect("refresh token"),
            unknown_token(403),
        )
        .await;
        let directory = TempDir::new().expect("isolated Matrix data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        sign_in_for_refresh_test(&server, &persistence).await;
        let before = persistence.load().await.unwrap().unwrap();

        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence.clone())
                .restore()
                .await,
            Err(SessionRestoreError::RestoreFailed),
        );
        let stored = persistence.load().await.unwrap().unwrap();
        assert_eq!(stored.store_id(), before.store_id());
        assert!(stored.session().tokens == before.session().tokens);
        assert!(persistence.store_path(&stored).unwrap().is_dir());
    }

    #[tokio::test]
    async fn a_refresh_from_a_signed_out_client_cannot_recreate_credentials() {
        let server = refresh_fixture_server().await;
        let login = mount_refreshable_login(&server).await;
        mock_logout(&server, 200).await;
        mount_refresh(
            &server,
            login["refresh_token"].as_str().expect("refresh token"),
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"access_token": fixture_token()})),
        )
        .await;
        let directory = TempDir::new().expect("isolated Matrix data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = sign_in_for_refresh_test(&server, &persistence).await;
        let old_client = session
            .authenticated_client
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .client()
            .clone();

        session.sign_out().await.expect("test sign-out succeeds");
        old_client
            .matrix_auth()
            .refresh_access_token()
            .await
            .expect("fixture simulates a late successful refresh");
        assert!(persistence.load().await.unwrap().is_none());
    }

    fn fixture_token() -> String {
        let mut bytes = zeroize::Zeroizing::new([0_u8; 16]);
        getrandom::fill(&mut *bytes).expect("generate isolated fixture token");
        hex::encode(*bytes)
    }

    async fn mount_refreshable_login(server: &MockServer) -> serde_json::Value {
        let mut login: serde_json::Value = serde_json::from_str(successful_login()).unwrap();
        login["access_token"] = fixture_token().into();
        login["refresh_token"] = fixture_token().into();
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/login"))
            .and(body_partial_json(
                serde_json::json!({"refresh_token": true}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(&login))
            .expect(1)
            .mount(server)
            .await;
        login
    }

    async fn mount_refresh(server: &MockServer, refresh_token: &str, response: ResponseTemplate) {
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/refresh"))
            .and(body_partial_json(
                serde_json::json!({"refresh_token": refresh_token}),
            ))
            .respond_with(response)
            .expect(1)
            .mount(server)
            .await;
    }

    fn unknown_token(status: u16) -> ResponseTemplate {
        ResponseTemplate::new(status).set_body_raw(
            r#"{"errcode":"M_UNKNOWN_TOKEN","error":"expired fixture session"}"#,
            "application/json",
        )
    }

    async fn sign_in_for_refresh_test(
        server: &MockServer,
        persistence: &NativeSessionPersistence,
    ) -> MatrixAccountSession {
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        session
            .authenticate(request)
            .await
            .expect("fixture sign-in succeeds");
        session
    }

    fn gitlab_callback_from_browser_url(url: &str) -> url::Url {
        let url = url::Url::parse(url).expect("SDK should build a sign-in URL");
        assert!(url.path().ends_with("/login/sso/redirect/oidc-gitlab"));
        let callback = url
            .query_pairs()
            .find_map(|(name, value)| (name == "redirectUrl").then_some(value))
            .expect("redirect parameter");
        let callback = url::Url::parse(&callback).expect("valid loopback callback");
        assert_eq!(callback.host_str(), Some("127.0.0.1"));
        assert!(
            callback
                .query_pairs()
                .any(|(name, value)| name == "state" && value.len() == 64)
        );
        callback
    }

    #[tokio::test]
    async fn exchanges_the_gitlab_callback_and_restores_the_persisted_session() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpStream,
            time::timeout,
        };

        let server = matrix_homeserver().await;
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/login"))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "type": "m.login.token",
                "token": "synthetic-once",
                "initial_device_display_name": "Summit",
            })))
            .respond_with(
                ResponseTemplate::new(200).set_body_raw(successful_login(), "application/json"),
            )
            .expect(1)
            .mount(&server)
            .await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let homeserver = server.uri();
        let mut browser_response = None;
        let attempt = SignInAttempt::default();
        let open_browser = |url: &str| {
            let mut callback = gitlab_callback_from_browser_url(url);
            callback
                .query_pairs_mut()
                .append_pair("loginToken", "synthetic-once");
            browser_response = Some(tokio::spawn(async move {
                let port = callback.port().expect("loopback port");
                let mut socket = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
                    .await
                    .expect("loopback callback listener");
                let query = callback.query().expect("callback parameters");
                let request = format!(
                    "GET /?{query} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
                );
                socket
                    .write_all(request.as_bytes())
                    .await
                    .expect("send callback");
                let mut response = Vec::new();
                socket
                    .read_to_end(&mut response)
                    .await
                    .expect("read callback page");
                assert!(String::from_utf8_lossy(&response).contains("Return to Summit"));
            }));
            Ok(())
        };
        let operation = native_sso::sign_in(
            &session,
            &homeserver,
            Some("oidc-gitlab"),
            &attempt,
            open_browser,
        );
        let account = timeout(std::time::Duration::from_secs(10), operation)
            .await
            .expect("synthetic callback should arrive")
            .expect("SSO should activate the persisted session");
        browser_response
            .expect("browser was launched")
            .await
            .expect("callback page arrived");
        assert_eq!(account.user_id(), "@alice:example.org");
        drop(session);
        let restored = MatrixAccountSession::with_native_persistence(persistence)
            .restore()
            .await
            .expect("restore saved SSO session")
            .expect("saved account");
        assert_eq!(restored, account);
    }

    #[tokio::test]
    async fn cancelling_gitlab_sign_in_closes_the_native_callback_listener() {
        use std::{io::ErrorKind, net::Ipv4Addr, time::Duration};

        use matrix_workspace_core::SsoSignInError;
        use tokio::{
            net::TcpStream,
            sync::oneshot,
            time::{sleep, timeout},
        };

        let server = matrix_homeserver().await;
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/login"))
            .and(body_partial_json(
                serde_json::json!({"type":"m.login.token"}),
            ))
            .respond_with(ResponseTemplate::new(500))
            .expect(0)
            .mount(&server)
            .await;
        mock_login(&server, 200, successful_login()).await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = sign_in_for_refresh_test(&server, &persistence).await;
        let saved = session.saved_accounts().await.unwrap();
        assert_eq!(saved.len(), 1);

        let pending_session = session.clone();
        let homeserver = server.uri();
        let (browser, launched) = oneshot::channel();
        let mut operation = run_sdk_operation(
            async move {
                let open_browser = |url: &str| {
                    let callback = gitlab_callback_from_browser_url(url);
                    browser.send(callback.port().unwrap()).unwrap();
                    Ok(())
                };
                native_sso::sign_in(
                    &pending_session,
                    &homeserver,
                    Some("oidc-gitlab"),
                    &SignInAttempt::default(),
                    open_browser,
                )
                .await
            },
            SsoSignInError::SignInFailed,
        );
        let port = timeout(Duration::from_secs(5), async {
            tokio::select! {
                result = &mut operation => panic!("sign-in completed without a callback: {result:?}"),
                port = launched => port.unwrap(),
            }
        })
        .await
        .expect("the sign-in attempt must launch a callback listener");
        let address = (Ipv4Addr::LOCALHOST, port);
        drop(TcpStream::connect(address).await.unwrap());

        drop(operation);
        // A connection can reset while the SDK is shutting down. Wait until
        // a new connection is refused to confirm the listener has stopped.
        timeout(Duration::from_secs(5), async {
            loop {
                match TcpStream::connect(address).await {
                    Err(error) if error.kind() == ErrorKind::ConnectionRefused => break,
                    Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
                    Err(error) => panic!("checking the callback listener failed: {error}"),
                    Ok(stream) => drop(stream),
                }
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the cancelled attempt must stop listening");
        assert_eq!(session.saved_accounts().await.unwrap(), saved);
        assert!(active_client(&session.authenticated_client, &saved[0]).is_some());
    }

    #[tokio::test]
    async fn reopens_and_selectively_clears_cached_events_during_an_outage() {
        use matrix_sdk::ruma::room_id;
        use matrix_sdk_crypto::{
            encrypt_room_key_export,
            olm::{InboundGroupSession, SenderData},
            types::EventEncryptionAlgorithm,
            vodozemac::{
                megolm::{GroupSession, SessionConfig},
                olm::Account,
            },
        };
        use matrix_workspace_core::{ConversationTimeline, MatrixDataSource};
        use serde_json::json;
        use wiremock::matchers::query_param;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let room_id = room_id!("!offline:example.org");
        let sender = Account::new();
        let mut group = GroupSession::new(SessionConfig::version_1());
        let inbound = InboundGroupSession::new(
            sender.curve25519_key(),
            sender.ed25519_key(),
            room_id,
            &group.session_key(),
            SenderData::unknown(),
            None,
            EventEncryptionAlgorithm::MegolmV1AesSha2,
            None,
            false,
        )
        .unwrap();
        let export = directory.path().join("synthetic-room-key.txt");
        std::fs::write(
            &export,
            encrypt_room_key_export(&[inbound.export().await], "fixture", 10).unwrap(),
        )
        .unwrap();
        let client = active_client(&session.authenticated_client, &account).unwrap();
        let imported = client
            .encryption()
            .import_room_keys(export.clone(), "fixture")
            .await
            .unwrap();
        assert_eq!(imported.imported_count, 1);
        std::fs::remove_file(export).unwrap();
        drop(client);
        let encrypted = |id, time, event: matrix_sdk_crypto::vodozemac::megolm::MegolmMessage| {
            json!({
                "type":"m.room.encrypted", "sender":"@bob:example.org", "event_id":id,
                "origin_server_ts":time, "room_id":room_id,
                "content":{"algorithm":"m.megolm.v1.aes-sha2", "session_id":inbound.session_id(),
                    "sender_key":sender.curve25519_key().to_base64(), "device_id":"FIXTURE",
                    "ciphertext":event.to_base64()}
            })
        };
        let encrypted_message = group.encrypt(
            json!({
                "type":"m.room.message", "room_id":room_id,
                "content":{"msgtype":"m.text","body":"An older encrypted fixture message"}
            })
            .to_string(),
        );
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "next_batch":"cached-sync",
                "rooms":{"join":{
                    "!offline:example.org":{"state":{"events":[{
                        "type":"m.room.encryption", "state_key":"", "sender":"@alice:example.org",
                        "event_id":"$encryption", "origin_server_ts":0,
                        "content":{"algorithm":"m.megolm.v1.aes-sha2"}
                    }]},"timeline":{"events":[{
                        "type":"m.room.message", "sender":"@bob:example.org", "event_id":"$cached-message", "origin_server_ts":1760000000000u64,
                        "content":{"msgtype":"m.text","body":"Synthetic saved text"}
                    }],"limited":true,"prev_batch":"before-restart"}},
                    "!empty:example.org":{}
                }}
            })))
            .expect(1)
            .mount(&server)
            .await;
        let updates = session.sync_room_updates(account.clone()).await.unwrap();
        assert_eq!(
            updates.timelines[0].timeline.messages[0].id,
            "$cached-message"
        );
        let text = |id, time, body| {
            json!({
                "type":"m.room.message", "sender":"@bob:example.org", "event_id":id,
                "origin_server_ts":time, "room_id":"!offline:example.org",
                "content":{"msgtype":"m.text","body":body}
            })
        };
        let file = json!({
            "type":"m.room.message", "sender":"@bob:example.org", "event_id":"$archive-file",
            "origin_server_ts":1000, "room_id":"!offline:example.org",
            "content":{"msgtype":"m.file","body":"archive.txt","url":"mxc://example.org/archive"}
        });
        let redaction = json!({
            "type":"m.room.redaction", "sender":"@bob:example.org", "event_id":"$remove",
            "origin_server_ts":4000, "room_id":"!offline:example.org", "redacts":"$removed",
            "content":{"redacts":"$removed"}
        });
        Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v3/rooms/!offline:example.org/messages",
            ))
            .and(query_param("from", "before-restart"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "start":"before-restart", "end":"archive-start",
                "chunk":[redaction, text("$removed", 3000, "Discarded synthetic content"), file]
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v3/rooms/!offline:example.org/messages",
            ))
            .and(query_param("from", "archive-start"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "start":"archive-start",
                "chunk":[encrypted("$encrypted-archive", 700, encrypted_message), text("$archive-link", 500, "https://example.test/older-link")]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let older = session
            .load_room_history(
                account.clone(),
                "!offline:example.org".into(),
                RoomHistoryRequest::Before("$cached-message".into()),
            )
            .await
            .unwrap();
        assert_eq!(older.previous.as_deref(), Some("$archive-file"));
        let earliest = session
            .load_room_history(
                account.clone(),
                "!offline:example.org".into(),
                RoomHistoryRequest::Before(older.previous.unwrap()),
            )
            .await
            .unwrap();
        assert_eq!(earliest.timeline.messages[0].id, "$archive-link");
        assert!(earliest.previous.is_none());
        let draft = ConversationDraft::new("Synthetic offline draft".into(), None);
        session
            .save_draft(
                account.clone(),
                "!offline:example.org".into(),
                draft.clone(),
            )
            .await
            .unwrap();
        drop(session);

        server.reset().await;
        let unavailable = ResponseTemplate::new(503)
            .set_body_json(serde_json::json!({"errcode":"M_UNKNOWN","error":"Synthetic outage"}));
        for endpoint in [
            "/_matrix/client/versions",
            "/_matrix/client/v3/account/whoami",
            "/_matrix/client/v3/sync",
            "/_matrix/client/v3/rooms/!offline:example.org/messages",
            "/_matrix/client/v3/rooms/!empty:example.org/messages",
        ] {
            Mock::given(method("GET"))
                .and(path(endpoint))
                .respond_with(unavailable.clone())
                .mount(&server)
                .await;
        }
        let restored = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(restored.restore().await.unwrap(), Some(account.clone()));
        let other_homeserver = AuthenticatedAccount::new(
            account.user_id().into(),
            "https://different.example.org/".into(),
        );
        assert_eq!(
            restored.load_room_directory(other_homeserver.clone()).await,
            Err(RoomDirectoryError::SessionChanged)
        );
        assert!(matches!(
            restored
                .load_room_history(
                    other_homeserver.clone(),
                    "!offline:example.org".into(),
                    RoomHistoryRequest::Recent
                )
                .await,
            Err(RoomHistoryError::RoomUnavailable)
        ));
        assert_eq!(
            restored.clear_cached_messages(other_homeserver).await,
            Err(LocalMatrixDataError::AccountUnavailable)
        );
        let directory = restored.load_room_directory(account.clone()).await.unwrap();
        assert_eq!(directory.source, MatrixDataSource::DeviceCache);
        assert_eq!(directory.joined.len(), 2);
        let page = restored
            .load_room_history(
                account.clone(),
                "!offline:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(page.source, MatrixDataSource::DeviceCache);
        assert_eq!(page.previous, None);
        let mut timeline = ConversationTimeline::default();
        timeline.append(page.timeline);
        let rows = timeline.messages();
        assert_eq!(rows[0].body(), "https://example.test/older-link");
        assert_eq!(rows[1].body(), "An older encrypted fixture message");
        assert_eq!(rows[2].attachment().unwrap().name(), "archive.txt");
        assert_eq!(rows.last().unwrap().body(), "Synthetic saved text");
        assert!(
            rows.iter()
                .all(|message| message.body() != "Discarded synthetic content")
        );
        let page = restored
            .load_room_history(
                account.clone(),
                "!empty:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(page.source, MatrixDataSource::DeviceCache);
        assert!(page.timeline.messages.is_empty());

        // A shorter, fresh server snapshot still overlaps the cached suffix.
        let online = Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v3/rooms/!offline:example.org/messages",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "start":"online", "end":"before-restart",
                "chunk":[
                    text("$fresh", 1760000001000u64, "New synthetic message"),
                    text("$cached-message", 1760000000000u64, "Synthetic saved text")
                ]
            })))
            .with_priority(1)
            .expect(1)
            .mount_as_scoped(&server)
            .await;
        let page = restored
            .load_room_history(
                account.clone(),
                "!offline:example.org".into(),
                RoomHistoryRequest::Refresh,
            )
            .await
            .unwrap();
        assert_eq!(page.source, MatrixDataSource::Homeserver);
        assert_eq!(page.timeline.messages.first().unwrap().id, "$archive-link");
        assert_eq!(page.timeline.messages.last().unwrap().id, "$fresh");
        drop(online);
        server.reset().await;
        Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v3/rooms/!offline:example.org/messages",
            ))
            .respond_with(unavailable)
            .mount(&server)
            .await;

        let client = active_client(&restored.authenticated_client, &account).unwrap();
        let device = client.device_id().unwrap().to_owned();
        restored
            .clear_cached_messages(account.clone())
            .await
            .unwrap();
        let page = restored
            .load_room_history(
                account.clone(),
                "!offline:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(page.source, MatrixDataSource::DeviceCache);
        assert!(page.timeline.messages.is_empty());
        assert_eq!(
            restored
                .load_draft(account.clone(), "!offline:example.org".into())
                .await,
            Ok(Some(draft))
        );
        assert_eq!(client.device_id(), Some(device.as_ref()));

        server.reset().await;
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/rooms/!offline:example.org/messages"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "start":"online",
                "chunk":[{
                    "type":"m.room.message", "sender":"@bob:example.org", "event_id":"$cached-message", "origin_server_ts":1760000000000u64,
                    "room_id":"!offline:example.org", "content":{"msgtype":"m.text","body":"Synthetic saved text"}
                }]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let page = restored
            .load_room_history(
                account,
                "!offline:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(page.source, MatrixDataSource::Homeserver);
        assert_eq!(page.timeline.messages[0].id, "$cached-message");
    }

    #[tokio::test]
    async fn lists_active_account_devices_even_if_verification_is_unavailable() {
        use matrix_workspace_core::DeviceVerification;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/devices"))
            .and(bearer_token("synthetic-access-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"devices":[
                {"device_id":"NODATE"},
                {"device_id":"OTHER", "display_name":"Synthetic Browser", "last_seen_ts": 1760000060000u64, "last_seen_ip":"192.0.2.1"},
                {"device_id":"TESTDEVICE", "display_name":"Synthetic Desktop", "last_seen_ts": 1760000000000u64}
            ]})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/keys/query"))
            .and(body_partial_json(
                serde_json::json!({"device_keys":{"@alice:example.org":[]}}),
            ))
            .respond_with(ResponseTemplate::new(403).set_body_json(
                serde_json::json!({"errcode":"M_FORBIDDEN","error":"Synthetic denied key query"}),
            ))
            .expect(1)
            .mount(&server)
            .await;

        let inactive = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://different.example.org".into(),
        );
        assert_eq!(
            session.list_devices(inactive.clone()).await,
            Err(DeviceRequestError::AccountUnavailable)
        );
        assert_eq!(
            session.start_verification(inactive, "OTHER".into()).await,
            Err(DeviceVerificationError::AccountUnavailable)
        );
        assert_eq!(
            session
                .start_verification(account.clone(), "TESTDEVICE".into())
                .await,
            Err(DeviceVerificationError::DeviceUnavailable)
        );
        let devices = session.list_devices(account).await.unwrap();
        assert_eq!(
            devices
                .iter()
                .map(|device| device.identifier())
                .collect::<Vec<_>>(),
            ["TESTDEVICE", "OTHER", "NODATE"]
        );
        assert!(devices[0].is_current());
        assert_eq!(devices[0].name(), Some("Synthetic Desktop"));
        assert_eq!(devices[0].last_active(), Some("2025-10-09 08:53 UTC"));
        assert_eq!(devices[2].last_active(), None);
        assert!(
            devices
                .iter()
                .all(|device| device.verification() == DeviceVerification::Unavailable)
        );
    }

    #[tokio::test]
    async fn renames_exactly_the_current_device_of_the_active_account() {
        use wiremock::matchers::body_json;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("isolated device data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let inactive = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://different.example.org".into(),
        );
        let name = DeviceName::parse("  Synthetic Travel Laptop  ").unwrap();
        Mock::given(method("PUT"))
            .and(path("/_matrix/client/v3/devices/TESTDEVICE"))
            .and(bearer_token("synthetic-access-token"))
            .and(body_json(
                serde_json::json!({"display_name": "Synthetic Travel Laptop"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;

        assert_eq!(
            session
                .rename_current_device(inactive, "TESTDEVICE".into(), name.clone())
                .await,
            Err(DeviceRequestError::AccountUnavailable),
        );
        assert_eq!(
            session
                .rename_current_device(account.clone(), "OTHER".into(), name.clone())
                .await,
            Err(DeviceRequestError::DeviceUnavailable),
        );
        assert_eq!(
            session
                .rename_current_device(account, "TESTDEVICE".into(), name)
                .await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn revokes_one_other_device_only_after_its_bound_challenge() {
        use matrix_workspace_core::DeviceRevocationProgress;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("isolated device data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let sign_in =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(sign_in).await.unwrap();
        let inactive = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://different.example.org".into(),
        );
        assert!(
            DeviceRevocation::new(account.clone(), "TESTDEVICE".into(), "TESTDEVICE".into())
                .is_none()
        );
        let request =
            DeviceRevocation::new(account.clone(), "TESTDEVICE".into(), "PEER".into()).unwrap();

        let endpoint = "/_matrix/client/v3/delete_devices";
        Mock::given(method("POST"))
            .and(path(endpoint))
            .and(bearer_token("synthetic-access-token"))
            .and(wiremock::matchers::body_json(
                serde_json::json!({"devices": ["PEER"]}),
            ))
            .respond_with(ResponseTemplate::new(401).set_body_json(serde_json::json!({
                "flows": [{"stages": ["m.login.password"]}, {"stages": ["m.login.sso"]}],
                "session": "synthetic challenge&encoded",
                "params": {"m.login.sso": {"url": "https://unrelated.example.org/"}}
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path(endpoint))
            .and(bearer_token("synthetic-access-token"))
            .and(wiremock::matchers::body_json(serde_json::json!({
                "devices": ["PEER"],
                "auth": {"session": "synthetic challenge&encoded"}
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;
        for stale in [
            DeviceRevocation::new(inactive, "TESTDEVICE".into(), "PEER".into()).unwrap(),
            DeviceRevocation::new(account, "OLDDEVICE".into(), "PEER".into()).unwrap(),
        ] {
            assert!(matches!(
                session.begin_device_revocation(stale).await,
                Err(DeviceRevocationError::Request(
                    DeviceRequestError::AccountUnavailable | DeviceRequestError::DeviceUnavailable
                ))
            ));
        }

        let Ok(DeviceRevocationProgress::Reauthenticate(challenge)) =
            session.begin_device_revocation(request.clone()).await
        else {
            panic!("expected confirmation challenge");
        };
        assert_eq!(challenge.revocation(), &request);
        assert!(challenge.password_supported());
        let mut fallback = url::Url::parse(challenge.browser_url().unwrap()).unwrap();
        assert_eq!(
            fallback.path(),
            "/_matrix/client/v3/auth/m.login.sso/fallback/web"
        );
        assert_eq!(
            fallback.query_pairs().collect::<Vec<_>>(),
            [("session".into(), "synthetic challenge&encoded".into())]
        );
        fallback.set_path("/");
        fallback.set_query(None);
        assert_eq!(fallback, url::Url::parse(&server.uri()).unwrap());
        assert!(matches!(
            session
                .continue_device_revocation(&challenge, DeviceRevocationAuthorization::Browser)
                .await,
            Ok(DeviceRevocationProgress::Removed)
        ));
    }

    #[tokio::test]
    async fn reads_presence_from_only_the_active_account_and_reports_denial() {
        use matrix_workspace_core::{AccountPresence, PresenceAvailability, PresenceError};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let inactive =
            AuthenticatedAccount::new(account.user_id().into(), "https://other.example.org".into());
        assert_eq!(
            session.load_presence(inactive).await,
            Err(PresenceError::AccountUnavailable)
        );

        let endpoint = "/_matrix/client/v3/presence/@alice:example.org/status";
        for (code, response) in [
            (
                200,
                serde_json::json!({"presence":"unavailable", "status_msg":"Sketching"}),
            ),
            (
                200,
                serde_json::json!({"presence":"offline", "status_msg":""}),
            ),
            (
                403,
                serde_json::json!({"errcode":"M_FORBIDDEN", "error":"Presence disabled"}),
            ),
        ] {
            Mock::given(method("GET"))
                .and(path(endpoint))
                .and(bearer_token("synthetic-access-token"))
                .respond_with(ResponseTemplate::new(code).set_body_json(response))
                .up_to_n_times(1)
                .expect(1)
                .mount(&server)
                .await;
        }
        let away = session.load_presence(account.clone()).await.unwrap();
        assert_eq!(away.availability(), PresenceAvailability::Away);
        assert_eq!(away.status(), Some("Sketching"));
        let offline = session.load_presence(account.clone()).await.unwrap();
        assert_eq!(offline.availability(), PresenceAvailability::Offline);
        assert_eq!(offline.status(), None);
        assert_eq!(
            session.load_presence(account).await,
            Err(PresenceError::Unsupported)
        );
    }

    #[tokio::test]
    async fn applies_only_confirmed_presence_writes_to_subsequent_syncs() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use matrix_sdk::config::SyncSettings;
        use matrix_workspace_core::{
            AccountPresence, PresenceAvailability, PresenceError, PresenceUpdate,
        };
        use wiremock::matchers::{body_json, query_param, query_param_is_missing};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let client = active_client(&session.authenticated_client, &account).unwrap();
        let endpoint = "/_matrix/client/v3/presence/@alice:example.org/status";
        let longer_remote_text = "Long externally set status ".repeat(4);
        let inactive = AuthenticatedAccount::new(
            account.user_id().into(),
            "https://different.example.org".into(),
        );
        assert_eq!(
            session
                .save_presence(
                    inactive,
                    PresenceUpdate::parse(None, Some("Wrong account")).unwrap()
                )
                .await,
            Err(PresenceError::AccountUnavailable)
        );

        for (remote, requested, sent_presence, sent_text, response, readback, expected, outgoing) in [
            (
                "unavailable",
                PresenceUpdate::parse(None, Some("Writing")).unwrap(),
                "unavailable",
                "Writing",
                ResponseTemplate::new(200).set_body_json(serde_json::json!({})),
                None,
                Ok(()),
                "online",
            ),
            (
                "online",
                PresenceUpdate::parse(Some(PresenceAvailability::Away), None).unwrap(),
                "unavailable",
                longer_remote_text.as_str(),
                ResponseTemplate::new(403).set_body_json(
                    serde_json::json!({"errcode":"M_FORBIDDEN","error":"Denied by fixture"}),
                ),
                None,
                Err(PresenceError::Unsupported),
                "online",
            ),
            (
                "online",
                PresenceUpdate::parse(Some(PresenceAvailability::Away), None).unwrap(),
                "unavailable",
                longer_remote_text.as_str(),
                ResponseTemplate::new(429).set_body_json(
                    serde_json::json!({"errcode":"M_LIMIT_EXCEEDED","error":"Rate limited"}),
                ),
                None,
                Err(PresenceError::RateLimited),
                "online",
            ),
            (
                "online",
                PresenceUpdate::parse(None, Some("Unconfirmed text")).unwrap(),
                "online",
                "Unconfirmed text",
                ResponseTemplate::new(502).set_body_string("Request outcome unavailable"),
                Some(ResponseTemplate::new(403).set_body_json(
                    serde_json::json!({"errcode":"M_FORBIDDEN","error":"Read-back denied"}),
                )),
                Err(PresenceError::UnconfirmedWrite),
                "online",
            ),
            (
                "online",
                PresenceUpdate::parse(Some(PresenceAvailability::Away), None).unwrap(),
                "unavailable",
                longer_remote_text.as_str(),
                ResponseTemplate::new(502).set_body_string("Request outcome unavailable"),
                Some(ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"presence":"offline","status_msg":longer_remote_text}),
                )),
                Err(PresenceError::UnconfirmedWrite),
                "online",
            ),
            (
                "online",
                PresenceUpdate::parse(Some(PresenceAvailability::Away), None).unwrap(),
                "unavailable",
                longer_remote_text.as_str(),
                ResponseTemplate::new(502).set_body_string("Request outcome unavailable"),
                Some(ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"presence":"unavailable","status_msg":longer_remote_text}),
                )),
                Ok(()),
                "unavailable",
            ),
            (
                "unavailable",
                PresenceUpdate::parse(None, Some("")).unwrap(),
                "unavailable",
                "",
                ResponseTemplate::new(200).set_body_json(serde_json::json!({})),
                None,
                Ok(()),
                "unavailable",
            ),
            (
                "unavailable",
                PresenceUpdate::parse(Some(PresenceAvailability::Active), None).unwrap(),
                "online",
                longer_remote_text.as_str(),
                ResponseTemplate::new(200).set_body_json(serde_json::json!({})),
                None,
                Ok(()),
                "online",
            ),
        ] {
            let initial = serde_json::json!({"presence":remote,"status_msg":longer_remote_text});
            let expected_reads = if readback.is_some() { 2 } else { 1_u64 };
            let reads = AtomicUsize::new(0);
            let read = Mock::given(method("GET"))
                .and(path(endpoint))
                .respond_with(move |_: &wiremock::Request| {
                    if reads.fetch_add(1, Ordering::Relaxed) != 0
                        && let Some(response) = &readback
                    {
                        return response.clone();
                    }
                    ResponseTemplate::new(200).set_body_json(&initial)
                })
                .expect(expected_reads)
                .mount_as_scoped(&server)
                .await;
            let write = Mock::given(method("PUT"))
                .and(path(endpoint))
                .and(body_json(
                    serde_json::json!({"presence":sent_presence,"status_msg":sent_text}),
                ))
                .respond_with(response)
                .expect(1)
                .mount_as_scoped(&server)
                .await;
            let sync = Mock::given(method("GET")).and(path("/_matrix/client/v3/sync"));
            let sync = if outgoing == "online" {
                sync.and(query_param_is_missing("set_presence"))
            } else {
                sync.and(query_param("set_presence", outgoing))
            }
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"next_batch":"after-presence"})),
            )
            .expect(1)
            .mount_as_scoped(&server)
            .await;
            let result = session.save_presence(account.clone(), requested).await;
            assert_eq!(
                result, expected,
                "{remote} fixture with {expected_reads} reads and {outgoing} sync"
            );
            client.sync_once(SyncSettings::new()).await.unwrap();
            drop((read, write, sync));
        }
    }

    #[tokio::test]
    async fn uses_only_active_account_matrix_media_for_a_profile_picture() {
        use matrix_workspace_core::ProfilePicture;
        use wiremock::matchers::{body_json, path_regex};

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("isolated profile picture data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .unwrap();
        let account = session.authenticate(request).await.unwrap();
        let inactive = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://different.example.org".into(),
        );
        assert!(matches!(
            session.load_profile_picture(inactive.clone()).request.await,
            Err(ProfileError::AccountUnavailable)
        ));
        assert_eq!(
            session
                .save_profile_picture(inactive, ProfilePictureEdit::Clear, None)
                .await,
            Err(ProfileError::AccountUnavailable)
        );

        let profile = "/_matrix/client/v3/profile/@alice:example.org/avatar_url";
        for uri in [
            serde_json::Value::Null,
            "https://different.example.org/picture.png".into(),
            "mxc://example.org/profile-fixture".into(),
        ] {
            Mock::given(method("GET"))
                .and(path(profile))
                .respond_with(
                    ResponseTemplate::new(200).set_body_json(serde_json::json!({"avatar_url":uri})),
                )
                .up_to_n_times(1)
                .expect(1)
                .mount(&server)
                .await;
        }
        let png = b"\x89PNG\r\n\x1a\nsynthetic-wire-body".to_vec();
        Mock::given(method("GET"))
            .and(path_regex(
                r"/_matrix/(client/v1/media|media/v3)/thumbnail/example\.org/profile-fixture$",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_raw(png.clone(), "image/png"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v1/media/config"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"m.upload.size":5242880})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path_regex(r"/_matrix/media/(v3|r0)/upload$"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"content_uri":"mxc://example.org/new-fixture"}),
                ),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path(profile))
            .and(body_json(
                serde_json::json!({"avatar_url":"mxc://example.org/new-fixture"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            session
                .load_profile_picture(account.clone())
                .request
                .await
                .unwrap(),
            ProfilePicture::Unset
        ));
        assert!(matches!(
            session
                .load_profile_picture(account.clone())
                .request
                .await
                .unwrap(),
            ProfilePicture::PreviewUnavailable
        ));
        assert!(
            matches!(session.load_profile_picture(account.clone()).request.await.unwrap(), ProfilePicture::Thumbnail(bytes) if bytes == png)
        );
        let result = session
            .save_profile_picture(account, ProfilePictureEdit::ReplacePng(png), None)
            .await;
        assert!(
            result.is_ok(),
            "fixture requests: {:?}",
            server
                .received_requests()
                .await
                .unwrap()
                .into_iter()
                .map(|request| (request.method.to_string(), request.url.path().to_owned()))
                .collect::<Vec<_>>()
        );
    }

    #[tokio::test]
    async fn saves_and_clears_the_active_account_display_name() {
        use wiremock::matchers::body_json;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = session.authenticate(request).await.expect("mock login");
        let profile = "/_matrix/client/v3/profile/@alice:example.org/displayname";
        Mock::given(method("GET"))
            .and(path(profile))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"displayname":"Alice Chen"})),
            )
            .expect(1)
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(profile))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"displayname":null})),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path(profile))
            .and(body_json(
                serde_json::json!({"displayname":"Alice Workspace"}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path(profile))
            .and(body_json(serde_json::json!({})))
            .respond_with(ResponseTemplate::new(400).set_body_json(
                serde_json::json!({"errcode":"M_BAD_JSON","error":"Expected a string"}),
            ))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(path(profile))
            .and(body_json(serde_json::json!({"displayname":""})))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;

        assert_eq!(
            session
                .load_display_name(account.clone())
                .await
                .unwrap()
                .as_deref(),
            Some("Alice Chen")
        );
        let inactive = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://different.example.org".into(),
        );
        assert_eq!(
            session.load_display_name(inactive.clone()).await,
            Err(ProfileError::AccountUnavailable)
        );
        assert_eq!(
            session
                .save_display_name(inactive, DisplayNameEdit::parse("Wrong account").unwrap())
                .await,
            Err(ProfileError::AccountUnavailable)
        );
        session
            .save_display_name(
                account.clone(),
                DisplayNameEdit::parse("Alice Workspace").unwrap(),
            )
            .await
            .unwrap();
        session
            .save_display_name(account.clone(), DisplayNameEdit::parse("").unwrap())
            .await
            .unwrap();
        assert_eq!(session.load_display_name(account).await.unwrap(), None);
    }

    #[tokio::test]
    async fn direct_recovery_rechecks_the_backup_and_survives_an_account_switch() {
        restore_from_backup_fixture(BackupFixtureKey::Direct).await;
    }

    #[tokio::test]
    async fn recovery_uses_the_secret_storage_key_that_wraps_the_backup() {
        restore_from_backup_fixture(BackupFixtureKey::NonDefault).await;
    }

    #[tokio::test]
    async fn recovery_authenticates_the_backup_when_the_key_description_is_stale() {
        restore_from_backup_fixture(BackupFixtureKey::StaleDefaultCheck).await;
    }

    #[tokio::test]
    async fn recovery_unlocks_the_account_using_the_entered_secret_storage_key() {
        restore_from_backup_fixture(BackupFixtureKey::SecretStorage).await;
    }

    enum BackupFixtureKey {
        Direct,
        NonDefault,
        StaleDefaultCheck,
        SecretStorage,
    }

    async fn restore_from_backup_fixture(fixture_key: BackupFixtureKey) {
        use std::collections::BTreeMap;

        use matrix_sdk::ruma::{events::secret::request::SecretName, room_id};
        use matrix_sdk_crypto::{
            olm::{InboundGroupSession, SenderData},
            secret_storage::SecretStorageKey,
            store::types::BackupDecryptionKey,
            types::EventEncryptionAlgorithm,
            vodozemac::{
                megolm::{GroupSession, SessionConfig},
                olm::Account,
            },
        };
        use matrix_workspace_core::{HistoryRecoveryOutcome, MatrixDataSource};
        use wiremock::matchers::query_param;
        use zeroize::Zeroizing;

        let server = matrix_homeserver().await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let account = login_for_recovery(&server, &session).await;
        let first = room_id!("!room:example.org");
        let joined = [
            first,
            room_id!("!channel:example.org"),
            room_id!("!dm:example.org"),
        ];
        let missing = room_id!("!missing:example.org");
        let joined_state = joined
            .into_iter()
            .chain([missing])
            .map(|room_id| {
                (
                    room_id.to_owned(),
                    serde_json::json!({
                        "state": {"events": [{
                            "type": "m.room.encryption", "state_key": "",
                            "event_id": "$encryption", "sender": "@alice:example.org",
                            "origin_server_ts": 1760000000000u64,
                            "content": {"algorithm": "m.megolm.v1.aes-sha2"}
                        }]}
                    }),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let directory_response = ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "next_batch": "joined", "rooms": {"join": joined_state},
            "account_data": {"events": [{
                "type": "m.direct", "content": {"@peer:example.org": ["!dm:example.org"]}
            }]}
        }));
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(directory_response.clone())
            .mount(&server)
            .await;
        let missing_backup = Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/room_keys/version"))
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "errcode": "M_NOT_FOUND",
                "error": "Synthetic missing backup"
            })))
            .mount_as_scoped(&server)
            .await;
        session
            .load_room_directory(account.clone())
            .await
            .expect("joined room");

        assert_eq!(
            session
                .recover_account_history(
                    account.clone(),
                    HistoryRecoveryRequest::new("synthetic key".into()).unwrap(),
                )
                .await,
            Err(HistoryRecoveryError::BackupUnavailable),
        );
        drop(missing_backup);
        if matches!(fixture_key, BackupFixtureKey::Direct) {
            let unavailable_backup = Mock::given(method("GET"))
                .and(path("/_matrix/client/v3/room_keys/version"))
                .respond_with(ResponseTemplate::new(503).set_body_json(serde_json::json!({
                    "errcode": "M_UNKNOWN",
                    "error": "Synthetic temporary outage"
                })))
                .expect(1..)
                .mount_as_scoped(&server)
                .await;
            let result = tokio::time::timeout(
                std::time::Duration::from_secs(15),
                session.recover_account_history(
                    account.clone(),
                    HistoryRecoveryRequest::new("synthetic key".into()).unwrap(),
                ),
            )
            .await
            .expect("the configured SDK retry policy should end the request");
            assert_eq!(result, Err(HistoryRecoveryError::RequestFailed));
            // The same account can retry after the outage and use the backup
            // without signing in again or replacing any encryption settings.
            drop(unavailable_backup);
        }
        let saved = SecretStorageKey::new();
        let backup_key = BackupDecryptionKey::new();
        let backup_public_key = backup_key.megolm_v1_public_key();
        let other = Zeroizing::new(SecretStorageKey::new().to_base58());
        let backup_version = serde_json::json!({
            "algorithm":"m.megolm_backup.v1.curve25519-aes-sha2",
            "auth_data":{"public_key":backup_public_key.to_base64(),"signatures":{}},
            "count":1, "etag":"fixture", "version":"1"
        });
        let current_backup = Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/room_keys/version"))
            .respond_with(ResponseTemplate::new(200).set_body_json(&backup_version))
            .mount_as_scoped(&server)
            .await;
        for (endpoint, response) in [
            ("/_matrix/client/v3/user/@alice:example.org/account_data/m.secret_storage.default_key".into(), serde_json::json!({
                "key": saved.key_id()
            })),
            (format!("/_matrix/client/v3/user/@alice:example.org/account_data/{}", saved.event_type()),
                serde_json::to_value(saved.event_content()).unwrap()),
        ] {
            Mock::given(method("GET"))
                .and(path(endpoint))
                .respond_with(ResponseTemplate::new(200).set_body_json(response))
                .mount(&server)
                .await;
        }
        let backup_secret_path =
            "/_matrix/client/v3/user/@alice:example.org/account_data/m.megolm_backup.v1";
        let missing_backup_secret = Mock::given(method("GET"))
            .and(path(backup_secret_path))
            .respond_with(ResponseTemplate::new(404).set_body_raw(
                r#"{"errcode":"M_NOT_FOUND","error":"Synthetic missing account data"}"#,
                "application/json",
            ))
            .mount_as_scoped(&server)
            .await;
        assert_eq!(
            session
                .recover_account_history(
                    account.clone(),
                    HistoryRecoveryRequest::new(other.as_str().into()).unwrap(),
                )
                .await,
            Err(HistoryRecoveryError::KeyMismatch),
        );
        drop(missing_backup_secret);
        let mut first_history = None;
        let mut history_mocks = Vec::new();
        for (index, room_id) in joined.into_iter().enumerate() {
            let sender = Account::new();
            let sender_key = sender.curve25519_key();
            let signing_key = sender.ed25519_key();
            let mut group = GroupSession::new(SessionConfig::version_1());
            let inbound = InboundGroupSession::new(
                sender_key,
                signing_key,
                room_id,
                &group.session_key(),
                SenderData::unknown(),
                None,
                EventEncryptionAlgorithm::MegolmV1AesSha2,
                None,
                false,
            )
            .unwrap();
            let encrypted_key = backup_public_key.encrypt(inbound).await.unwrap();
            let session_id = group.session_id();
            let relation = serde_json::json!({"rel_type":"m.thread", "event_id":"$thread-root"});
            let event = group.encrypt(
                serde_json::json!({
                    "type":"m.room.message", "room_id":room_id,
                    "content":{"msgtype":"m.text","body":"Recovered synthetic message","m.relates_to":relation}
                })
                .to_string(),
            );
            let endpoint = format!("/_matrix/client/v3/rooms/{room_id}/messages");
            let encrypted_events = serde_json::json!([{
                    "event_id":format!("$recover-{index}"), "sender":"@alice:example.org", "origin_server_ts":1760000000000u64,
                    "room_id":room_id, "type":"m.room.encrypted", "content":{
                        "algorithm":"m.megolm.v1.aes-sha2", "session_id":session_id,
                        "sender_key":sender_key.to_base64(), "device_id":"FIXTURE", "ciphertext":event.to_base64(),
                        "m.relates_to":relation
                    }
            }]);
            let history = ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "start":"fixture", "chunk":encrypted_events
            }));
            Mock::given(method("GET"))
                .and(path(format!(
                    "/_matrix/client/v1/rooms/{room_id}/relations/$thread-root/m.thread"
                )))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "chunk":encrypted_events
                })))
                .expect(2)
                .mount(&server)
                .await;
            history_mocks.push(
                Mock::given(method("GET"))
                    .and(path(endpoint.clone()))
                    .respond_with(history.clone())
                    .mount_as_scoped(&server)
                    .await,
            );
            if room_id == first {
                first_history = Some((endpoint, history));
            }
            let before = session
                .load_room_history(
                    account.clone(),
                    room_id.to_string(),
                    RoomHistoryRequest::Recent,
                )
                .await
                .unwrap();
            assert!(before.timeline.has_unavailable_encrypted_events);
            let before_thread = session
                .load_message_thread(
                    account.clone(),
                    room_id.to_string(),
                    "$thread-root".into(),
                    Some("replies".into()),
                )
                .await
                .unwrap();
            assert!(before_thread.missing_keys);
            assert!(before_thread.replies.is_empty());
            Mock::given(method("GET"))
                .and(path(format!("/_matrix/client/v3/room_keys/keys/{room_id}")))
                .and(query_param("version", "1"))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "sessions":{session_id:encrypted_key}
                })))
                .expect(1)
                .mount(&server)
                .await;
        }
        Mock::given(method("GET"))
            .and(path(format!("/_matrix/client/v3/room_keys/keys/{missing}")))
            .and(query_param("version", "1"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"sessions":{}})),
            )
            .expect(1)
            .mount(&server)
            .await;
        let raw = match fixture_key {
            BackupFixtureKey::Direct => Zeroizing::new(backup_key.to_base58()),
            BackupFixtureKey::SecretStorage => {
                let secret = Zeroizing::new(backup_key.to_base64());
                let encrypted = saved.encrypt(secret.as_bytes().to_vec(), &SecretName::RecoveryKey);
                Mock::given(method("GET"))
                    .and(path(backup_secret_path))
                    .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                        "encrypted": {(saved.key_id()): encrypted}
                    })))
                    .mount(&server)
                    .await;
                Zeroizing::new(saved.to_base58())
            }
            BackupFixtureKey::NonDefault | BackupFixtureKey::StaleDefaultCheck => {
                let wrapper = SecretStorageKey::new();
                let key_id = if matches!(fixture_key, BackupFixtureKey::StaleDefaultCheck) {
                    saved.key_id()
                } else {
                    Mock::given(method("GET"))
                        .and(path(format!(
                            "/_matrix/client/v3/user/@alice:example.org/account_data/{}",
                            wrapper.event_type()
                        )))
                        .respond_with(
                            ResponseTemplate::new(200).set_body_json(wrapper.event_content()),
                        )
                        .mount(&server)
                        .await;
                    wrapper.key_id()
                };
                let raw_wrapper = Zeroizing::new(wrapper.to_base58());
                let wrapped = |backup_key: &BackupDecryptionKey| {
                    let secret = Zeroizing::new(backup_key.to_base64());
                    let encrypted =
                        wrapper.encrypt(secret.as_bytes().to_vec(), &SecretName::RecoveryKey);
                    Mock::given(method("GET"))
                        .and(path(backup_secret_path))
                        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                            "encrypted": {(key_id): encrypted}
                        })))
                };
                if matches!(fixture_key, BackupFixtureKey::StaleDefaultCheck) {
                    let stale_backup = wrapped(&BackupDecryptionKey::new())
                        .mount_as_scoped(&server)
                        .await;
                    assert_eq!(
                        session
                            .recover_account_history(
                                account.clone(),
                                HistoryRecoveryRequest::new(raw_wrapper.as_str().into()).unwrap(),
                            )
                            .await,
                        Err(HistoryRecoveryError::BackupKeyMismatch),
                    );
                    drop(stale_backup);
                }
                wrapped(&backup_key).mount(&server).await;
                assert_eq!(
                    session
                        .recover_account_history(
                            account.clone(),
                            HistoryRecoveryRequest::new(other.as_str().into()).unwrap(),
                        )
                        .await,
                    Err(HistoryRecoveryError::KeyMismatch),
                );
                raw_wrapper
            }
        };
        let another_account = AuthenticatedAccount::new(
            account.user_id().to_owned(),
            "https://other.example.org".into(),
        );
        assert_eq!(
            session
                .recover_account_history(
                    another_account,
                    HistoryRecoveryRequest::new(raw.as_str().into()).unwrap(),
                )
                .await,
            Err(HistoryRecoveryError::SessionChanged),
        );
        let recovery = session.recover_account_history(
            account.clone(),
            HistoryRecoveryRequest::new(raw.as_str().into()).unwrap(),
        );
        let result = if matches!(fixture_key, BackupFixtureKey::Direct) {
            // Replace the version responder instead of sorting overlapping
            // scoped mocks by priority: Wiremock 0.6 uses positional guards.
            drop(current_backup);
            let (endpoint, history) = first_history.as_ref().unwrap();
            recover_across_switch(
                &session,
                &server,
                &account,
                recovery,
                BackupSwitchFixture {
                    version: backup_version,
                    directory: directory_response,
                    room_id: first.as_str(),
                    history_endpoint: endpoint,
                    encrypted_history: history.clone(),
                },
            )
            .await
        } else {
            recovery.await.unwrap()
        };
        assert_eq!(result, HistoryRecoveryOutcome::Partial);
        drop(session);
        let session = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(
            session.restore().await.unwrap(),
            Some(account.clone()),
            "reopen the SDK store without requesting the recovery key again",
        );
        for room_id in joined {
            let after = session
                .load_room_history(
                    account.clone(),
                    room_id.to_string(),
                    RoomHistoryRequest::Refresh,
                )
                .await
                .unwrap();
            assert!(!after.timeline.has_unavailable_encrypted_events);
            assert_eq!(
                after.timeline.messages[0].body(),
                "Recovered synthetic message"
            );
            let after_thread = session
                .load_message_thread(
                    account.clone(),
                    room_id.to_string(),
                    "$thread-root".into(),
                    Some("replies".into()),
                )
                .await
                .unwrap();
            assert!(!after_thread.missing_keys);
            assert_eq!(after_thread.replies, after.timeline.messages);
        }

        drop(history_mocks);
        let (history_endpoint, encrypted_history) = first_history.unwrap();
        let room_id = first;
        let stalled_history = Mock::given(method("GET"))
            .and(path(history_endpoint.clone()))
            .respond_with(
                encrypted_history
                    .clone()
                    .set_delay(CACHE_FALLBACK_DEADLINE * 3),
            )
            .expect(1)
            .mount_as_scoped(&server)
            .await;
        let cached = session
            .load_room_history(
                account.clone(),
                room_id.to_string(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(cached.source, MatrixDataSource::DeviceCache);
        drop(stalled_history);
        Mock::given(method("GET"))
            .and(path(history_endpoint))
            .respond_with(encrypted_history)
            .expect(1)
            .mount(&server)
            .await;
        let after = session
            .load_room_history(account, room_id.to_string(), RoomHistoryRequest::Refresh)
            .await
            .unwrap();
        assert_eq!(after.source, MatrixDataSource::Homeserver);
        assert!(!after.timeline.has_unavailable_encrypted_events);
        assert_eq!(
            after.timeline.messages[0].body(),
            "Recovered synthetic message"
        );
        assert!(
            server
                .received_requests()
                .await
                .expect("record requests")
                .iter()
                .all(|request| {
                    request.method == "GET"
                        || !request.url.path().contains("/room_keys/")
                            && !request
                                .url
                                .path()
                                .contains("/account_data/m.secret_storage")
                })
        );
    }

    struct BackupSwitchFixture<'a> {
        version: serde_json::Value,
        directory: ResponseTemplate,
        room_id: &'a str,
        history_endpoint: &'a str,
        encrypted_history: ResponseTemplate,
    }

    async fn recover_across_switch(
        session: &MatrixAccountSession,
        server: &MockServer,
        account: &AuthenticatedAccount,
        mut recovery: HistoryRecoveryFuture,
        fixture: BackupSwitchFixture<'_>,
    ) -> matrix_workspace_core::HistoryRecoveryOutcome {
        use std::{sync::mpsc, time::Duration};
        use tokio::{sync::Notify, time::timeout};

        let second_server = matrix_homeserver().await;
        let second_session = login_for_recovery(&second_server, session).await;
        assert_eq!(account.user_id(), second_session.user_id());
        assert_ne!(account.homeserver(), second_session.homeserver());
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(fixture.directory)
            .mount(&second_server)
            .await;
        // Both homeservers use the same Matrix IDs and ciphertext. The
        // restored key must still be stored only for the originating server.
        Mock::given(method("GET"))
            .and(path(fixture.history_endpoint))
            .respond_with(fixture.encrypted_history)
            .expect(1)
            .mount(&second_server)
            .await;
        session.activate_account(account.clone()).await.unwrap();

        let requested = Arc::new(Notify::new());
        let received = requested.clone();
        let (release, gate) = mpsc::channel();
        let gate = Mutex::new(gate);
        let limit = Duration::from_secs(10);
        let paused = Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/room_keys/version"))
            .respond_with(move |_: &wiremock::Request| {
                received.notify_one();
                // Wiremock serves this request on the original homeserver's
                // own thread. The other server can activate before we answer.
                if gate.lock().unwrap().recv_timeout(limit).is_err() {
                    return ResponseTemplate::new(503);
                }
                ResponseTemplate::new(200).set_body_json(fixture.version.clone())
            })
            .expect(1)
            .mount_as_scoped(server)
            .await;
        tokio::select! {
            started = timeout(limit, requested.notified()) => started.expect("recovery should contact the original homeserver"),
            _ = &mut recovery => panic!("recovery completed before the backup was released"),
        }
        assert_eq!(
            session
                .activate_account(second_session.clone())
                .await
                .unwrap(),
            second_session
        );
        release.send(()).unwrap();
        let result = timeout(limit, recovery).await.unwrap().unwrap();
        drop(paused);

        session
            .load_room_directory(second_session.clone())
            .await
            .unwrap();
        let history = session
            .load_room_history(
                second_session,
                fixture.room_id.to_owned(),
                RoomHistoryRequest::Refresh,
            )
            .await
            .unwrap();
        assert!(history.timeline.has_unavailable_encrypted_events);
        assert!(history.timeline.messages.is_empty());
        session.activate_account(account.clone()).await.unwrap();
        result
    }

    async fn login_for_recovery(
        server: &MockServer,
        session: &MatrixAccountSession,
    ) -> AuthenticatedAccount {
        mock_login(server, 200, successful_login()).await;
        session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn creates_an_invite_only_channel_with_encryption_in_the_initial_state() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = session.authenticate(request).await.expect("mock login");
        assert_eq!(
            session.create_channel(account.clone(), "  ".into()).await,
            Err(ChannelCreationError::MissingName),
        );

        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/createRoom"))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "name": "Project planning",
                "preset": "private_chat",
                "initial_state": [{
                    "type": "m.room.encryption",
                    "state_key": "",
                    "content": {"algorithm": "m.megolm.v1.aes-sha2"}
                }]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "room_id": "!planning:example.org"
            })))
            .expect(1)
            .mount(&server)
            .await;

        let channel = session
            .create_channel(account, "  Project planning  ".into())
            .await
            .expect("create encrypted channel");
        assert_eq!(channel.id, "!planning:example.org");
        assert_eq!(channel.name, "Project planning");
        assert_eq!(channel.kind, matrix_workspace_core::RoomKind::Channel);
    }

    #[tokio::test]
    async fn creates_one_encrypted_group_and_preserves_existing_direct_conversations() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = session.authenticate(request).await.expect("mock login");
        for (peers, error) in [
            (
                vec!["@bob:example.org", "@bob:example.org"],
                GroupCreationError::MissingPeers,
            ),
            (
                vec!["@bob:example.org", "@alice:example.org"],
                GroupCreationError::OwnAccount,
            ),
            (
                vec!["@bob:example.org", "invalid address"],
                GroupCreationError::InvalidUserId,
            ),
        ] {
            assert_eq!(
                session
                    .create_group(
                        account.clone(),
                        peers.into_iter().map(str::to_owned).collect()
                    )
                    .await,
                Err(error),
            );
        }

        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/createRoom"))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "invite": ["@bob:example.org", "@sam:example.org"],
                "is_direct": true,
                "preset": "private_chat",
                "initial_state": [{
                    "type": "m.room.encryption",
                    "state_key": "",
                    "content": {"algorithm": "m.megolm.v1.aes-sha2"}
                }]
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "room_id": "!group:example.org"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let direct_path = r"/_matrix/client/v3/user/.*alice.*/account_data/m\.direct";
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(direct_path))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "@bob:example.org": ["!existing:example.org"],
            })))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(wiremock::matchers::path_regex(direct_path))
            .and(wiremock::matchers::body_json(serde_json::json!({
                "@bob:example.org": ["!existing:example.org", "!group:example.org"],
                "@sam:example.org": ["!group:example.org"],
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;

        let group = session
            .create_group(
                account.clone(),
                vec![
                    "@sam:example.org".into(),
                    "@bob:example.org".into(),
                    "@sam:example.org".into(),
                ],
            )
            .await
            .expect("create encrypted group");
        assert_eq!(group.id, "!group:example.org");
        assert_eq!(group.name, "bob, sam");
        assert_eq!(group.kind, matrix_workspace_core::RoomKind::Group);

        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "next_batch":"direct-members-without-counts",
                    "account_data":{"events":[
                        {"type":"m.direct","content":{"@bob:example.org":["!group:example.org","!existing:example.org"]}}
                    ]},
                    "rooms":{"join":{
                        "!group:example.org":{"state":{"events":[
                            {"type":"m.room.member","state_key":"@alice:example.org","sender":"@alice:example.org","origin_server_ts":12345,"event_id":"$alice","content":{"membership":"join"}},
                            {"type":"m.room.member","state_key":"@bob:example.org","sender":"@bob:example.org","origin_server_ts":12345,"event_id":"$bob","content":{"membership":"join"}}
                        ]}},
                        "!existing:example.org":{"state":{"events":[
                            {"type":"m.room.name","state_key":"","sender":"@bob:example.org","origin_server_ts":12345,"event_id":"$existing-name","content":{"name":"Bob"}}
                        ]}}
                    }}
                }"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*group.*/members$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"chunk":[
                    {"type":"m.room.member","room_id":"!group:example.org","state_key":"@alice:example.org","sender":"@alice:example.org","origin_server_ts":12345,"event_id":"$alice","content":{"membership":"join"}},
                    {"type":"m.room.member","room_id":"!group:example.org","state_key":"@bob:example.org","sender":"@bob:example.org","origin_server_ts":12345,"event_id":"$bob","content":{"membership":"join"}},
                    {"type":"m.room.member","room_id":"!group:example.org","state_key":"@sam:example.org","sender":"@sam:example.org","origin_server_ts":12345,"event_id":"$sam","content":{"membership":"join"}}
                ]}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        let directory = session
            .load_room_directory(account.clone())
            .await
            .expect("project member state");
        let projected_group = directory
            .joined
            .iter()
            .find(|room| room.id == "!group:example.org")
            .unwrap();
        assert_eq!(projected_group.kind, matrix_workspace_core::RoomKind::Group);
        assert_eq!(projected_group.name, "bob, sam");
        assert_eq!(
            session
                .open_direct_chat(account, "@bob:example.org".into())
                .await
                .expect("open the one-to-one room")
                .id,
            "!existing:example.org",
        );
    }

    #[tokio::test]
    async fn resolves_the_alias_joins_by_id_and_reuses_the_membership() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = session.authenticate(request).await.expect("mock login");
        assert_eq!(
            session
                .join_channel(account.clone(), "https://example.org".into())
                .await,
            Err(ChannelJoinError::InvalidAddress),
        );

        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/directory/room/.*support.*",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "room_id": "!support:example.org",
                "servers": ["example.org"],
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/join/.*support.*",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "room_id": "!support:example.org"
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/rooms/.*support.*/state/m\.room\.create/?$",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "room_version": "11"
            })))
            .mount(&server)
            .await;

        let channel = session
            .join_channel(account.clone(), " #support:example.org ".into())
            .await
            .expect("join the result of resolving the address");
        assert_eq!(channel.id, "!support:example.org");
        assert_eq!(
            session
                .join_channel(account, channel.id.clone())
                .await
                .expect("reuse joined room")
                .id,
            channel.id,
        );
        let requests = server.received_requests().await.expect("record requests");
        let join = requests
            .iter()
            .find(|request| request.url.path().contains("/join/"))
            .unwrap();
        assert!(join.url.path().contains("support"));
        assert!(join.url.query_pairs().any(|(key, value)| {
            matches!(key.as_ref(), "via" | "server_name") && value == "example.org"
        }));
    }

    #[tokio::test]
    async fn reads_joined_channels_direct_messages_and_recent_text_for_the_account() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = session.authenticate(request).await.expect("mock login");
        let wrong_account = AuthenticatedAccount::new("@bob:example.org".into(), server.uri());
        assert_eq!(
            session.load_room_directory(wrong_account.clone()).await,
            Err(RoomDirectoryError::SessionChanged),
        );
        assert_eq!(
            session.load_room_directory(account.clone()).await,
            Err(RoomDirectoryError::Unavailable),
        );

        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(wiremock::matchers::header(
                "authorization",
                "Bearer synthetic-access-token",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "next_batch":"channels",
                    "account_data":{"events":[
                        {"type":"m.direct","content":{"@bob:example.org":["!direct:example.org"]}}
                    ]},
                    "rooms":{"join":{
                        "!zebra:example.org":{
                            "state":{"events":[
                                {"type":"m.room.create","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$create","content":{"room_version":"11"}},
                                {"type":"m.room.power_levels","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$levels","content":{"users":{"@alice:example.org":100},"notifications":{"room":50}}},
                                {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$zebra","content":{"name":"Zebra"}},
                                {"type":"m.room.topic","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$topic","content":{"topic":"Planning"}},
                                {"type":"m.room.member","state_key":"@alice:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$zebra-member","content":{"membership":"join","displayname":"Alice Chen","avatar_url":"mxc://example.org/author-photo"}}
                            ]},
                            "account_data":{"events":[
                                {"type":"m.fully_read","content":{"event_id":"$old"}}
                            ]},
                            "unread_notifications":{"notification_count":3}
                        },
                        "!apple:example.org":{
                            "state":{"events":[
                                {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$apple","content":{"name":"Apple"}}
                            ]}
                        },
                        "!direct:example.org":{
                            "summary":{"m.joined_member_count":2,"m.invited_member_count":0},
                            "state":{"events":[
                                {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$direct","content":{"name":"Sam"}},
                                {"type":"m.room.member","state_key":"@alice:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$own-dm","content":{"membership":"join","avatar_url":"mxc://example.org/own-avatar"}},
                                {"type":"m.room.member","state_key":"@bob:example.org","sender":"@bob:example.org","origin_server_ts":0,"event_id":"$peer-dm","content":{"membership":"join","avatar_url":"mxc://example.org/dm-peer"}}
                            ]}
                        },
                        "!space:example.org":{
                            "state":{"events":[
                                {"type":"m.room.create","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$space","content":{"creator":"@alice:example.org","room_version":"10","type":"m.space"}},
                                {"type":"m.room.name","state_key":"","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$space-name","content":{"name":"Engineering"}},
                                {"type":"m.space.child","state_key":"!apple:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$child-apple","content":{"via":["example.org"],"order":"B"}},
                                {"type":"m.space.child","state_key":"!zebra:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$child-zebra","content":{"via":["example.org"],"order":"A"}},
                                {"type":"m.space.child","state_key":"!direct:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$cleared","content":{}},
                                {"type":"m.space.child","state_key":"!missing:example.org","sender":"@alice:example.org","origin_server_ts":0,"event_id":"$unjoined","content":{"via":["example.org"]}}
                            ]}
                        }
                    },"invite":{
                        "!invite:example.org":{"invite_state":{"events":[
                            {"type":"m.room.name","state_key":"","sender":"@bob:example.org","content":{"name":"Launch invite"}},
                            {"type":"m.room.member","state_key":"@alice:example.org","sender":"@bob:example.org","content":{"membership":"invite"}}
                        ]}}
                    }}
                }"#,
                "application/json",
            ))
            .mount(&server)
            .await;

        let directory = session
            .load_room_directory(account.clone())
            .await
            .expect("SDK should project the joined conversations and invitations");
        assert_eq!(
            directory.invitations,
            vec![matrix_workspace_core::RoomInvitation {
                room_id: "!invite:example.org".into(),
                name: "Launch invite".into(),
                inviter: Some("@bob:example.org".into()),
            }],
        );
        assert_eq!(
            directory.spaces,
            vec![matrix_workspace_core::MatrixSpace {
                id: "!space:example.org".into(),
                name: "Engineering".into(),
                child_ids: vec!["!zebra:example.org".into(), "!apple:example.org".into()],
            }],
        );
        let rooms = directory.joined;
        assert_eq!(rooms.len(), 3);
        assert_eq!(rooms[0].name, "Apple");
        assert_eq!(rooms[0].kind, matrix_workspace_core::RoomKind::Channel);
        assert_eq!(rooms[1].id, "!direct:example.org");
        assert_eq!(rooms[1].kind, matrix_workspace_core::RoomKind::Direct);
        assert_eq!(
            rooms[1].direct_peer_avatar().map(MemberAvatar::as_mxc),
            Some("mxc://example.org/dm-peer")
        );
        assert!(rooms[2].direct_peer_avatar().is_none());
        assert_eq!(rooms[2].id, "!zebra:example.org");
        assert_eq!(rooms[2].name, "Zebra");
        assert_eq!(rooms[2].topic, "Planning");
        assert_eq!(rooms[2].read_state.unread_count, 3);
        assert_eq!(rooms[2].read_state.marker.as_deref(), Some("$old"));
        Mock::given(method("POST"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/rooms/.*zebra.*/read_markers$",
            ))
            .and(wiremock::matchers::body_json(serde_json::json!({
                "m.fully_read": "$new",
                "m.read.private": "$new"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .expect(1)
            .mount(&server)
            .await;
        session
            .mark_room_read(account.clone(), "!zebra:example.org".into(), "$new".into())
            .await
            .expect("write the fully-read marker and private receipt");
        assert!(rooms.iter().all(|room| room.messages.is_empty()));
        assert_eq!(
            session
                .open_direct_chat(account.clone(), "@bob:example.org".into())
                .await
                .expect("reuse the SDK's existing DM")
                .id,
            "!direct:example.org",
        );
        assert_eq!(
            session
                .open_direct_chat(account.clone(), "invalid target".into())
                .await,
            Err(DirectChatError::InvalidUserId),
        );
        let requests = server.received_requests().await.expect("record requests");
        let filter = requests
            .iter()
            .rev()
            .find(|request| request.url.path() == "/_matrix/client/v3/sync")
            .expect("authenticated sync request")
            .url
            .query_pairs()
            .find_map(|(key, value)| (key == "filter").then_some(value))
            .expect("sync should carry its metadata filter");
        let filter: serde_json::Value = serde_json::from_str(&filter).expect("sync filter JSON");
        assert_eq!(filter["room"]["timeline"]["types"], serde_json::json!([]));

        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(wiremock::matchers::query_param("since", "channels"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"next_batch":"updated-direct","account_data":{"events":[
                    {"type":"m.direct","content":{"@bob:example.org":["!direct:example.org"]}}
                ]}}"#,
                "application/json",
            ))
            .with_priority(1)
            .expect(1)
            .mount(&server)
            .await;
        let updated_directory = session
            .sync_room_updates(account.clone())
            .await
            .expect("sync should register an account data event")
            .directory
            .expect("m.direct updates the room directory without a membership change");
        assert!(
            updated_directory
                .joined
                .iter()
                .any(|room| room.kind == matrix_workspace_core::RoomKind::Direct)
        );

        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(wiremock::matchers::query_param("since", "updated-direct"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "next_batch":"updated-name",
                    "rooms":{"join":{
                        "!zebra:example.org":{
                            "timeline":{"limited":true,"prev_batch":"earlier-name","events":[
                                {"type":"m.room.name","state_key":"","sender":"@alice:example.org",
                                 "origin_server_ts":12345,"event_id":"$new-name","content":{"name":"New name"}}
                            ]},
                            "ephemeral":{"events":[
                                {"type":"m.typing","content":{"user_ids":["@alice:example.org","@bob:example.org","@bob:example.org"]}},
                                {"type":"m.receipt","content":{"$channel":{"m.read":{"@bob:example.org":{"ts":3}}}}}
                            ]}
                        },
                        "!direct:example.org":{
                            "ephemeral":{"events":[{"type":"m.receipt","content":{
                                "$first":{"m.read":{"@bob:example.org":{"ts":4},"@alice:example.org":{"ts":4}},
                                          "m.read.private":{"@alice:example.org":{"ts":5}}},
                                "$thread":{"m.read":{"@bob:example.org":{"ts":8,"thread_id":"$root"}}}
                            }}]}
                        }
                    }}
                }"#,
                "application/json",
            ))
            .with_priority(1)
            .expect(1)
            .mount(&server)
            .await;
        let updated = session
            .sync_room_updates(account.clone())
            .await
            .expect("sync should register the room name and typing activity");
        assert_eq!(updated.history_gaps, ["!zebra:example.org"]);
        let updated_directory = updated
            .directory
            .expect("room state in the timeline updates the sidebar without a membership change");
        assert!(
            updated_directory
                .joined
                .iter()
                .any(|room| { room.id == "!zebra:example.org" && room.name == "New name" })
        );
        assert_eq!(updated.typing_updates.len(), 1);
        assert_eq!(updated.typing_updates[0].room_id, "!zebra:example.org");
        assert_eq!(updated.typing_updates[0].participant_count, 1);
        assert_eq!(updated.typing_updates[0].participant_labels, ["bob"]);
        assert_eq!(updated.timelines.len(), 1);
        assert_eq!(updated.timelines[0].room_id, "!direct:example.org");
        let public = &updated.timelines[0].timeline.public_receipts;
        assert_eq!(public.len(), 1);
        assert_eq!(public[0].event_id, "$first");
        assert_eq!(public[0].reader_label, "bob");
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(wiremock::matchers::query_param("since", "updated-name"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "next_batch":"main-receipt", "rooms":{"join":{"!direct:example.org":{
                    "state":{"events":[{"type":"m.room.member","state_key":"@bob:example.org",
                        "sender":"@bob:example.org","origin_server_ts":9,"event_id":"$peer-dm-new",
                        "content":{"membership":"join","avatar_url":"mxc://example.org/dm-peer-new"}}]},
                    "ephemeral":{"events":[{"type":"m.receipt","content":{
                        "$second":{"m.read":{"@bob:example.org":{"ts":9,"thread_id":"main"}}}
                    }}]}
                }}}
            })))
            .with_priority(1)
            .expect(1)
            .mount(&server)
            .await;
        let live = session.sync_room_updates(account.clone()).await.unwrap();
        assert_eq!(
            live.directory
                .as_ref()
                .and_then(|directory| directory
                    .joined
                    .iter()
                    .find(|room| room.id == "!direct:example.org"))
                .and_then(|room| room.direct_peer_avatar())
                .map(MemberAvatar::as_mxc),
            Some("mxc://example.org/dm-peer-new"),
        );
        let latest = &live.timelines[0].timeline.public_receipts;
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].event_id, "$second");
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*direct.*/messages$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "start":"recent", "chunk":[
                    {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":8,"event_id":"$second","content":{"msgtype":"m.text","body":"Synthetic newer message"}},
                    {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":3,"event_id":"$first","content":{"msgtype":"m.text","body":"Synthetic earlier message"}}
                ]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let direct_history = session
            .load_room_history(
                account.clone(),
                "!direct:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .unwrap();
        assert_eq!(&direct_history.timeline.public_receipts, latest);
        for (typing, content) in [
            (true, serde_json::json!({"typing":true,"timeout":4000})),
            (false, serde_json::json!({"typing":false})),
        ] {
            Mock::given(method("PUT"))
                .and(wiremock::matchers::path_regex(
                    r"/_matrix/client/v3/rooms/.*zebra.*/typing/.*alice.*$",
                ))
                .and(wiremock::matchers::body_json(content))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
                .expect(1)
                .mount(&server)
                .await;
            session
                .set_typing(account.clone(), "!zebra:example.org".into(), typing)
                .await
                .expect("send short-lived typing status");
        }

        assert!(matches!(
            session
                .load_room_history(
                    account.clone(),
                    "!space:example.org".into(),
                    RoomHistoryRequest::Recent
                )
                .await,
            Err(RoomHistoryError::RoomUnavailable),
        ));
        let pagination_sync = Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/sync"))
            .and(wiremock::matchers::query_param("since", "main-receipt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "next_batch":"history-sync", "rooms":{"join":{
                    "!zebra:example.org":{"timeline":{"limited":true,"prev_batch":"older-position","events":[
                        {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":60000,
                         "event_id":"$old","content":{"msgtype":"m.text","body":"First synthetic message"}}
                    ]}}
                }}
            })))
            .with_priority(1)
            .expect(1)
            .mount_as_scoped(&server)
            .await;
        session.sync_room_updates(account.clone()).await.unwrap();
        drop(pagination_sync);

        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*zebra.*/messages$"))
            .and(wiremock::matchers::query_param("dir", "b"))
            .and(wiremock::matchers::query_param("limit", "30"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{
                    "start":"newest",
                    "end":"older-position",
                    "chunk":[
                        {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":120000,"room_id":"!zebra:example.org","event_id":"$new","content":{"msgtype":"m.text","body":"Newer synthetic message","format":"org.matrix.custom.html","formatted_body":"<strong>Newer synthetic message</strong><img src=\"https://example.org/tracker\">"}},
                        {"type":"m.reaction","sender":"@alice:example.org","origin_server_ts":121000,"room_id":"!zebra:example.org","event_id":"$recent-reaction","content":{"m.relates_to":{"rel_type":"m.annotation","event_id":"$new","key":"✅"}}},
                        {"type":"m.room.encrypted","sender":"@alice:example.org","origin_server_ts":90000,"room_id":"!zebra:example.org","event_id":"$encrypted","content":{"algorithm":"m.megolm.v1.aes-sha2","ciphertext":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","session_id":"fixture-only","sender_key":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","device_id":"TESTDEVICE"}},
                        {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":60000,"room_id":"!zebra:example.org","event_id":"$old","content":{"msgtype":"m.text","body":"First synthetic message"}},
                        {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":60000,"room_id":"!zebra:example.org","event_id":"$old","content":{"msgtype":"m.text","body":"First synthetic message"}}
                    ]
                }"#,
                "application/json",
            ))
            .expect(1)
            .mount(&server)
            .await;
        let history = session
            .load_room_history(
                account.clone(),
                "!zebra:example.org".into(),
                RoomHistoryRequest::Recent,
            )
            .await
            .expect("SDK should return recent text");
        assert_eq!(history.previous.as_deref(), Some("$old"));
        let history = history.timeline;
        assert!(history.has_unavailable_encrypted_events);
        assert_eq!(history.messages.len(), 2);
        assert_eq!(history.messages[0].body(), "First synthetic message");
        assert_eq!(history.messages[0].sender, "@alice:example.org");
        assert_eq!(history.messages[0].author_label(), "Alice Chen");
        let photo = history.messages[0]
            .author_avatar()
            .cloned()
            .expect("cached member avatar");
        assert_eq!(photo.as_mxc(), "mxc://example.org/author-photo");
        assert_eq!(history.messages[1].author_avatar(), Some(&photo));
        assert!(matches!(
            session
                .load_member_avatar(wrong_account, "!zebra:example.org".into(), photo.clone())
                .await,
            Err(ProfileError::AccountUnavailable)
        ));
        assert!(matches!(
            session
                .load_member_avatar(
                    account.clone(),
                    "!unjoined:example.org".into(),
                    photo.clone()
                )
                .await,
            Err(ProfileError::PermissionDenied)
        ));
        Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v1/media/thumbnail/example.org/author-photo",
            ))
            .and(wiremock::matchers::header(
                "authorization",
                "Bearer synthetic-access-token",
            ))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(b"synthetic thumbnail bytes".as_slice(), "image/png"),
            )
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            session
                .load_member_avatar(account.clone(), "!zebra:example.org".into(), photo)
                .await,
            Ok(matrix_workspace_core::ProfilePicture::Thumbnail(bytes)) if bytes == b"synthetic thumbnail bytes"
        ));
        assert_eq!(history.messages[0].timestamp.full(), "1970-01-01 00:01 UTC");
        assert_eq!(history.messages[0].timestamp.compact(), "00:01");
        assert_eq!(history.messages[1].body(), "Newer synthetic message");
        assert_eq!(
            history.messages[1].formatted_body().map(|body| body.html()),
            Some("<strong>Newer synthetic message</strong>"),
        );
        assert_eq!(history.reactions.len(), 1);
        assert_eq!(history.reactions[0].target_id, "$new");
        assert_eq!(history.reactions[0].reactor_label(), "Alice Chen");

        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*zebra.*/messages$"))
            .and(wiremock::matchers::query_param("dir", "b"))
            .and(wiremock::matchers::query_param("from", "older-position"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"start":"older-position","chunk":[
                    {"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":30000,"room_id":"!zebra:example.org","event_id":"$earlier","content":{"msgtype":"m.text","body":"Earlier synthetic message"}}
                ]}"#,
                "application/json",
            ))
            .with_priority(1)
            .expect(1)
            .mount(&server)
            .await;
        let earlier = session
            .load_room_history(
                account.clone(),
                "!zebra:example.org".into(),
                RoomHistoryRequest::Before("$old".into()),
            )
            .await
            .expect("SDK should continue from the event at the page edge");
        assert!(earlier.previous.is_none());
        assert_eq!(earlier.timeline.messages[0].id, "$earlier");
        assert_eq!(earlier.timeline.messages.len(), 1);

        let request = OutgoingText::new(
            "!zebra:example.org".into(),
            "**Send 🌍**\nSecond line".into(),
        )
        .expect("nonempty synthetic text");
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/rooms/.*zebra.*/state/m\.room\.encryption/?$",
            ))
            .respond_with(ResponseTemplate::new(404).set_body_raw(
                r#"{"errcode":"M_NOT_FOUND","error":"Room is not encrypted"}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        let transaction_match = format!(
            r"/_matrix/client/v3/rooms/.*zebra.*/send/m\.room\.message/{}$",
            request.transaction_id()
        );
        Mock::given(method("PUT"))
            .and(wiremock::matchers::path_regex(transaction_match))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "msgtype": "m.text",
                "body": "**Send 🌍**\nSecond line",
                "format": "org.matrix.custom.html",
                "formatted_body": "<strong>Send 🌍</strong><br>\nSecond line",
                "m.mentions": {},
            })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"event_id":"$sent"}"#, "application/json"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let sent = session
            .send_text(account.clone(), request)
            .await
            .expect("SDK should send the text");
        assert_eq!(sent.id, "$sent");
        assert_eq!(sent.body(), "**Send 🌍**\nSecond line");
        assert!(
            sent.formatted_body()
                .is_some_and(|body| body.html().contains("<strong>Send 🌍</strong>"))
        );

        let reply = OutgoingText::from_draft(
            "!zebra:example.org".into(),
            ConversationDraft::new("Acknowledged".into(), Some("$new".into())),
        )
        .unwrap();
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*zebra.*/event/.*new$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"type":"m.room.message","sender":"@alice:example.org","origin_server_ts":120000,"room_id":"!zebra:example.org","event_id":"$new","content":{"msgtype":"m.text","body":"Newer synthetic message"}}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        Mock::given(method("PUT"))
            .and(wiremock::matchers::path_regex(format!(
                r"/_matrix/client/v3/rooms/.*zebra.*/send/m\.room\.message/{}$",
                reply.transaction_id()
            )))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "msgtype": "m.text",
                "m.relates_to": { "m.in_reply_to": { "event_id": "$new" } }
            })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"event_id":"$direct-reply"}"#, "application/json"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let sent_reply = session.send_text(account.clone(), reply).await.unwrap();
        assert_eq!(sent_reply.reply_to(), Some("$new"));
        assert_eq!(sent_reply.body(), "Acknowledged");

        let threaded = OutgoingText::for_destination(
            "!zebra:example.org".into(),
            ConversationDraft::new("In the thread".into(), None),
            Some(matrix_workspace_core::ThreadReplyTarget {
                root_id: "$old".into(),
                latest_id: "$new".into(),
            }),
        )
        .unwrap();
        Mock::given(method("PUT"))
            .and(wiremock::matchers::path_regex(format!(
                r"/_matrix/client/v3/rooms/.*zebra.*/send/m\.room\.message/{}$",
                threaded.transaction_id()
            )))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "msgtype":"m.text",
                "body":"In the thread",
                "m.relates_to":{
                    "rel_type":"m.thread",
                    "event_id":"$old",
                    "m.in_reply_to":{"event_id":"$new"},
                    "is_falling_back":true
                }
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "event_id":"$thread-reply"
            })))
            .expect(1)
            .mount(&server)
            .await;
        let sent = session.send_text(account.clone(), threaded).await.unwrap();
        assert_eq!(sent.thread_root(), Some("$old"));
        assert_eq!(sent.reply_to(), None);

        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(r"/_matrix/client/v3/rooms/.*zebra.*/members$"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(r#"{"chunk":[
                {"type":"m.room.member","state_key":"@alice:example.org","sender":"@alice:example.org","origin_server_ts":1,"event_id":"$self-member","room_id":"!zebra:example.org","content":{"membership":"join"}},
                {"type":"m.room.member","state_key":"@bob:example.org","sender":"@bob:example.org","origin_server_ts":1,"event_id":"$peer-member","room_id":"!zebra:example.org","content":{"membership":"join","displayname":"Bob Chen"}},
                {"type":"m.room.member","state_key":"@outside:example.org","sender":"@alice:example.org","origin_server_ts":1,"event_id":"$invite-member","room_id":"!zebra:example.org","content":{"membership":"invite"}}
            ]}"#, "application/json"))
            .expect(1)
            .mount(&server)
            .await;
        let targets = session
            .load_room_mention_targets(account.clone(), "!zebra:example.org".into())
            .await
            .unwrap();
        assert!(targets.can_mention_room);
        let members = targets.members;
        assert_eq!(members.len(), 1);
        assert_eq!(
            (members[0].user_id(), members[0].label()),
            ("@bob:example.org", "Bob Chen")
        );
        let bob = matrix_workspace_core::MessageMention::user_markdown(&members[0]);
        let room = matrix_workspace_core::MessageMention::room_markdown("!zebra:example.org");
        let body = format!(
            "{bob} and {bob}. {room} [@Invited](https://matrix.to/#/@outside:example.org)\n\n`[@Unrelated](https://matrix.to/#/@other:example.org)`"
        );
        let request = OutgoingText::new("!zebra:example.org".into(), body.clone()).unwrap();
        Mock::given(method("PUT"))
            .and(wiremock::matchers::path_regex(format!(
                r"/_matrix/client/v3/rooms/.*zebra.*/send/m\.room\.message/{}$",
                request.transaction_id()
            )))
            .and(wiremock::matchers::body_partial_json(serde_json::json!({
                "body": body,
                "m.mentions": {"user_ids":["@bob:example.org"],"room":true},
            })))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"event_id":"$mention"}"#, "application/json"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let mentioned = session.send_text(account.clone(), request).await.unwrap();
        assert_eq!(mentioned.id, "$mention");
        assert!(
            mentioned
                .formatted_body()
                .unwrap()
                .html()
                .contains("@Bob Chen</a>")
        );

        // Generate disposable encrypted media with the SDK, and serve it back
        // only through the authenticated Matrix media endpoint.
        let payload = b"synthetic raster payload";
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v1/media/config"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"m.upload.size":1048576}"#, "application/json"),
            )
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/media/(r0|v3)/upload$",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"content_uri":"mxc://example.org/encrypted-fixture"}"#,
                "application/json",
            ))
            .expect(1)
            .mount(&server)
            .await;
        let client = active_client(&session.authenticated_client, &account).unwrap();
        let encrypted_file = client
            .upload_encrypted_file(&mut std::io::Cursor::new(payload))
            .await;
        let requests = server.received_requests().await.unwrap();
        let encrypted_file = encrypted_file.unwrap_or_else(|error| {
            let paths: Vec<_> = requests.iter().map(|request| request.url.path()).collect();
            panic!("fixture upload failed: {error}; requested paths: {paths:?}");
        });
        let ciphertext = requests
            .into_iter()
            .find(|request| {
                let path = request.url.path();
                path.starts_with("/_matrix/media/") && path.ends_with("/upload")
            })
            .unwrap()
            .body;
        assert_ne!(ciphertext, payload);
        Mock::given(method("GET"))
            .and(wiremock::matchers::path_regex(
                r"/_matrix/client/v3/rooms/.*zebra.*/event/.*encrypted-image$",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "type": "m.room.message",
                "sender": "@alice:example.org",
                "origin_server_ts": 125000,
                "event_id": "$encrypted-image",
                "room_id": "!zebra:example.org",
                "content": {
                    "msgtype": "m.image",
                    "body": "synthetic.png",
                    "file": encrypted_file,
                    "info": { "size": payload.len() }
                }
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(
                "/_matrix/client/v1/media/download/example.org/encrypted-fixture",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(ciphertext))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            session
                .download_attachment(
                    account,
                    "!zebra:example.org".into(),
                    "$encrypted-image".into()
                )
                .await
                .unwrap(),
            payload
        );
    }

    #[tokio::test]
    #[ignore = "uses an isolated entry in the operating-system credential store and a second process"]
    async fn restores_the_same_sdk_store_after_a_process_restart() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let (service, account) = isolated_keyring_identity();
        let homeserver = format!("{}/", server.uri());
        let key = account_id(&homeserver, "@alice:example.org");
        let secure_entry = format!("{account}.account.{key}");
        let index_entry = format!("{account}.{SESSION_INDEX_KEY}");
        let _cleanup = KeyringCleanup([secure_entry, index_entry].map(|entry| {
            keyring::Entry::new(&service, &entry).expect("open isolated verification credential")
        }));
        let persistence = NativeSessionPersistence::with_keyring(
            directory.path().into(),
            service.clone(),
            account.clone(),
        );
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");

        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let active = session
            .authenticate(request)
            .await
            .expect("mock login should persist before restart");
        let draft = process_restart_draft();
        session
            .save_draft(active, "!room:example.org".into(), draft.clone())
            .await
            .unwrap();
        let record = persistence.load().await.unwrap().unwrap();
        let sealed = persistence
            .read_draft_bytes(record.store_id(), "!room:example.org")
            .await
            .unwrap()
            .unwrap();
        assert!(
            !sealed
                .windows(draft.text.len())
                .any(|part| part == draft.text.as_bytes())
        );
        drop(session);

        let data_root = directory.path().to_owned();
        // Keep servicing the fixture while the child proves online restoration.
        let status = tokio::task::spawn_blocking(move || {
            Command::new(env::current_exe().expect("locate Matrix test executable"))
                .arg("matrix_account_session::tests::restore_saved_session_in_fresh_process")
                .arg("--exact")
                .arg("--ignored")
                .arg("--nocapture")
                .env("MATRIX_TEST_DATA_ROOT", data_root)
                .env("MATRIX_TEST_KEYRING_SERVICE", service)
                .env("MATRIX_TEST_KEYRING_ACCOUNT", account)
                .status()
                .expect("start fresh Matrix restore test process")
        })
        .await
        .expect("join Matrix restore worker");

        assert!(status.success(), "fresh restore process should succeed");
        assert!(
            server
                .received_requests()
                .await
                .unwrap()
                .iter()
                .any(|request| { request.url.path() == "/_matrix/client/v3/account/whoami" })
        );
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[test]
    #[ignore = "helper for the process-restart integration test"]
    fn restore_saved_session_in_fresh_process() {
        let Some(data_root) = env::var_os("MATRIX_TEST_DATA_ROOT") else {
            return;
        };
        let service = env::var("MATRIX_TEST_KEYRING_SERVICE")
            .expect("restart test should provide a synthetic service name");
        let account = env::var("MATRIX_TEST_KEYRING_ACCOUNT")
            .expect("restart test should provide a synthetic account name");
        let persistence =
            NativeSessionPersistence::with_keyring(data_root.into(), service, account);
        let runtime = tokio::runtime::Runtime::new().expect("start restore runtime");

        let session = MatrixAccountSession::with_native_persistence(persistence);
        let restored = runtime
            .block_on(session.restore())
            .expect("saved session should restore in a fresh process")
            .expect("saved session should exist in a fresh process");
        assert_eq!(restored.user_id(), "@alice:example.org");
        let client = session.authenticated_client.lock().unwrap();
        assert_eq!(
            client
                .as_ref()
                .and_then(|active| active.client().device_id())
                .map(|device| device.as_str()),
            Some("TESTDEVICE"),
        );
        drop(client);
        assert_eq!(
            runtime
                .block_on(session.load_draft(restored, "!room:example.org".into()))
                .unwrap(),
            Some(process_restart_draft())
        );
    }

    fn process_restart_draft() -> ConversationDraft {
        ConversationDraft::new(
            "Synthetic secure-storage restart draft".into(),
            Some("$parent".into()),
        )
    }

    #[tokio::test]
    async fn maps_forbidden_without_persisting_the_server_message() {
        let server = matrix_homeserver().await;
        mock_login(
            &server,
            403,
            r#"{"errcode":"M_FORBIDDEN","error":"server-specific detail"}"#,
        )
        .await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let session = MatrixAccountSession::with_native_persistence(NativeSessionPersistence::new(
            directory.path().into(),
            secrets.clone(),
        ));
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");

        assert_eq!(
            session.authenticate(request).await,
            Err(PasswordSignInError::InvalidCredentials),
        );
        assert!(secrets.is_empty());
    }

    #[tokio::test]
    async fn missing_and_corrupt_records_fail_safely() {
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence.clone())
                .restore()
                .await,
            Ok(None),
        );

        secrets.save(LEGACY_SESSION_KEY, &[1, 2, 3]).unwrap();
        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence)
                .restore()
                .await,
            Err(SessionRestoreError::CorruptSession),
        );
    }

    #[tokio::test]
    async fn does_not_replace_a_corrupt_record_during_sign_in() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let corrupt_record = vec![1, 2, 3];
        secrets.save(LEGACY_SESSION_KEY, &corrupt_record).unwrap();
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");

        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence)
                .authenticate(request)
                .await,
            Err(PasswordSignInError::Unexpected),
        );
        assert_eq!(
            secrets.load(LEGACY_SESSION_KEY).unwrap().as_ref(),
            Some(&corrupt_record),
        );
        assert!(!directory.path().join("matrix-sdk").exists());
    }

    #[tokio::test]
    async fn restores_only_the_saved_accounts_thumbnail_and_purges_its_old_store() {
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let saved_account = |homeserver: &str, device_id: &str| {
            SessionRecord::for_account(
                homeserver.into(),
                matrix_sdk::authentication::matrix::MatrixSession {
                    meta: matrix_sdk::SessionMeta {
                        user_id: "@alice:example.org".try_into().unwrap(),
                        device_id: device_id.into(),
                    },
                    tokens: matrix_sdk::SessionTokens {
                        access_token: "synthetic-thumbnail-session".into(),
                        refresh_token: None,
                    },
                },
                None,
            )
            .unwrap()
        };
        let original = saved_account("https://first.example.org/", "FIRST");
        let other = saved_account("https://second.example.org/", "SECOND");
        let original = persistence.save(original).await.unwrap();
        let other = persistence.save(other).await.unwrap();
        let profile = MatrixAccountSession::with_native_persistence(persistence.clone());
        let picture =
            WorkspaceThumbnail::from_png(b"\x89PNG\r\n\x1a\nsynthetic png".to_vec()).unwrap();
        let old_writer = profile
            .saved_thumbnail(original.account_id().into(), original.store_id().into())
            .unwrap();
        let version = old_writer.refresh_version().unwrap();
        old_writer
            .write(Some(picture.clone()), version)
            .await
            .unwrap();

        let reopened = NativeSessionPersistence::new(directory.path().into(), secrets);
        let reopened_profile = MatrixAccountSession::with_native_persistence(reopened.clone());
        assert_eq!(
            reopened_profile
                .load_workspace_thumbnail(original.account())
                .await,
            Some(picture.clone())
        );
        assert_eq!(
            reopened_profile
                .load_workspace_thumbnail(other.account())
                .await,
            None
        );
        {
            let editor = profile
                .saved_thumbnail(original.account_id().into(), original.store_id().into())
                .unwrap();
            let (_edit, edit_version) = editor.begin_edit().await;
            assert!(old_writer.refresh_version().is_none());
            editor.invalidate(edit_version).await.unwrap();
            old_writer
                .write(Some(picture.clone()), version)
                .await
                .unwrap();
            assert_eq!(
                profile.load_workspace_thumbnail(original.account()).await,
                None
            );
            editor
                .write(Some(picture.clone()), edit_version)
                .await
                .unwrap();
            old_writer.write(None, version).await.unwrap();
            assert_eq!(
                profile.load_workspace_thumbnail(original.account()).await,
                Some(picture.clone())
            );
        }
        let artifact = AccountArtifact::WorkspaceThumbnail;
        let old_bytes = reopened
            .read_account_artifact(original.store_id(), artifact)
            .await
            .unwrap()
            .unwrap();
        reopened.retain_store(&original).await.unwrap();
        reopened
            .remove_credentials(original.account_id().into())
            .await
            .unwrap();
        reopened
            .remove_local_store(original.account_id().into())
            .await
            .unwrap();
        assert_eq!(
            reopened
                .read_account_artifact(original.store_id(), artifact)
                .await
                .unwrap(),
            None
        );
        assert!(
            reopened
                .write_account_artifact(&original, artifact, Some(old_bytes), || true)
                .await
                .is_err()
        );
        assert_eq!(
            reopened_profile
                .load_workspace_thumbnail(original.account())
                .await,
            None
        );
        let replacement = reopened
            .save(saved_account("https://first.example.org/", "REPLACEMENT"))
            .await
            .unwrap();
        assert_eq!(replacement.account(), original.account());
        assert!(old_writer.write(Some(picture), version).await.is_err());
        assert_eq!(
            reopened_profile
                .load_workspace_thumbnail(replacement.account())
                .await,
            None
        );
    }

    #[tokio::test]
    async fn bookmark_writes_are_independent_and_survive_session_restore() {
        use matrix_workspace_core::ConversationBookmarkStore as _;

        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_whoami(&server, 200, successful_whoami()).await;
        let directory = TempDir::new().unwrap();
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let signed_in = session
            .authenticate(
                PasswordSignInRequest::new(
                    server.uri(),
                    "alice".into(),
                    "synthetic-password".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let room = "!studio:example.org";
        let other_room = "!quiet:example.org";
        let (first, second, other) = tokio::join!(
            session.set_bookmark(signed_in.clone(), room.into(), "$first".into(), true),
            session.set_bookmark(signed_in.clone(), room.into(), "$second".into(), true),
            session.set_bookmark(signed_in.clone(), other_room.into(), "$other".into(), true),
        );
        first.unwrap();
        second.unwrap();
        other.unwrap();
        assert_eq!(
            session
                .load_bookmarks(signed_in.clone(), room.into())
                .await
                .unwrap(),
            ["$first", "$second"]
        );
        session
            .set_bookmark(signed_in.clone(), room.into(), "$first".into(), false)
            .await
            .unwrap();
        drop(session);

        let reopened = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(reopened.restore().await.unwrap(), Some(signed_in.clone()));
        assert_eq!(
            reopened
                .load_bookmarks(signed_in.clone(), room.into())
                .await
                .unwrap(),
            ["$second"]
        );
        assert_eq!(
            reopened
                .load_bookmarks(signed_in.clone(), other_room.into())
                .await
                .unwrap(),
            ["$other"]
        );
        let outsider =
            AuthenticatedAccount::new("@else:example.org".into(), signed_in.homeserver().into());
        assert!(
            reopened
                .load_bookmarks(outsider, room.into())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn signs_out_remotely_and_keeps_the_local_sdk_store() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_logout(&server, 200).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let account_session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        let account = account_session
            .authenticate(request)
            .await
            .expect("mock login should persist");
        let record = persistence.load().await.unwrap().unwrap();
        let room = "!room:example.org";
        account_session
            .save_draft(
                account,
                room.into(),
                ConversationDraft::new("Synthetic retained draft".into(), None),
            )
            .await
            .unwrap();
        let sealed = persistence
            .read_draft_bytes(record.store_id(), room)
            .await
            .unwrap()
            .unwrap();

        let outcome = account_session
            .sign_out()
            .await
            .expect("local sign-out should succeed");

        assert_eq!(outcome.remote_status(), RemoteSignOutStatus::Confirmed);
        assert!(secrets.is_empty());
        assert!(directory.path().join("matrix-sdk").is_dir());
        assert!(
            account_session
                .authenticated_client
                .lock()
                .expect("active client")
                .is_none()
        );
        let retained = account_session.retained_accounts().await.unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].identity(), Some(&record.account()));
        account_session
            .remove(retained[0].clone())
            .await
            .expect("confirmed local removal should succeed");
        assert!(
            persistence
                .read_draft_bytes(record.store_id(), room)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            persistence
                .write_draft_bytes(&record, room, Some(sealed))
                .await,
            Err(DraftStorageError::Unavailable)
        );
        assert_eq!(
            std::fs::read_dir(directory.path().join("matrix-sdk"))
                .expect("SDK store root should remain")
                .count(),
            0,
        );
        assert!(
            account_session
                .retained_accounts()
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            account_session.sign_out().await,
            Err(SignOutError::NoActiveSession)
        );
    }

    #[tokio::test]
    async fn refuses_to_remove_a_retained_store_still_used_by_a_saved_session() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let account_session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        account_session
            .authenticate(request)
            .await
            .expect("mock login should persist");

        let record = persistence.load().await.unwrap().unwrap();
        persistence.retain_store(&record).await.unwrap();
        let signed_in =
            RetainedMatrixAccount::new(record.account_id().into(), Some(record.account()));
        assert!(
            account_session
                .retained_accounts()
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            account_session.remove(signed_in).await,
            Err(LocalMatrixDataError::ActiveSession),
        );
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[tokio::test]
    async fn sign_out_keeps_the_other_saved_account() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_logout(&server, 200).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets);
        let account_session = MatrixAccountSession::with_native_persistence(persistence.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        account_session
            .authenticate(request)
            .await
            .expect("mock login should persist");
        let other_account = SessionRecord::for_account(
            server.uri(),
            matrix_sdk::authentication::matrix::MatrixSession {
                meta: matrix_sdk::SessionMeta {
                    user_id: "@bob:example.org".try_into().expect("valid synthetic user"),
                    device_id: "BOBDEVICE".into(),
                },
                tokens: matrix_sdk::SessionTokens {
                    access_token: "synthetic-bob-access-token".into(),
                    refresh_token: None,
                },
            },
            None,
        )
        .expect("create another account record");
        persistence
            .save(other_account)
            .await
            .expect("save another valid account record");

        assert_eq!(
            account_session.sign_out().await.unwrap().remote_status(),
            RemoteSignOutStatus::Confirmed,
        );
        assert!(
            account_session
                .authenticated_client
                .lock()
                .expect("active client")
                .is_none()
        );
        assert_eq!(
            persistence
                .load()
                .await
                .unwrap()
                .unwrap()
                .account()
                .user_id(),
            "@bob:example.org"
        );
        assert_eq!(persistence.accounts().await.unwrap().len(), 1);
        let retained = account_session.retained_accounts().await.unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(
            retained[0].identity().unwrap().user_id(),
            "@alice:example.org"
        );
    }

    #[tokio::test]
    async fn signs_out_locally_when_remote_logout_is_not_confirmed() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_logout(&server, 401).await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let account_session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        account_session
            .authenticate(request)
            .await
            .expect("mock login should persist");

        let outcome = account_session
            .sign_out()
            .await
            .expect("local sign-out should succeed");

        assert_eq!(outcome.remote_status(), RemoteSignOutStatus::NotConfirmed);
        assert!(secrets.is_empty());
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[tokio::test]
    async fn keeps_the_active_client_when_credential_removal_fails() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_logout(&server, 200).await;
        let directory = TempDir::new().expect("create isolated app data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::with_removal_failure()),
        );
        let account_session = MatrixAccountSession::with_native_persistence(persistence);
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        account_session
            .authenticate(request)
            .await
            .expect("mock login should persist");

        assert_eq!(
            account_session.sign_out().await,
            Err(SignOutError::LocalCredentialRemovalFailed),
        );
        assert!(
            account_session
                .authenticated_client
                .lock()
                .expect("active client")
                .is_some()
        );
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[tokio::test]
    async fn keeps_local_data_when_the_server_rejects_a_restored_session() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        mock_whoami(
            &server,
            401,
            r#"{"errcode":"M_UNKNOWN_TOKEN","error":"synthetic expired session"}"#,
        )
        .await;
        let directory = TempDir::new().expect("create isolated app data");
        let secrets = Arc::new(MemorySecretStore::default());
        let persistence = NativeSessionPersistence::new(directory.path().into(), secrets.clone());
        let request =
            PasswordSignInRequest::new(server.uri(), "alice".into(), "synthetic-password".into())
                .expect("test request should be complete");
        MatrixAccountSession::with_native_persistence(persistence.clone())
            .authenticate(request)
            .await
            .expect("mock login should persist before revocation");

        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence)
                .restore()
                .await,
            Err(SessionRestoreError::RestoreFailed),
        );
        assert!(!secrets.is_empty());
        assert!(directory.path().join("matrix-sdk").is_dir());
    }

    #[tokio::test]
    async fn signs_in_again_with_a_new_device_without_replacing_the_old_crypto_store() {
        let server = matrix_homeserver().await;
        mock_login(&server, 200, successful_login()).await;
        let directory = TempDir::new().expect("isolated Matrix data");
        let persistence = NativeSessionPersistence::new(
            directory.path().into(),
            Arc::new(MemorySecretStore::default()),
        );
        let session = sign_in_for_refresh_test(&server, &persistence).await;
        let old = persistence.load().await.unwrap().unwrap();
        let old_store = persistence.store_path(&old).unwrap();
        let room = "!room:example.org";
        let account = old.account();
        session
            .save_draft(
                account.clone(),
                room.into(),
                ConversationDraft::new("Synthetic draft from the old device".into(), None),
            )
            .await
            .unwrap();
        let old_draft = persistence
            .read_draft_bytes(old.store_id(), room)
            .await
            .unwrap()
            .unwrap();
        drop(session);

        mock_whoami(
            &server,
            401,
            r#"{"errcode":"M_UNKNOWN_TOKEN","error":"synthetic revoked session"}"#,
        )
        .await;
        assert_eq!(
            MatrixAccountSession::with_native_persistence(persistence.clone())
                .restore()
                .await,
            Err(SessionRestoreError::RestoreFailed),
        );

        server.reset().await;
        let server = configure_homeserver(server).await;
        mock_login(
            &server,
            200,
            r#"{"user_id":"@alice:example.org","access_token":"synthetic-new-token","device_id":"NEWDEVICE"}"#,
        )
        .await;
        mock_whoami(
            &server,
            200,
            r#"{"user_id":"@alice:example.org","device_id":"NEWDEVICE","is_guest":false}"#,
        )
        .await;
        let session = sign_in_for_refresh_test(&server, &persistence).await;
        let new = persistence.load().await.unwrap().unwrap();
        assert_eq!(new.account(), account);
        assert_eq!(new.session().meta.device_id.as_str(), "NEWDEVICE");
        assert_ne!(new.store_id(), old.store_id());
        assert!(old_store.is_dir());
        assert_eq!(
            persistence
                .read_draft_bytes(old.store_id(), room)
                .await
                .unwrap(),
            Some(old_draft),
        );
        assert_eq!(
            session.load_draft(account.clone(), room.into()).await,
            Ok(None)
        );
        let retained = persistence.retained_accounts().await.unwrap();
        assert_eq!(retained.len(), 1);
        assert_eq!(retained[0].identity(), Some(&account));
        drop(session);

        let restarted = MatrixAccountSession::with_native_persistence(persistence);
        assert_eq!(restarted.restore().await, Ok(Some(account)));
    }

    async fn matrix_homeserver() -> MockServer {
        configure_homeserver(MockServer::start().await).await
    }

    async fn refresh_fixture_server() -> MockServer {
        configure_homeserver(
            MockServer::builder()
                .disable_request_recording()
                .start()
                .await,
        )
        .await
    }

    async fn configure_homeserver(server: MockServer) -> MockServer {
        Mock::given(method("GET"))
            .and(path("/_matrix/client/versions"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                r#"{"versions":["v1.11"],"unstable_features":{}}"#,
                "application/json",
            ))
            .mount(&server)
            .await;
        server
    }

    async fn mock_login(server: &MockServer, status: u16, body: &'static str) {
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/login"))
            .respond_with(ResponseTemplate::new(status).set_body_raw(body, "application/json"))
            .expect(1)
            .mount(server)
            .await;
    }

    async fn mock_whoami(server: &MockServer, status: u16, body: &'static str) {
        Mock::given(method("GET"))
            .and(path("/_matrix/client/v3/account/whoami"))
            .respond_with(ResponseTemplate::new(status).set_body_raw(body, "application/json"))
            .mount(server)
            .await;
    }

    async fn mock_logout(server: &MockServer, status: u16) {
        let body = if status == 200 {
            "{}"
        } else {
            r#"{"errcode":"M_UNKNOWN_TOKEN","error":"synthetic revoked session"}"#
        };
        Mock::given(method("POST"))
            .and(path("/_matrix/client/v3/logout"))
            .respond_with(ResponseTemplate::new(status).set_body_raw(body, "application/json"))
            .expect(1)
            .mount(server)
            .await;
    }

    fn successful_login() -> &'static str {
        r#"{"user_id":"@alice:example.org","access_token":"synthetic-access-token","home_server":"example.org","device_id":"TESTDEVICE"}"#
    }

    fn successful_whoami() -> &'static str {
        r#"{"user_id":"@alice:example.org","device_id":"TESTDEVICE","is_guest":false}"#
    }

    fn isolated_keyring_identity() -> (String, String) {
        let mut suffix = zeroize::Zeroizing::new([0_u8; 8]);
        getrandom::fill(&mut *suffix).expect("generate isolated credential account suffix");
        (
            "com.jelsmadevelopment.matrix-workspace-client.verification".into(),
            format!("process-restart-{}", hex::encode(*suffix)),
        )
    }

    struct KeyringCleanup([keyring::Entry; 2]);

    impl Drop for KeyringCleanup {
        fn drop(&mut self) {
            for entry in &self.0 {
                let _ = entry.delete_credential();
            }
        }
    }
}
