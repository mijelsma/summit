#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomFavoriteError {
    RoomUnavailable,
    RequestFailed,
}
