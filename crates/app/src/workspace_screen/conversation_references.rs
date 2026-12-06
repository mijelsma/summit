use gpui_kit::{
    AnyElement, Context, IntoElement, Pixels, Role, Task, TestSupportExt as _,
    assets::IconName,
    component::{
        Disableable as _, Icon,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    MessageReferenceError, MessageReferenceSource, ReferencedMessages, Room,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    MessageExtras,
    design::{
        components::{
            MessageBodyFormat, MessageHeader, MessageRowAccessories, MessageRowStyle, message_row,
        },
        tokens::{color::Palette, radius, space, typography},
    },
};

const REFERENCES_PAGE: usize = 12;

pub(super) struct ConversationReferences {
    limit: usize,
    results: ReferencedMessages,
    loading: Vec<String>,
    request: Option<Task<()>>,
}

impl Default for ConversationReferences {
    fn default() -> Self {
        Self {
            limit: REFERENCES_PAGE,
            results: ReferencedMessages::new(),
            loading: Vec::new(),
            request: None,
        }
    }
}

impl WorkspaceScreen {
    fn reference_ids<'a>(&'a self, room: &'a Room, source: MessageReferenceSource) -> &'a [String] {
        match source {
            MessageReferenceSource::Pins => room.pinned_event_ids(),
            MessageReferenceSource::Bookmarks => self.bookmarks.ids(),
        }
    }

    pub(super) fn refresh_message_references(&mut self, cx: &mut Context<Self>) {
        let Some(reference_source) = self.conversation_view.reference_source() else {
            return;
        };
        if !self.can_show_conversations(cx) {
            return;
        }
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(live) = self.live_rooms.as_ref() else {
            return;
        };
        let timeline = live.history.timeline();
        let ids = self.reference_ids(room, reference_source);
        let visible = ids.iter().take(self.conversation_references.limit);
        let missing: Vec<_> = visible
            .filter(|id| {
                !self.conversation_references.results.contains_key(*id)
                    && live.history.message(id).is_none()
                    && !timeline.is_some_and(|timeline| timeline.is_event_redacted(id))
            })
            .take(REFERENCES_PAGE)
            .cloned()
            .collect();
        let source = live.source.clone();
        let room_id = room.id.clone();
        let ids = match reference_source {
            MessageReferenceSource::Pins => room.pinned_event_ids(),
            MessageReferenceSource::Bookmarks => self.bookmarks.ids(),
        };
        self.conversation_references.results.retain(|id, _| {
            ids.contains(id) && !timeline.is_some_and(|timeline| timeline.is_event_redacted(id))
        });
        if self.conversation_references.loading == missing {
            return;
        }
        // Replacing the task cancels a page whose requested IDs changed on sync.
        self.conversation_references.request = None;
        self.conversation_references.loading = missing.clone();
        if missing.is_empty() {
            return;
        }
        self.conversation_references.request = Some(cx.spawn(async move |screen, cx| {
            let result = source
                .load_message_references(
                    account.clone(),
                    room_id.clone(),
                    missing.clone(),
                    reference_source,
                )
                .await;
            let _ = screen.update(cx, |screen, cx| {
                if screen.conversation_view.reference_source() != Some(reference_source)
                    || !screen.is_selected_conversation(&account, &room_id, cx)
                    || screen.conversation_references.loading != missing
                {
                    return;
                }
                let results = match result {
                    Ok(mut results) => missing
                        .into_iter()
                        .map(|id| {
                            let result = results
                                .remove(&id)
                                .unwrap_or(Err(MessageReferenceError::Unavailable));
                            (id, result)
                        })
                        .collect(),
                    Err(error) => missing
                        .into_iter()
                        .map(|id| (id, Err(error)))
                        .collect::<ReferencedMessages>(),
                };
                screen.conversation_references.results.extend(results);
                screen.conversation_references.loading.clear();
                screen.conversation_references.request = None;
                screen.refresh_message_references(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn has_available_reference(&self, event_id: &str, cx: &gpui_kit::App) -> bool {
        let (Some(source), Some(room), Some(live)) = (
            self.conversation_view.reference_source(),
            self.workspace.selected_room(),
            self.current_live_rooms(cx),
        ) else {
            return false;
        };
        self.reference_ids(room, source)
            .iter()
            .take(self.conversation_references.limit)
            .any(|id| id == event_id)
            && !live
                .history
                .timeline()
                .is_some_and(|timeline| timeline.is_event_redacted(event_id))
            && self
                .conversation_references
                .results
                .get(event_id)
                .is_some_and(|result| result.as_ref().is_ok_and(|message| !message.is_redacted()))
    }

    pub(super) fn render_message_references(
        &self,
        room: &Room,
        source: MessageReferenceSource,
        narrow: bool,
        width: Pixels,
        palette: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let labels = ReferenceLabels::for_source(source);
        if source == MessageReferenceSource::Bookmarks
            && let Some(status) = self.render_bookmarks_status(palette, cx)
        {
            return status;
        }
        let ids = self.reference_ids(room, source);
        let account = self.active_account(cx).cloned();
        let room_id = room.id.clone();
        let live_history = self.current_live_rooms(cx).map(|live| &live.history);
        let timeline = live_history.and_then(|history| history.timeline());
        let messages = self.conversation_messages(cx);
        let rows = ids
            .iter()
            .take(self.conversation_references.limit)
            .enumerate()
            .map(|(index, id)| {
                let original = messages.iter().find(|message| message.id == *id);
                let message = original.cloned().or_else(|| {
                    let fetched = self
                        .conversation_references
                        .results
                        .get(id)?
                        .as_ref()
                        .ok()?
                        .clone();
                    Some(match timeline {
                        Some(timeline) => timeline.reconcile_unloaded_message(fetched),
                        None => fetched,
                    })
                });
                let mut row = div()
                    .id(format!("{}:{id}", labels.row_id))
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border));
                let remove = account.as_ref().and_then(|account| {
                    let target = MessageActionTarget {
                        account: account.clone(),
                        room_id: room_id.clone(),
                        message_id: id.clone(),
                    };
                    match source {
                        MessageReferenceSource::Pins if room.can_manage_pins() => {
                            Some(self.unpin_message_button(target, cx))
                        }
                        MessageReferenceSource::Bookmarks => {
                            Some(self.remove_bookmark_button(target, cx))
                        }
                        MessageReferenceSource::Pins => None,
                    }
                });
                if let Some(message) = message {
                    let copy = account
                        .as_ref()
                        .filter(|_| id.starts_with('$') && !message.is_redacted())
                        .map(|account| {
                            let target = MessageActionTarget {
                                account: account.clone(),
                                room_id: room_id.clone(),
                                message_id: id.clone(),
                            };
                            Button::new(format!("copy-referenced-message-link:{id}"))
                                .ghost()
                                .compact()
                                .label("Copy message link")
                                .on_click(cx.listener(move |screen, _, _, cx| {
                                    screen.copy_message_link(target.clone(), cx)
                                }))
                        });
                    row = row.child(message_row(
                        index,
                        message,
                        MessageExtras::default(),
                        MessageRowStyle {
                            narrow,
                            width: (width - px(2. * space::LG + 2.)).max(px(1.)),
                            palette,
                            format: MessageBodyFormat::Matrix,
                            header: MessageHeader::Full,
                        },
                        MessageRowAccessories::default(),
                    ));
                    let reveal =
                        original
                            .is_some_and(|message| !message.is_redacted())
                            .then(|| {
                                let id = id.clone();
                                let room_id = room_id.clone();
                                let account = account.clone();
                                Button::new(format!("{}:{id}", labels.reveal_id))
                                    .ghost()
                                    .compact()
                                    .label("View in conversation")
                                    .on_click(cx.listener(move |screen, _, window, cx| {
                                        if screen.is_selected_conversation(
                                            account.as_ref(),
                                            &room_id,
                                            cx,
                                        ) {
                                            screen.reveal_message(id.clone(), window, cx);
                                        }
                                    }))
                            });
                    if reveal.is_some() || copy.is_some() || remove.is_some() {
                        row = row.child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap(px(space::SM))
                                .px(px(space::LG))
                                .pb(px(space::SM))
                                .children(reveal)
                                .children(copy)
                                .children(remove),
                        );
                    }
                    return row;
                }
                let redacted = timeline.is_some_and(|timeline| timeline.is_event_redacted(id));
                let fallback = if redacted {
                    labels.deleted
                } else {
                    match self
                        .conversation_references
                        .results
                        .get(id)
                        .and_then(|result| result.as_ref().err())
                    {
                        Some(MessageReferenceError::MissingKeys) => labels.missing_keys,
                        Some(MessageReferenceError::RequestFailed) => labels.failed,
                        Some(MessageReferenceError::Deleted) => labels.deleted,
                        Some(MessageReferenceError::Unavailable) => labels.unavailable,
                        None if self.conversation_references.request.is_some() => labels.loading,
                        None => labels.unavailable,
                    }
                };
                row.child(
                    div()
                        .id(labels.status_id)
                        .test_support()
                        .role(Role::Status)
                        .aria_label(fallback)
                        .px(px(space::LG))
                        .py(px(space::MD))
                        .text_size(px(typography::META))
                        .text_color(rgb(palette.text_muted))
                        .child(fallback),
                )
                .children(
                    remove.map(|button| div().px(px(space::LG)).pb(px(space::SM)).child(button)),
                )
            });
        div()
            .id(labels.pane_id)
            .test_support()
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .when(source == MessageReferenceSource::Bookmarks, |pane| {
                pane.child(
                    div()
                        .px(px(space::LG))
                        .pt(px(space::MD))
                        .text_size(px(typography::META))
                        .text_color(rgb(palette.text_muted))
                        .child("Bookmarks are saved on this device."),
                )
            })
            .child(if ids.is_empty() {
                div()
                    .id(labels.empty_id)
                    .test_support()
                    .role(Role::Status)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::SM))
                    .pt(px(space::XXL))
                    .text_color(rgb(palette.text_muted))
                    .child(Icon::new(labels.icon))
                    .child(labels.empty)
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .px(px(space::LG))
                    .py(px(space::MD))
                    .children(rows)
                    .when(
                        self.conversation_references.results.values().any(|entry| {
                            matches!(
                                entry,
                                Err(MessageReferenceError::RequestFailed
                                    | MessageReferenceError::MissingKeys)
                            )
                        }),
                        |pane| {
                            pane.child(
                                Button::new(labels.retry_id)
                                    .compact()
                                    .label(labels.retry)
                                    .disabled(self.conversation_references.request.is_some())
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.conversation_references.results.retain(
                                            |_, entry| {
                                                !matches!(
                                                    entry,
                                                    Err(MessageReferenceError::RequestFailed
                                                        | MessageReferenceError::MissingKeys)
                                                )
                                            },
                                        );
                                        screen.refresh_message_references(cx);
                                        cx.notify();
                                    })),
                            )
                        },
                    )
                    .when(ids.len() > self.conversation_references.limit, |pane| {
                        pane.child(
                            Button::new(labels.more_id)
                                .compact()
                                .label(labels.more)
                                .disabled(self.conversation_references.request.is_some())
                                .on_click(cx.listener(|screen, _, _, cx| {
                                    screen.conversation_references.limit = screen
                                        .conversation_references
                                        .limit
                                        .saturating_add(REFERENCES_PAGE);
                                    screen.refresh_message_references(cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .into_any_element()
            })
            .into_any_element()
    }
}

struct ReferenceLabels {
    pane_id: &'static str,
    row_id: &'static str,
    status_id: &'static str,
    empty_id: &'static str,
    empty: &'static str,
    reveal_id: &'static str,
    loading: &'static str,
    missing_keys: &'static str,
    failed: &'static str,
    deleted: &'static str,
    unavailable: &'static str,
    retry_id: &'static str,
    retry: &'static str,
    more_id: &'static str,
    more: &'static str,
    icon: IconName,
}

impl ReferenceLabels {
    fn for_source(source: MessageReferenceSource) -> Self {
        match source {
            MessageReferenceSource::Pins => Self {
                pane_id: "conversation-pins",
                row_id: "pinned-message",
                status_id: "pinned-message-status",
                empty_id: "pins-empty",
                empty: "No pinned messages",
                reveal_id: "reveal-pin",
                loading: "Loading pinned message…",
                missing_keys: "This pin needs encryption keys",
                failed: "Couldn’t load this pinned message",
                deleted: "Pinned message deleted",
                unavailable: "Pinned message unavailable",
                retry_id: "retry-pinned-messages",
                retry: "Retry pinned messages",
                more_id: "load-more-pins",
                more: "Show more pins",
                icon: IconName::Pin,
            },
            MessageReferenceSource::Bookmarks => Self {
                pane_id: "conversation-bookmarks",
                row_id: "bookmarked-message",
                status_id: "bookmarked-message-status",
                empty_id: "bookmarks-empty",
                empty: "No bookmarked messages",
                reveal_id: "reveal-bookmark",
                loading: "Loading bookmarked message…",
                missing_keys: "This bookmark needs encryption keys",
                failed: "Couldn’t load this bookmarked message",
                deleted: "Bookmarked message deleted",
                unavailable: "Bookmarked message unavailable",
                retry_id: "retry-bookmarked-messages",
                retry: "Retry bookmarked messages",
                more_id: "load-more-bookmarks",
                more: "Show more bookmarks",
                icon: IconName::Bookmark,
            },
        }
    }
}
