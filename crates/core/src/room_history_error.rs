#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomHistoryError {
    RoomUnavailable,
    RequestFailed,
}
