#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomMentionTargetsError {
    RoomUnavailable,
    RequestFailed,
}
