#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceStatus {
    Preview,
    Offline,
    Error,
    EncryptedHistory,
    SessionExpired,
    ReactionDenied,
    ReactionFailed,
    StorageUnavailable,
    UpdateAvailable,
    IncomingCall,
}

impl WorkspaceStatus {
    pub(crate) fn sync_will_retry(self) -> bool {
        matches!(self, Self::Offline | Self::StorageUnavailable)
    }
}
