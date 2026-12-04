use gpui_kit::{
    Anchor, AnyElement, App, ClipboardItem, Context, Entity, Focusable, IntoElement, Render,
    Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        IndexPath, WindowExt as _,
        button::Button,
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{AuthenticatedAccount, Message};

use super::WorkspaceScreen;
use crate::{
    design::{
        components::ConversationView,
        tokens::{dimension, space, typography},
    },
    presentation::conversation_label,
};

struct MessageSearch {
    screen: WeakEntity<WorkspaceScreen>,
    account: Option<AuthenticatedAccount>,
    room_id: String,
    results: Entity<ListState<MessageResults>>,
    room_observer: Option<Subscription>,
    _events: Subscription,
}

struct SearchMessage {
    event_id: String,
    author: String,
    excerpt: String,
    content: String,
}

struct MessageResults {
    messages: Vec<SearchMessage>,
    matches: Vec<usize>,
    searched: bool,
}

impl WorkspaceScreen {
    pub(super) fn room_search_trigger(&self, cx: &Context<Self>) -> AnyElement {
        Button::new("room-message-search")
            .compact()
            .icon(IconName::Search)
            .accessibility_label("Search this conversation")
            .tooltip("Search this conversation")
            .on_click(cx.listener(|screen, _, window, cx| screen.open_message_search(window, cx)))
            .into_any_element()
    }

    pub(super) fn room_overflow_trigger(&self, cx: &Context<Self>) -> AnyElement {
        let screen = cx.weak_entity();
        Button::new("room-overflow")
            .compact()
            .icon(IconName::Ellipsis)
            .accessibility_label("More conversation actions")
            .tooltip("More conversation actions")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let details = screen.clone();
                let copy = screen.clone();
                menu.accessibility_label("More conversation actions")
                    .item(PopupMenuItem::new("Conversation details").on_click(
                        move |_, window, cx| {
                            let _ = details.update(cx, |screen, cx| {
                                screen.set_conversation_view(ConversationView::Details, window, cx);
                            });
                        },
                    ))
                    .item(
                        PopupMenuItem::new("Copy Matrix room ID").on_click(move |_, _, cx| {
                            if let Some(screen) = copy.upgrade()
                                && let Some(room) = screen.read(cx).workspace.selected_room()
                            {
                                cx.write_to_clipboard(ClipboardItem::new_string(room.id.clone()));
                            }
                        }),
                    )
            })
            .into_any_element()
    }

    fn searchable_messages<'a>(&'a self, cx: &App) -> &'a [Message] {
        if self.live_rooms.is_some() {
            self.current_live_rooms(cx)
                .map_or(&[], |live| live.history.messages())
        } else {
            self.workspace
                .selected_room()
                .map_or(&[], |room| room.messages.as_slice())
        }
    }

    fn open_message_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        if !self.can_show_conversations(cx) || window.has_active_dialog(cx) {
            return;
        }
        let title = format!("Search {}", conversation_label(room));
        let room_id = room.id.clone();
        let account = self.active_account(cx).cloned();
        let screen = cx.entity();
        let results = MessageResults::new(self.searchable_messages(cx));
        let search =
            cx.new(|cx| MessageSearch::new(&screen, account, room_id, results, window, cx));
        let focus = search.read(cx).results.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = search.clone();
            dialog
                .title(title.clone())
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| {
                    closing.update(cx, |search, _| search.room_observer = None)
                })
                .child(search.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }
}

impl MessageSearch {
    fn new(
        screen: &Entity<WorkspaceScreen>,
        account: Option<AuthenticatedAccount>,
        room_id: String,
        results: MessageResults,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| ListState::new(results, window, cx).searchable(true));
        let events = cx.subscribe_in(
            &list,
            window,
            |search, list, event, window, cx| match event {
                ListEvent::Confirm(index) => {
                    if let Some(message) = list.read(cx).delegate().result(index.row) {
                        search.jump_to(message.event_id.clone(), window, cx);
                    }
                }
                ListEvent::Cancel => search.close(window, cx),
                ListEvent::Select(_) => {}
            },
        );
        let room_observer = cx.observe_in(screen, window, |search, screen, window, cx| {
            if !search.is_current(screen.read(cx), cx) {
                search.close(window, cx);
            }
        });
        Self {
            screen: screen.downgrade(),
            account,
            room_id,
            results: list,
            room_observer: Some(room_observer),
            _events: events,
        }
    }

    fn is_current(&self, screen: &WorkspaceScreen, cx: &App) -> bool {
        screen.can_show_conversations(cx)
            && screen.active_account(cx) == self.account.as_ref()
            && screen
                .workspace
                .selected_room()
                .is_some_and(|room| room.id == self.room_id)
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.room_observer.take().is_some() {
            window.close_dialog(cx);
        }
    }

    fn jump_to(&mut self, event_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        let _ = self.screen.update(cx, |screen, cx| {
            if self.is_current(screen, cx)
                && let Some(index) = screen
                    .searchable_messages(cx)
                    .iter()
                    .position(|message| message.id == event_id && !message.is_redacted())
            {
                screen.set_conversation_view(ConversationView::Messages, window, cx);
                screen.scroll_to_message(index);
                cx.notify();
            }
        });
    }
}

impl Render for MessageSearch {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("room-message-search-dialog").test_support().child(
            List::new(&self.results)
                .search_placeholder("Search loaded messages")
                .max_h(window.viewport_size().height * 0.48),
        )
    }
}

impl MessageResults {
    fn new(messages: &[Message]) -> Self {
        let messages = messages
            .iter()
            .rev()
            .filter_map(|message| {
                Some(SearchMessage {
                    event_id: message.id.clone(),
                    author: message.author_label().to_owned(),
                    excerpt: message.excerpt()?,
                    content: message.body().to_lowercase(),
                })
            })
            .collect();
        Self {
            messages,
            matches: Vec::new(),
            searched: false,
        }
    }

    fn result(&self, row: usize) -> Option<&SearchMessage> {
        self.messages.get(*self.matches.get(row)?)
    }
}

impl ListDelegate for MessageResults {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        let query = query.trim().to_lowercase();
        self.searched = !query.is_empty();
        self.matches.clear();
        if self.searched {
            self.matches.extend(
                self.messages
                    .iter()
                    .enumerate()
                    .filter(|(_, message)| message.content.contains(&query))
                    .map(|(index, _)| index),
            );
        }
        super::conversation_finder::select_first_search_result(
            |results| !results.matches.is_empty(),
            window,
            cx,
        )
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.matches.len()
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let message = self.result(index.row)?;
        Some(
            ListItem::new(("message-search-result", index.row))
                .h(px(dimension::CONVERSATION_ROW_NARROW))
                .accessibility_label(format!("{}: {}", message.author, message.excerpt))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .gap(px(space::SM))
                        .text_size(px(typography::META))
                        .child(div().flex_shrink_0().child(message.author.clone()))
                        .child(div().min_w_0().truncate().child(message.excerpt.clone())),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .id("message-search-empty")
            .test_support()
            .px(px(space::MD))
            .py(px(space::SM))
            .child(if self.searched {
                "No matching messages"
            } else {
                "Type to search messages in this conversation"
            })
    }
}
