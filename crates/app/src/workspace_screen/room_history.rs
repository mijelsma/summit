use std::collections::{HashMap, HashSet, VecDeque};

use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FocusHandle, IntoElement, Pixels, Role, ScrollStrategy,
    Task, TestSupportExt as _, WeakEntity, Window,
    base::VirtualListScrollHandle,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationTimeline, MatrixDataSource, Message, MessageEdit, Room,
    RoomHistoryError, RoomHistoryPage, RoomHistoryRequest, RoomTimeline,
};

use super::{WorkspaceScreen, timeline_layout::TimelineLayoutCache};
use crate::{
    WorkspaceStatus,
    design::{
        components::{ConversationView, WorkspaceEmptyState, status_banner, workspace_empty_state},
        tokens::{color::Palette, dimension, space, typography},
    },
};

// Limit each browse to a handful of pages, including pages with no visible events.
const BROWSE_PAGES: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum EarlierHistorySurface {
    Timeline,
    Search,
    SharedItems,
}

struct HistoryBrowse {
    surface: EarlierHistorySurface,
    remaining: u8,
}

const RETAINED_ROOMS: usize = 6;
const RETAINED_MESSAGES_PER_ROOM: usize = 2_000;

pub(super) struct MessageReveal {
    account: Option<AuthenticatedAccount>,
    room_id: String,
    event_id: String,
}

#[derive(Default)]
pub(super) struct RoomHistory {
    request_id: u64,
    message_revision: u64,
    phase: HistoryPhase,
    browse: Option<HistoryBrowse>,
    retained: VecDeque<RetainedHistory>,
    awaiting_history: HashMap<String, Vec<RoomTimeline>>,
}

#[derive(Default)]
enum HistoryPhase {
    #[default]
    Idle,
    Loading {
        _task: Task<()>,
    },
    Loaded(Box<LoadedHistory>),
    Failed(RoomHistoryError),
}

struct RetainedHistory {
    room_id: String,
    loaded: Box<LoadedHistory>,
    scroll: VirtualListScrollHandle,
}

struct LoadedHistory {
    timeline: ConversationTimeline,
    layout: TimelineLayoutCache,
    source: MatrixDataSource,
    cached_refresh: Option<Task<()>>,
    earlier: EarlierHistory,
    fetched_positions: HashSet<String>,
}

enum EarlierHistory {
    Available(String),
    Loading { position: String, _task: Task<()> },
    Failed(String),
    Exhausted,
}

impl EarlierHistory {
    fn with_position(position: Option<String>) -> Self {
        position.map_or(Self::Exhausted, Self::Available)
    }
}

impl LoadedHistory {
    fn can_retain(&self) -> bool {
        self.source == MatrixDataSource::Homeserver
            && !self.timeline.has_unavailable_encrypted_events()
            && (1..=RETAINED_MESSAGES_PER_ROOM).contains(&self.timeline.messages().len())
    }

    fn append(&mut self, incoming: RoomTimeline) -> bool {
        let changed = self.timeline.append(incoming);
        if changed {
            self.layout.invalidate();
        }
        changed
    }
}

impl RoomHistory {
    pub(super) fn message_revision(&self) -> u64 {
        self.message_revision
    }

    fn set_phase(&mut self, phase: HistoryPhase) {
        self.phase = phase;
        self.browse = None;
        self.message_revision = self.message_revision.wrapping_add(1);
    }

    pub(super) fn stop_browsing(&mut self, surface: EarlierHistorySurface) {
        if self
            .browse
            .as_ref()
            .is_some_and(|browse| browse.surface == surface)
        {
            self.browse = None;
        }
    }

    pub(super) fn is_cached(&self) -> bool {
        matches!(&self.phase, HistoryPhase::Loaded(loaded) if loaded.source == MatrixDataSource::DeviceCache)
    }

    pub(super) fn message(&self, id: &str) -> Option<&Message> {
        self.messages().iter().find(|message| message.id == id)
    }

    pub(super) fn messages(&self) -> &[Message] {
        self.timeline().map_or(&[], ConversationTimeline::messages)
    }

    pub(super) fn layout_cache(&self) -> Option<&TimelineLayoutCache> {
        let HistoryPhase::Loaded(loaded) = &self.phase else {
            return None;
        };
        Some(&loaded.layout)
    }

    pub(super) fn timeline(&self) -> Option<&ConversationTimeline> {
        let HistoryPhase::Loaded(loaded) = &self.phase else {
            return None;
        };
        Some(&loaded.timeline)
    }

    pub(super) fn apply_edit(&mut self, edit: MessageEdit) -> bool {
        let HistoryPhase::Loaded(loaded) = &mut self.phase else {
            return false;
        };
        let changed = loaded.timeline.apply_edit(edit);
        if changed {
            loaded.layout.invalidate();
            self.message_revision = self.message_revision.wrapping_add(1);
        }
        changed
    }

    pub(super) fn clear(&mut self) {
        self.set_phase(HistoryPhase::Idle);
        self.retained.clear();
        self.awaiting_history.clear();
    }

    pub(super) fn clear_departed_selection(&mut self, room_id: &str) {
        self.set_phase(HistoryPhase::Idle);
        self.awaiting_history.remove(room_id);
    }

    pub(super) fn select(
        &mut self,
        previous: Option<&str>,
        next: &str,
        scroll: VirtualListScrollHandle,
    ) -> Option<VirtualListScrollHandle> {
        // Take the destination first so leaving the current room cannot evict it.
        let next = self
            .retained_index(next)
            .and_then(|index| self.retained.remove(index));
        if let (Some(room_id), HistoryPhase::Loaded(mut loaded)) =
            (previous, std::mem::take(&mut self.phase))
            && loaded.can_retain()
        {
            // Cancel an in-flight page while keeping its retry position.
            if let EarlierHistory::Loading { position, .. } = &loaded.earlier {
                loaded.earlier = EarlierHistory::Available(position.clone());
            }
            self.retained.push_back(RetainedHistory {
                room_id: room_id.into(),
                loaded,
                scroll,
            });
            if self.retained.len() > RETAINED_ROOMS {
                self.retained.pop_front();
            }
        }
        if let Some(next) = next {
            self.set_phase(HistoryPhase::Loaded(next.loaded));
            Some(next.scroll)
        } else {
            self.set_phase(HistoryPhase::Idle);
            None
        }
    }

    fn retained_index(&self, room_id: &str) -> Option<usize> {
        self.retained
            .iter()
            .position(|entry| entry.room_id == room_id)
    }

    pub(super) fn retain_joined_rooms(&mut self, rooms: &[Room]) {
        self.retained
            .retain(|entry| rooms.iter().any(|room| room.id == entry.room_id));
    }

    pub(super) fn discard_retained_history(&mut self, room_id: &str) {
        if let Some(index) = self.retained_index(room_id) {
            self.retained.remove(index);
        }
    }

    pub(super) fn record_sync_update(
        &mut self,
        room_id: &str,
        selected: bool,
        incoming: RoomTimeline,
    ) -> Option<usize> {
        if selected || self.retained_index(room_id).is_some() {
            self.record_update(room_id, selected, incoming)
        } else {
            None
        }
    }

    pub(super) fn clear_pending_encryption_warning(&mut self, room_id: &str) {
        if let Some(updates) = self.awaiting_history.get_mut(room_id) {
            for update in updates {
                update.has_unavailable_encrypted_events = false;
            }
        }
    }

    pub(super) fn record_sent(
        &mut self,
        room_id: &str,
        selected: bool,
        message: Message,
    ) -> Option<usize> {
        self.record_update(
            room_id,
            selected,
            RoomTimeline {
                messages: vec![message],
                ..RoomTimeline::default()
            },
        )
        .and_then(|len| len.checked_sub(1))
    }

    pub(super) fn record_update(
        &mut self,
        room_id: &str,
        selected: bool,
        incoming: RoomTimeline,
    ) -> Option<usize> {
        if selected && let HistoryPhase::Loaded(loaded) = &mut self.phase {
            if loaded.cached_refresh.is_some() {
                // Keep rendering sync updates and replay them over the latest
                // server page, which may have been captured before they arrived.
                self.awaiting_history
                    .entry(room_id.to_owned())
                    .or_default()
                    .push(incoming.clone());
            }
            let affects_messages = affects_searchable_messages(&incoming);
            let changed = loaded.append(incoming);
            if changed && affects_messages {
                self.message_revision = self.message_revision.wrapping_add(1);
            }
            return changed.then_some(loaded.timeline.messages().len());
        }
        if !selected && let Some(index) = self.retained_index(room_id) {
            let loaded = &mut self.retained[index].loaded;
            loaded.append(incoming);
            if !loaded.can_retain() {
                self.retained.remove(index);
            }
            return None;
        }
        self.awaiting_history
            .entry(room_id.to_owned())
            .or_default()
            .push(incoming);
        None
    }
}

fn affects_searchable_messages(timeline: &RoomTimeline) -> bool {
    !timeline.messages.is_empty() || !timeline.edits.is_empty() || !timeline.redactions.is_empty()
}

impl WorkspaceScreen {
    pub(super) fn load_earlier_history(
        &mut self,
        automatic: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(HistoryPhase::Loaded(loaded)) =
            self.current_live_rooms(cx).map(|live| &live.history.phase)
        else {
            return;
        };
        let position = match &loaded.earlier {
            EarlierHistory::Available(position) => position.clone(),
            EarlierHistory::Failed(position) if !automatic => position.clone(),
            _ => return,
        };
        self.load_room_history(RoomHistoryRequest::Before(position), window, cx);
    }

    pub(super) fn browse_earlier_history(
        &mut self,
        surface: EarlierHistorySurface,
        retry: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(live) = &mut self.live_rooms else {
            return false;
        };
        let HistoryPhase::Loaded(loaded) = &live.history.phase else {
            return false;
        };
        if !matches!(loaded.earlier, EarlierHistory::Available(_))
            && !(retry && matches!(loaded.earlier, EarlierHistory::Failed(_)))
        {
            return false;
        }
        live.history.browse = Some(HistoryBrowse {
            surface,
            remaining: BROWSE_PAGES - 1,
        });
        self.load_earlier_history(!retry, window, cx);
        true
    }

    fn continue_history_browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if let Some(browse) = &mut live.history.browse
            && (browse.surface != EarlierHistorySurface::SharedItems || self.new_message.is_none())
            && browse.remaining > 0
            && matches!(&live.history.phase, HistoryPhase::Loaded(loaded)
                if matches!(loaded.earlier, EarlierHistory::Available(_)))
        {
            browse.remaining -= 1;
            self.load_earlier_history(true, window, cx);
        } else {
            live.history.browse = None;
        }
    }

    pub(super) fn load_room_history(
        &mut self,
        request: RoomHistoryRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room_id) = self.workspace.selected_room().map(|room| room.id.clone()) else {
            return;
        };
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        let earlier = match &request {
            RoomHistoryRequest::Before(position) => Some(position.clone()),
            _ => None,
        };
        if let HistoryPhase::Loaded(loaded) = &live.history.phase
            && (loaded.cached_refresh.is_some()
                || matches!(loaded.earlier, EarlierHistory::Loading { .. }))
        {
            return;
        }
        live.history.request_id = live.history.request_id.wrapping_add(1);
        let request_id = live.history.request_id;
        let source = live.source.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = source
                .load_room_history(account.clone(), room_id.clone(), request.clone())
                .await;
            let _ = screen.update_in(cx, |screen, window, cx| {
                if !screen.is_selected_conversation(&account, &room_id, cx)
                    || screen
                        .live_rooms
                        .as_ref()
                        .map(|live| live.history.request_id)
                        != Some(request_id)
                {
                    return;
                }
                if let RoomHistoryRequest::Before(position) = request {
                    screen.finish_earlier_history(position, result);
                    screen.continue_history_browse(window, cx);
                } else {
                    screen.finish_recent_history(&room_id, result);
                }
                cx.notify();
            });
        });
        if let Some(position) = earlier {
            if let HistoryPhase::Loaded(loaded) = &mut live.history.phase {
                loaded.earlier = EarlierHistory::Loading {
                    position,
                    _task: task,
                };
            }
        } else if let HistoryPhase::Loaded(loaded) = &mut live.history.phase
            && loaded.source == MatrixDataSource::DeviceCache
        {
            loaded.cached_refresh = Some(task);
        } else {
            self.timeline_scroll = gpui_kit::base::VirtualListScrollHandle::new();
            live.history
                .set_phase(HistoryPhase::Loading { _task: task });
        }
        cx.notify();
    }

    fn finish_recent_history(
        &mut self,
        room_id: &str,
        result: Result<RoomHistoryPage, RoomHistoryError>,
    ) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if let HistoryPhase::Loaded(loaded) = &mut live.history.phase
            && loaded.cached_refresh.is_some()
            && !matches!(&result, Ok(page) if page.source == MatrixDataSource::Homeserver)
        {
            loaded.cached_refresh = None;
            live.history.awaiting_history.remove(room_id);
            return;
        }
        let phase = match result {
            Ok(RoomHistoryPage {
                source,
                timeline: page,
                previous,
            }) => {
                let mut timeline = ConversationTimeline::default();
                timeline.append(page);
                for pending in live
                    .history
                    .awaiting_history
                    .remove(room_id)
                    .unwrap_or_default()
                {
                    timeline.append(pending);
                }
                HistoryPhase::Loaded(Box::new(LoadedHistory {
                    timeline,
                    layout: TimelineLayoutCache::default(),
                    source,
                    cached_refresh: None,
                    earlier: EarlierHistory::with_position(previous),
                    fetched_positions: HashSet::new(),
                }))
            }
            Err(error) => HistoryPhase::Failed(error),
        };
        let anchor = match &phase {
            HistoryPhase::Loaded(loaded) => {
                let messages = loaded.timeline.messages();
                messages.len().checked_sub(1).map(|latest| {
                    self.workspace.selected_room().map_or(latest, |room| {
                        room.read_state
                            .first_unread_index(messages)
                            .unwrap_or(latest)
                    })
                })
            }
            _ => None,
        };
        live.history.set_phase(phase);
        if let Some(anchor) = anchor {
            self.scroll_to_message(anchor);
        }
    }

    fn finish_earlier_history(
        &mut self,
        requested: String,
        result: Result<RoomHistoryPage, RoomHistoryError>,
    ) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        let HistoryPhase::Loaded(loaded) = &mut live.history.phase else {
            return;
        };
        let Ok(RoomHistoryPage {
            timeline: incoming,
            previous,
            ..
        }) = result
        else {
            loaded.earlier = EarlierHistory::Failed(requested);
            return;
        };
        loaded.fetched_positions.insert(requested);
        loaded.earlier = EarlierHistory::with_position(
            previous.filter(|position| !loaded.fetched_positions.contains(position)),
        );
        if affects_searchable_messages(&incoming) {
            live.history.message_revision = live.history.message_revision.wrapping_add(1);
        }
        let inserted = loaded.timeline.prepend(incoming);
        // Headings and lists can only be measured during GPUI layout. Apply the
        // scroll adjustment after their actual row heights are available.
        loaded.layout.prepend(inserted);
    }

    pub(super) fn conversation_messages<'a>(&'a self, cx: &App) -> &'a [Message] {
        if self.live_rooms.is_some() {
            self.current_live_rooms(cx)
                .map_or(&[], |live| live.history.messages())
        } else {
            self.workspace
                .selected_room()
                .map_or(&[], |room| room.messages.as_slice())
        }
    }

    pub(super) fn reveal_message(
        &mut self,
        event_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        self.pending_message_reveal = Some(MessageReveal {
            account: self.active_account(cx).cloned(),
            room_id: room.id.clone(),
            event_id,
        });
        self.set_conversation_view(ConversationView::Messages, window, cx);
        if self.live_rooms.is_some() {
            self.timeline_focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn apply_message_reveal(&self, reveal: MessageReveal, cx: &App) {
        // Resolve the event when building the virtual list. History loaded
        // since the click may have shifted every row index in the timeline.
        if self.is_selected_conversation(reveal.account.as_ref(), &reveal.room_id, cx)
            && let Some(index) = self
                .conversation_messages(cx)
                .iter()
                .position(|message| message.id == reveal.event_id && !message.is_redacted())
        {
            self.scroll_to_message(index);
        }
    }

    pub(super) fn scroll_to_message(&self, index: usize) {
        // The live timeline reserves its first row for paging controls.
        self.timeline_scroll.scroll_to_item(
            index + usize::from(self.live_rooms.is_some()),
            ScrollStrategy::Top,
        );
    }

    pub(super) fn timeline_is_at_latest(&self) -> bool {
        self.timeline_scroll.max_offset().y + self.timeline_scroll.offset().y <= px(2.)
    }

    pub(super) fn retain_timeline_bottom(&self, cx: &Context<Self>) {
        if self.timeline_is_at_latest()
            && let Some(live) = self.current_live_rooms(cx)
            && let Some(last) = live.history.messages().len().checked_sub(1)
        {
            self.scroll_to_message(last);
        }
    }

    pub(super) fn render_earlier_history(
        &self,
        palette: Palette,
        screen: WeakEntity<Self>,
        surface: EarlierHistorySurface,
        return_focus: Option<FocusHandle>,
        cx: &App,
    ) -> AnyElement {
        let live = self.current_live_rooms(cx);
        let loaded = live.and_then(|live| match &live.history.phase {
            HistoryPhase::Loaded(loaded) => Some(loaded),
            _ => None,
        });
        let earlier = loaded.map(|loaded| &loaded.earlier);
        let cached = loaded.is_some_and(|loaded| loaded.source == MatrixDataSource::DeviceCache);
        let refreshing = loaded.is_some_and(|loaded| loaded.cached_refresh.is_some());
        let action = |id, label, request: Option<RoomHistoryRequest>| {
            let account = self.active_account(cx).cloned();
            let room_id = self.workspace.selected_room().map(|room| room.id.clone());
            let screen = screen.clone();
            let return_focus = return_focus.clone();
            Button::new(id)
                .compact()
                .ghost()
                .label(label)
                .on_click(move |_: &ClickEvent, window, cx| {
                    let _ = screen.update(cx, |screen, cx| {
                        if !room_id.as_ref().is_some_and(|room_id| {
                            screen.is_selected_conversation(account.as_ref(), room_id, cx)
                        }) {
                            return;
                        }
                        if let Some(focus) = &return_focus {
                            focus.focus(window, cx);
                        }
                        if let Some(request) = request.clone() {
                            screen.load_room_history(request, window, cx);
                        } else if surface == EarlierHistorySurface::Timeline {
                            if screen.conversation_timeline_visible()
                                && screen.timeline_scroll.bounds().size.height > px(0.)
                            {
                                screen.timeline_focus.focus(window, cx);
                            }
                            screen.load_earlier_history(false, window, cx);
                        } else {
                            screen.browse_earlier_history(surface, true, window, cx);
                        }
                    });
                })
                .into_any_element()
        };
        let item = match earlier {
            Some(EarlierHistory::Available(_)) => {
                let label = match surface {
                    EarlierHistorySurface::Timeline => "Load earlier messages",
                    EarlierHistorySurface::Search => "Search further back",
                    EarlierHistorySurface::SharedItems => "Find older files and links",
                };
                action("load-earlier-history", label, None)
            }
            Some(EarlierHistory::Loading { .. }) => div()
                .id("earlier-history-loading")
                .test_support()
                .role(Role::Status)
                .aria_label("Loading earlier messages")
                .child("Loading earlier messages…")
                .into_any_element(),
            Some(EarlierHistory::Failed(_)) => action(
                "retry-earlier-history",
                "Couldn’t load earlier messages. Retry",
                None,
            ),
            _ => div()
                .id("earlier-history-end")
                .test_support()
                .role(Role::Status)
                .aria_label("No earlier messages")
                .child("No earlier messages")
                .into_any_element(),
        };
        let cached_control = cached.then(|| {
            if refreshing {
                div()
                    .id("cached-history-refreshing")
                    .test_support()
                    .role(Role::Status)
                    .aria_label("Loading current messages")
                    .child("Loading current messages…")
                    .into_any_element()
            } else if live.is_some_and(|live| live.sync_status.is_none()) {
                action(
                    "refresh-cached-history",
                    "Refresh from homeserver",
                    Some(RoomHistoryRequest::Refresh),
                )
            } else {
                div()
                    .id("cached-room-history")
                    .test_support()
                    .role(Role::Status)
                    .aria_label("Showing messages saved on this device")
                    .child("Showing messages saved on this device")
                    .into_any_element()
            }
        });
        div()
            .id("earlier-history")
            .test_support()
            .h(px(dimension::HISTORY_CONTROL_ROW))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(typography::META))
            .text_color(rgb(palette.text_muted))
            .gap(px(space::SM))
            .children(cached_control)
            .children(
                (!refreshing && (!cached || !matches!(earlier, Some(EarlierHistory::Exhausted))))
                    .then_some(item),
            )
            .into_any_element()
    }

    pub(super) fn has_earlier_history_control(&self, cx: &App) -> bool {
        self.current_live_rooms(cx).is_some_and(|live| {
            let HistoryPhase::Loaded(loaded) = &live.history.phase else {
                return false;
            };
            !matches!(loaded.earlier, EarlierHistory::Exhausted)
                || (loaded.source == MatrixDataSource::DeviceCache
                    && (loaded.cached_refresh.is_some() || live.sync_status.is_none()))
        })
    }

    pub(super) fn render_room_history(
        &self,
        narrow: bool,
        width: Pixels,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = match self.current_live_rooms(cx).map(|live| &live.history.phase) {
            Some(HistoryPhase::Loaded(loaded)) if !loaded.timeline.messages().is_empty() => {
                return div()
                    .min_h(px(0.))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .children(loaded.timeline.has_unavailable_encrypted_events().then(|| {
                        status_banner(
                            WorkspaceStatus::EncryptedHistory,
                            palette,
                            self.history_recovery_action(cx),
                        )
                    }))
                    .child(self.render_timeline(narrow, width, palette, window, cx))
                    .into_any_element();
            }
            Some(HistoryPhase::Loaded(loaded))
                if loaded.timeline.has_unavailable_encrypted_events() =>
            {
                WorkspaceEmptyState::EncryptedHistory {
                    action: self.history_recovery_action(cx),
                }
            }
            Some(HistoryPhase::Loaded(loaded))
                if loaded.source == MatrixDataSource::DeviceCache =>
            {
                WorkspaceEmptyState::CachedHistoryEmpty
            }
            Some(HistoryPhase::Loaded(_)) => WorkspaceEmptyState::RecentHistoryEmpty,
            Some(HistoryPhase::Failed(error)) => WorkspaceEmptyState::HistoryFailed {
                detail: match error {
                    RoomHistoryError::RoomUnavailable => {
                        "The channel is unavailable in this session."
                    }
                    RoomHistoryError::RequestFailed => {
                        "The homeserver could not provide your messages."
                    }
                },
                retry: Button::new("retry-room-history")
                    .label("Retry")
                    .accessibility_label("Retry loading messages")
                    .on_click(cx.listener(|screen, _: &ClickEvent, window, cx| {
                        screen.load_room_history(RoomHistoryRequest::Refresh, window, cx);
                    }))
                    .into_any_element(),
            },
            _ => WorkspaceEmptyState::HistoryLoading,
        };
        let has_earlier = self.has_earlier_history_control(cx);
        div()
            .min_h(px(0.))
            .flex_1()
            .flex()
            .flex_col()
            .children(has_earlier.then(|| {
                self.render_earlier_history(
                    palette,
                    cx.weak_entity(),
                    EarlierHistorySurface::Timeline,
                    None,
                    cx,
                )
            }))
            .child(workspace_empty_state(state, palette))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_history_restores_the_scroll_and_cursor_until_the_session_ends() {
        let mut history = RoomHistory::default();
        let mut timeline = ConversationTimeline::default();
        timeline.append(RoomTimeline {
            messages: vec![Message::new("$old", "Fixture", "09:12", "Earlier message")],
            ..RoomTimeline::default()
        });
        history.set_phase(HistoryPhase::Loaded(Box::new(LoadedHistory {
            timeline,
            layout: TimelineLayoutCache::default(),
            earlier: EarlierHistory::Loading {
                position: "before-old".into(),
                _task: Task::ready(()),
            },
            fetched_positions: HashSet::new(),
        })));
        let scroll = VirtualListScrollHandle::new();
        scroll.set_offset(gpui_kit::point(px(0.), px(-120.)));
        assert!(history.select(Some("one"), "two", scroll).is_none());
        let restored = history
            .select(Some("two"), "one", VirtualListScrollHandle::new())
            .unwrap();
        assert_eq!(restored.offset().y, px(-120.));
        assert!(matches!(&history.phase, HistoryPhase::Loaded(loaded)
            if matches!(&loaded.earlier, EarlierHistory::Available(cursor) if cursor == "before-old")));
        assert!(history.message("$old").is_some());
        assert!(history.select(Some("one"), "two", restored).is_none());
        history.clear();
        assert!(
            history
                .select(None, "one", VirtualListScrollHandle::new())
                .is_none()
        );
    }

    #[test]
    fn search_revision_ignores_metadata_and_tracks_message_updates() {
        let mut history = RoomHistory::default();
        history.set_phase(HistoryPhase::Loaded(Box::new(LoadedHistory {
            timeline: ConversationTimeline::default(),
            layout: TimelineLayoutCache::default(),
            source: MatrixDataSource::Homeserver,
            cached_refresh: None,
            earlier: EarlierHistory::Exhausted,
            fetched_positions: HashSet::new(),
        })));
        let opened = history.message_revision();
        assert_eq!(
            history.record_update(
                "room",
                true,
                RoomTimeline {
                    has_unavailable_encrypted_events: true,
                    ..RoomTimeline::default()
                }
            ),
            Some(0)
        );
        assert_eq!(history.message_revision(), opened);
        history.record_sent(
            "room",
            true,
            Message::new("one", "Fixture", "09:12", "Synthetic"),
        );
        let received = history.message_revision();
        assert_ne!(received, opened);
        history.record_update(
            "room",
            true,
            RoomTimeline {
                redactions: vec!["one".into()],
                ..RoomTimeline::default()
            },
        );
        assert_ne!(history.message_revision(), received);
    }
}
