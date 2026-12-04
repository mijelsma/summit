#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelJoinError {
    InvalidAddress,
    SessionChanged,
    PermissionDenied,
    NotFound,
    Space,
    RequestFailed,
}
