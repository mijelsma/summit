#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectChatError {
    InvalidUserId,
    OwnAccount,
    SessionChanged,
    PermissionDenied,
    RequestFailed,
}
