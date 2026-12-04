#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypingNoticeError {
    RoomUnavailable,
    RequestFailed,
}
