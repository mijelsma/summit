#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MarkRoomReadError {
    RoomUnavailable,
    RequestFailed,
}
