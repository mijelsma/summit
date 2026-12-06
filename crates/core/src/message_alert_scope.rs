use crate::MessageAlertKind;

/// A device-local filter applied to messages selected by Matrix push rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageAlertScope {
    #[default]
    Everything,
    MentionsAndDirectMessages,
}

impl MessageAlertScope {
    pub fn includes(self, kind: MessageAlertKind) -> bool {
        self == Self::Everything || kind == MessageAlertKind::MentionOrDirectMessage
    }
}
