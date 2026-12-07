use gpui_kit::{
    Anchor, AnyElement, App, ClipboardItem, Context, Entity, Focusable, IntoElement, Render,
    Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, IndexPath, WindowExt as _,
        button::Button,
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{AuthenticatedAccount, Message, Room};

use super::{WorkspaceScreen, room_history::EarlierHistorySurface};
use crate::{
    design::{
        components::ConversationView,
        tokens::{color, dimension, space, typography},
    },
    presentation::conversation_label,
};

struct MessageSearch {
    results: Entity<ListState<MessageResults>>,
    room_observer: Option<Subscription>,
    message_revision: Option<u64>,
    started_browse: bool,
    _query_changes: Subscription,
    _events: Subscription,
}

struct MessageResults {
    screen: WeakEntity<WorkspaceScreen>,
    account: Option<AuthenticatedAccount>,
    room_id: String,
    matches: Vec<MessageMatch>,
    query: String,
}

struct MessageMatch {
    event_id: String,
    timeline_index: usize,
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
            matches: Vec::new(),
            query: String::new(),
        };
        let message_revision = self
            .current_live_rooms(cx)
            .map(|live| live.history.message_revision());
        let search =
            cx.new(|cx| MessageSearch::new(&screen, results, message_revision, window, cx));
        let focus = search.read(cx).results.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = search.clone();
            dialog
                .title(title.clone())
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| closing.update(cx, |search, cx| search.stop_browsing(cx)))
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
        let list = cx.new(|cx| ListState::new(results, window, cx).searchable(true));
        let events = cx.subscribe_in(
            &list,
            window,
            |search, list, event, window, cx| match event {
                ListEvent::Confirm(index) => {
                    if let Some(message) = list.read(cx).delegate().matches.get(index.row) {
                        search.jump_to(message.event_id.clone(), window, cx);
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
            // The pager also changes state when no messages are added.
            cx.notify();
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
                    .map(|hit| hit.event_id.clone());
                // Resolve against current messages so edits and redactions also
                // invalidate matches while the dialog is open.
                list.delegate_mut().refresh_matches(cx);
                let matches = &list.delegate().matches;
                let selection = (!matches.is_empty()).then(|| {
                    let row = selected
                        .and_then(|id| matches.iter().position(|hit| hit.event_id == id))
                        .unwrap_or_default();
                    IndexPath::new(row)
                });
                list.set_selected_index(selection, window, cx);
                cx.notify();
            });
        });
        let query_changes = cx.observe_in(&list, window, |search, list, window, cx| {
            if search.room_observer.is_none() {
                return;
            }
            let results = list.read(cx).delegate();
            let empty = results.query.is_empty();
            if empty {
                search.cancel_browse(cx);
                search.started_browse = false;
            } else if !search.started_browse {
                let screen = results.screen.clone();
                let room = results.room_id.clone();
                let account = results.account.clone();
                search.started_browse = screen
                    .update(cx, |screen, cx| {
                        screen.is_selected_conversation(account.as_ref(), &room, cx)
                            && screen.browse_earlier_history(
                                EarlierHistorySurface::Search,
                                false,
                                window,
                                cx,
                            )
                    })
                    .unwrap_or(false);
            }
        });
        Self {
            results: list,
            room_observer: Some(room_observer),
            message_revision,
            started_browse: false,
            _query_changes: query_changes,
            _events: events,
        }
    }

    fn cancel_browse(&self, cx: &mut Context<Self>) {
        let results = self.results.read(cx).delegate();
        let screen = results.screen.clone();
        let room = results.room_id.clone();
        let account = results.account.clone();
        // Closing on a screen notification must also work while that screen
        // is being updated. Defer the cancellation to its next update.
        cx.defer(move |cx| {
            let _ = screen.update(cx, |screen, cx| {
                if screen.is_selected_conversation(account.as_ref(), &room, cx)
                    && let Some(live) = &mut screen.live_rooms
                {
                    live.history.stop_browsing(EarlierHistorySurface::Search);
                }
            });
        });
    }

    fn stop_browsing(&mut self, cx: &mut Context<Self>) {
        if self.room_observer.take().is_some() {
            self.cancel_browse(cx);
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.room_observer.is_some() {
            self.stop_browsing(cx);
            window.close_dialog(cx);
        }
    }

    fn jump_to(&mut self, event_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        let results = self.results.read(cx).delegate();
        let screen = results.screen.clone();
        let room_id = results.room_id.clone();
        let account = results.account.clone();
        let _ = screen.update(cx, |screen, cx| {
            if screen.is_selected_conversation(account.as_ref(), &room_id, cx) {
                screen.reveal_message(event_id, window, cx);
            }
        });
    }
}

impl Render for MessageSearch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.results.read(cx);
        let results = list.delegate();
        let history = results.screen.upgrade().and_then(|entity| {
            let screen = entity.read(cx);
            let live = screen.current_live_rooms(cx)?;
            (!results.query.is_empty()
                && results.is_current(screen, cx)
                && live.history.timeline().is_some())
            .then(|| {
                screen.render_earlier_history(
                    color::for_dark_mode(cx.theme().is_dark()),
                    entity.downgrade(),
                    EarlierHistorySurface::Search,
                    Some(list.focus_handle(cx)),
                    cx,
                )
            })
        });
        div()
            .id("room-message-search-dialog")
            .test_support()
            .flex()
            .flex_col()
            .child(
                List::new(&self.results)
                    .h_auto()
                    .search_placeholder("Search messages")
                    .max_h(window.viewport_size().height * 0.48),
            )
            .children(history)
    }
}

impl MessageResults {
    fn is_current(&self, screen: &WorkspaceScreen, cx: &App) -> bool {
        screen.is_selected_conversation(self.account.as_ref(), &self.room_id, cx)
    }

    fn messages<'a>(&self, cx: &'a App) -> &'a [Message] {
        self.screen.upgrade().map_or(&[], |screen| {
            let screen = screen.read(cx);
            if self.is_current(screen, cx) {
                screen.conversation_messages(cx)
            } else {
                &[]
            }
        })
    }

    fn matches_query(&self, message: &Message) -> bool {
        !message.is_redacted() && message.body().to_lowercase().contains(&self.query)
    }

    fn refresh_matches(&mut self, cx: &App) {
        self.matches = if self.query.is_empty() {
            Vec::new()
        } else {
            self.messages(cx)
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, message)| self.matches_query(message))
                .map(|(timeline_index, message)| MessageMatch {
                    event_id: message.id.clone(),
                    timeline_index,
                })
                .collect()
        };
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
        self.query = query.trim().to_lowercase();
        self.refresh_matches(cx);
        crate::design::components::select_first_search_result(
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
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let hit = self.matches.get(index.row)?;
        let message = self.messages(cx).get(hit.timeline_index)?;
        if message.id != hit.event_id || !self.matches_query(message) {
            return None;
        }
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
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        let incomplete = self.screen.upgrade().is_some_and(|screen| {
            let screen = screen.read(cx);
            self.is_current(screen, cx) && screen.has_earlier_history_control(cx)
        });
        div()
            .id("message-search-empty")
            .test_support()
            .px(px(space::MD))
            .py(px(space::SM))
            .child(if self.query.is_empty() {
                "Type to search messages in this conversation"
            } else if incomplete {
                "No matches in the messages searched so far"
            } else {
                "No matching messages"
            })
    }
}
