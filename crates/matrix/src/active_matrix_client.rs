use std::sync::Arc;

use matrix_sdk::{Client, notification_settings::NotificationSettings};
use tokio::sync::OnceCell;

use crate::{persistent_client::PersistentMatrixClient, verification_inbox::VerificationInbox};

pub(crate) struct ActiveMatrixClient {
    pub(crate) persistent: PersistentMatrixClient,
    pub(crate) store_id: String,
    pub(crate) verification_inbox: VerificationInbox,
    #[cfg(not(target_family = "wasm"))]
    pub(crate) history_index:
        Arc<tokio::sync::Mutex<crate::encrypted_history_index::EncryptedHistoryIndex>>,
    pub(crate) notification_settings: Arc<OnceCell<NotificationSettings>>,
}

impl ActiveMatrixClient {
    pub(crate) fn new(persistent: PersistentMatrixClient, store_id: String) -> Self {
        // Attach before the first sync can deliver a new verification request.
        let verification_inbox = VerificationInbox::new(persistent.client());
        Self {
            persistent,
            store_id,
            verification_inbox,
            #[cfg(not(target_family = "wasm"))]
            history_index: Arc::default(),
            notification_settings: Arc::default(),
        }
    }

    pub(crate) fn client(&self) -> &Client {
        self.persistent.client()
    }
}
