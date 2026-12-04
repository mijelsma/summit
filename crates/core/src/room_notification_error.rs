#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomNotificationError {
    SessionChanged,
    ConversationUnavailable,
    ReadFailed,
    SaveFailed,
}
