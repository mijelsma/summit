#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelCreationError {
    MissingName,
    SessionChanged,
    PermissionDenied,
    RequestFailed,
}
