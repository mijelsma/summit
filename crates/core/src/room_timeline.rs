use crate::{Message, MessageEdit, MessageReaction, PublicReadReceipt};

#[derive(Clone, Default, Eq, PartialEq)]
pub struct RoomTimeline {
    pub messages: Vec<Message>,
    pub edits: Vec<MessageEdit>,
    pub reactions: Vec<MessageReaction>,
    pub public_receipts: Vec<PublicReadReceipt>,
    /// Event IDs whose content the Matrix server removed, including revisions.
    pub redactions: Vec<String>,
    pub has_unavailable_encrypted_events: bool,
}
