#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceRequestError {
    AccountUnavailable,
    DeviceUnavailable,
    PermissionDenied,
    RequestFailed,
}
