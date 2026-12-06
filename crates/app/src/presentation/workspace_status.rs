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
    CopyingMessageLink,
    #[cfg(target_arch = "wasm32")]
    MessageLinkReady,
    MessageLinkCopied,
    MessageLinkFailed,
    SavingMessagePin,
    MessagePinDenied,
    MessagePinFailed,
    BookmarkSaveFailed,
}

impl WorkspaceStatus {
    pub(crate) fn sync_will_retry(self) -> bool {
        matches!(self, Self::Offline | Self::StorageUnavailable)
    }
}
