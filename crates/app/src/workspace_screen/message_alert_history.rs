use std::collections::VecDeque;

use matrix_workspace_core::IncomingMessageAlert;

const RECENT_EVENTS: usize = 256;

#[derive(Default)]
pub(super) struct MessageAlertHistory(VecDeque<IncomingMessageAlert>);

impl MessageAlertHistory {
    /// Consume every candidate, even when current context keeps the batch quiet.
    pub(super) fn should_alert(
        &mut self,
        candidates: Vec<IncomingMessageAlert>,
        visible_room: Option<&str>,
        caught_up: bool,
    ) -> bool {
        let mut alert = false;
        for candidate in candidates {
            if self.0.contains(&candidate) {
                continue;
            }
            alert |= caught_up && visible_room != Some(candidate.room_id.as_str());
            if self.0.len() == RECENT_EVENTS {
                self.0.pop_front();
            }
            self.0.push_back(candidate);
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
        }
    }

    #[test]
    fn consumes_current_room_and_catch_up_alerts_without_delivering_them_later() {
        let mut history = MessageAlertHistory::default();
        let visible = event("!visible", "$first");
        let missed = event("!other", "$missed");
        assert!(!history.should_alert(vec![visible.clone()], Some("!visible"), true));
        assert!(!history.should_alert(vec![missed.clone()], None, false));
        assert!(!history.should_alert(vec![visible, missed], None, true));
        let new = vec![event("!other", "$new"), event("!another", "$next")];
        assert!(history.should_alert(new.clone(), Some("!visible"), true));
        assert!(!history.should_alert(new, None, true));
    }
}
