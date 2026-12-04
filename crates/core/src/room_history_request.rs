#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RoomHistoryRequest {
    /// Fetch recent history with a short deadline for falling back to cache.
    Recent,
    /// Wait for the homeserver using its normal request policy.
    Refresh,
    /// Fetch the previous page from the homeserver at this position.
    Before(String),
}
