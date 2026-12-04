#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryRecoveryError {
    MissingKey,
    MalformedKey,
    KeyMismatch,
    BackupKeyMismatch,
    BackupUnavailable,
    SessionChanged,
    RoomKeysUnavailable,
    RequestFailed,
}
