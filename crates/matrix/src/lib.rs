mod giphy_integration;
pub use giphy_integration::GiphyIntegration;

mod account_artifact;
mod account_devices;
mod account_profile;
mod active_matrix_client;
mod attachment_metadata;
#[cfg(any(target_family = "wasm", test))]
mod browser_session_persistence;
#[cfg(target_family = "wasm")]
mod browser_storage_locks;
mod cached_room_history;
mod call_alerts;
#[cfg(target_family = "wasm")]
pub use browser_storage_locks::BrowserStorageLocks;
mod conversation_search;
mod create_channel;
mod create_group;
mod device_verification;
mod direct_chat;
mod download_attachment;
mod draft_cipher;
mod edit_message;
#[cfg(not(target_family = "wasm"))]
mod encrypted_history_index;
mod homeserver_input;
mod homeserver_probe;
mod join_channel;
mod matrix_account_session;
mod matrix_data_source;
mod matrix_homeserver_discovery;
mod matrix_timestamp;
mod message_authors;
mod message_context;
mod message_permalink;
mod message_references;
mod message_thread;
#[cfg(not(target_family = "wasm"))]
mod native_session_persistence;
mod persistent_client;
mod persistent_client_error;
mod private_room_creation;
mod public_read_receipts;
mod recover_account_history;
mod recover_backup_key;
mod redact_message;
mod retained_store_locator;
mod room_directory;
mod room_favorites;
mod room_history;
mod room_invitations;
mod room_mention_targets;
mod room_pins;
mod room_read;
mod room_sync;
mod room_typing;
mod sdk_operation;
mod send_attachment;
mod send_reaction;
mod send_text;
mod session_catalog;
mod session_credential_storage;
mod session_persistence_error;
mod session_record;
mod session_refresh;
mod session_store_identity;
pub use session_store_identity::account_id as account_storage_key;
mod space_directory;
#[cfg(all(test, not(target_family = "wasm")))]
mod test_secret_store;
mod verification_inbox;
mod workspace_thumbnail_record;

#[cfg(target_family = "wasm")]
pub(crate) use browser_session_persistence::BrowserSessionPersistence;
pub use homeserver_probe::probe_homeserver;
pub use matrix_account_session::MatrixAccountSession;
pub use matrix_homeserver_discovery::MatrixHomeserverDiscovery;
pub use matrix_workspace_core::{
    HomeserverDiscoveryError as HomeserverProbeError,
    HomeserverDiscoveryResult as HomeserverProbeResult,
};
#[cfg(not(target_family = "wasm"))]
pub(crate) use native_session_persistence::NativeSessionPersistence;
pub use persistent_client::{PersistentMatrixClient, open_persistent_client};
pub use persistent_client_error::PersistentClientError;
