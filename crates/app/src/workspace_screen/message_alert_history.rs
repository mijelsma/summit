use std::collections::VecDeque;

use matrix_workspace_core::{IncomingMessageAlert, MessageAlertKind};

const RECENT_EVENTS: usize = 256;

#[derive(Default)]
pub(super) struct MessageAlertHistory(VecDeque<(String, String)>);

#[derive(Default)]
pub(super) struct MessageAlertBatch {
    pub call: Option<IncomingMessageAlert>,
    pub notification: Option<IncomingMessageAlert>,
    pub open_conversation: bool,
}

impl MessageAlertHistory {
    /// Consume every candidate, even when current context keeps the batch quiet.
    pub(super) fn consume(
        &mut self,
        candidates: Vec<IncomingMessageAlert>,
        visible_room: Option<&str>,
        caught_up: bool,
    ) -> MessageAlertBatch {
        let mut batch = MessageAlertBatch::default();
        for candidate in candidates {
            let key = (candidate.room_id.clone(), candidate.event_id.clone());
            if self.0.contains(&key) {
                continue;
            }
            if self.0.len() == RECENT_EVENTS {
                self.0.pop_front();
            }
            if caught_up {
                if candidate.kind == MessageAlertKind::CallInvitation {
                    batch.call = Some(candidate);
                } else if visible_room == Some(key.0.as_str()) {
                    batch.open_conversation = true;
                } else if batch
                    .notification
                    .as_ref()
                    .is_none_or(|current| candidate.kind > current.kind)
                {
                    batch.notification = Some(candidate);
                }
            }
            self.0.push_back(key);
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(room_id: &str, event_id: &str) -> IncomingMessageAlert {
        IncomingMessageAlert {
            room_id: room_id.into(),
            event_id: event_id.into(),
            kind: MessageAlertKind::ChannelMessage,
        }
    }

    #[test]
    fn distinguishes_visible_messages_and_calls_without_replaying_catch_up_alerts() {
        let mut history = MessageAlertHistory::default();
        let visible = event("!visible", "$first");
        let missed = event("!other", "$missed");
        let local = history.consume(vec![visible.clone()], Some("!visible"), true);
        assert!(local.open_conversation);
        assert!(local.notification.is_none());
        let catch_up = history.consume(vec![missed.clone()], None, false);
        assert!(catch_up.notification.is_none());
        assert!(!catch_up.open_conversation);
        let duplicates = history.consume(vec![visible, missed], None, true);
        assert!(duplicates.notification.is_none());
        assert!(!duplicates.open_conversation);

        let mut priority = event("!another", "$next");
        priority.kind = MessageAlertKind::MentionOrDirectMessage;
        let mut call = event("!visible", "$call");
        call.kind = MessageAlertKind::CallInvitation;
        let new = vec![event("!other", "$new"), priority.clone(), call.clone()];
        let delivered = history.consume(new.clone(), Some("!visible"), true);
        assert_eq!(delivered.notification, Some(priority));
        assert_eq!(delivered.call, Some(call));
        assert!(!delivered.open_conversation);
        let replayed = history.consume(new, None, true);
        assert!(replayed.notification.is_none());
        assert!(replayed.call.is_none());
    }
}
