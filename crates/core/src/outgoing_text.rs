use crate::ConversationDraft;

/// A text submission whose transaction stays stable across delivery retries.
#[derive(Clone)]
pub struct OutgoingText {
    room_id: String,
    draft: ConversationDraft,
    transaction_id: String,
}

impl OutgoingText {
    pub fn new(room_id: String, body: String) -> Option<Self> {
        Self::from_draft(room_id, ConversationDraft::new(body, None))
    }

    pub fn from_draft(room_id: String, draft: ConversationDraft) -> Option<Self> {
        if draft.text.trim().is_empty() {
            return None;
        }
        Some(Self {
            room_id,
            draft,
            transaction_id: uuid::Uuid::new_v4().simple().to_string(),
        })
    }

    pub fn room_id(&self) -> &str {
        &self.room_id
    }
    pub fn body(&self) -> &str {
        &self.draft.text
    }
    pub fn draft(&self) -> &ConversationDraft {
        &self.draft
    }
    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }
    pub fn into_draft(self) -> ConversationDraft {
        self.draft
    }
}
