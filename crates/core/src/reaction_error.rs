#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReactionError {
    RoomUnavailable,
    MessageUnavailable,
    PermissionDenied,
    RequestFailed,
}
