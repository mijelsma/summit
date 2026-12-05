#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresenceError {
    AccountUnavailable,
    Unsupported,
    RequestFailed,
    RateLimited,
    InvalidStatus,
    StatusTooLong,
}
