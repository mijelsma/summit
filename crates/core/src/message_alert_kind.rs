/// Order candidates by which notification scopes admit them. One alert for a
/// batch can use its most specific candidate.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum MessageAlertKind {
    ChannelMessage,
    MentionOrDirectMessage,
    CallInvitation,
}
