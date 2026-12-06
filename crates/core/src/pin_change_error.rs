#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PinChangeError {
    PermissionDenied,
    Unavailable,
    RequestFailed,
}
