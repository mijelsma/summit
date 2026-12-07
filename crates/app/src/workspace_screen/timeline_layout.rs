use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use gpui_kit::{App, Font, Pixels, SharedString, Size, TextRun, Window, px, size};
use matrix_workspace_core::{
    ConversationTimeline, FormattedMessageBody, MemberAvatar, Message, RoomReadState,
};

use crate::{
    MessageExtras,
    design::{
        components::{MessageHeader, formatted_message_height, message_body_width},
        tokens::{dimension, space, typography},
    },
};

#[derive(Default)]
pub(super) struct TimelineLayoutCache {
    state: RefCell<LayoutCacheState>,
}

#[derive(Default)]
struct LayoutCacheState {
    prepared: Option<(TimelineLayoutKey, Rc<TimelineLayout>)>,
    formatted_heights: HashMap<String, FormattedHeight>,
    dirty: bool,
    prepended: usize,
}

struct FormattedHeight {
    body: FormattedMessageBody,
    width: Pixels,
    height: Pixels,
}

#[derive(PartialEq)]
pub(super) struct TimelineLayoutKey {
    pub(super) read_state: Option<RoomReadState>,
    pub(super) width: Pixels,
    pub(super) narrow: bool,
    pub(super) font: Font,
    pub(super) rem_size: Pixels,
}

/// Derived geometry for one history and viewport. The message content stays with
/// its existing owner and is only cloned for the rows that GPUI mounts.
pub(super) struct TimelineLayout {
    pub(super) rows: Vec<TimelineRowLayout>,
    pub(super) sizes: Rc<Vec<Size<Pixels>>>,
    pub(super) height: Pixels,
    pub(super) author_avatars: HashMap<String, Option<MemberAvatar>>,
}

impl TimelineLayoutCache {
    pub(super) fn invalidate(&mut self) {
        self.state.get_mut().dirty = true;
    }

    pub(super) fn prepend(&mut self, count: usize) {
        let state = self.state.get_mut();
        state.prepended += count;
        state.dirty = true;
    }

    pub(super) fn prepare(
        &self,
        key: TimelineLayoutKey,
        timeline: Option<&ConversationTimeline>,
        messages: &[Message],
        extras: &HashMap<String, MessageExtras>,
        window: &mut Window,
        cx: &mut App,
    ) -> (Rc<TimelineLayout>, Pixels) {
        let mut state = self.state.borrow_mut();
        if let Some((cached_key, layout)) = state.prepared.as_ref()
            && !state.dirty
            && cached_key == &key
            && layout.rows.len() == messages.len()
        {
            return (layout.clone(), px(0.));
        }
        if state.prepared.as_ref().is_some_and(|(previous, _)| {
            previous.font != key.font || previous.rem_size != key.rem_size
        }) {
            state.formatted_heights.clear();
        }
        let layout = Rc::new(state.measure(&key, timeline, messages, extras, window, cx));
        let prepended = std::mem::take(&mut state.prepended);
        let prepend_height = if prepended > 0 {
            state.prepared.as_ref().map_or(px(0.), |(_, previous)| {
                // A new predecessor can change the first retained message's
                // header or divider. Include that difference in the anchor.
                match (previous.sizes.get(1), layout.sizes.get(1 + prepended)) {
                    (Some(old_first), Some(new_first)) => {
                        layout.sizes[1..=prepended]
                            .iter()
                            .map(|row| row.height)
                            .sum::<Pixels>()
                            + new_first.height
                            - old_first.height
                    }
                    _ => px(0.),
                }
            })
        } else {
            px(0.)
        };
        state.prepared = Some((key, layout.clone()));
        state.dirty = false;
        (layout, prepend_height)
    }
}

impl LayoutCacheState {
    fn measure(
        &mut self,
        key: &TimelineLayoutKey,
        timeline: Option<&ConversationTimeline>,
        messages: &[Message],
        extras: &HashMap<String, MessageExtras>,
        window: &mut Window,
        cx: &mut App,
    ) -> TimelineLayout {
        let unread_index = key
            .read_state
            .as_ref()
            .and_then(|state| state.first_unread_index(messages));
        let readers_by_event = timeline
            .map(ConversationTimeline::public_readers_by_event)
            .unwrap_or_default();
        let mut author_avatars = HashMap::new();
        if timeline.is_some() {
            // The newest observed membership is authoritative, including a removed avatar.
            for message in messages.iter().rev() {
                if !author_avatars.contains_key(&message.sender) {
                    author_avatars.insert(message.sender.clone(), message.author_avatar().cloned());
                }
            }
        }
        let mut rows = Vec::with_capacity(messages.len());
        let mut sizes = Vec::with_capacity(messages.len() + usize::from(timeline.is_some()));
        if timeline.is_some() {
            sizes.push(size(key.width, px(dimension::HISTORY_CONTROL_ROW)));
        }
        // Reuse measurements during sync while dropping stale or redacted bodies.
        let mut previous_heights = std::mem::take(&mut self.formatted_heights);
        for (index, message) in messages.iter().enumerate() {
            let row = TimelineRowLayout::for_message(
                message,
                index.checked_sub(1).map(|previous| &messages[previous]),
                unread_index == Some(index),
                &readers_by_event,
            );
            let rich_body_height = message
                .formatted_body()
                .filter(|_| !message.is_redacted() && message.attachment().is_none())
                .map(|body| {
                    let width = message_body_width(key.narrow, key.width, row.header);
                    let measured = previous_heights
                        .remove(&message.id)
                        .filter(|cached| cached.width == width && cached.body.html() == body.html())
                        .unwrap_or_else(|| FormattedHeight {
                            body: body.clone(),
                            width,
                            height: formatted_message_height(body.html(), width, window, cx),
                        });
                    let height = measured.height;
                    self.formatted_heights.insert(message.id.clone(), measured);
                    height
                });
            let height = super::timeline_message_height(
                message,
                extras,
                key.narrow,
                key.width,
                timeline.is_some_and(|timeline| timeline.has_reactions(&message.id)),
                &row,
                rich_body_height,
                window,
            );
            sizes.push(size(key.width, height));
            rows.push(row);
        }
        let height = sizes.iter().fold(px(0.), |total, row| total + row.height);
        TimelineLayout {
            rows,
            sizes: Rc::new(sizes),
            height,
            author_avatars,
        }
    }
}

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
        let width = message_body_width(narrow, width, self.header);
        (self.header == MessageHeader::Continuation)
            .then(|| shaped_line_count(message.body(), width, window))
            .flatten()
    }
}

fn shaped_line_count(body: &str, width: Pixels, window: &Window) -> Option<usize> {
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
            Some(width),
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

    #[gpui_kit::test]
    fn reuses_timeline_geometry_until_layout_inputs_or_history_change(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (_, cx) = cx.add_window_view(|_, _| gpui_kit::EmptyView);
        cx.update(|window, cx| {
            let mut cache = TimelineLayoutCache::default();
            let mut timeline = ConversationTimeline::default();
            timeline.append(matrix_workspace_core::RoomTimeline {
                messages: vec![
                    message("$1", "@alex:example.org", 0, "Today"),
                    message("$2", "@alex:example.org", 60, "Today"),
                ],
                ..Default::default()
            });
            let rem_size = window.rem_size();
            let key = |width, read_state, font| TimelineLayoutKey {
                width: px(width),
                narrow: width < 720.,
                read_state,
                font,
                rem_size,
            };
            let extras = HashMap::new();
            let font = window.text_style().font();
            let mut prepare = |cache: &TimelineLayoutCache, key| {
                cache
                    .prepare(
                        key,
                        Some(&timeline),
                        timeline.messages(),
                        &extras,
                        window,
                        cx,
                    )
                    .0
            };
            let wide = prepare(&cache, key(800., None, font.clone()));
            let same = prepare(&cache, key(800., None, font.clone()));
            assert!(Rc::ptr_eq(&wide, &same));
            assert_eq!(wide.rows[1].header, MessageHeader::Continuation);
            let narrow = prepare(&cache, key(360., None, font.clone()));
            assert_eq!(narrow.sizes[0].width, px(360.));
            let unread_state = RoomReadState {
                unread_count: 1,
                marker: Some("$1".into()),
            };
            let unread = prepare(&cache, key(360., Some(unread_state.clone()), font));
            assert!(unread.rows[1].unread);
            assert_eq!(unread.rows[1].header, MessageHeader::Full);
            let monospace = gpui_kit::font("monospace");
            let different_font = prepare(
                &cache,
                key(360., Some(unread_state.clone()), monospace.clone()),
            );
            assert!(!Rc::ptr_eq(&unread, &different_font));
            cache.invalidate();
            let refreshed = prepare(&cache, key(360., Some(unread_state), monospace));
            assert!(!Rc::ptr_eq(&different_font, &refreshed));
        });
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
