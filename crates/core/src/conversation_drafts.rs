use std::collections::HashMap;

use crate::ConversationDraft;

/// Drafts for inactive conversations in one workspace session.
/// The active composer owns its text until the next conversation switch.
#[derive(Default)]
pub struct ConversationDrafts {
    inactive: HashMap<String, ConversationDraft>,
}

impl ConversationDrafts {
    pub fn switch(
        &mut self,
        previous_room: Option<String>,
        previous: ConversationDraft,
        next_room: &str,
    ) -> ConversationDraft {
        if let Some(room) = previous_room {
            self.remember(room, previous);
        }
        self.inactive.remove(next_room).unwrap_or_default()
    }

    pub fn remember(&mut self, room_id: String, draft: ConversationDraft) {
        if draft.is_empty() {
            self.inactive.remove(&room_id);
        } else {
            self.inactive.insert(room_id, draft);
        }
    }

    pub fn clear_sent(&mut self, room_id: &str, sent: &ConversationDraft) -> bool {
        if self
            .inactive
            .get(room_id)
            .is_some_and(|draft| draft == sent)
        {
            self.inactive.remove(room_id);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cleared_draft_does_not_return_after_switching_again() {
        let mut drafts = ConversationDrafts::default();
        let reply = ConversationDraft::new(" 📝\n".into(), Some("$older".into()));
        let ordinary = ConversationDraft::new("Second".into(), None);
        assert_eq!(
            drafts.switch(Some("a".into()), reply.clone(), "b"),
            ConversationDraft::default()
        );
        assert_eq!(
            drafts.switch(Some("b".into()), ordinary.clone(), "a"),
            reply,
        );
        assert_eq!(
            drafts.switch(Some("a".into()), ConversationDraft::default(), "b"),
            ordinary,
        );
        assert_eq!(
            drafts.switch(Some("b".into()), ordinary, "a"),
            ConversationDraft::default()
        );
    }

    #[test]
    fn an_acknowledgement_clears_only_the_sent_reply_target() {
        let body = "Thanks".to_owned();
        let previous = ConversationDraft::new(body.clone(), Some("$first".into()));
        let current = ConversationDraft::new(body, Some("$second".into()));
        let mut drafts = ConversationDrafts::default();
        drafts.remember("a".into(), current.clone());
        drafts.clear_sent("a", &previous);
        assert_eq!(
            drafts.switch(None, ConversationDraft::default(), "a"),
            current
        );
    }
}
