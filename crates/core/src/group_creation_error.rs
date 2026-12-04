#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupCreationError {
    MissingPeers,
    InvalidUserId,
    OwnAccount,
    SessionChanged,
    PermissionDenied,
    RequestFailed,
}
