#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendAttachmentError {
    RoomUnavailable,
    PermissionDenied,
    TooLarge,
    RequestFailed,
}
