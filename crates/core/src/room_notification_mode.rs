#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomNotificationMode {
    AllMessages,
    MentionsOnly,
    Mute,
}
