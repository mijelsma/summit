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
use matrix_workspace_core::{PinnedMessageError, PinnedMessages, Room};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    MessageExtras,
    design::{
        components::{
            ConversationView, MessageBodyFormat, MessageHeader, MessageRowAccessories,
            MessageRowStyle, message_row,
        },
        tokens::{color::Palette, radius, space, typography},
    },
};

const PINS_PAGE: usize = 12;

pub(super) struct ConversationPins {
    limit: usize,
    results: PinnedMessages,
    loading: Vec<String>,
    request: Option<Task<()>>,
}

impl Default for ConversationPins {
    fn default() -> Self {
        Self {
            limit: PINS_PAGE,
            results: PinnedMessages::new(),
            loading: Vec::new(),
            request: None,
        }
    }
}

impl WorkspaceScreen {
    pub(super) fn refresh_pinned_messages(&mut self, cx: &mut Context<Self>) {
        if self.conversation_view != ConversationView::Pins || !self.can_show_conversations(cx) {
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
        let visible = room
            .pinned_event_ids()
            .iter()
            .take(self.conversation_pins.limit);
        let missing: Vec<_> = visible
            .filter(|id| {
                !self.conversation_pins.results.contains_key(*id)
                    && live.history.message(id).is_none()
                    && !timeline.is_some_and(|timeline| timeline.is_event_redacted(id))
            })
            .take(PINS_PAGE)
            .cloned()
            .collect();
        let source = live.source.clone();
        let room_id = room.id.clone();
        self.conversation_pins.results.retain(|id, _| {
            room.pinned_event_ids().contains(id)
                && !timeline.is_some_and(|timeline| timeline.is_event_redacted(id))
        });
        if self.conversation_pins.loading == missing {
            return;
        }
        // Replacing the task cancels a page whose requested IDs changed on sync.
        self.conversation_pins.request = None;
        self.conversation_pins.loading = missing.clone();
        if missing.is_empty() {
            return;
        }
        self.conversation_pins.request = Some(cx.spawn(async move |screen, cx| {
            let result = source
                .load_pinned_messages(account.clone(), room_id.clone(), missing.clone())
                .await;
            let _ = screen.update(cx, |screen, cx| {
                if screen.conversation_view != ConversationView::Pins
                    || !screen.is_selected_conversation(&account, &room_id, cx)
                    || screen.conversation_pins.loading != missing
                {
                    return;
                }
                let results = match result {
                    Ok(mut results) => missing
                        .into_iter()
                        .map(|id| {
                            let result = results
                                .remove(&id)
                                .unwrap_or(Err(PinnedMessageError::Unavailable));
                            (id, result)
                        })
                        .collect(),
                    Err(error) => missing
                        .into_iter()
                        .map(|id| (id, Err(error)))
                        .collect::<PinnedMessages>(),
                };
                screen.conversation_pins.results.extend(results);
                screen.conversation_pins.loading.clear();
                screen.conversation_pins.request = None;
                screen.refresh_pinned_messages(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn render_pinned_messages(
        &self,
        room: &Room,
        narrow: bool,
        width: Pixels,
        palette: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ids = room.pinned_event_ids();
        let account = self.active_account(cx).cloned();
        let room_id = room.id.clone();
        let live_history = self.current_live_rooms(cx).map(|live| &live.history);
        let timeline = live_history.and_then(|history| history.timeline());
        let messages = self.conversation_messages(cx);
        let rows = ids
            .iter()
            .take(self.conversation_pins.limit)
            .enumerate()
            .map(|(index, id)| {
                let original = messages.iter().find(|message| message.id == *id);
                let message = original.cloned().or_else(|| {
                    let fetched = self
                        .conversation_pins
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
                    .id(format!("pinned-message:{id}"))
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border));
                let unpin = account
                    .as_ref()
                    .filter(|_| room.can_manage_pins())
                    .map(|account| {
                        self.unpin_message_button(
                            MessageActionTarget {
                                account: account.clone(),
                                room_id: room_id.clone(),
                                message_id: id.clone(),
                            },
                            cx,
                        )
                    });
                if let Some(message) = message {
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
                                Button::new(format!("reveal-pin:{id}"))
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
                    if reveal.is_some() || unpin.is_some() {
                        row = row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(space::SM))
                                .px(px(space::LG))
                                .pb(px(space::SM))
                                .children(reveal)
                                .children(unpin),
                        );
                    }
                    return row;
                }
                let redacted = timeline.is_some_and(|timeline| timeline.is_event_redacted(id));
                let fallback = if redacted {
                    "Pinned message deleted"
                } else {
                    match self
                        .conversation_pins
                        .results
                        .get(id)
                        .and_then(|result| result.as_ref().err())
                    {
                        Some(PinnedMessageError::MissingKeys) => "This pin needs encryption keys",
                        Some(PinnedMessageError::RequestFailed) => {
                            "Couldn’t load this pinned message"
                        }
                        Some(PinnedMessageError::Deleted) => "Pinned message deleted",
                        Some(PinnedMessageError::Unavailable) => "Pinned message unavailable",
                        None if self.conversation_pins.request.is_some() => {
                            "Loading pinned message…"
                        }
                        None => "Pinned message unavailable",
                    }
                };
                row.child(
                    div()
                        .id("pinned-message-status")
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
                    unpin.map(|button| div().px(px(space::LG)).pb(px(space::SM)).child(button)),
                )
            });
        div()
            .id("conversation-pins")
            .test_support()
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .child(if ids.is_empty() {
                div()
                    .id("pins-empty")
                    .test_support()
                    .role(Role::Status)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::SM))
                    .pt(px(space::XXL))
                    .text_color(rgb(palette.text_muted))
                    .child(Icon::new(IconName::Pin))
                    .child("No pinned messages")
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
                        self.conversation_pins.results.values().any(|entry| {
                            matches!(
                                entry,
                                Err(PinnedMessageError::RequestFailed
                                    | PinnedMessageError::MissingKeys)
                            )
                        }),
                        |pane| {
                            pane.child(
                                Button::new("retry-pinned-messages")
                                    .compact()
                                    .label("Retry pinned messages")
                                    .disabled(self.conversation_pins.request.is_some())
                                    .on_click(cx.listener(|screen, _, _, cx| {
                                        screen.conversation_pins.results.retain(|_, entry| {
                                            !matches!(
                                                entry,
                                                Err(PinnedMessageError::RequestFailed
                                                    | PinnedMessageError::MissingKeys)
                                            )
                                        });
                                        screen.refresh_pinned_messages(cx);
                                        cx.notify();
                                    })),
                            )
                        },
                    )
                    .when(ids.len() > self.conversation_pins.limit, |pane| {
                        pane.child(
                            Button::new("load-more-pins")
                                .compact()
                                .label("Show more pins")
                                .disabled(self.conversation_pins.request.is_some())
                                .on_click(cx.listener(|screen, _, _, cx| {
                                    screen.conversation_pins.limit =
                                        screen.conversation_pins.limit.saturating_add(PINS_PAGE);
                                    screen.refresh_pinned_messages(cx);
                                    cx.notify();
                                })),
                        )
                    })
                    .into_any_element()
            })
            .into_any_element()
    }
}
