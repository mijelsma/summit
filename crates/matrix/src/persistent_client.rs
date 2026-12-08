#[cfg(not(target_family = "wasm"))]
use std::path::Path;

use matrix_sdk::Client;
use matrix_sdk::{
    Error, authentication::matrix::MatrixSession, config::RequestConfig, store::RoomLoadSettings,
};
#[cfg(target_family = "wasm")]
use matrix_sdk::{
    ThreadingSupport, cross_process_lock::CrossProcessLockConfig, store::StoreConfig,
};
#[cfg(target_family = "wasm")]
use matrix_sdk_base::{BaseClient, DmRoomDefinition};
#[cfg(target_family = "wasm")]
use matrix_sdk_crypto::olm::ExportedRoomKey;
#[cfg(target_family = "wasm")]
use matrix_workspace_core::HistoryRecoveryError;

use crate::{PersistentClientError, homeserver_input::validate_homeserver_input};

/// Matrix SDK client backed by the target's encrypted persistent stores.
///
/// The wrapper keeps SDK types inside the infrastructure crate. Authentication,
/// sync, and translated application updates will be added as focused adapter
/// operations instead of exposing the raw client to presentation code.
#[derive(Clone)]
pub struct PersistentMatrixClient {
    client: Client,
    #[cfg(target_family = "wasm")]
    base: BaseClient,
}

impl PersistentMatrixClient {
    pub fn resolved_homeserver(&self) -> String {
        self.client.homeserver().to_string()
    }

    pub(crate) fn client(&self) -> &Client {
        &self.client
    }

    pub(crate) async fn restore_session(&self, session: MatrixSession) -> Result<(), Error> {
        self.client
            .matrix_auth()
            .restore_session(session, RoomLoadSettings::default())
            .await
    }

    #[cfg(target_family = "wasm")]
    pub(crate) async fn import_verified_room_keys(
        &self,
        version: &str,
        keys: Vec<ExportedRoomKey>,
    ) -> Result<(), HistoryRecoveryError> {
        let machine = self.base.olm_machine().await;
        let machine = machine
            .as_ref()
            .ok_or(HistoryRecoveryError::SessionChanged)?;
        let result = machine
            .store()
            .import_room_keys(keys, Some(version), |_, _| {})
            .await
            .map_err(|_| HistoryRecoveryError::RequestFailed)?;
        if result.total_count == 0 {
            return Err(HistoryRecoveryError::RoomKeysUnavailable);
        }
        Ok(())
    }
}

/// Opens the SQLite SDK stores for an already resolved homeserver.
#[cfg(not(target_family = "wasm"))]
pub async fn open_persistent_client(
    homeserver: &str,
    store_path: impl AsRef<Path>,
    store_passphrase: Option<&str>,
) -> Result<PersistentMatrixClient, PersistentClientError> {
    let homeserver =
        validate_homeserver_input(homeserver).map_err(|_| PersistentClientError::InvalidInput)?;
    if store_path.as_ref().as_os_str().is_empty() {
        return Err(PersistentClientError::StoreUnavailable);
    }

    let mut builder = Client::builder()
        .homeserver_url(homeserver)
        .request_config(RequestConfig::short_retry())
        .handle_refresh_tokens();
    if let Some(key) = store_passphrase {
        builder = builder.search_index_store(
            matrix_sdk::search_index::SearchIndexStoreKind::EncryptedDirectory(
                store_path.as_ref().join("search"),
                key.to_owned(),
            ),
        );
    }
    let client = builder
        .sqlite_store(store_path, store_passphrase)
        .build()
        .await?;

    Ok(PersistentMatrixClient { client })
}

/// Opens the IndexedDB SDK stores for an already resolved homeserver.
#[cfg(target_family = "wasm")]
pub async fn open_persistent_client(
    homeserver: &str,
    store_name: &str,
    store_passphrase: Option<&str>,
) -> Result<PersistentMatrixClient, PersistentClientError> {
    let homeserver =
        validate_homeserver_input(homeserver).map_err(|_| PersistentClientError::InvalidInput)?;
    if store_name.trim().is_empty() || store_name.chars().any(char::is_control) {
        return Err(PersistentClientError::StoreUnavailable);
    }

    // Use the same stores and lock holder as ClientBuilder::indexeddb_store.
    // Retain a handle to the active SDK machine because its browser API has no
    // in-memory room-key import on Encryption. Do not construct a second store.
    let stores = matrix_sdk_indexeddb::IndexeddbStores::open(store_name, store_passphrase)
        .await
        .map_err(|_| PersistentClientError::StoreUnavailable)?;
    let config = StoreConfig::new(CrossProcessLockConfig::multi_process("main".to_owned()))
        .state_store(stores.state)
        .event_cache_store(stores.event_cache)
        .media_store(stores.media)
        .crypto_store(stores.crypto);
    let base = BaseClient::new(
        config,
        ThreadingSupport::Disabled,
        DmRoomDefinition::MatrixSpec,
    );
    let client = Client::builder()
        .homeserver_url(homeserver)
        .request_config(RequestConfig::short_retry())
        .handle_refresh_tokens()
        .base_client(base.clone())
        .build()
        .await?;

    Ok(PersistentMatrixClient { client, base })
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use tempfile::tempdir;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };

    use super::*;

    #[tokio::test]
    async fn opens_and_reopens_the_same_encrypted_sqlite_stores() {
        let directory = tempdir().expect("create isolated SDK store directory");
        let store_path = directory.path().join("matrix-sdk");
        let homeserver = matrix_homeserver().await;

        let first =
            open_persistent_client(&homeserver.uri(), &store_path, Some("test-only-store-key"))
                .await
                .expect("open encrypted SDK stores");
        assert_eq!(
            first.resolved_homeserver().trim_end_matches('/'),
            homeserver.uri()
        );
        drop(first);

        let reopened =
            open_persistent_client(&homeserver.uri(), &store_path, Some("test-only-store-key"))
                .await
                .expect("reopen encrypted SDK stores");
        assert_eq!(
            reopened.resolved_homeserver().trim_end_matches('/'),
            homeserver.uri()
        );
        drop(reopened);

        assert_eq!(
            open_persistent_client(
                &homeserver.uri(),
                &store_path,
                Some("different-test-store-key"),
            )
            .await
            .err(),
            Some(PersistentClientError::StoreUnavailable),
            "a different key must not open the encrypted SDK stores",
        );
        assert!(
            store_path
                .read_dir()
                .expect("read SDK store directory")
                .next()
                .is_some(),
            "the SDK should create persistent store files",
        );
    }

    #[tokio::test]
    async fn rejects_an_empty_store_path_without_touching_the_filesystem() {
        assert_eq!(
            open_persistent_client("https://example.com", "", None)
                .await
                .err(),
            Some(PersistentClientError::StoreUnavailable),
        );
    }

    async fn matrix_homeserver() -> MockServer {
        let server = MockServer::start().await;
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
}
