#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendTextError {
    RoomUnavailable,
    PermissionDenied,
    ReplyUnavailable,
    RequestFailed,
}
