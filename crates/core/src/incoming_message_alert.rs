use crate::{MessageAlertKind, RoomTimelineUpdate};

/// An event selected by the homeserver account's Matrix notification rules.
/// Identifies a message selected for local delivery without carrying its content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IncomingMessageAlert {
    pub room_id: String,
    pub event_id: String,
    pub kind: MessageAlertKind,
    pub can_preview: bool,
}

impl IncomingMessageAlert {
    pub fn preview_from(&self, updates: &[RoomTimelineUpdate]) -> Option<String> {
        if !self.can_preview {
            return None;
        }
        let timeline = &updates
            .iter()
            .find(|room| room.room_id == self.room_id)?
            .timeline;
        let message = timeline
            .messages
            .iter()
            .find(|message| message.id == self.event_id)?;
        if message.attachment().is_some() || timeline.redactions.contains(&self.event_id) {
            return None;
        }
        message.excerpt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Message, RoomTimeline};

    #[test]
    fn previews_only_use_the_eligible_message_from_the_same_sync() {
        let mut alert = IncomingMessageAlert {
            room_id: "!example:matrix.test".into(),
            event_id: "$notification".into(),
            kind: MessageAlertKind::ChannelMessage,
            can_preview: false,
        };
        let mut updates = [RoomTimelineUpdate {
            room_id: alert.room_id.clone(),
            timeline: RoomTimeline {
                messages: vec![Message::new(
                    "$notification",
                    "@someone:matrix.test",
                    "12:00",
                    "Synthetic\nmessage",
                )],
                ..RoomTimeline::default()
            },
        }];
        assert!(alert.preview_from(&updates).is_none());
        alert.can_preview = true;
        assert_eq!(
            alert.preview_from(&updates).as_deref(),
            Some("Synthetic message")
        );
        updates[0].timeline.redactions.push(alert.event_id.clone());
        assert!(alert.preview_from(&updates).is_none());
        assert!(alert.preview_from(&[]).is_none());
    }
}
