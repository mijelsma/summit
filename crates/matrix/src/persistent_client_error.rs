use matrix_sdk::ClientBuildError;
use thiserror::Error;

/// Safe failure categories for opening an SDK client with persistent stores.
///
/// Raw SDK errors are deliberately discarded because they can contain a store
/// path, database name, or supplied homeserver URL.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum PersistentClientError {
    #[error("enter a valid Matrix server name or HTTPS homeserver URL")]
    InvalidInput,
    #[error("the Matrix homeserver could not be discovered")]
    DiscoveryFailed,
    #[error("the Matrix homeserver could not be reached")]
    ConnectionFailed,
    #[error("the encrypted Matrix store could not be opened")]
    StoreUnavailable,
    #[error("the Matrix client configuration is not supported")]
    UnsupportedConfiguration,
}

impl From<ClientBuildError> for PersistentClientError {
    fn from(error: ClientBuildError) -> Self {
        match error {
            ClientBuildError::MissingHomeserver
            | ClientBuildError::InvalidServerName
            | ClientBuildError::WellKnownLookupDisabled
            | ClientBuildError::Url(_) => Self::InvalidInput,
            ClientBuildError::AutoDiscovery(_) => Self::DiscoveryFailed,
            ClientBuildError::Http(_) => Self::ConnectionFailed,
            #[cfg(target_family = "wasm")]
            ClientBuildError::IndexeddbStore(_) => Self::StoreUnavailable,
            #[cfg(not(target_family = "wasm"))]
            ClientBuildError::SqliteStore(_) => Self::StoreUnavailable,
            _ => Self::UnsupportedConfiguration,
        }
    }
}
