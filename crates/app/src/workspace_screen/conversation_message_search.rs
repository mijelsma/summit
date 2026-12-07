use std::{collections::HashSet, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, ClipboardItem, Context, Entity, Focusable, IntoElement, Render,
    Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        IndexPath, WindowExt as _,
        button::Button,
        input::{Input, InputEvent, InputState},
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationSearchError, Message, Room, RoomAccess,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    design::{
        components::ConversationView,
        tokens::{dimension, space, typography},
    },
    presentation::conversation_label,
};

struct MessageSearch {
    input: Entity<InputState>,
    results: Entity<ListState<MessageResults>>,
    room_observer: Option<Subscription>,
    message_revision: Option<u64>,
    _events: Subscription,
    _input: Subscription,
}

struct MessageResults {
    screen: WeakEntity<WorkspaceScreen>,
    account: Option<AuthenticatedAccount>,
    room_id: String,
    source: Option<Rc<dyn RoomAccess>>,
    matches: Vec<Message>,
    query: String,
    next: Option<String>,
    error: Option<ConversationSearchError>,
    generation: u64,
    loading: bool,
    more: Option<Task<()>>,
}

impl WorkspaceScreen {
    pub(super) fn room_search_trigger(&self, cx: &Context<Self>) -> AnyElement {
        Button::new("room-message-search")
            .compact()
            .icon(IconName::Search)
            .accessibility_label("Search this conversation")
            .tooltip("Search this conversation")
            .track_focus(&self.room_search_focus)
            .on_click(cx.listener(|screen, _, window, cx| {
                screen.room_search_focus.focus(window, cx);
                screen.open_message_search(window, cx);
            }))
            .into_any_element()
    }

    pub(super) fn room_overflow_trigger(&self, room: &Room, cx: &Context<Self>) -> AnyElement {
        let room_id = room.id.clone();
        let account = self.active_account(cx).cloned();
        let screen = cx.weak_entity();
        Button::new("room-overflow")
            .compact()
            .icon(IconName::Ellipsis)
            .accessibility_label("More conversation actions")
            .tooltip("More conversation actions")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let details = screen.clone();
                let details_account = account.clone();
                let details_room = room_id.clone();
                let copy = screen.clone();
                let copy_account = account.clone();
                let copy_room = room_id.clone();
                menu.accessibility_label("More conversation actions")
                    .item(PopupMenuItem::new("Conversation details").on_click(
                        move |_, window, cx| {
                            let _ = details.update(cx, |screen, cx| {
                                if screen.is_selected_conversation(
                                    details_account.as_ref(),
                                    &details_room,
                                    cx,
                                ) {
                                    screen.set_conversation_view(
                                        ConversationView::Details,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        },
                    ))
                    .item(
                        PopupMenuItem::new("Copy Matrix room ID").on_click(move |_, _, cx| {
                            if let Some(screen) = copy.upgrade()
                                && screen.read(cx).is_selected_conversation(
                                    copy_account.as_ref(),
                                    &copy_room,
                                    cx,
                                )
                            {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy_room.clone()));
                            }
                        }),
                    )
            })
            .into_any_element()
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
        let results = MessageResults {
            screen: screen.downgrade(),
            account,
            room_id,
            source: self.current_live_rooms(cx).map(|live| live.source.clone()),
            matches: Vec::new(),
            query: String::new(),
            next: None,
            error: None,
            generation: 0,
            loading: false,
            more: None,
        };
        let message_revision = self
            .current_live_rooms(cx)
            .map(|live| live.history.message_revision());
        let search =
            cx.new(|cx| MessageSearch::new(&screen, results, message_revision, window, cx));
        let focus = search.read(cx).input.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = search.clone();
            dialog
                .title(title.clone())
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| closing.update(cx, |search, cx| search.cancel(cx)))
                .child(search.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }
}

impl MessageSearch {
    fn new(
        screen: &Entity<WorkspaceScreen>,
        results: MessageResults,
        message_revision: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| ListState::new(results, window, cx).searchable(false));
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search messages"));
        let submission = cx.subscribe_in(&input, window, |search, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                search.submit(window, cx);
            }
        });
        let events = cx.subscribe_in(
            &list,
            window,
            |search, list, event, window, cx| match event {
                ListEvent::Confirm(index) => {
                    if let Some(message) = list.read(cx).delegate().matches.get(index.row) {
                        search.jump_to(message.id.clone(), window, cx);
                    }
                }
                ListEvent::Cancel => search.close(window, cx),
                ListEvent::Select(_) => {}
            },
        );
        let room_observer = cx.observe_in(screen, window, |search, screen, window, cx| {
            if !search
                .results
                .read(cx)
                .delegate()
                .is_current(screen.read(cx), cx)
            {
                search.close(window, cx);
                return;
            }
            let revision = screen
                .read(cx)
                .current_live_rooms(cx)
                .map(|live| live.history.message_revision());
            if search.message_revision == revision {
                return;
            }
            search.message_revision = revision;
            search.results.update(cx, |list, cx| {
                let results = list.delegate();
                if results.query.is_empty() {
                    return;
                }
                let selected = list
                    .selected_index()
                    .and_then(|index| results.matches.get(index.row))
                    .map(|hit| hit.id.clone());
                // Resolve against current messages so edits and redactions also
                // invalidate matches while the dialog is open.
                list.delegate_mut().refresh_visible_messages(cx);
                let matches = &list.delegate().matches;
                let selection = (!matches.is_empty()).then(|| {
                    let row = selected
                        .and_then(|id| matches.iter().position(|hit| hit.id == id))
                        .unwrap_or_default();
                    IndexPath::new(row)
                });
                list.set_selected_index(selection, window, cx);
                cx.notify();
            });
        });
        Self {
            input,
            results: list,
            room_observer: Some(room_observer),
            message_revision,
            _events: events,
            _input: submission,
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.room_observer = None;
        self.results.update(cx, |list, _| {
            let results = list.delegate_mut();
            results.generation += 1;
            results.more = None;
        });
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.room_observer.is_some() {
            self.cancel(cx);
            window.close_dialog(cx);
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value();
        self.results.update(cx, |list, cx| {
            list.set_query(&query, window, cx);
            list.focus_handle(cx).focus(window, cx);
        });
    }

    fn jump_to(&mut self, event_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        let results = self.results.read(cx).delegate();
        let screen = results.screen.clone();
        let room_id = results.room_id.clone();
        let account = results.account.clone();
        let _ = screen.update(cx, |screen, cx| {
            if screen.is_selected_conversation(account.as_ref(), &room_id, cx) {
                if let Some(account) = account {
                    screen.reveal_message_reference(
                        MessageActionTarget {
                            account,
                            room_id,
                            message_id: event_id,
                        },
                        window,
                        cx,
                    );
                } else {
                    screen.reveal_message(event_id, window, cx);
                }
            }
        });
    }
}

impl Render for MessageSearch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("room-message-search-dialog")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(
                div()
                    .flex()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(Input::new(&self.input).id("room-message-search-input")),
                    )
                    .child(
                        Button::new("submit-room-search").label("Search").on_click(
                            cx.listener(|search, _, window, cx| search.submit(window, cx)),
                        ),
                    ),
            )
            .child(
                List::new(&self.results)
                    .h_auto()
                    .max_h(window.viewport_size().height * 0.48),
            )
            .when(
                self.results.read(cx).delegate().error.is_some()
                    && !self.results.read(cx).delegate().matches.is_empty(),
                |view| view.child("Could not load more results. Submit your search to try again."),
            )
    }
}

impl MessageResults {
    fn is_current(&self, screen: &WorkspaceScreen, cx: &App) -> bool {
        screen.is_selected_conversation(self.account.as_ref(), &self.room_id, cx)
    }

    fn refresh_visible_messages(&mut self, cx: &App) {
        let Some(screen) = self.screen.upgrade() else {
            return;
        };
        let screen = screen.read(cx);
        if !self.is_current(screen, cx) {
            return;
        }
        let visible = screen.conversation_messages(cx);
        if self.source.is_none() {
            let query = self.query.to_lowercase();
            self.matches = visible
                .iter()
                .rev()
                .filter(|message| {
                    !message.is_redacted() && message.body().to_lowercase().contains(&query)
                })
                .cloned()
                .collect();
        } else if let Some(timeline) = screen
            .current_live_rooms(cx)
            .and_then(|live| live.history.timeline())
        {
            self.matches
                .retain(|hit| !timeline.is_event_redacted(&hit.id));
        }
    }

    fn request_page(
        &mut self,
        cursor: Option<String>,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        let (Some(source), Some(account)) = (&self.source, &self.account) else {
            return Task::ready(());
        };
        let source = source.clone();
        let account = account.clone();
        let room_id = self.room_id.clone();
        let query = self.query.clone();
        let generation = self.generation;
        self.loading = true;
        cx.notify();
        cx.spawn_in(window, async move |list, cx| {
            let mut cursor = cursor;
            let mut seen = HashSet::new();
            let page = loop {
                let page = source
                    .search_conversation(
                        account.clone(),
                        room_id.clone(),
                        query.clone(),
                        cursor.clone(),
                    )
                    .await;
                // A server or index page can consist entirely of unavailable events.
                // Keep going so an empty page cannot hide older valid results.
                let Ok(mut page) = page else {
                    break page;
                };
                if !page.messages.is_empty() {
                    break Ok(page);
                }
                let Some(next) = page.next.take() else {
                    break Ok(page);
                };
                if !seen.insert(next.clone()) || cursor.as_ref() == Some(&next) {
                    break Ok(page);
                }
                cursor = Some(next);
            };
            let _ = list.update_in(cx, |list, window, cx| {
                let results = list.delegate_mut();
                if results.generation != generation
                    || !results
                        .screen
                        .upgrade()
                        .is_some_and(|screen| results.is_current(screen.read(cx), cx))
                {
                    return;
                }
                results.loading = false;
                match page {
                    Ok(page) => {
                        for message in page.messages {
                            if !results.matches.iter().any(|hit| hit.id == message.id) {
                                results.matches.push(message);
                            }
                        }
                        results.next = page.next.filter(|next| Some(next) != cursor.as_ref());
                        results.refresh_visible_messages(cx);
                    }
                    Err(error) => results.error = Some(error),
                }
                if list.selected_index().is_none() && !list.delegate().matches.is_empty() {
                    list.set_selected_index(Some(IndexPath::new(0)), window, cx);
                }
                cx.notify();
            });
        })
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
        self.query = query.trim().to_owned();
        self.generation += 1;
        self.matches.clear();
        self.more = None;
        self.next = None;
        self.error = None;
        self.loading = false;
        if self.query.is_empty() {
            return Task::ready(());
        }
        if self.source.is_some() {
            self.request_page(None, window, cx)
        } else {
            self.refresh_visible_messages(cx);
            crate::design::components::select_first_search_result(
                |results| !results.matches.is_empty(),
                window,
                cx,
            )
        }
    }

    fn has_more(&self, _: &App) -> bool {
        self.next.is_some() && self.error.is_none() && !self.loading
    }

    fn load_more_threshold(&self) -> usize {
        2
    }

    fn load_more(&mut self, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        if self.has_more(cx) {
            self.more = Some(self.request_page(self.next.clone(), window, cx));
        }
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
        let message = self.matches.get(index.row)?;
        let author = message.author_label().to_owned();
        let excerpt = message.excerpt()?;
        Some(
            ListItem::new(("message-search-result", index.row))
                .h(px(dimension::CONVERSATION_ROW_NARROW))
                .accessibility_label(format!("{author}: {excerpt}"))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .gap(px(space::SM))
                        .text_size(px(typography::META))
                        .child(div().flex_shrink_0().child(author))
                        .child(div().min_w_0().truncate().child(excerpt)),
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
            .child(match (self.error, self.loading, self.query.is_empty()) {
                (Some(ConversationSearchError::EncryptedSearchUnavailable), _, _) => {
                    "Open Summit Desktop to search this encrypted conversation"
                }
                (Some(ConversationSearchError::RoomUnavailable), _, _) => {
                    "This conversation is no longer available"
                }
                (Some(ConversationSearchError::RequestFailed), _, _) => {
                    "Search failed. Submit your search to try again."
                }
                (_, true, _) => "Searching messages…",
                (_, _, true) => "Search messages in this conversation",
                _ => "No matching messages",
            })
    }
}
