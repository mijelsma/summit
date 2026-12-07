#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RoomHistoryRequest {
    /// Fetch recent history with a short deadline for falling back to cache.
    Recent,
    /// Wait for the homeserver using its normal request policy.
    Refresh,
    /// Read the previous page from this opaque position, using the SDK cache or homeserver.
    Before(String),
}
