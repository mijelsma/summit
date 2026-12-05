use std::collections::VecDeque;

use matrix_workspace_core::{IncomingMessageAlert, MessageAlertKind};

const RECENT_EVENTS: usize = 256;

#[derive(Default)]
pub(super) struct MessageAlertHistory(VecDeque<(String, String)>);

impl MessageAlertHistory {
    /// Consume every candidate, even when current context keeps the batch quiet.
    pub(super) fn consume(
        &mut self,
        candidates: Vec<IncomingMessageAlert>,
        visible_room: Option<&str>,
        caught_up: bool,
    ) -> Option<MessageAlertKind> {
        let mut alert = None;
        for candidate in candidates {
            let key = (candidate.room_id, candidate.event_id);
            if self.0.contains(&key) {
                continue;
            }
            if caught_up && visible_room != Some(key.0.as_str()) {
                alert = alert.max(Some(candidate.kind));
            }
            if self.0.len() == RECENT_EVENTS {
                self.0.pop_front();
            }
            self.0.push_back(key);
        }
        alert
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
    fn consumes_current_room_and_catch_up_alerts_without_delivering_them_later() {
        let mut history = MessageAlertHistory::default();
        let visible = event("!visible", "$first");
        let missed = event("!other", "$missed");
        assert_eq!(
            history.consume(vec![visible.clone()], Some("!visible"), true),
            None
        );
        assert_eq!(history.consume(vec![missed.clone()], None, false), None);
        assert_eq!(history.consume(vec![visible, missed], None, true), None);
        let mut priority = event("!another", "$next");
        priority.kind = MessageAlertKind::MentionOrDirectMessage;
        let new = vec![event("!other", "$new"), priority.clone()];
        assert_eq!(
            history.consume(new.clone(), Some("!visible"), true),
            Some(MessageAlertKind::MentionOrDirectMessage)
        );
        priority.kind = MessageAlertKind::ChannelMessage;
        assert_eq!(history.consume(new, None, true), None);
        assert_eq!(history.consume(vec![priority], None, true), None);
    }
}
