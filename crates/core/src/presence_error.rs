#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresenceError {
    AccountUnavailable,
    Unsupported,
    RequestFailed,
    UnconfirmedWrite,
    RateLimited,
    InvalidStatus,
    StatusTooLong,
}
