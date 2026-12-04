#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvitationError {
    Unavailable,
    PermissionDenied,
    RequestFailed,
}
