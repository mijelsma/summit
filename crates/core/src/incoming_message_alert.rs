use crate::MessageAlertKind;

/// An event selected by the homeserver account's Matrix notification rules.
/// Only used for scope and deduplication inside the client.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IncomingMessageAlert {
    pub room_id: String,
    pub event_id: String,
    pub kind: MessageAlertKind,
}
