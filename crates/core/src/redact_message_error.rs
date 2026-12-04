#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RedactMessageError {
    RoomUnavailable,
    MessageUnavailable,
    PermissionDenied,
    RequestFailed,
}
