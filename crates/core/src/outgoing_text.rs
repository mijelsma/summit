use crate::{ConversationDraft, ThreadReplyTarget};

/// A text submission whose transaction stays stable across delivery retries.
#[derive(Clone)]
pub struct OutgoingText {
    room_id: String,
    draft: ConversationDraft,
    thread: Option<ThreadReplyTarget>,
    transaction_id: String,
}

impl OutgoingText {
    pub fn new(room_id: String, body: String) -> Option<Self> {
        Self::from_draft(room_id, ConversationDraft::new(body, None))
    }

    pub fn from_draft(room_id: String, draft: ConversationDraft) -> Option<Self> {
        Self::for_destination(room_id, draft, None)
    }

    pub fn for_destination(
        room_id: String,
        draft: ConversationDraft,
        thread: Option<ThreadReplyTarget>,
    ) -> Option<Self> {
        if draft.text.trim().is_empty() || (thread.is_some() && draft.reply_to.is_some()) {
            return None;
        }
        Some(Self {
            room_id,
            draft,
            thread,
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

    pub fn thread(&self) -> Option<&ThreadReplyTarget> {
        self.thread.as_ref()
    }
    pub fn into_draft(self) -> ConversationDraft {
        self.draft
    }
}
