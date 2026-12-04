#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceVerificationError {
    AccountUnavailable,
    DeviceUnavailable,
    VerificationUnavailable,
    UnsupportedMethod,
    RequestFailed,
}
