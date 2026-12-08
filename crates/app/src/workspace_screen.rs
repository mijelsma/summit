mod attachment_delivery;
mod attachment_download;
mod attachment_preview;
mod attachment_thumbnail;
mod call_device_controls;
mod composer_emoji;
mod composer_mentions;
mod conversation_bookmarks;
mod conversation_dialog;
mod conversation_favorites;
mod conversation_finder;
mod conversation_message_search;
mod conversation_notifications;
mod conversation_references;
mod conversation_search_index;
mod conversation_shared_items;
mod direct_message_filter;
mod draft_persistence;
mod gif_picker;
mod gif_preferences;
mod history_recovery_dialog;
mod live_rooms;
mod message_actions;
mod message_alert_history;
mod message_delete_dialog;
mod message_delivery;
mod message_edit_dialog;
mod message_link_copy;
mod message_pin_change;
mod message_reactions;
mod message_reply;
mod message_thread;
mod preferences;
mod read_progress;
mod room_history;
mod room_invitations;
mod space_navigation;
mod timeline_layout;
mod typing_presence;
mod workspace_reload;

use std::{collections::HashMap, rc::Rc};

use gpui_kit::component::{
    ActiveTheme as _, Icon,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    input::{InputEvent, TextareaState},
};
use gpui_kit::{
    Anchor, ClickEvent, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, Pixels, Render,
    Role, ScrollEvent, ScrollHandle, Subscription, TestSupportExt as _, Window, assets::IconName,
    div, point, prelude::*, px, rgb,
};
use matrix_workspace_core::{
    AppearancePreferenceStore, ConversationDrafts, ConversationTimeline, GifIntegration,
    HomeUnreadDot, HomeserverDiscovery, LocalPreferenceStore, Message, NavigationPreferences, Room,
    RoomHistoryRequest, RoomKind, RoomNotificationRules, TypingIndicatorVisibility,
    WorkspaceSnapshot,
};

use crate::{
    AccountSessionServices, DirectMessageItem, MessageExtras, WorkspacePresentation,
    WorkspaceStatus,
    appearance_settings::AppearanceSettings,
    conversation_avatars::ConversationAvatars,
    demo::{demo_spaces, demo_workspace_preview},
    design::{
        WorkspaceChromeTransition,
        components::{
            AvatarStyle, ConversationView, MessageBodyFormat, MessageHeader, MessageRowAccessories,
            MessageRowStyle, SelectRoom, SidebarDestination, SidebarLayout, SidebarNavigation,
            WorkspaceEmptyState, WorkspaceHeading, avatar, composer, conversation_details,
            conversation_sidebar, message_body_width, message_row, status_banner, timeline_date,
            unread_divider, workspace_empty_state, workspace_focus_control, workspace_header,
            workspace_mark, workspace_rail, workspace_top_bar,
        },
        tokens::{breakpoint, color, dimension, space, typography},
    },
    focus_mode::FocusMode,
    local_preference_settings::LocalPreferenceSettings,
    narrow_navigation::NarrowNavigation,
    presentation::{conversation_label, message_prompt},
    workspace_connection::WorkspaceConnection,
};
use conversation_finder::{ConversationFinder, ConversationFinderTrigger};
use conversation_notifications::{
    ConversationNotifications, notification_rule_control, notification_rule_notice,
};
use direct_message_filter::DirectMessageFilter;
use gif_preferences::GifSettings;
use live_rooms::LiveRooms;
pub use preferences::OpenPreferences;
pub(crate) use preferences::{OpenAvailabilityPreferences, OpenNotificationPreferences};
use space_navigation::SpaceNavigation;
use timeline_layout::{TimelineLayoutCache, TimelineLayoutKey, TimelineRowLayout};
use workspace_reload::WorkspaceReload;

pub struct WorkspaceScreen {
    appearance: Entity<AppearanceSettings>,
    call_devices: Option<(
        Rc<dyn matrix_workspace_core::CallDeviceBackend>,
        Entity<LocalPreferenceSettings<matrix_workspace_core::CallDevicePreferences>>,
    )>,
    navigation_settings: Entity<LocalPreferenceSettings<NavigationPreferences>>,
    typing_indicator: Entity<LocalPreferenceSettings<TypingIndicatorVisibility>>,
    _typing_indicator_changes: Subscription,
    home_unread_dot: Entity<LocalPreferenceSettings<HomeUnreadDot>>,
    _home_unread_dot_changes: Subscription,
    _navigation_preferences: Subscription,
    focus_mode_button: FocusHandle,
    chrome_transition: WorkspaceChromeTransition,
    _focus_mode: Subscription,
    gif_settings: Option<Entity<GifSettings>>,
    gif_settings_subscription: Option<Subscription>,
    narrow_navigation: NarrowNavigation,
    _navigation_resize: Subscription,
    _composer_events: Option<Subscription>,
    _typing_activation: Option<Subscription>,
    _notification_rules: Option<Subscription>,
    workspace: WorkspaceSnapshot,
    workspace_subtitle: Option<String>,
    direct_messages: Vec<DirectMessageItem>,
    message_extras: Rc<HashMap<String, MessageExtras>>,
    room_member_counts: HashMap<String, u32>,
    status: Option<WorkspaceStatus>,
    sidebar_scroll: ScrollHandle,
    sidebar_destination: SidebarDestination,
    direct_message_filter: DirectMessageFilter,
    conversation_view: ConversationView,
    conversation_references: conversation_references::ConversationReferences,
    bookmark_store: Option<Rc<dyn matrix_workspace_core::ConversationBookmarkStore>>,
    bookmarks: conversation_bookmarks::ConversationBookmarks,
    message_link_copy: message_link_copy::MessageLinkCopy,
    message_pin_change: message_pin_change::MessagePinChange,
    shared_items: conversation_shared_items::SharedItemsView,
    new_message: Option<Entity<ConversationFinder>>,
    new_message_focus: FocusHandle,
    space_navigation: SpaceNavigation,
    conversation_finder_focus: FocusHandle,
    top_bar_search_focus: FocusHandle,
    room_search_focus: FocusHandle,
    preferences_focus: FocusHandle,
    timeline_scroll: gpui_kit::base::VirtualListScrollHandle,
    preview_timeline_layouts: HashMap<String, TimelineLayoutCache>,
    pending_message_reveal: Option<room_history::MessageReveal>,
    active_thread: Option<gpui_kit::WeakEntity<message_thread::MessageThread>>,
    timeline_focus: FocusHandle,
    composer: Entity<TextareaState>,
    composer_reply_to: Option<String>,
    drafts: ConversationDrafts,
    connection: Option<Entity<WorkspaceConnection>>,
    conversation_notifications: Option<Entity<ConversationNotifications>>,
    live_rooms: Option<LiveRooms>,
    reload: Option<WorkspaceReload>,
}

impl WorkspaceScreen {
    pub fn new(
        presentation: WorkspacePresentation,
        homeserver_discovery: Rc<dyn HomeserverDiscovery>,
        mut account_session_services: AccountSessionServices,
        appearance_store: Rc<dyn AppearancePreferenceStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let room_access = account_session_services.room_access.take();
        let recovery = account_session_services.encryption_recovery.take();
        let member_avatars = account_session_services.member_avatars.take();
        let notification_rules = account_session_services.room_notification_rules.take();
        let draft_store = account_session_services.draft_store.take();
        let bookmark_store = account_session_services.bookmark_store.take();
        let connection = cx.new(|cx| {
            WorkspaceConnection::new(homeserver_discovery, account_session_services, window, cx)
        });
        let live_rooms = room_access.map(|source| {
            LiveRooms::observe(
                source,
                recovery,
                member_avatars,
                draft_store,
                &connection,
                window,
                cx,
            )
        });
        let presentation = if live_rooms.is_some() {
            let mut workspace = presentation.workspace;
            workspace.replace_rooms(Vec::new());
            WorkspacePresentation::new(workspace)
        } else {
            presentation
        };
        let mut screen = Self::build(
            presentation,
            Some(connection),
            live_rooms,
            notification_rules,
            appearance_store,
            window,
            cx,
        );
        screen.bookmark_store = bookmark_store;
        screen
    }

    pub fn with_gif_integration(
        mut self,
        service: Rc<dyn GifIntegration>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = cx.new(|cx| GifSettings::new(service, window, cx));
        self.gif_settings_subscription = Some(cx.observe(&settings, |_, _, cx| cx.notify()));
        self.gif_settings = Some(settings);
        self
    }

    pub fn with_navigation_preferences(
        self,
        store: Rc<dyn LocalPreferenceStore<NavigationPreferences>>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.navigation_settings
            .update(cx, |settings, cx| settings.restore(store, cx));
        self
    }

    pub fn with_typing_indicator_preferences(
        self,
        store: Rc<dyn LocalPreferenceStore<TypingIndicatorVisibility>>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.typing_indicator
            .update(cx, |settings, cx| settings.restore(store, cx));
        self
    }

    pub fn with_home_unread_dot_preferences(
        self,
        store: Rc<dyn LocalPreferenceStore<HomeUnreadDot>>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.home_unread_dot
            .update(cx, |settings, cx| settings.restore(store, cx));
        self
    }

    pub fn with_call_devices(
        mut self,
        backend: Rc<dyn matrix_workspace_core::CallDeviceBackend>,
        store: Rc<dyn LocalPreferenceStore<matrix_workspace_core::CallDevicePreferences>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = cx.new(|cx| {
            let mut settings = LocalPreferenceSettings::default();
            settings.restore(store, cx);
            settings
        });
        self.call_devices = Some((backend, settings));
        self
    }

    pub fn preview(
        appearance_store: Rc<dyn AppearancePreferenceStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut screen = Self::build(
            demo_workspace_preview(),
            None,
            None,
            None,
            appearance_store,
            window,
            cx,
        );
        screen.space_navigation.reconcile(demo_spaces());
        screen
    }

    fn build(
        presentation: WorkspacePresentation,
        connection: Option<Entity<WorkspaceConnection>>,
        live_rooms: Option<LiveRooms>,
        notification_rules: Option<Rc<dyn RoomNotificationRules>>,
        appearance_store: Rc<dyn AppearancePreferenceStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let appearance = cx.new(|cx| AppearanceSettings::new(appearance_store, window, cx));
        let home_unread_dot = cx.new(|_| LocalPreferenceSettings::default());
        let home_unread_dot_changes = cx.observe(&home_unread_dot, |_, _, cx| cx.notify());
        let typing_indicator = cx.new(|_| LocalPreferenceSettings::default());
        let typing_indicator_changes = cx.observe(&typing_indicator, |_, _, cx| cx.notify());
        let navigation_settings =
            cx.new(|_| LocalPreferenceSettings::<NavigationPreferences>::default());
        let navigation_preferences = cx.observe(&navigation_settings, |screen, settings, cx| {
            if !settings
                .read(cx)
                .preferences
                .shows(screen.sidebar_destination)
            {
                screen.select_sidebar_destination(SidebarDestination::Home, cx);
            }
            cx.notify();
        });
        let conversation_notifications =
            notification_rules.map(|source| cx.new(|_| ConversationNotifications::new(source)));
        let notification_changes = conversation_notifications
            .as_ref()
            .map(|settings| cx.observe(settings, |_, _, cx| cx.notify()));
        let navigation_resize = cx.observe_window_bounds(window, |screen, window, cx| {
            if window.viewport_size().width >= px(breakpoint::NARROW) {
                screen.set_narrow_navigation(false, window, cx);
            }
        });
        let WorkspacePresentation {
            workspace,
            workspace_subtitle,
            direct_messages,
            message_extras,
            room_member_counts,
            status,
        } = presentation;
        // Preview rooms are fixed for the lifetime of the screen. Each can reuse
        // its layout after switching rooms, just like an unchanged render.
        let preview_timeline_layouts = if live_rooms.is_none() {
            workspace
                .rooms()
                .iter()
                .map(|room| (room.id.clone(), TimelineLayoutCache::default()))
                .collect()
        } else {
            HashMap::new()
        };
        let placeholder = selected_room_placeholder(&workspace);
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .submit_on_enter(live_rooms.is_some())
                .rows(2)
        });
        let composer_events = live_rooms.as_ref().map(|_| {
            cx.subscribe_in(
                &composer,
                window,
                |screen, _, event, window, cx| match event {
                    InputEvent::PressEnter { shift: false, .. } => screen.send_composer(window, cx),
                    InputEvent::Change => {
                        screen.refresh_composer_mentions(cx);
                        screen.composer_changed(window, cx);
                        screen.persist_composer_draft(cx);
                        cx.notify();
                    }
                    InputEvent::Blur => screen.stop_editor_typing(),
                    _ => {}
                },
            )
        });
        let typing_activation = live_rooms.as_ref().map(|_| {
            cx.observe_window_activation(window, |screen, window, _| {
                if !window.is_window_active() {
                    screen.stop_editor_typing();
                }
            })
        });

        let focus_mode = cx.observe_global::<FocusMode>(|screen, cx| {
            let focus_active = FocusMode::is_active(cx);
            if focus_active && let Some(connection) = &screen.connection {
                connection.update(cx, |connection, cx| {
                    connection.stop_message_alert_bounce();
                    if let Some(event_id) = connection.ringing_call_id().map(str::to_owned) {
                        connection.silence_call(&event_id, cx);
                    }
                });
            }
            screen.update_dock_badge(cx);
            cx.notify();
        });

        Self {
            appearance,
            call_devices: None,
            navigation_settings,
            typing_indicator,
            _typing_indicator_changes: typing_indicator_changes,
            home_unread_dot,
            _home_unread_dot_changes: home_unread_dot_changes,
            _navigation_preferences: navigation_preferences,
            focus_mode_button: cx.focus_handle().tab_stop(true),
            chrome_transition: WorkspaceChromeTransition::new(
                FocusMode::is_active(cx),
                cx.background_executor().now(),
            ),
            _focus_mode: focus_mode,
            gif_settings: None,
            gif_settings_subscription: None,
            narrow_navigation: NarrowNavigation::new(cx),
            _navigation_resize: navigation_resize,
            _composer_events: composer_events,
            _typing_activation: typing_activation,
            _notification_rules: notification_changes,
            workspace,
            workspace_subtitle,
            direct_messages,
            message_extras: Rc::new(message_extras),
            room_member_counts,
            status,
            timeline_scroll: gpui_kit::base::VirtualListScrollHandle::new(),
            preview_timeline_layouts,
            pending_message_reveal: None,
            active_thread: None,
            timeline_focus: cx.focus_handle().tab_stop(true),
            sidebar_scroll: ScrollHandle::new(),
            sidebar_destination: SidebarDestination::Home,
            direct_message_filter: DirectMessageFilter::new(cx),
            conversation_view: ConversationView::Messages,
            conversation_references: Default::default(),
            bookmark_store: None,
            bookmarks: Default::default(),
            message_link_copy: Default::default(),
            message_pin_change: Default::default(),
            shared_items: Default::default(),
            new_message: None,
            new_message_focus: cx.focus_handle(),
            space_navigation: SpaceNavigation::default(),
            conversation_finder_focus: cx.focus_handle(),
            top_bar_search_focus: cx.focus_handle(),
            room_search_focus: cx.focus_handle(),
            preferences_focus: cx.focus_handle(),
            composer,
            composer_reply_to: None,
            drafts: ConversationDrafts::default(),
            connection,
            conversation_notifications,
            live_rooms,
            reload: None,
        }
    }

    fn select_room(&mut self, room_id: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_show_conversations(cx) {
            return;
        }
        let previous_room = self.workspace.selected_room().map(|room| room.id.clone());
        if self.workspace.select_room(&room_id).is_err() {
            return;
        }
        self.new_message = None;
        self.shared_items = Default::default();
        self.set_conversation_view(ConversationView::Messages, window, cx);
        self.update_notification_scope(false, cx);
        if let Some(room) = self.workspace.selected_room() {
            self.space_navigation.reveal_room(room);
            if room.kind == RoomKind::Channel
                && self.sidebar_destination == SidebarDestination::DirectMessages
            {
                self.select_sidebar_destination(SidebarDestination::Home, cx);
            }
        }
        if previous_room.as_deref() == Some(room_id.as_str()) {
            self.set_narrow_navigation(false, window, cx);
            cx.notify();
            return;
        }
        self.pending_message_reveal = None;
        self.bookmarks = Default::default();
        self.load_bookmarks(cx);
        self.message_link_copy = Default::default();
        self.message_pin_change = Default::default();
        if let Some(live) = &mut self.live_rooms {
            live.history.clear_selection();
            live.mention_picker = None;
            // A file selection belongs to this visit to the conversation.
            live.clear_attachment_transfers();
            live.read_progress = read_progress::ReadProgress::Idle;
            live.typing = typing_presence::TypingPresence::default();
        }

        let previous_draft = self.composer_draft(cx);
        let draft = self.drafts.switch(previous_room, previous_draft, &room_id);
        self.composer_reply_to = draft.reply_to;
        let placeholder = selected_room_placeholder(&self.workspace);
        self.composer.update(cx, |state, cx| {
            // Loading a draft clears the previous conversation's undo and IME state.
            state.set_value(
                composer_mentions::mention_input_content(draft.text),
                window,
                cx,
            );
            state.set_placeholder(placeholder, window, cx);
        });
        self.load_room_history(RoomHistoryRequest::Recent, window, cx);
        self.restore_saved_draft(window, cx);
        self.narrow_navigation.set_open(false, window, cx);
        cx.notify();
    }

    fn set_narrow_navigation(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.narrow_navigation.set_open(open, window, cx) {
            cx.notify();
        }
    }

    fn set_conversation_view(
        &mut self,
        view: ConversationView,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.conversation_view == view {
            return;
        }
        self.conversation_view = view;
        self.conversation_references = Default::default();
        match view {
            ConversationView::Messages => self.schedule_read_to_bottom(window, cx),
            ConversationView::Details
            | ConversationView::FilesAndLinks
            | ConversationView::Pins
            | ConversationView::Bookmarks => {
                self.stop_editor_typing();
                if let Some(live) = &mut self.live_rooms {
                    live.mention_picker = None;
                }
            }
        }
        if view == ConversationView::Bookmarks {
            self.load_bookmarks(cx);
        }
        self.refresh_message_references(cx);
        cx.notify();
    }

    fn conversation_timeline_visible(&self) -> bool {
        !self.narrow_navigation.is_open
            && self.new_message.is_none()
            && self.conversation_view == ConversationView::Messages
    }

    fn select_sidebar_destination(
        &mut self,
        destination: SidebarDestination,
        cx: &mut Context<Self>,
    ) {
        if self.sidebar_destination != destination
            && self
                .navigation_settings
                .read(cx)
                .preferences
                .shows(destination)
        {
            self.sidebar_destination = destination;
            self.sidebar_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    fn render_conversation_messages(
        &self,
        room: &Room,
        narrow: bool,
        timeline_width: Pixels,
        palette: color::Palette,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let timeline = if self.live_rooms.is_some() {
            self.render_room_history(narrow, timeline_width, palette, window, cx)
        } else if room.messages.is_empty() {
            workspace_empty_state(WorkspaceEmptyState::Channel, palette).into_any_element()
        } else {
            self.render_timeline(narrow, timeline_width, palette, window, cx)
        };

        div()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .children(self.reaction_failure_banner(&room.id, palette, cx))
            .children(self.attachment_download_error(palette, cx))
            .children(self.render_read_progress(room, palette, cx))
            .child(timeline)
            .child(composer(
                self.composer.clone(),
                message_prompt(room),
                crate::design::components::ComposerPlacement::Conversation { narrow },
                palette,
                self.composer_submission(&room.id, palette, cx),
            ))
    }

    fn timeline_source(&self, cx: &gpui_kit::App) -> (Option<&ConversationTimeline>, &[Message]) {
        if self.live_rooms.is_some() {
            let timeline = self
                .current_live_rooms(cx)
                .and_then(|live| live.history.timeline());
            (
                timeline,
                timeline.map_or(&[], ConversationTimeline::messages),
            )
        } else {
            (
                None,
                self.workspace
                    .selected_room()
                    .map_or(&[], |room| room.messages.as_slice()),
            )
        }
    }

    fn render_timeline(
        &self,
        narrow: bool,
        timeline_width: Pixels,
        palette: color::Palette,
        window: &Window,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let (live_timeline, messages) = self.timeline_source(cx);
        let avatar_source = self.conversation_avatars(cx);
        let room = self
            .workspace
            .selected_room()
            .expect("only a selected room renders a timeline");
        let room_id = room.id.clone();
        let is_live = self.live_rooms.is_some();
        let message_extras = self.message_extras.clone();
        let read_state = is_live.then(|| room.read_state.clone());
        let cache = if is_live {
            self.current_live_rooms(cx)
                .and_then(|live| live.history.layout_cache())
                .expect("only a loaded history renders a live timeline")
        } else {
            &self.preview_timeline_layouts[&room_id]
        };
        let layout = cache.prepare(
            TimelineLayoutKey {
                read_state,
                width: timeline_width,
                narrow,
                font: window.text_style().font(),
            },
            live_timeline,
            messages,
            &message_extras,
            window,
        );
        let content_height = layout.height;
        div()
            .id("timeline")
            .test_support()
            .min_h(px(0.))
            .flex_1()
            .flex()
            .flex_col()
            .justify_end()
            .bg(rgb(palette.surface))
            .when(is_live, |timeline| {
                timeline
                    .track_focus(&self.timeline_focus)
                    .aria_label("Message history")
                    .border_t_1()
                    .border_color(rgb(palette.surface))
                    .focus_visible(|style| style.border_color(rgb(palette.accent)))
                    .on_key_down(cx.listener(Self::navigate_timeline))
                    .on_scroll(cx.listener(|screen, event: &ScrollEvent, window, cx| {
                        let delta = event.delta.pixel_delta(window.line_height()).y;
                        if delta > px(0.)
                            && screen.timeline_scroll.offset().y
                                >= -px(dimension::HISTORY_CONTROL_ROW)
                        {
                            screen.load_earlier_history(true, window, cx);
                        } else if delta < px(0.) {
                            screen.schedule_read_to_bottom(window, cx);
                        }
                    }))
            })
            .child(
                gpui_kit::base::v_virtual_list(
                    cx.entity(),
                    "timeline-list",
                    layout.sizes.clone(),
                    move |screen, range, window, cx| {
                        // GPUI measures and paints this list during the same synchronous
                        // frame. Borrow the authoritative history for its visible rows.
                        let (_, messages) = screen.timeline_source(cx);
                        debug_assert_eq!(messages.len(), layout.rows.len());
                        range
                            .map(|row| {
                                if is_live && row == 0 {
                                    return screen.render_earlier_history(
                                        palette,
                                        cx.weak_entity(),
                                        None,
                                        cx,
                                    );
                                }
                                let index = row - usize::from(is_live);
                                let message = &messages[index];
                                let authored_layout = &layout.rows[index];
                                let author_photo = avatar_source.as_ref().and_then(|source| {
                                    if authored_layout.header != MessageHeader::Full {
                                        return None;
                                    }
                                    let avatar =
                                        layout.author_avatars.get(&message.sender)?.as_ref()?;
                                    source.photo(&room_id, avatar, window, cx)
                                });
                                let row = message_row(
                                    index,
                                    message.clone(),
                                    message_extras.get(&message.id).cloned().unwrap_or_default(),
                                    MessageRowStyle {
                                        narrow,
                                        width: timeline_width,
                                        palette,
                                        header: authored_layout.header,
                                        format: if is_live {
                                            MessageBodyFormat::Matrix
                                        } else {
                                            MessageBodyFormat::PreviewMarkdown
                                        },
                                    },
                                    MessageRowAccessories {
                                        author_photo,
                                        action: screen
                                            .message_actions(message, narrow, palette, cx),
                                        reply: screen.message_reply_reference(message, palette, cx),
                                        reaction_chips: screen
                                            .message_reaction_chips(message, palette, cx),
                                        attachment: screen
                                            .message_attachment_control(message, palette, cx),
                                        public_read_receipt: authored_layout
                                            .public_read_receipt
                                            .clone(),
                                    },
                                )
                                .into_any_element();
                                if authored_layout.unread || authored_layout.date.is_some() {
                                    div()
                                        .id(gpui_kit::SharedString::from(format!(
                                            "timeline-decorations-{}",
                                            message.id
                                        )))
                                        .h_full()
                                        .flex()
                                        .flex_col()
                                        .children(authored_layout.date.as_ref().map(|date| {
                                            timeline_date(date.clone(), narrow, palette)
                                        }))
                                        .children(
                                            authored_layout
                                                .unread
                                                .then(|| unread_divider(narrow, palette)),
                                        )
                                        .child(div().min_h(px(0.)).flex_1().child(row))
                                        .into_any_element()
                                } else {
                                    row
                                }
                            })
                            .collect()
                    },
                )
                .h(content_height)
                .min_h(px(0.))
                .flex_shrink_1()
                .track_scroll(&self.timeline_scroll),
            )
            .into_any_element()
    }

    fn conversation_avatars(&self, cx: &gpui_kit::App) -> Option<ConversationAvatars> {
        Some(ConversationAvatars {
            account: self.active_account(cx)?.clone(),
            source: self.current_live_rooms(cx)?.member_avatars.clone()?,
        })
    }

    fn navigate_timeline(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.timeline_focus.is_focused(window) {
            return;
        }
        let mut offset = self.timeline_scroll.offset();
        let oldest_row = offset.y >= -px(2.);
        let Some(y) = page_offset(
            &event.keystroke.key,
            offset.y,
            self.timeline_scroll.bounds().size.height,
            self.timeline_scroll.max_offset().y,
        ) else {
            return;
        };
        offset.y = y;
        self.timeline_scroll.set_offset(offset);
        if oldest_row && matches!(event.keystroke.key.as_str(), "home" | "pageup") {
            self.load_earlier_history(true, window, cx);
        }
        if matches!(event.keystroke.key.as_str(), "end" | "pagedown") {
            self.schedule_read_to_bottom(window, cx);
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }
}

fn page_offset(key: &str, y: Pixels, viewport: Pixels, limit: Pixels) -> Option<Pixels> {
    match key {
        "home" => Some(px(0.)),
        "end" => Some(-limit),
        "pageup" => Some((y + viewport).min(px(0.))),
        "pagedown" => Some((y - viewport).max(-limit)),
        _ => None,
    }
}

impl Render for WorkspaceScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width;
        let focus_active = FocusMode::is_active(cx);
        let palette =
            self.chrome_transition
                .palette(cx.theme().is_dark(), focus_active, window, cx);
        let nav_button = ButtonCustomVariant::new(cx)
            .foreground(rgb(palette.nav_text).into())
            .hover(rgb(palette.nav_hover).into())
            .active(rgb(palette.nav_hover).into());
        let is_narrow = width < px(breakpoint::NARROW);
        let is_wide = width >= px(breakpoint::WIDE);
        let show_conversations = self.can_show_conversations(cx);
        let has_conversations = show_conversations && !self.workspace.rooms().is_empty();
        let workspace_name = self.active_account(cx).map_or_else(
            || self.workspace.name.clone(),
            |account| WorkspaceConnection::workspace_name(account).to_owned(),
        );
        let screen = cx.entity();
        let add_account = Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            let screen = screen.clone();
            // Let the switcher restore focus before opening a modal.
            window.defer(cx, move |window, cx| {
                screen.update(cx, |screen, cx| {
                    let focus = (window.viewport_size().width < px(breakpoint::NARROW))
                        .then(|| screen.narrow_navigation.trigger_focus.clone());
                    screen.set_narrow_navigation(false, window, cx);
                    if let Some(connection) = &screen.connection {
                        connection.update(cx, |connection, cx| {
                            connection.begin_add_account(focus, window, cx)
                        });
                    }
                });
            });
        });
        let navigation_preferences = self.navigation_settings.read(cx).preferences;
        let show_home_unread_dot = self.home_unread_dot.read(cx).preferences.0;
        let unread_total = if show_conversations
            && !focus_active
            && (!navigation_preferences.icons_only || show_home_unread_dot)
        {
            self.workspace.total_unread_count()
        } else {
            0
        };
        let unread_count = if navigation_preferences.icons_only {
            0
        } else {
            unread_total
        };
        let account_menu = self.connection.as_ref().and_then(|connection| {
            let anchor = if is_wide {
                Anchor::BottomLeft
            } else {
                // Leave room on the inside for the account's notification submenu.
                Anchor::TopLeft
            };
            connection
                .read(cx)
                .account_menu(connection.clone(), nav_button, palette, anchor)
        });
        let workspace_switcher = self.connection.as_ref().and_then(|connection| {
            let state = connection.read(cx);
            let picture = state
                .authenticated_account()
                .and_then(|account| state.account_picture_image(account));
            let button = Button::new("workspace-switcher")
                .compact()
                .custom(nav_button);
            let trigger = if is_wide {
                button
                    .size(px(dimension::WORKSPACE_MARK + 4.))
                    .p_0()
                    .child(workspace_mark(
                        &workspace_name,
                        picture,
                        unread_count,
                        palette,
                    ))
            } else {
                button
                    .min_w_0()
                    .flex_shrink_1()
                    .child(avatar(
                        &workspace_name,
                        picture,
                        AvatarStyle::Compact,
                        palette,
                    ))
                    .child(div().min_w_0().truncate().child(workspace_name.clone()))
                    .child(Icon::new(IconName::ChevronDown).size(px(typography::SECTION)))
            };
            state.workspace_switcher(connection.clone(), trigger, add_account)
        });
        let has_accounts = account_menu.is_some() || workspace_switcher.is_some();
        let (rail_account, sidebar_account) = if is_wide {
            (account_menu, None)
        } else {
            (None, account_menu)
        };
        let (rail_workspace, sidebar_workspace) = if is_wide {
            (
                Some(workspace_switcher.unwrap_or_else(|| {
                    workspace_mark(&workspace_name, None, unread_count, palette).into_any_element()
                })),
                None,
            )
        } else {
            (None, workspace_switcher)
        };
        let invitations = self.invitation_rows(palette, cx);
        let destination = self.sidebar_destination;
        let spaces = (destination == SidebarDestination::Home)
            .then(|| self.sidebar_spaces(cx))
            .flatten();
        let (channel_actions, start_direct_message) = self.conversation_actions(nav_button, cx);
        let can_navigate = has_conversations
            || has_accounts
            || channel_actions.is_some()
            || !invitations.is_empty();
        let navigation = can_navigate.then(|| {
            let screen = cx.weak_entity();
            SidebarNavigation {
                destination,
                preferences: navigation_preferences,
                home_unread: show_home_unread_dot && unread_total > 0,
                on_select: Rc::new(move |destination, cx| {
                    let _ = screen.update(cx, |screen, cx| {
                        screen.select_sidebar_destination(destination, cx);
                    });
                }),
            }
        });
        let (rail_navigation, compact_navigation) = if is_wide {
            (navigation, None)
        } else {
            (None, navigation)
        };
        let navigation_open = is_narrow && can_navigate && self.narrow_navigation.is_open;
        let back = navigation_open.then(|| {
            Button::new("back-to-conversation")
                .compact()
                .icon(IconName::ArrowLeft)
                .label("Back")
                .accessibility_label("Back to conversation")
                .track_focus(&self.narrow_navigation.back_focus)
                .on_click(cx.listener(|screen, _: &ClickEvent, window, cx| {
                    screen.set_narrow_navigation(false, window, cx);
                }))
                .into_any_element()
        });
        let navigation_control = (is_narrow && !navigation_open && can_navigate).then(|| {
            Button::new("open-channel-navigation")
                .compact()
                .icon(IconName::Menu)
                .accessibility_label(match destination {
                    SidebarDestination::Home => "Browse channels",
                    SidebarDestination::DirectMessages => "Browse direct messages",
                    SidebarDestination::Activity => "Browse activity",
                })
                .track_focus(&self.narrow_navigation.trigger_focus)
                .on_click(cx.listener(|screen, _: &ClickEvent, window, cx| {
                    screen.set_narrow_navigation(true, window, cx);
                }))
                .into_any_element()
        });
        let timeline_width = conversation_width(width);
        let selected_room = self
            .workspace
            .selected_room()
            .filter(|_| show_conversations)
            .cloned();
        let selected_room_id = selected_room.as_ref().map(|room| room.id.clone());
        let conversation_view = self.conversation_view;
        let conversation_tabs = selected_room.as_ref().map(|room| {
            let room_id = room.id.clone();
            let account = self.active_account(cx).cloned();
            let screen = cx.weak_entity();
            conversation_view.tabs(
                timeline_width < px(dimension::CONVERSATION_TAB_LABELS_WIDTH),
                self.bookmark_store.is_some() && self.current_live_rooms(cx).is_some(),
                palette,
                move |view, _, window, cx| {
                    let _ = screen.update(cx, |screen, cx| {
                        if screen.is_selected_conversation(account.as_ref(), &room_id, cx) {
                            screen.set_conversation_view(view, window, cx);
                        }
                    });
                },
            )
        });
        let sign_in = self
            .connection
            .as_ref()
            .and_then(|connection| connection.read(cx).sign_in_trigger(connection.clone()));
        let (inline_sign_in, welcome_sign_in) = if has_conversations {
            (sign_in, None)
        } else {
            (None, sign_in)
        };
        let heading = match selected_room.as_ref() {
            Some(room) => WorkspaceHeading::Conversation {
                name: conversation_label(room),
                topic: room.topic.clone(),
                member_count: self.room_member_counts.get(&room.id).copied(),
            },
            None => WorkspaceHeading::Workspace {
                name: workspace_name.clone(),
                subtitle: self.workspace_subtitle.clone(),
            },
        };
        let mut rooms = if show_conversations {
            self.workspace.rooms().to_vec()
        } else {
            Vec::new()
        };
        let entity = cx.entity();
        let on_select: SelectRoom = Rc::new(move |room_id, window, cx| {
            entity.update(cx, |screen, cx| screen.select_room(room_id, window, cx));
        });
        let sidebar_search = (has_conversations && destination != SidebarDestination::Activity)
            .then(|| {
                self.conversation_finder_trigger(ConversationFinderTrigger::Sidebar, palette, cx)
            });
        let global_search = has_conversations.then(|| {
            self.conversation_finder_trigger(ConversationFinderTrigger::TopBar, palette, cx)
        });

        let new_message = self
            .new_message
            .as_ref()
            .filter(|finder| finder.read(cx).matches_workspace(self, cx))
            .cloned();
        let composing = new_message.is_some();
        let reveal = self.pending_message_reveal.take();
        let dm_filter = (!is_narrow || (navigation_open && !composing))
            .then(|| self.direct_message_filter(&mut rooms, palette, window, cx))
            .flatten();
        let content = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(palette.nav_rail))
            .when_some(rail_workspace, |shell, workspace| {
                shell.child(workspace_rail(
                    palette,
                    workspace,
                    rail_account,
                    self.rail_create_menu(nav_button.color(rgb(palette.nav_search).into()), cx),
                    workspace_focus_control(
                        &self.focus_mode_button,
                        nav_button,
                        palette,
                        focus_active,
                        Anchor::LeftCenter,
                        window,
                        cx,
                    ),
                    rail_navigation,
                ))
            })
            .when(!is_narrow || (navigation_open && !composing), |shell| {
                shell.child(conversation_sidebar(
                    workspace_name,
                    self.workspace_subtitle.clone(),
                    rooms,
                    selected_room_id,
                    self.direct_messages.clone(),
                    on_select,
                    SidebarLayout {
                        avatars: self.conversation_avatars(cx).map(Rc::new),
                        back,
                        workspace_control: sidebar_workspace,
                        account_control: sidebar_account,
                        preferences: Some(self.preferences_trigger(nav_button, cx)),
                        compose: self.new_message_trigger(nav_button, cx),
                        search: sidebar_search,
                        dm_filter,
                        invitations,
                        start_direct_message,
                        channel_actions,
                        spaces,
                        destination,
                        navigation: compact_navigation,
                        palette,
                        scroll: self.sidebar_scroll.clone(),
                    },
                ))
            })
            .children(new_message.map(|finder| {
                div()
                    .id("new-message-pane")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .bg(rgb(palette.surface))
                    .child(finder)
            }))
            .children((!navigation_open && !composing).then(|| {
                div()
                    .id("conversation-pane")
                    .bg(rgb(palette.surface))
                    .min_w(px(0.))
                    .h_full()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(workspace_header(
                        heading,
                        is_narrow,
                        navigation_control,
                        selected_room
                            .as_ref()
                            .and_then(|room| self.room_favorite_control(room, palette, cx)),
                        [
                            self.conversation_notifications
                                .as_ref()
                                .and_then(|settings| {
                                    notification_rule_control(settings, is_narrow, cx)
                                }),
                            selected_room.as_ref().map(|_| self.room_search_trigger(cx)),
                            selected_room
                                .as_ref()
                                .map(|room| self.room_overflow_trigger(room, cx)),
                        ]
                        .into_iter()
                        .flatten(),
                        palette,
                    ))
                    .children(conversation_tabs)
                    .children(
                        selected_room
                            .as_ref()
                            .and_then(|room| self.room_favorite_notice(room, palette, cx)),
                    )
                    .children(
                        self.conversation_notifications
                            .as_ref()
                            .and_then(|settings| notification_rule_notice(settings, palette, cx)),
                    )
                    .children(
                        self.current_live_rooms(cx)
                            .and_then(|live| live.sync_status)
                            .or(self.status)
                            .map(|status| status_banner(status, palette, None)),
                    )
                    .children(
                        self.connection
                            .iter()
                            .filter(|connection| !connection.read(cx).adding_account())
                            .cloned(),
                    )
                    .children(
                        inline_sign_in
                            .map(|action| div().px(px(space::LG)).py(px(space::SM)).child(action)),
                    )
                    .children(self.message_link_notice(palette, cx))
                    .children(self.message_pin_notice(palette, cx))
                    .children(self.bookmark_notice(palette, cx))
                    .child(
                        div()
                            .id("conversation-view-panel")
                            .test_support()
                            .min_h_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .when(selected_room.is_some(), |panel| {
                                panel
                                    .role(Role::TabPanel)
                                    .aria_label(conversation_view.label())
                            })
                            .child(match selected_room {
                                Some(room) if conversation_view == ConversationView::Details => {
                                    conversation_details(
                                        &room,
                                        self.room_member_counts.get(&room.id).copied(),
                                        palette,
                                    )
                                    .into_any_element()
                                }
                                Some(room)
                                    if conversation_view == ConversationView::FilesAndLinks =>
                                {
                                    self.render_shared_items(
                                        &room,
                                        is_narrow,
                                        timeline_width,
                                        palette,
                                        window,
                                        cx,
                                    )
                                }
                                Some(room) => {
                                    if let Some(source) = conversation_view.reference_source() {
                                        self.render_message_references(
                                            &room,
                                            source,
                                            is_narrow,
                                            timeline_width,
                                            palette,
                                            cx,
                                        )
                                    } else {
                                        if let Some(reveal) = reveal {
                                            self.apply_message_reveal(reveal, cx);
                                        }
                                        self.render_conversation_messages(
                                            &room,
                                            is_narrow,
                                            timeline_width,
                                            palette,
                                            window,
                                            cx,
                                        )
                                        .into_any_element()
                                    }
                                }
                                None => workspace_empty_state(
                                    match welcome_sign_in {
                                        Some(action) => WorkspaceEmptyState::SignIn { action },
                                        None => self.channel_empty_state(has_conversations, cx),
                                    },
                                    palette,
                                )
                                .into_any_element(),
                            }),
                    )
            }));

        div()
            .id("workspace-shell")
            .on_action(cx.listener(|screen, _: &OpenPreferences, window, cx| {
                cx.stop_propagation();
                screen.open_preferences(window, cx);
            }))
            .on_action(
                cx.listener(|screen, _: &OpenAvailabilityPreferences, window, cx| {
                    cx.stop_propagation();
                    screen.open_availability_preferences(window, cx);
                }),
            )
            .on_action(
                cx.listener(|screen, _: &OpenNotificationPreferences, window, cx| {
                    cx.stop_propagation();
                    screen.open_notification_preferences(window, cx);
                }),
            )
            .on_key_down(cx.listener(|screen, event: &KeyDownEvent, window, cx| {
                if screen.narrow_navigation.is_open
                    && screen.new_message.is_none()
                    && event.keystroke.key == "escape"
                {
                    cx.stop_propagation();
                    window.prevent_default();
                    screen.set_narrow_navigation(false, window, cx);
                }
                screen.open_finder_from_key(event, window, cx);
            }))
            .size_full()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(palette.surface))
            .text_color(rgb(palette.text))
            .child(workspace_top_bar(
                global_search,
                (!is_wide && can_navigate).then(|| {
                    workspace_focus_control(
                        &self.focus_mode_button,
                        nav_button,
                        palette,
                        focus_active,
                        Anchor::TopRight,
                        window,
                        cx,
                    )
                }),
                window.is_window_active(),
                palette,
            ))
            .children(self.connection.as_ref().and_then(|connection| {
                WorkspaceConnection::ringing_notice(connection, palette, cx)
            }))
            .children(self.reload_notice(palette, cx))
            .child(content)
    }
}

fn selected_room_placeholder(workspace: &WorkspaceSnapshot) -> String {
    workspace
        .selected_room()
        .map(message_prompt)
        .unwrap_or_else(|| "Write a message".into())
}

fn conversation_width(width: Pixels) -> Pixels {
    if width >= px(breakpoint::WIDE) {
        width - px(dimension::WORKSPACE_RAIL + dimension::SIDEBAR)
    } else if width >= px(breakpoint::NARROW) {
        width - px(dimension::SIDEBAR)
    } else {
        width
    }
}

fn timeline_message_height(
    message: &Message,
    extras: &HashMap<String, MessageExtras>,
    narrow: bool,
    width: Pixels,
    has_reactions: bool,
    layout: &TimelineRowLayout,
    window: &Window,
) -> Pixels {
    let has_accessories = has_reactions
        || extras
            .get(&message.id)
            .is_some_and(MessageExtras::has_accessories);
    let reply_height = if message.reply_to().is_some() {
        dimension::MESSAGE_REPLY_CONTEXT + crate::design::tokens::space::XS
    } else {
        0.
    };
    let measured_lines = layout.measure_plain_lines(message, narrow, width, window);
    px(timeline_row_height(
        message,
        narrow,
        width,
        has_accessories,
        layout.header,
        measured_lines,
    ) + reply_height)
        + layout.divider_height()
        + layout.read_receipt_height()
}

fn timeline_row_height(
    message: &Message,
    narrow: bool,
    width: Pixels,
    has_accessories: bool,
    header: MessageHeader,
    measured_lines: Option<usize>,
) -> f32 {
    let decoration = if has_accessories {
        dimension::MESSAGE_ACCESSORIES
    } else {
        0.
    };
    if let Some(attachment) = message.attachment() {
        let thumbnail_height = if attachment.kind() == matrix_workspace_core::AttachmentKind::Image
        {
            dimension::IMAGE_THUMBNAIL_HEIGHT + crate::design::tokens::space::XS
        } else {
            0.
        };
        return dimension::MESSAGE_ROW_MIN - dimension::MESSAGE_LINE
            + dimension::ATTACHMENT_CARD_HEIGHT
            + thumbnail_height
            + decoration;
    }
    let body_width = f32::from(message_body_width(narrow, width, header));
    let body_capacity = (body_width / (typography::BODY * 0.53)).floor().max(1.) as usize;
    let wrapped_lines = |length: usize| length.div_ceil(body_capacity).max(1);
    let lines: usize = measured_lines.unwrap_or_else(|| {
        message.formatted_body().map_or_else(
            || {
                message
                    .body()
                    .split('\n')
                    .map(|line| wrapped_lines(line.chars().count()))
                    .sum()
            },
            |formatted| {
                let text = formatted
                    .line_lengths()
                    .iter()
                    .copied()
                    .map(wrapped_lines)
                    .sum::<usize>();
                // Fenced code measures in explicit lines; wide lines scroll
                // inside the block rather than making the timeline row taller.
                text + formatted.code_line_count()
            },
        )
    });
    let base_height = match header {
        MessageHeader::Full => dimension::MESSAGE_ROW_MIN,
        MessageHeader::Continuation if narrow => dimension::MESSAGE_ACTION + 2.,
        MessageHeader::Continuation => dimension::MESSAGE_CONTINUATION_MIN,
    };
    let height =
        base_height + (lines.saturating_sub(1) as f32 * dimension::MESSAGE_LINE) + decoration;
    if let Some(formatted) = message.formatted_body() {
        height
            + formatted.code_block_count() as f32 * dimension::MESSAGE_CODE_FRAME
            + formatted.block_count().saturating_sub(1) as f32 * dimension::MESSAGE_BLOCK_GAP
    } else {
        height
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Bounds, WindowBounds, WindowOptions, size, test::TestWindowExt as _};
    use matrix_workspace_core::{AppearancePreference, AppearanceStorageFuture};

    pub(super) fn open_preview(
        cx: &mut gpui_kit::TestAppContext,
    ) -> (gpui_kit::AnyWindowHandle, Entity<WorkspaceScreen>) {
        struct PreviewAppearance;

        impl AppearancePreferenceStore for PreviewAppearance {
            fn load(&self) -> AppearanceStorageFuture<AppearancePreference> {
                Box::pin(async { Ok(AppearancePreference::System) })
            }

            fn save(&self, _: AppearancePreference) -> AppearanceStorageFuture<()> {
                Box::pin(async { Ok(()) })
            }
        }

        cx.update(gpui_kit::init);
        cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(1180.), px(780.)),
                    })),
                    ..WindowOptions::default()
                },
                cx,
                |window, cx| {
                    cx.new(|cx| WorkspaceScreen::preview(Rc::new(PreviewAppearance), window, cx))
                },
            )
            .unwrap()
        })
    }

    #[gpui_kit::test]
    fn resolves_a_queued_message_reveal_after_rows_shift(cx: &mut gpui_kit::TestAppContext) {
        let (handle, screen) = open_preview(cx);
        let message = |index| {
            Message::new(
                format!("event-{index}"),
                "Fixture",
                "09:12",
                "Synthetic history",
            )
        };
        cx.update_window(handle, |_, window, cx| {
            screen.update(cx, |screen, cx| {
                let mut room = screen.workspace.selected_room().unwrap().clone();
                room.messages = (40..80).map(message).collect();
                screen.workspace.upsert_room(room.clone());
                screen.reveal_message("event-40".into(), window, cx);
                // Simulate older history arriving in the same frame as the reveal.
                room.messages.splice(..0, (0..40).map(message));
                screen.workspace.upsert_room(room);
            });
            window.render_frame(cx);
            let target = window
                .try_find(("message-content", 40usize))
                .expect("the selected event is now row 40");
            let timeline = window.find("timeline").bounds();
            assert!(target.bounds().top() >= timeline.top());
            assert!(target.bounds().bottom() <= timeline.bottom());
            assert!(window.try_find(("message-content", 0usize)).is_none());
        })
        .unwrap();
    }

    #[test]
    fn message_rows_grow_for_longer_content_and_narrow_widths() {
        let message = Message::new("id", "Maya Chen", "09:12", "a".repeat(150));

        assert!(
            timeline_row_height(&message, true, px(620.), false, MessageHeader::Full, None)
                > timeline_row_height(&message, false, px(868.), false, MessageHeader::Full, None)
        );
    }

    #[test]
    fn plain_rows_use_the_available_width_without_truncating_multiple_lines() {
        let body = ["Second line to check variable-height anchors."; 7].join("\n");
        let message = Message::new("plain", "Maya", "09:12", body);
        assert_eq!(
            timeline_row_height(&message, true, px(360.), false, MessageHeader::Full, None),
            dimension::MESSAGE_ROW_MIN + 13. * dimension::MESSAGE_LINE
        );
        assert_eq!(
            timeline_row_height(&message, false, px(868.), false, MessageHeader::Full, None),
            dimension::MESSAGE_ROW_MIN + 6. * dimension::MESSAGE_LINE
        );
    }

    #[test]
    fn formatted_rows_make_space_for_rich_blocks_even_with_a_short_plain_fallback() {
        let plain = Message::new("one", "Maya", "09:12", "Status");
        let formatted = plain.clone().with_formatted_body(
            matrix_workspace_core::FormattedMessageBody::from_html(
                "<p>Status</p><pre><code>let ready = true;\nready;</code></pre>",
            ),
        );
        assert!(
            timeline_row_height(&formatted, true, px(360.), false, MessageHeader::Full, None)
                >= timeline_row_height(&plain, true, px(360.), false, MessageHeader::Full, None)
                    + 2. * dimension::MESSAGE_LINE
                    + dimension::MESSAGE_CODE_FRAME
        );
    }

    #[test]
    fn long_code_lines_do_not_add_timeline_height_at_narrow_widths() {
        let code = "x".repeat(130);
        let html = format!("<pre><code>{code}</code></pre><p>After the code block.</p>");
        let message = Message::new("one", "Maya", "09:12", &code).with_formatted_body(
            matrix_workspace_core::FormattedMessageBody::from_html(&html),
        );
        let narrow_height =
            timeline_row_height(&message, true, px(360.), false, MessageHeader::Full, None);
        let desktop_height =
            timeline_row_height(&message, false, px(850.), false, MessageHeader::Full, None);
        assert_eq!(narrow_height, desktop_height);
    }

    #[test]
    fn compact_rows_still_make_space_for_explicit_line_breaks() {
        let short = Message::new("one", "Maya", "09:12", "Hello");
        let multiline = Message::new("two", "Maya", "09:12", "Hello\n\nworld");

        assert_eq!(
            timeline_row_height(
                &multiline,
                false,
                px(868.),
                false,
                MessageHeader::Continuation,
                None
            ) - timeline_row_height(
                &short,
                false,
                px(868.),
                false,
                MessageHeader::Continuation,
                None
            ),
            2. * dimension::MESSAGE_LINE,
        );
    }
}
