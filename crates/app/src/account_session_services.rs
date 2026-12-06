use std::rc::Rc;

use matrix_workspace_core::{
    AccountDevices, AccountDirectory, AccountPresence, AccountProfile, ConversationBookmarkStore,
    ConversationDraftStore, DeviceVerifier, EncryptionRecovery, LocalMatrixData, MemberAvatars,
    MessageAlertBackend, PasswordAuthenticator, RoomAccess, RoomNotificationRules, SessionRestorer,
    SessionSignOut, SsoAuthenticator,
};

/// Application ports used by the account-session area of the workspace.
pub struct AccountSessionServices {
    pub(crate) password_authenticator: Rc<dyn PasswordAuthenticator>,
    pub(crate) sso_authenticator: Option<Rc<dyn SsoAuthenticator>>,
    pub(crate) session_restorer: Rc<dyn SessionRestorer>,
    pub(crate) session_sign_out: Rc<dyn SessionSignOut>,
    pub(crate) local_matrix_data: Rc<dyn LocalMatrixData>,
    pub(crate) room_access: Option<Rc<dyn RoomAccess>>,
    pub(crate) encryption_recovery: Option<Rc<dyn EncryptionRecovery>>,
    pub(crate) account_directory: Option<Rc<dyn AccountDirectory>>,
    pub(crate) profile: Option<Rc<dyn AccountProfile>>,
    pub(crate) presence: Option<Rc<dyn AccountPresence>>,
    pub(crate) member_avatars: Option<Rc<dyn MemberAvatars>>,
    pub(crate) room_notification_rules: Option<Rc<dyn RoomNotificationRules>>,
    pub(crate) devices: Option<Rc<dyn AccountDevices>>,
    pub(crate) device_verifier: Option<Rc<dyn DeviceVerifier>>,
    pub(crate) bookmark_store: Option<Rc<dyn ConversationBookmarkStore>>,
    pub(crate) draft_store: Option<Rc<dyn ConversationDraftStore>>,
    pub(crate) message_alerts: Option<Rc<dyn MessageAlertBackend>>,
}

impl AccountSessionServices {
    pub fn new(
        password_authenticator: Rc<dyn PasswordAuthenticator>,
        session_restorer: Rc<dyn SessionRestorer>,
        session_sign_out: Rc<dyn SessionSignOut>,
        local_matrix_data: Rc<dyn LocalMatrixData>,
        room_access: Option<Rc<dyn RoomAccess>>,
        sso_authenticator: Option<Rc<dyn SsoAuthenticator>>,
    ) -> Self {
        Self {
            password_authenticator,
            sso_authenticator,
            session_restorer,
            session_sign_out,
            local_matrix_data,
            room_access,
            encryption_recovery: None,
            account_directory: None,
            profile: None,
            presence: None,
            member_avatars: None,
            room_notification_rules: None,
            devices: None,
            device_verifier: None,
            bookmark_store: None,
            draft_store: None,
            message_alerts: None,
        }
    }

    pub fn with_encryption_recovery(mut self, recovery: Rc<dyn EncryptionRecovery>) -> Self {
        self.encryption_recovery = Some(recovery);
        self
    }

    pub fn with_account_directory(mut self, directory: Rc<dyn AccountDirectory>) -> Self {
        self.account_directory = Some(directory);
        self
    }

    pub fn with_profile(mut self, profile: Rc<dyn AccountProfile>) -> Self {
        self.profile = Some(profile);
        self
    }

    pub fn with_presence(mut self, presence: Rc<dyn AccountPresence>) -> Self {
        self.presence = Some(presence);
        self
    }

    pub fn with_member_avatars(mut self, avatars: Rc<dyn MemberAvatars>) -> Self {
        self.member_avatars = Some(avatars);
        self
    }

    pub fn with_room_notification_rules(mut self, rules: Rc<dyn RoomNotificationRules>) -> Self {
        self.room_notification_rules = Some(rules);
        self
    }

    pub fn with_devices(mut self, devices: Rc<dyn AccountDevices>) -> Self {
        self.devices = Some(devices);
        self
    }

    pub fn with_device_verifier(mut self, verifier: Rc<dyn DeviceVerifier>) -> Self {
        self.device_verifier = Some(verifier);
        self
    }

    pub fn with_bookmark_store(mut self, store: Rc<dyn ConversationBookmarkStore>) -> Self {
        self.bookmark_store = Some(store);
        self
    }

    pub fn with_draft_store(mut self, draft_store: Rc<dyn ConversationDraftStore>) -> Self {
        self.draft_store = Some(draft_store);
        self
    }

    pub fn with_message_alerts(mut self, backend: Rc<dyn MessageAlertBackend>) -> Self {
        self.message_alerts = Some(backend);
        self
    }
}
