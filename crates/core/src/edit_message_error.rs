#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EditMessageError {
    RoomUnavailable,
    MessageUnavailable,
    NotAuthor,
    RequestFailed,
}
