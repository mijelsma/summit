use std::{collections::HashMap, time::Duration};

use gpui_kit::{Pixels, SharedString, TextRun, Window, px};
use matrix_workspace_core::Message;

use crate::design::{
    components::{MessageHeader, message_body_width},
    tokens::{dimension, space, typography},
};

pub(super) struct TimelineRowLayout {
    pub(super) header: MessageHeader,
    pub(super) date: Option<String>,
    pub(super) unread: bool,
    pub(super) public_read_receipt: Option<String>,
}

impl TimelineRowLayout {
    pub(super) fn for_message(
        message: &Message,
        previous: Option<&Message>,
        unread: bool,
        readers_by_event: &HashMap<&str, Vec<&str>>,
    ) -> Self {
        let day = message.timestamp.date_label();
        let previous_day = previous.and_then(|previous| previous.timestamp.date_label());
        let date = day.filter(|_| day != previous_day).map(ToOwned::to_owned);
        let continues_author = !unread
            && day.is_some()
            && day == previous_day
            && can_group(message)
            && previous.is_some_and(|previous| {
                previous.sender == message.sender
                    && can_group(previous)
                    && message
                        .timestamp
                        .elapsed_since(&previous.timestamp)
                        .is_some_and(|gap| gap <= Duration::from_secs(5 * 60))
            });
        Self {
            header: if continues_author {
                MessageHeader::Continuation
            } else {
                MessageHeader::Full
            },
            date,
            unread,
            public_read_receipt: readers_by_event
                .get(message.id.as_str())
                .map(|readers| format!("Read by {}", readers.join(", "))),
        }
    }

    pub(super) fn divider_height(&self) -> Pixels {
        let date = if self.date.is_some() {
            dimension::TIMELINE_DATE_DIVIDER
        } else {
            0.
        };
        let unread = if self.unread {
            dimension::UNREAD_DIVIDER
        } else {
            0.
        };
        px(date + unread)
    }

    pub(super) fn read_receipt_height(&self) -> Pixels {
        self.public_read_receipt
            .as_ref()
            .map_or(px(0.), |_| px(dimension::MESSAGE_READ_RECEIPT + space::XS))
    }

    pub(super) fn measure_plain_lines(
        &self,
        message: &Message,
        narrow: bool,
        width: Pixels,
        window: &Window,
    ) -> Option<usize> {
        if self.header != MessageHeader::Continuation || message.formatted_body().is_some() {
            return None;
        }
        let body = message.body();
        let style = window.text_style();
        let run = TextRun {
            len: body.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let lines = window
            .text_system()
            .shape_text(
                SharedString::from(body.to_owned()),
                px(typography::BODY),
                &[run],
                Some(message_body_width(narrow, width, self.header)),
                None,
            )
            .ok()?;
        Some(
            lines
                .iter()
                .map(|line| line.wrap_boundaries.len() + 1)
                .sum(),
        )
    }
}

fn can_group(message: &Message) -> bool {
    !message.is_redacted()
        && !message.is_edited()
        && message.reply_to().is_none()
        && message.attachment().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrix_workspace_core::MessageTimestamp;

    fn message(id: &str, sender: &str, seconds: u64, date: &str) -> Message {
        let time = MessageTimestamp::new("12:00 UTC".into(), "12:00".into())
            .with_calendar_time(seconds * 1000, date.into());
        Message::new(id, sender, time, "Synthetic message")
    }

    #[test]
    fn splits_groups_at_sender_date_unread_and_elapsed_time_boundaries() {
        let previous = message("$1", "@alex:example.org", 0, "Previous day");
        let next = message("$2", "@alex:example.org", 30, "Previous day");
        let later = message("$3", "@alex:example.org", 301, "Previous day");
        let tomorrow = message("$4", "@alex:example.org", 91_000, "Next day");
        let peer = message("$5", "@other:example.org", 35, "Previous day");
        let readers_by_event = HashMap::new();
        assert_eq!(
            TimelineRowLayout::for_message(&next, Some(&previous), false, &readers_by_event).header,
            MessageHeader::Continuation
        );
        for boundary in [&later, &tomorrow, &peer] {
            assert_eq!(
                TimelineRowLayout::for_message(boundary, Some(&previous), false, &readers_by_event)
                    .header,
                MessageHeader::Full
            );
        }
        assert_eq!(
            TimelineRowLayout::for_message(&next, Some(&previous), true, &readers_by_event).header,
            MessageHeader::Full
        );
        assert_eq!(
            TimelineRowLayout::for_message(&tomorrow, Some(&previous), false, &readers_by_event)
                .date
                .as_deref(),
            Some("Next day")
        );
        assert_eq!(
            TimelineRowLayout::for_message(&previous, None, false, &readers_by_event)
                .date
                .as_deref(),
            Some("Previous day")
        );
    }
}
