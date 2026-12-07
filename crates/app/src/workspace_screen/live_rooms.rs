use std::{collections::HashMap, rc::Rc, time::Duration};

use gpui_kit::{
    App, ClickEvent, Context, Entity, IntoElement, ScrollHandle, Subscription, Task, Window,
    component::button::Button,
};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationDraft, ConversationDraftStore, ConversationDrafts,
    EncryptionRecovery, IncomingCallAlert, MatrixDataSource, MemberAvatars, RoomAccess,
    RoomDirectoryError, RoomHistoryRequest, RoomSyncBatch, RoomSyncError,
};

use super::{
    WorkspaceScreen, attachment_delivery::AttachmentDelivery,
    attachment_download::AttachmentDownload, composer_mentions::ComposerMentionPicker,
    conversation_favorites::FavoriteChanges, draft_persistence::PersistentDrafts,
    message_alert_history::MessageAlertHistory, message_delivery::MessageDelivery,
    message_reactions::MessageReactions, read_progress::ReadProgress, room_history::RoomHistory,
    room_invitations::RoomInvitations, typing_presence::TypingPresence,
};
use crate::{
    WorkspaceStatus,
    design::components::{SidebarDestination, WorkspaceEmptyState},
    presentation::message_prompt,
    workspace_connection::WorkspaceConnection,
};

pub(super) struct LiveRooms {
    pub(super) source: Rc<dyn RoomAccess>,
    pub(super) recovery: Option<Rc<dyn EncryptionRecovery>>,
    pub(super) member_avatars: Option<Rc<dyn MemberAvatars>>,
    pub(super) persistent_drafts: Option<PersistentDrafts>,
    pub(super) mention_picker: Option<Entity<ComposerMentionPicker>>,
    pub(super) favorites: FavoriteChanges,
    pub(super) history: RoomHistory,
    pub(super) delivery: MessageDelivery,
    pub(super) attachments: AttachmentDelivery,
    pub(super) download: AttachmentDownload,
    pub(super) read_progress: ReadProgress,
    pub(super) typing: TypingPresence,
    pub(super) reactions: MessageReactions,
    pub(super) invitations: RoomInvitations,
    account: Option<AuthenticatedAccount>,
    phase: LoadPhase,
    request_id: u64,
    sync: Option<Task<()>>,
    pub(super) sync_status: Option<WorkspaceStatus>,
    message_alerts: MessageAlertHistory,
    inactive_workspaces: HashMap<AuthenticatedAccount, InactiveWorkspace>,
    resume_room: Option<String>,
    _observe_account: Subscription,
}

struct InactiveWorkspace {
    selected_room: Option<String>,
    drafts: ConversationDrafts,
    delivery: MessageDelivery,
    reactions: MessageReactions,
}

enum LoadPhase {
    Idle,
    Loading { _task: Task<()> },
    Ready,
    Failed(RoomDirectoryError),
}

impl LiveRooms {
    pub(super) fn clear_attachment_transfers(&mut self) {
        self.attachments = AttachmentDelivery::Idle;
        self.download = AttachmentDownload::Idle;
    }

    pub(super) fn is_loaded(&self) -> bool {
        matches!(self.phase, LoadPhase::Ready)
    }

    pub(super) fn observe(
        source: Rc<dyn RoomAccess>,
        recovery: Option<Rc<dyn EncryptionRecovery>>,
        member_avatars: Option<Rc<dyn MemberAvatars>>,
        draft_store: Option<Rc<dyn ConversationDraftStore>>,
        connection: &Entity<WorkspaceConnection>,
        window: &mut Window,
        cx: &mut Context<WorkspaceScreen>,
    ) -> Self {
        let observe_account =
            cx.observe_in(connection, window, |screen, connection, window, cx| {
                let account = connection.read(cx).authenticated_account().cloned();
                screen.reconcile_live_account(account, window, cx);
                screen.update_dock_badge(cx);
            });
        Self {
            source,
            recovery,
            member_avatars,
            persistent_drafts: draft_store.map(PersistentDrafts::new),
            mention_picker: None,
            favorites: FavoriteChanges::default(),
            history: RoomHistory::default(),
            delivery: MessageDelivery::default(),
            attachments: AttachmentDelivery::Idle,
            download: AttachmentDownload::Idle,
            read_progress: ReadProgress::Idle,
            typing: TypingPresence::default(),
            reactions: MessageReactions::default(),
            invitations: RoomInvitations::default(),
            account: None,
            phase: LoadPhase::Idle,
            request_id: 0,
            sync: None,
            sync_status: None,
            message_alerts: MessageAlertHistory::default(),
            inactive_workspaces: HashMap::new(),
            resume_room: None,
            _observe_account: observe_account,
        }
    }
}

impl WorkspaceScreen {
    pub(super) fn active_account<'a>(&'a self, cx: &'a App) -> Option<&'a AuthenticatedAccount> {
        self.connection.as_ref()?.read(cx).authenticated_account()
    }

    pub(super) fn is_selected_conversation<'a>(
        &self,
        account: impl Into<Option<&'a AuthenticatedAccount>>,
        room_id: &str,
        cx: &App,
    ) -> bool {
        self.can_show_conversations(cx)
            && self.active_account(cx) == account.into()
            && self
                .workspace
                .selected_room()
                .is_some_and(|room| room.id == room_id)
    }

    pub(super) fn current_live_rooms(&self, cx: &App) -> Option<&LiveRooms> {
        let account = self.active_account(cx)?;
        self.live_rooms
            .as_ref()
            .filter(|live| live.account.as_ref() == Some(account))
    }

    pub(super) fn can_show_conversations(&self, cx: &App) -> bool {
        // A frame can render before the account observer clears the old projection.
        self.live_rooms.is_none() || self.current_live_rooms(cx).is_some()
    }

    pub(super) fn update_dock_badge(&self, cx: &App) {
        if let Some(connection) = &self.connection {
            connection.read(cx).update_dock_badge(cx, || {
                self.current_live_rooms(cx).is_some()
                    && self
                        .workspace
                        .rooms()
                        .iter()
                        .any(|room| room.read_state.unread_count > 0)
            });
        }
    }

    fn reconcile_live_account(
        &mut self,
        account: Option<AuthenticatedAccount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if live.account == account {
            return;
        }
        if let Some(drafts) = &mut live.persistent_drafts {
            drafts.clear_reader();
        }
        live.mention_picker = None;
        if let Some(previous) = live.account.take() {
            if account.is_some() {
                let selected_room = self.workspace.selected_room().map(|room| room.id.clone());
                if let Some(room_id) = &selected_room {
                    self.drafts.remember(
                        room_id.clone(),
                        ConversationDraft::new(
                            self.composer.read(cx).value().to_string(),
                            self.composer_reply_to.take(),
                        ),
                    );
                }
                live.delivery.interrupt();
                live.reactions.interrupt();
                live.inactive_workspaces.insert(
                    previous,
                    InactiveWorkspace {
                        selected_room,
                        drafts: std::mem::take(&mut self.drafts),
                        delivery: std::mem::take(&mut live.delivery),
                        reactions: std::mem::take(&mut live.reactions),
                    },
                );
            } else {
                live.inactive_workspaces.remove(&previous);
            }
        }
        let resume = account
            .as_ref()
            .and_then(|account| live.inactive_workspaces.remove(account));
        live.account = account;
        live.phase = LoadPhase::Idle;
        live.sync = None;
        live.sync_status = None;
        live.message_alerts = MessageAlertHistory::default();
        live.history.clear();
        live.favorites = FavoriteChanges::default();
        live.delivery = MessageDelivery::default();
        live.clear_attachment_transfers();
        live.read_progress = ReadProgress::Idle;
        live.typing = TypingPresence::default();
        live.reactions = MessageReactions::default();
        live.invitations = RoomInvitations::default();
        self.space_navigation = Default::default();
        live.resume_room = None;
        self.workspace.replace_rooms(Vec::new());
        self.new_message = None;
        self.conversation_view = Default::default();
        self.conversation_references = Default::default();
        self.bookmarks = Default::default();
        self.message_link_copy = Default::default();
        self.message_pin_change = Default::default();
        self.shared_items = Default::default();
        self.composer_reply_to = None;
        self.drafts = ConversationDrafts::default();
        if let Some(resume) = resume {
            live.resume_room = resume.selected_room;
            live.delivery = resume.delivery;
            live.reactions = resume.reactions;
            self.drafts = resume.drafts;
        }
        self.composer
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.sidebar_scroll = ScrollHandle::new();
        self.sidebar_destination = SidebarDestination::Home;
        self.direct_message_filter.reset();
        self.narrow_navigation.set_open(false, window, cx);
        self.update_notification_scope(false, cx);
        self.load_live_rooms(window, cx);
        cx.notify();
    }

    fn load_live_rooms(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        let Some(account) = live.account.clone() else {
            return;
        };
        let source = live.source.clone();
        live.request_id = live.request_id.wrapping_add(1);
        let request_id = live.request_id;
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = source.load_room_directory(account.clone()).await;
            let _ = screen.update_in(cx, |screen, window, cx| {
                // Account notifications and task completion can arrive in either order.
                if screen.active_account(cx) != Some(&account) {
                    return;
                }
                let Some(live) = screen
                    .live_rooms
                    .as_mut()
                    .filter(|live| live.request_id == request_id)
                else {
                    return;
                };
                live.phase = match result {
                    Ok(directory) => {
                        if directory.source == MatrixDataSource::DeviceCache {
                            live.sync_status = Some(WorkspaceStatus::Offline);
                        }
                        screen.workspace.replace_rooms(directory.joined);
                        live.invitations.reconcile(directory.invitations);
                        screen.space_navigation.reconcile(directory.spaces);
                        LoadPhase::Ready
                    }
                    Err(error) => LoadPhase::Failed(error),
                };
                if matches!(live.phase, LoadPhase::Ready) {
                    if let Some(room) = live.resume_room.take() {
                        screen.select_room(room, window, cx);
                    }
                    screen.start_room_updates(account, request_id, window, cx);
                }
                screen.update_dock_badge(cx);
                cx.notify();
            });
        });
        live.phase = LoadPhase::Loading { _task: task };
    }

    fn start_room_updates(
        &mut self,
        account: AuthenticatedAccount,
        request_id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        let source = live.source.clone();
        live.sync = Some(cx.spawn_in(window, async move |screen, cx| {
            let mut retry = Duration::from_secs(2);
            loop {
                let result = source.sync_room_updates(account.clone()).await;
                let status = match &result {
                    Ok(_) => None,
                    Err(RoomSyncError::SessionChanged) => break,
                    Err(RoomSyncError::SessionExpired) => Some(WorkspaceStatus::SessionExpired),
                    Err(RoomSyncError::StorageUnavailable) => {
                        Some(WorkspaceStatus::StorageUnavailable)
                    }
                    Err(RoomSyncError::Unavailable) => Some(WorkspaceStatus::Offline),
                };
                let current = screen.update_in(cx, |screen, window, cx| {
                    screen.apply_room_updates(&account, request_id, status, result.ok(), window, cx)
                });
                if !matches!(current, Ok(true)) || status == Some(WorkspaceStatus::SessionExpired) {
                    break;
                }
                if status.is_some_and(WorkspaceStatus::sync_will_retry) {
                    cx.background_executor().timer(retry).await;
                    retry = (retry * 2).min(Duration::from_secs(30));
                } else {
                    retry = Duration::from_secs(2);
                }
            }
        }));
    }

    fn apply_room_updates(
        &mut self,
        account: &AuthenticatedAccount,
        request_id: u64,
        status: Option<WorkspaceStatus>,
        updates: Option<RoomSyncBatch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.active_account(cx) != Some(account) {
            return false;
        }
        let messages_visible = window.is_window_active() && self.conversation_timeline_visible();
        let follow_latest = self.timeline_is_at_latest();
        let Some(live) = self
            .live_rooms
            .as_mut()
            .filter(|live| live.request_id == request_id)
        else {
            return false;
        };
        let mut changed = live.sync_status != status;
        let reconnecting = live
            .sync_status
            .is_some_and(WorkspaceStatus::sync_will_retry)
            && status.is_none();
        live.sync_status = status;
        if changed && status.is_some() {
            live.typing = TypingPresence::default();
        }
        let RoomSyncBatch {
            directory,
            pin_updates,
            favorite_updates,
            timelines,
            history_gaps,
            read_updates,
            typing_updates,
            message_alerts,
            call_alerts,
            notification_rules_changed,
        } = updates.unwrap_or_default();
        let directory_changed = directory.is_some();
        if let Some(directory) = directory {
            let previous_prompt = self.workspace.selected_room().map(message_prompt);
            let removed_selection = self.workspace.reconcile_rooms(directory.joined);
            live.history.retain_joined_rooms(self.workspace.rooms());
            live.invitations.reconcile(directory.invitations);
            self.space_navigation.reconcile(directory.spaces);
            if let Some(room_id) = removed_selection {
                self.conversation_view = Default::default();
                self.conversation_references = Default::default();
                self.bookmarks = Default::default();
                self.message_link_copy = Default::default();
                self.message_pin_change = Default::default();
                live.history.clear_departed_selection(&room_id);
                live.mention_picker = None;
                live.clear_attachment_transfers();
                live.read_progress = ReadProgress::Idle;
                live.typing = TypingPresence::default();
                self.drafts.remember(
                    room_id,
                    ConversationDraft::new(
                        self.composer.read(cx).value().to_string(),
                        self.composer_reply_to.take(),
                    ),
                );
                self.composer
                    .update(cx, |state, cx| state.set_value("", window, cx));
            } else if let Some(prompt) = self.workspace.selected_room().map(message_prompt)
                && Some(&prompt) != previous_prompt.as_ref()
            {
                self.composer
                    .update(cx, |state, cx| state.set_placeholder(prompt, window, cx));
            }
            changed = true;
        }
        let pins_changed = self.workspace.update_room_pins(pin_updates);
        changed |= pins_changed;
        if directory_changed || !favorite_updates.is_empty() {
            changed |= self.workspace.update_room_favorites(favorite_updates);
            changed |= live.favorites.reconcile(self.workspace.rooms());
        }
        let unread_changed = self.workspace.update_room_read_states(read_updates);
        changed |= unread_changed;
        let visible_room = if messages_visible {
            self.workspace.selected_room().map(|room| room.id.as_str())
        } else {
            None
        };
        let caught_up = status.is_none() && !reconnecting;
        let alerts = live
            .message_alerts
            .consume(message_alerts, visible_room, caught_up);
        if let Some(connection) = &self.connection {
            let redacted = |event_id: &str| {
                timelines
                    .iter()
                    .any(|update| update.timeline.redactions.iter().any(|id| id == event_id))
            };
            let redacted_call = connection
                .read(cx)
                .ringing_call_id()
                .filter(|id| redacted(id))
                .map(str::to_owned);
            if let Some(event_id) = redacted_call {
                connection.update(cx, |connection, cx| {
                    connection.apply_call_alert(account, IncomingCallAlert::End { event_id }, cx);
                });
            }
            let mut call_has_sound = false;
            for alert in call_alerts {
                if let IncomingCallAlert::Ring {
                    room_id, event_id, ..
                } = &alert
                    && (!live.message_alerts.record(room_id, event_id)
                        || !caught_up
                        || redacted(event_id))
                {
                    continue;
                }
                call_has_sound |= connection.update(cx, |connection, cx| {
                    connection.apply_call_alert(account, alert, cx)
                });
            }
            let connection = connection.read(cx);
            let notification_has_sound = call_has_sound
                || alerts.notification.is_some_and(|alert| {
                    connection.show_message_alert(account, alert.kind, cx, || {
                        alert.preview_from(&timelines)
                    })
                });
            // A batch makes at most one sound. Call and off-screen alerts take
            // precedence over feedback in the open conversation.
            if alerts.open_conversation && !notification_has_sound {
                connection.play_local_message_sound(
                    account,
                    matrix_workspace_core::NotificationSoundEvent::OpenConversation,
                    cx,
                );
            }
        }
        if let Some(room) = self.workspace.selected_room()
            && let Some(update) = typing_updates
                .into_iter()
                .find(|update| update.room_id == room.id)
        {
            changed |= live.typing.update_peers(update, account, window, cx);
        }
        let reference_messages_changed = self.conversation_view.reference_source().is_some()
            && self.workspace.selected_room().is_some_and(|room| {
                timelines.iter().any(|update| {
                    update.room_id == room.id
                        && (!update.timeline.edits.is_empty()
                            || !update.timeline.redactions.is_empty())
                })
            });
        changed |= reference_messages_changed;
        let selected_room = self.workspace.selected_room().map(|room| room.id.as_str());
        let selected_has_gap = live.history.timeline().is_some()
            && history_gaps
                .iter()
                .any(|room_id| Some(room_id.as_str()) == selected_room);
        for room_id in history_gaps {
            live.history.discard_retained_history(&room_id);
        }
        let mut latest = None;
        for update in timelines {
            let selected = Some(update.room_id.as_str()) == selected_room;
            if selected && selected_has_gap {
                continue;
            }
            if let Some(len) =
                live.history
                    .record_sync_update(&update.room_id, selected, update.timeline)
            {
                changed = true;
                latest = len.checked_sub(1);
            }
        }
        if follow_latest && let Some(last) = latest {
            self.scroll_to_message(last);
        }
        if directory_changed || pins_changed || reference_messages_changed {
            self.refresh_message_references(cx);
        }
        if changed {
            cx.notify();
        }
        if directory_changed || unread_changed {
            self.update_dock_badge(cx);
        }
        self.update_notification_scope(notification_rules_changed || reconnecting, cx);
        if selected_has_gap {
            self.load_room_history(RoomHistoryRequest::Recent, window, cx);
        } else if reconnecting
            && self
                .live_rooms
                .as_ref()
                .is_some_and(|live| live.history.is_cached())
        {
            self.load_room_history(RoomHistoryRequest::Refresh, window, cx);
        }
        true
    }

    pub(super) fn channel_empty_state(
        &self,
        has_conversations: bool,
        cx: &Context<Self>,
    ) -> WorkspaceEmptyState {
        let live = self.current_live_rooms(cx);
        match live.map(|live| &live.phase) {
            Some(LoadPhase::Loading { .. }) => WorkspaceEmptyState::LoadingChannels,
            Some(LoadPhase::Failed(error)) => WorkspaceEmptyState::ChannelsUnavailable {
                detail: match error {
                    RoomDirectoryError::SessionChanged => "The active Matrix session changed.",
                    RoomDirectoryError::SessionExpired => {
                        "Your Matrix session expired. Sign in again to continue."
                    }
                    RoomDirectoryError::StorageUnavailable => {
                        "Local Matrix storage is unavailable."
                    }
                    RoomDirectoryError::Unavailable => {
                        "The homeserver could not provide your channels."
                    }
                },
                retry: Button::new("retry-joined-rooms")
                    .label("Retry")
                    .accessibility_label("Retry loading channels")
                    .on_click(cx.listener(|screen, _: &ClickEvent, window, cx| {
                        screen.load_live_rooms(window, cx);
                        cx.notify();
                    }))
                    .into_any_element(),
            },
            _ if has_conversations => WorkspaceEmptyState::Unselected,
            _ if live.is_some_and(|live| live.sync_status == Some(WorkspaceStatus::Offline)) => {
                WorkspaceEmptyState::CachedRoomsEmpty
            }
            _ => WorkspaceEmptyState::Workspace,
        }
    }
}
