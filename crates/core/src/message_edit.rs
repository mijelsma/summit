use crate::FormattedMessageBody;

/// A server-confirmed revision of a text event in its existing conversation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageEdit {
    pub event_id: String,
    pub target_id: String,
    pub sender: String,
    pub origin_millis: u64,
    pub body: String,
    pub formatted: Option<FormattedMessageBody>,
}

impl MessageEdit {
    pub(crate) fn is_newer_than(&self, other: &Self) -> bool {
        // Matrix resolves equal timestamps by the lexicographically larger event ID.
        (self.origin_millis, &self.event_id) > (other.origin_millis, &other.event_id)
    }
}
