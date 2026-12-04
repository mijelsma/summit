use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, IndexPath, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AuthenticatedAccount, Room, RoomKind};

use super::WorkspaceScreen;
use crate::{
    design::{
        components::SidebarDestination,
        tokens::{color::Palette, dimension, space, typography},
    },
    presentation::conversation_label,
};

pub(super) struct ConversationFinder {
    screen: WeakEntity<WorkspaceScreen>,
    account: Option<AuthenticatedAccount>,
    results: Entity<ListState<ConversationResults>>,
    account_observer: Option<Subscription>,
    _events: Subscription,
    return_focus: Option<FocusHandle>,
}

struct ConversationChoice {
    id: String,
    name: String,
    normalized_name: String,
    kind: RoomKind,
}

struct ConversationResults {
    scope: ConversationSearchScope,
    choices: Vec<ConversationChoice>,
    matching: Vec<usize>,
}

pub(super) enum ConversationFinderTrigger {
    Sidebar,
    TopBar,
}

#[derive(Clone, Copy)]
enum ConversationSearchScope {
    NewMessage,
    Workspace,
    DirectMessages,
}

impl ConversationSearchScope {
    fn includes(self, kind: RoomKind) -> bool {
        match self {
            Self::Workspace | Self::NewMessage => true,
            Self::DirectMessages => matches!(kind, RoomKind::Direct | RoomKind::Group),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::NewMessage => "New message",
            Self::Workspace => "Find a conversation",
            Self::DirectMessages => "Find a DM",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::NewMessage => "Search channels or people",
            Self::Workspace => "Search channels, DMs and groups",
            Self::DirectMessages => "Search direct messages and groups",
        }
    }

    fn empty_label(self, has_choices: bool) -> &'static str {
        match self {
            Self::Workspace | Self::NewMessage => "No matching conversations",
            Self::DirectMessages if has_choices => "No matching DMs or groups",
            Self::DirectMessages => "No direct messages or groups yet",
        }
    }
}

impl WorkspaceScreen {
    pub(super) fn can_start_new_message(&self, cx: &App) -> bool {
        self.can_show_conversations(cx)
            && (!self.workspace.rooms().is_empty() || self.can_create_conversation(cx))
    }

    pub(super) fn start_new_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_new_message(cx) || window.has_active_dialog(cx) {
            return;
        }
        let finder = if let Some(finder) = &self.new_message {
            finder.clone()
        } else {
            let screen = cx.entity();
            let account = self.active_account(cx).cloned();
            let results = ConversationResults::new(
                self.workspace.rooms(),
                ConversationSearchScope::NewMessage,
            );
            let return_focus = window.focused(cx);
            let finder = cx.new(|cx| {
                ConversationFinder::new(&screen, account, results, return_focus, window, cx)
            });
            self.stop_editor_typing();
            if let Some(live) = &mut self.live_rooms {
                live.mention_picker = None;
            }
            self.new_message = Some(finder.clone());
            cx.notify();
            finder
        };
        let focus = finder.read(cx).results.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    pub(super) fn new_message_trigger(
        &self,
        style: ButtonCustomVariant,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        self.can_start_new_message(cx).then(|| {
            Button::new("workspace-new-message")
                .compact()
                .custom(style)
                .icon(IconName::SquarePen)
                .accessibility_label("New message")
                .tooltip("New message")
                .track_focus(&self.new_message_focus)
                .on_click(cx.listener(|screen, _, window, cx| {
                    screen.new_message_focus.focus(window, cx);
                    screen.start_new_message(window, cx);
                }))
                .into_any_element()
        })
    }

    pub(super) fn conversation_finder_trigger(
        &self,
        placement: ConversationFinderTrigger,
        palette: Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        use ConversationFinderTrigger::*;
        let scope = match (&placement, self.sidebar_destination) {
            (Sidebar, SidebarDestination::DirectMessages) => {
                ConversationSearchScope::DirectMessages
            }
            _ => ConversationSearchScope::Workspace,
        };
        let (id, label, focus) = match placement {
            Sidebar => (
                "workspace-conversation-search",
                scope.title(),
                &self.conversation_finder_focus,
            ),
            TopBar => (
                "top-bar-conversation-search",
                "Search conversations",
                &self.top_bar_search_focus,
            ),
        };
        let action_focus = focus.clone();
        Button::new(id)
            .compact()
            .accessibility_label(label)
            .track_focus(focus)
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(
                        rgb(match placement {
                            TopBar => palette.nav_search,
                            Sidebar => palette.nav_hover,
                        })
                        .into(),
                    )
                    .foreground(rgb(palette.nav_text).into())
                    .hover(rgb(palette.nav_search).into())
                    .active(rgb(palette.nav_hover).into()),
            )
            .h(px(match placement {
                TopBar => dimension::WORKSPACE_TOP_BAR_ACTION,
                Sidebar => dimension::HEADER_ACTION,
            }))
            .w_full()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(space::SM))
                    .text_size(px(typography::META))
                    .child(Icon::new(IconName::Search).size(px(typography::BODY)))
                    .child(div().min_w_0().truncate().child(label)),
            )
            .on_click(cx.listener(move |screen, _, window, cx| {
                action_focus.focus(window, cx);
                screen.open_conversation_finder(scope, window, cx);
            }))
            .into_any_element()
    }

    pub(super) fn open_finder_from_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = event.keystroke.modifiers;
        if event.keystroke.key == "k"
            && modifiers.number_of_modifiers() == 1
            && modifiers.secondary(cx)
            && self.open_conversation_finder(ConversationSearchScope::Workspace, window, cx)
        {
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    fn open_conversation_finder(
        &self,
        scope: ConversationSearchScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.can_show_conversations(cx)
            || self.workspace.rooms().is_empty()
            || window.has_active_dialog(cx)
        {
            return false;
        }
        let screen = cx.entity();
        let account = self.active_account(cx).cloned();
        let results = ConversationResults::new(self.workspace.rooms(), scope);
        let finder =
            cx.new(|cx| ConversationFinder::new(&screen, account, results, None, window, cx));
        let focus = finder.read(cx).results.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = finder.clone();
            dialog
                .title(scope.title())
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| {
                    closing.update(cx, |finder, _| finder.account_observer = None)
                })
                .child(finder.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        true
    }
}

impl ConversationFinder {
    fn new(
        screen: &Entity<WorkspaceScreen>,
        account: Option<AuthenticatedAccount>,
        results: ConversationResults,
        return_focus: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list = cx.new(|cx| {
            let first = results.first_index();
            let mut list = ListState::new(results, window, cx).searchable(true);
            list.set_selected_index(first, window, cx);
            list
        });
        let events = cx.subscribe_in(
            &list,
            window,
            |finder, list, event, window, cx| match event {
                ListEvent::Confirm(index) => {
                    if let Some(choice) = list.read(cx).delegate().choice(index.row) {
                        finder.choose(choice.id.clone(), window, cx);
                    }
                }
                ListEvent::Cancel => finder.close(window, cx),
                ListEvent::Select(_) => {}
            },
        );
        let account_observer = cx.observe_in(screen, window, |finder, screen, window, cx| {
            if finder.account_observer.is_some() && !finder.matches_workspace(screen.read(cx), cx) {
                finder.close(window, cx);
            }
        });
        Self {
            screen: screen.downgrade(),
            account,
            results: list,
            account_observer: Some(account_observer),
            _events: events,
            return_focus,
        }
    }

    pub(super) fn matches_workspace(&self, screen: &WorkspaceScreen, cx: &App) -> bool {
        screen.can_show_conversations(cx) && screen.active_account(cx) == self.account.as_ref()
    }

    fn choose(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let scope = self.scope(cx);
        self.close(window, cx);
        let _ = self.screen.update(cx, |screen, cx| {
            if !self.matches_workspace(screen, cx) {
                return;
            }
            // A directory update can remove or reclassify a room while the finder is open.
            if !screen
                .workspace
                .rooms()
                .iter()
                .any(|room| room.id == id && scope.includes(room.kind))
            {
                return;
            }
            screen.select_room(id, window, cx);
            screen.focus_composer(window, cx);
        });
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account_observer.take().is_none() {
            return;
        }
        if matches!(self.scope(cx), ConversationSearchScope::NewMessage) {
            let _ = self.screen.update(cx, |screen, cx| {
                screen.new_message = None;
                cx.notify();
            });
            if let Some(focus) = self.return_focus.take() {
                focus.focus(window, cx);
            }
        } else {
            window.close_dialog(cx);
        }
    }

    fn scope(&self, cx: &App) -> ConversationSearchScope {
        self.results.read(cx).delegate().scope
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        TestAppContext,
        test::{TestQueryExt as _, TestWindowExt as _},
    };

    use super::*;

    #[gpui_kit::test]
    fn mismatched_chooser_is_hidden_before_the_account_observer_runs(cx: &mut TestAppContext) {
        let (handle, screen) = super::super::tests::open_preview(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("workspace-new-message", cx);
            window.render_frame(cx);
            assert!(window.try_find("new-message-heading").is_some());

            let finder = screen.read(cx).new_message.clone().unwrap();
            finder.update(cx, |finder, _| {
                finder.account = Some(AuthenticatedAccount::new(
                    "@sam:previous.test".into(),
                    "https://previous.test/".into(),
                ));
            });
            // Render while the previous account's chooser is still stored.
            window.render_frame(cx);
            assert!(screen.read(cx).new_message.is_some());
            assert!(window.try_find("new-message-heading").is_none());
            window.find_by_label("Message #general");
        })
        .unwrap();
    }
}

impl Render for ConversationFinder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scope = self.scope(cx);
        let list = List::new(&self.results)
            .search_placeholder(scope.placeholder())
            .max_h(window.viewport_size().height * 0.48);
        let palette = crate::design::tokens::color::for_dark_mode(cx.theme().is_dark());
        let inline = matches!(scope, ConversationSearchScope::NewMessage);
        let start_direct = inline
            && self
                .screen
                .upgrade()
                .is_some_and(|screen| screen.read(cx).can_create_conversation(cx));
        div()
            .id("workspace-conversation-finder")
            .test_support()
            .when(inline, |finder| {
                finder
                    .on_key_down(cx.listener(|finder, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            window.prevent_default();
                            cx.stop_propagation();
                            finder.close(window, cx);
                        }
                    }))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("new-message-heading")
                            .test_support()
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(scope.title())
                            .h(px(dimension::HEADER))
                            .px(px(space::LG))
                            .border_b_1()
                            .border_color(rgb(palette.border))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(typography::TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(scope.title()),
                            )
                            .child(
                                Button::new("close-new-message")
                                    .compact()
                                    .icon(IconName::X)
                                    .accessibility_label("Close new message")
                                    .on_click(cx.listener(|finder, _, window, cx| {
                                        finder.close(window, cx)
                                    })),
                            ),
                    )
            })
            .child(
                div()
                    .when(inline, |row| {
                        row.flex()
                            .items_start()
                            .gap(px(space::SM))
                            .px(px(space::LG))
                            .pt(px(space::MD))
                            .child(
                                div()
                                    .pt(px(space::SM))
                                    .text_size(px(typography::META))
                                    .text_color(rgb(palette.text_muted))
                                    .child("To"),
                            )
                    })
                    .child(div().min_w_0().flex_1().child(list)),
            )
            .when(start_direct, |finder| {
                finder.child(
                    div().px(px(space::LG)).pt(px(space::SM)).child(
                        Button::new("compose-new-direct-message")
                            .label("New direct message")
                            .on_click(cx.listener(|finder, _, window, cx| {
                                finder.close(window, cx);
                                let _ = finder.screen.update(cx, |screen, cx| {
                                    screen.open_new_direct_message(window, cx)
                                });
                            })),
                    ),
                )
            })
    }
}

impl ConversationResults {
    fn new(rooms: &[Room], scope: ConversationSearchScope) -> Self {
        let choices: Vec<_> = rooms
            .iter()
            .filter(|room| scope.includes(room.kind))
            .map(|room| ConversationChoice {
                id: room.id.clone(),
                name: conversation_label(room),
                normalized_name: room.name.to_lowercase(),
                kind: room.kind,
            })
            .collect();
        let matching = (0..choices.len()).collect();
        Self {
            scope,
            choices,
            matching,
        }
    }

    fn first_index(&self) -> Option<IndexPath> {
        (!self.matching.is_empty()).then_some(IndexPath::default())
    }

    fn choice(&self, row: usize) -> Option<&ConversationChoice> {
        self.choices.get(*self.matching.get(row)?)
    }

    fn filter(&mut self, query: &str) {
        let normalized = query.trim().trim_start_matches('#').trim().to_lowercase();
        let words: Vec<_> = normalized.split_whitespace().collect();
        self.matching = self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| {
                words
                    .iter()
                    .all(|word| choice.normalized_name.contains(word))
            })
            .map(|(index, _)| index)
            .collect();
        self.matching.sort_by_key(|index| {
            !self.choices[*index]
                .normalized_name
                .starts_with(&normalized)
        });
    }
}

impl ListDelegate for ConversationResults {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.filter(query);
        select_first_search_result(|results| !results.matching.is_empty(), window, cx)
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.matching.len()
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
        let choice = self.choice(index.row)?;
        let kind = match choice.kind {
            RoomKind::Channel => "Channel",
            RoomKind::Direct => "DM",
            RoomKind::Group => "Group",
        };
        Some(
            ListItem::new(("conversation-finder-result", index.row))
                .h(px(dimension::CONVERSATION_ROW_NARROW))
                .accessibility_label(format!("Open {}, {kind}", choice.name))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(space::SM))
                        .child(div().min_w(px(0.)).truncate().child(choice.name.clone()))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(typography::META))
                                .text_color(cx.theme().muted_foreground)
                                .child(kind),
                        ),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        let label = self.scope.empty_label(!self.choices.is_empty());
        div()
            .id("conversation-finder-empty")
            .test_support()
            .role(Role::Status)
            .aria_label(label)
            .p(px(space::LG))
            .text_color(cx.theme().muted_foreground)
            .child(label)
    }
}

// Apply the fresh list selection after GPUI seeds it from the previous layout.
pub(super) fn select_first_search_result<D: ListDelegate>(
    has_matches: impl Fn(&D) -> bool + 'static,
    window: &mut Window,
    cx: &mut Context<ListState<D>>,
) -> Task<()> {
    let list = cx.weak_entity();
    window.defer(cx, move |window, cx| {
        let _ = list.update(cx, |list, cx| {
            let first = has_matches(list.delegate()).then_some(IndexPath::default());
            list.set_selected_index(first, window, cx);
            cx.notify();
        });
    });
    cx.notify();
    Task::ready(())
}
