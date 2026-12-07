use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    future::{Future, pending, poll_fn},
    pin::Pin,
    rc::Rc,
    task::{Poll, Waker},
    time::Duration,
};

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode, WindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, ClipboardItem, ElementInputHandler, InputEvent as _,
    Point, ScrollDelta, ScrollEvent, TestAppContext, WindowBounds, WindowOptions,
    base::TextSelection,
    component::input::Copy,
    point, px, size,
    test::{TestInput, TestQueryExt as _, TestWindowExt as _},
};
use matrix_workspace_client::{
    AccountSessionServices, ComponentGallery, WorkspacePresentation, WorkspaceScreen,
    WorkspaceStatus, demo_presentation,
};
use matrix_workspace_core::{
    AccountActivationFuture, AccountDevice, AccountDevices, AccountDirectory, AccountProfile,
    AppearancePreference, AppearancePreferenceStore, AppearanceStorageFuture,
    AppearanceStorageUnavailable, AttachmentInfo, AttachmentKind, AuthenticatedAccount,
    ChannelCreationError, ChannelCreationFuture, ChannelJoinError, ChannelJoinFuture,
    ConversationDraft, ConversationDraftStore, DeviceChangeFuture, DeviceListFuture, DeviceName,
    DeviceRequestError, DeviceRevocation, DeviceRevocationAuthorization, DeviceRevocationChallenge,
    DeviceRevocationFuture, DeviceRevocationProgress, DeviceVerification,
    DeviceVerificationAttempt, DeviceVerificationDecision, DeviceVerificationDecisionFuture,
    DeviceVerificationNotice, DeviceVerificationNoticeFuture, DeviceVerificationProgress,
    DeviceVerificationProgressFuture, DeviceVerifier, DirectChatError, DirectChatFuture,
    DisplayNameEdit, DockBounce, DownloadAttachmentError, DownloadAttachmentFuture,
    DraftStorageError, EditMessageError, EditMessageFuture, EncryptionRecovery,
    FormattedMessageBody, GroupCreationError, GroupCreationFuture, HistoryRecoveryError,
    HistoryRecoveryFuture, HistoryRecoveryOutcome, HistoryRecoveryRequest, HomeserverDiscovery,
    HomeserverDiscoveryError, HomeserverDiscoveryFuture, HomeserverDiscoveryResult,
    IncomingDeviceVerification, InvalidMessageAlertSchedule, InvitationError, InvitationFuture,
    InvitationResponse, LoadDisplayNameFuture, LoadDraftFuture, LoadProfilePictureFuture,
    LocalMatrixData, LocalMatrixDataError, LocalMatrixDataFuture, MarkRoomReadError,
    MarkRoomReadFuture, MatrixDataSource, MatrixSpace, MemberAvatar, MemberAvatars, Message,
    MessageAlertBackend, MessageAlertChange, MessageAlertFuture, MessageAlertPermission,
    MessageAlertPreferences, MessageAlertPreferencesRead, MessageAlertReadError,
    MessageAlertScheduleField, MessageContextFuture, MessageEdit, MessageMention,
    MessagePermalinkFuture, MessageReaction, MessageReferenceSource, MessageThreadFuture,
    NotificationDock, OutgoingAttachment, OutgoingMessageEdit, OutgoingMessageRedaction,
    OutgoingReaction, OutgoingText, PasswordAuthenticator, PasswordSignInError,
    PasswordSignInFuture, PendingNotificationPause, PinChangeFuture, ProfileError, ProfilePicture,
    ProfilePictureEdit, ReactionError, ReactionFuture, RedactMessageError, RedactMessageFuture,
    ReferencedMessagesFuture, RemoteSignOutStatus, RetainedMatrixAccount,
    RetainedMatrixAccountsFuture, Room, RoomAccess, RoomDirectory, RoomDirectoryError,
    RoomDirectoryFuture, RoomFavoriteFuture, RoomHistoryError, RoomHistoryFuture, RoomHistoryPage,
    RoomHistoryRequest, RoomInvitation, RoomMentionTargets, RoomMentionTargetsFuture,
    RoomNotificationError, RoomNotificationFuture, RoomNotificationMode, RoomNotificationRules,
    RoomParticipant, RoomReadState, RoomReadUpdate, RoomSyncBatch, RoomSyncError, RoomSyncFuture,
    RoomTimeline, RoomTimelineUpdate, RoomTypingUpdate, SaveDisplayNameFuture, SaveDraftFuture,
    SaveProfilePictureFuture, SavedAccountsFuture, SendAttachmentError, SendAttachmentFuture,
    SendTextError, SendTextFuture, SessionRestoreError, SessionRestoreFuture, SessionRestorer,
    SessionSignOut, SignInAttempt, SignInCapabilities, SignInProvider, SignOutError, SignOutFuture,
    SignOutOutcome, SsoAuthenticator, SsoSignInError, SsoSignInFuture, SsoSignInOutcome,
    StartDeviceVerificationFuture, TypingNoticeFuture, VerificationEmoji, WorkspaceSnapshot,
};

#[path = "workspace_screen/favorites.rs"]
mod favorites;

#[path = "workspace_screen/shared_items.rs"]
mod shared_items;

#[path = "workspace_screen/message_toolbar.rs"]
mod message_toolbar;

#[path = "workspace_screen/message_links.rs"]
mod message_links;

#[path = "workspace_screen/bookmarks.rs"]
mod bookmarks;

#[path = "workspace_screen/pins.rs"]
mod pins;

#[path = "workspace_screen/threads.rs"]
mod threads;

#[path = "workspace_screen/giphy.rs"]
mod giphy;

#[path = "workspace_screen/preferences.rs"]
mod preferences;

#[path = "workspace_screen/profile_presence.rs"]
mod profile_presence;

#[gpui_kit::test]
fn renders_desktop_and_narrow_workspace_layouts(cx: &mut TestAppContext) {
    for (width, sidebar_count) in [(1180., 1), (760., 1), (620., 0)] {
        cx.update(gpui_kit::init);
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
                cx.new(|cx| {
                    WorkspaceScreen::new(
                        demo_presentation(),
                        fixed_discovery(Ok(discovery_result())),
                        account_session_services(
                            fixed_authenticator(Ok(authenticated_account())),
                            no_session_restorer(),
                            no_session_sign_out(),
                            no_local_matrix_data(),
                        ),
                        Rc::new(TestAppearanceStore::default()),
                        window,
                        cx,
                    )
                })
            })
            .expect("workspace test window should open")
        });
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all("conversation-sidebar").len(), sidebar_count);
            assert_eq!(window.find_all("message-composer").len(), 1);
            assert!(window.try_find("homeserver-connection").is_none());
            open_workspace_sign_in(window, cx);
        })
        .unwrap();
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all("homeserver-connection").len(), 1);
            assert_eq!(
                window.find_all_by_label("Message #general").len(),
                1,
                "the real multiline composer should remain accessible",
            );

            let panel = window.find("homeserver-connection").bounds();
            let controls = window.find("homeserver-controls").bounds();
            assert!(window.try_find("homeserver-status").is_none());
            assert_eq!(
                window.find_by_label("Matrix homeserver").focused(),
                Some(true)
            );
            assert!(
                controls.left() >= panel.left() && controls.right() <= panel.right(),
                "homeserver controls should remain inside the panel at {width}px",
            );
            window.click("cancel-add-account", cx);
            window.render_frame(cx);

            if width == 1180. {
                let input_id = window
                    .within("message-composer")
                    .find_by_label("Message #general")
                    .path()
                    .last()
                    .expect("the composer should have an observed input id")
                    .clone();
                window.within("message-composer").click(input_id, cx);
                window.input("Hello 🌍", cx);
                let composer = window.find_by_label("Message #general");
                assert_eq!(composer.focused(), Some(true));
                assert_eq!(composer.value(), Some("Hello 🌍"));

                window.click(("room", 1usize), cx);
                window.render_frame(cx);
                assert_eq!(window.find_all_by_label("Message #product").len(), 1);
            }
        })
        .expect("workspace frame should render");
    }
}

#[gpui_kit::test]
fn switches_channels_with_tab_enter_and_space(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("keyboard-navigation test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.focused(cx).is_none());

        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("top-bar-conversation-search").focused(),
            Some(true)
        );
        let bar = window.find("workspace-top-bar").bounds();
        let search = window.find("top-bar-conversation-search").bounds();
        assert!(search.top() >= bar.top() && search.bottom() <= bar.bottom());
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("workspace-conversation-finder").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("top-bar-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("rail-home").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("rail-dms").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("rail-activity").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-create-menu").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-preferences").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-new-message").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("workspace-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find(("room", 0usize)).focused(), Some(true));

        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find(("room", 1usize)).focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Message #product").len(), 1);
        assert_eq!(window.find(("room", 1usize)).focused(), Some(true));

        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find(("room", 0usize)).focused(), Some(true));
        window.press("space", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Message #general").len(), 1);
    })
    .expect("channel navigation should remain keyboard accessible");
}

#[gpui_kit::test]
fn preview_shows_synthetic_conversations_without_any_matrix_controls(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::preview(Rc::new(TestAppearanceStore::default()), window, cx)
            })
        })
        .unwrap()
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_all(("status-banner", 0usize)).is_empty());
        assert_eq!(window.find_all("timeline").len(), 1);
        assert!(window.try_find("workspace-appearance").is_none());
        window.find_by_label("Preferences");
        assert!(window.find_all("homeserver-connection").is_empty());
        assert!(window.find_all("account-session").is_empty());
        window.click(("room", 1usize), cx);
        assert_eq!(window.find_all_by_label("Message #product").len(), 1);
        assert!(window.find_all("account-session").is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn connects_and_signs_in_with_no_channels(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for width in [1180., 620.] {
        let presentation = WorkspacePresentation::new(
            WorkspaceSnapshot::new("Empty workspace", vec![], None).unwrap(),
        );
        let window = open_test_workspace(
            cx,
            width,
            presentation,
            Rc::new(TestAppearanceStore::default()),
        );
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find("workspace-signed-out");
            assert!(window.try_find("homeserver-input").is_none());
            assert!(window.try_find("workspace-appearance").is_none());
            assert!(window.find_all(("status-banner", 0usize)).is_empty());
            assert!(window.find_all("message-composer").is_empty());
            assert!(window.find_all("open-channel-navigation").is_empty());
            open_workspace_sign_in(window, cx);
            assert!(window.has_active_dialog(cx));
            assert_eq!(window.find_all("homeserver-input").len(), 1);
            window.click("homeserver-input", cx);
            window.input("discarded.example.org", cx);
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!window.has_active_dialog(cx));
            assert_eq!(window.find("workspace-sign-in").focused(), Some(true));
            assert!(window.try_find("homeserver-input").is_none());
            window.press("enter", cx);
            window.render_frame(cx);
            assert_eq!(window.find("homeserver-input").value(), Some(""));
            window.click("homeserver-input", cx);
            window.input("matrix.example.org", cx);
            window.click("homeserver-check", cx);
        })
        .unwrap();
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("matrix-username", cx);
            window.input("test-user", cx);
            window.click("matrix-password", cx);
            window.input("synthetic-test-password", cx);
            window.click("matrix-password-sign-in", cx);
        })
        .unwrap();
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("account-session-status").is_none());
            assert!(!window.has_active_dialog(cx));
            assert!(window.try_find("workspace-sign-in").is_none());
            assert_eq!(window.find_all_by_label("No channels to show").len(), 1);
            assert!(window.find_all("message-composer").is_empty());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn distinguishes_no_selected_channel_from_an_empty_channel(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for width in [1180., 620.] {
        let presentation = WorkspacePresentation::new(
            WorkspaceSnapshot::new(
                "Example workspace",
                vec![Room::new("empty", "empty", "", 0, vec![])],
                None,
            )
            .unwrap(),
        );
        let window = open_test_workspace(
            cx,
            width,
            presentation,
            Rc::new(TestAppearanceStore::default()),
        );
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all_by_label("Choose a conversation").len(), 1);
            assert!(window.find_all("message-composer").is_empty());
            if width == 620. {
                window.click("open-channel-navigation", cx);
            }
            window.click(("room", 0usize), cx);
            assert_eq!(window.find_all_by_label("No messages yet").len(), 1);
            assert_eq!(window.find_all_by_label("Message #empty").len(), 1);
            assert!(window.find_all("timeline").is_empty());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn narrow_channel_list_returns_focus_and_keeps_each_draft(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        620.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("top-bar-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.press("down", cx);
        window.render_frame(cx);
        window.find("focus-mode-panel");
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(
            window.find_by_label("Browse channels").focused(),
            Some(true)
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("conversation-sidebar").len(), 1);
        assert!(window.find_all("message-composer").is_empty());
        assert_eq!(
            window.find_by_label("Back to conversation").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Browse channels").focused(),
            Some(true)
        );

        let input = window
            .find_by_label("Message #general")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("My general draft", cx);
        window.click("open-channel-navigation", cx);
        window.press("tab", cx);
        assert_eq!(window.find("sidebar-nav-home").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("sidebar-nav-dms").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("sidebar-nav-activity").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(
            window.find("workspace-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(
            window
                .find_by_label("Open #product, 4 unread messages")
                .focused(),
            Some(true)
        );
        window.press("space", cx);
        window.render_frame(cx);
        assert!(window.find_all("conversation-sidebar").is_empty());
        assert_eq!(
            window.find_by_label("Browse channels").focused(),
            Some(true)
        );
        assert_eq!(window.find_by_label("Message #product").value(), Some(""));

        window.press("enter", cx);
        window.render_frame(cx);
        window.click("back-to-conversation", cx);
        assert_eq!(window.find_all_by_label("Message #product").len(), 1);
        window.click("open-channel-navigation", cx);
        window.click(("room", 0usize), cx);
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some("My general draft")
        );
    })
    .expect("operate narrow navigation through the actual workspace");
}

#[gpui_kit::test]
fn selected_dm_is_revealed_in_a_short_sidebar_without_locking_scroll(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let rooms = (0..20)
        .map(|index| {
            Room::new(
                format!("!contact-{index}:example.org"),
                format!("Contact {index:02}"),
                "",
                0,
                Vec::new(),
            )
            .with_kind(matrix_workspace_core::RoomKind::Direct)
        })
        .collect();
    let snapshot = WorkspaceSnapshot::new("Studio", rooms, None).unwrap();
    let window = open_test_workspace(
        cx,
        1080.,
        WorkspacePresentation::new(snapshot),
        Rc::default(),
    );
    cx.simulate_window_resize(window, size(px(1080.), px(360.)));
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_by_label("Search channels, DMs and groups")
                .focused(),
            Some(true)
        );
        window.input("Contact 19", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.press("enter", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Message Contact 19");
        let last = window.find_by_label("Open Contact 19").bounds();
        let viewport = window.find("conversation-sidebar-list").bounds();
        assert!(
            last.top() >= viewport.top() && last.bottom() <= viewport.bottom(),
            "{last:?} is outside {viewport:?}"
        );
        assert!(last.bottom() < window.find("conversation-sidebar").bounds().bottom());

        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(2000.))),
            cx,
        );
        window.render_frame(cx);
        let first = window.find_by_label("Open Contact 00").bounds();
        assert!(first.top() >= viewport.top() && first.bottom() <= viewport.bottom());
        assert!(window.find_by_label("Open Contact 19").bounds().top() >= viewport.bottom());
        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(-2000.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.find_by_label("Open Contact 19").bounds().bottom() <= viewport.bottom());
        window.click("rail-dms", cx);
    })
    .unwrap();
    cx.run_until_parked();

    for _ in 0..40 {
        let reached_last = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let last = window.find_by_label("Open Contact 19");
                if last.focused() == Some(true) {
                    let viewport = window.find("conversation-sidebar-list").bounds();
                    assert!(last.bounds().top() >= viewport.top());
                    assert!(
                        last.bounds().bottom() <= viewport.bottom(),
                        "Focused DM {:?} is outside {viewport:?}",
                        last.bounds()
                    );
                    true
                } else {
                    window.press("tab", cx);
                    false
                }
            })
            .unwrap();
        if reached_last {
            return;
        }
        cx.run_until_parked();
    }
    panic!("Keyboard navigation did not reach the final DM");
}

#[gpui_kit::test]
fn narrow_channel_list_scrolls_below_a_fixed_back_control_and_resets_on_resize(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        620.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.simulate_window_resize(window, size(px(620.), px(270.)));
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        let back = window.find("back-to-conversation").bounds();
        let first = window.find(("room", 0usize)).bounds();
        let list = window.find("conversation-sidebar-list").bounds();
        assert!(back.bottom() < list.top());

        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(-500.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(window.find("back-to-conversation").bounds(), back);
        assert!(window.find(("room", 0usize)).bounds().top() < first.top());

        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(500.))),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();

    let tabs_to_last_room = 9;
    for _ in 0..tabs_to_last_room {
        cx.update_window(window, |_, window, cx| window.press("tab", cx))
            .unwrap();
        cx.run_until_parked();
    }
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let last = window.find(("room", 4usize));
        assert_eq!(last.focused(), Some(true));
        let row_bottom = last.bounds().bottom();
        let viewport_bottom = window.find("conversation-sidebar-list").bounds().bottom();
        assert!(
            row_bottom <= viewport_bottom,
            "{row_bottom:?} > {viewport_bottom:?}"
        );
        for _ in 0..tabs_to_last_room {
            window.press("shift-tab", cx);
        }
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("conversation-sidebar").len(), 1);
        assert_eq!(window.find_all("message-composer").len(), 1);
        assert!(window.find_all("back-to-conversation").is_empty());
        window.press("tab", cx);
        assert_eq!(
            window.find("top-bar-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        assert_eq!(window.find("rail-home").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("rail-dms").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("rail-activity").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("workspace-create-menu").focused(), Some(true));
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("workspace-preferences").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("workspace-new-message").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(
            window.find("workspace-conversation-search").focused(),
            Some(true)
        );
        window.press("tab", cx);
        assert_eq!(window.find(("room", 0usize)).focused(), Some(true));
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_all("conversation-sidebar").is_empty());
        assert_eq!(window.find_all("open-channel-navigation").len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn keeps_composer_state_when_the_shared_theme_changes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| Theme::change(ThemeMode::Light, None, cx));
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("theme test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window.find_by_label("Message #general");
        let composer_id = composer
            .path()
            .last()
            .expect("the composer should expose its input id")
            .clone();
        window.within("message-composer").click(composer_id, cx);
        window.input("Unsent draft", cx);
    })
    .expect("the light workspace should remain interactive");

    cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        let composer = window.find_by_label("Message #general");
        assert_eq!(composer.focused(), Some(true));
        assert_eq!(composer.value(), Some("Unsent draft"));
        assert_eq!(window.find_all("conversation-sidebar").len(), 1);
        assert_eq!(window.find_all("message-composer").len(), 1);
    })
    .expect("the dark workspace should preserve focus and draft state");
}

#[gpui_kit::test]
fn searches_messages_in_only_the_selected_conversation(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #general")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Keep this draft", cx);
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Search messages").focused(),
            Some(true)
        );
        window.input("research notes", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_some());
        assert!(window.try_find(("message-search-result", 1usize)).is_none());
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_none());
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some("Keep this draft")
        );
        window.click(("room", 1usize), cx);
        window.render_frame(cx);
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("research notes", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_none());
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_none());
        assert_eq!(window.find("workspace-heading").label(), Some("#product"));
        assert_eq!(window.find("room-message-search").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn conversation_search_loads_earlier_matches_and_retries_the_failed_page(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let room = "!studio:example.org";
    let waiting = Rc::new(Cell::new(None));
    let released = Rc::new(Cell::new(false));
    let waiter = waiting.clone();
    let ready = released.clone();
    let pages: [(&str, RoomHistoryFuture); 4] = [
        (
            room,
            Box::pin(async { Ok(history_fixture_page(20..30, Some("before-20"))) }),
        ),
        (
            room,
            Box::pin(async { Err(RoomHistoryError::RequestFailed) }),
        ),
        (
            room,
            Box::pin(async { Ok(history_fixture_page(10..20, Some("before-10"))) }),
        ),
        (
            room,
            Box::pin(poll_fn(move |cx| {
                if ready.get() {
                    Poll::Ready(Ok(history_fixture_page(0..10, None)))
                } else {
                    waiter.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })),
        ),
    ];
    adapter.history.borrow_mut().extend(pages);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.input("History entry 4", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(adapter.requested_history.borrow().len(), 2);
    cx.update_window(window, |_, window, cx| {
        window.resize(size(px(430.), px(610.)));
        window.render_frame(cx);
        let mut search = window.within("room-message-search-dialog");
        search.click("retry-earlier-history", cx);
        window.render_frame(cx);
        let search = window.within("room-message-search-dialog");
        assert!(search.try_find("earlier-history-loading").is_some());
        assert_eq!(
            window.find_by_label("Search messages").focused(),
            Some(true)
        );
        window.press("cmd-a", cx);
        window.input("History entry 5", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        &*adapter.requested_history.borrow(),
        &[
            (room.into(), RoomHistoryRequest::Recent),
            (room.into(), RoomHistoryRequest::Before("before-20".into())),
            (room.into(), RoomHistoryRequest::Before("before-20".into())),
            (room.into(), RoomHistoryRequest::Before("before-10".into())),
        ]
    );

    released.set(true);
    waiting.take().expect("earlier page is pending").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_some());
        assert_eq!(
            window.find_by_label("Search messages").value(),
            Some("History entry 5")
        );
        let search = window.within("room-message-search-dialog");
        assert!(search.try_find("earlier-history-end").is_some());
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_none());
        assert!(window.try_find(("message-content", 5usize)).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn conversation_search_limits_each_browse_and_stops_paging_after_close(cx: &mut TestAppContext) {
    let room = "!studio:example.org";
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    for first in (2..=6).rev() {
        adapter.history.borrow_mut().push_back((
            room,
            Box::pin(async move {
                let cursor = format!("before-{first}");
                Ok(history_fixture_page(first..first + 1, Some(&cursor)))
            }),
        ));
    }
    let released = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    let ready = released.clone();
    let waiter = waiting.clone();
    adapter.history.borrow_mut().push_back((
        room,
        Box::pin(poll_fn(move |cx| {
            if ready.get() {
                Poll::Ready(Ok(history_fixture_page(1..2, Some("before-1"))))
            } else {
                waiter.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        })),
    ));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.click("room-message-search", cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.input("History entry 1", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(adapter.requested_history.borrow().len(), 5);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_none());
        let mut search = window.within("room-message-search-dialog");
        assert_eq!(
            search.find("load-earlier-history").label(),
            Some("Search further back")
        );
        search.click("load-earlier-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within("room-message-search-dialog")
            .find("earlier-history-loading");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    released.set(true);
    waiting.take().expect("earlier page is pending").wake();
    cx.run_until_parked();
    assert_eq!(adapter.requested_history.borrow().len(), 6);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_none());
        window.find("load-earlier-history");
    })
    .unwrap();
}

#[gpui_kit::test]
fn conversation_search_reveals_offscreen_messages_and_removes_live_redactions(
    cx: &mut TestAppContext,
) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(history_fixture_page(45..90, Some("before-45"))) }),
    ));
    let earlier_ready = Rc::new(Cell::new(false));
    let earlier_waiting = Rc::new(Cell::new(None));
    let ready = earlier_ready.clone();
    let waiter = earlier_waiting.clone();
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(poll_fn(move |cx| {
            if ready.get() {
                Poll::Ready(Ok(history_fixture_page(0..45, None)))
            } else {
                waiter.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        })),
    ));
    let released = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None));
    let ready = released.clone();
    let waiter = waiting.clone();
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn(move |cx| {
            if !ready.get() {
                waiter.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                timelines: vec![RoomTimelineUpdate {
                    room_id: "!studio:example.org".into(),
                    timeline: RoomTimeline {
                        redactions: vec!["$history-entry-45".into()],
                        ..RoomTimeline::default()
                    },
                }],
                ..RoomSyncBatch::default()
            }))
        })));
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 44usize)).is_some());
        window.scroll(
            "timeline",
            ScrollDelta::Pixels(point(px(0.), px(25_000.))),
            cx,
        );
        assert!(window.try_find("earlier-history-loading").is_some());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.scroll(
            "timeline",
            ScrollDelta::Pixels(point(px(0.), px(-25_000.))),
            cx,
        );
        assert!(window.try_find(("message-content", 0usize)).is_none());
        open_conversation_details(window, cx);
        window.render_frame(cx);
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.input("History entry 45", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_some());
        // Leave rendering to the event loop so paging can complete while
        // the search reveal is queued.
        window.dispatch_event(
            gpui_kit::KeyDownEvent {
                keystroke: gpui_kit::Keystroke::parse("enter").unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        earlier_ready.set(true);
        earlier_waiting
            .take()
            .expect("earlier history is pending")
            .wake();
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_none());
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert_eq!(window.find("timeline").focused(), Some(true));
        let target = window.find(("message-content", 45usize)).bounds();
        let timeline = window.find("timeline").bounds();
        assert!(target.top() >= timeline.top() && target.bottom() <= timeline.bottom());
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.input("History entry 45", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-search-result", 0usize)).is_some());
    })
    .unwrap();
    released.set(true);
    waiting
        .take()
        .expect("sync is waiting for the update")
        .wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("message-search-empty").is_some());
        assert!(window.try_find(("message-search-result", 0usize)).is_none());
        assert_eq!(
            window.find_by_label("Search messages").value(),
            Some("History entry 45")
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("room-message-search-dialog").is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn revealing_an_older_search_result_keeps_new_messages_unread(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        let mut room = joined_channel();
        room.read_state.unread_count = 1;
        Ok(vec![room])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(history_fixture_page(0..45, None)) }),
    ));
    adapter
        .read_receipts
        .borrow_mut()
        .push_back(Box::pin(async { Ok(()) }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.activate_window();
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.is_window_active());
        assert!(window.try_find(("message-content", 44usize)).is_some());
        assert!(adapter.marked_read.borrow().is_empty());
        open_conversation_details(window, cx);
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.input("History entry 0", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 0usize)).is_some());
    })
    .unwrap();
    cx.run_until_parked();
    assert!(adapter.marked_read.borrow().is_empty());
    cx.update_window(window, |_, window, cx| {
        window.press("end", cx);
        window.simulate_next_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        adapter.marked_read.borrow().as_slice(),
        [("!studio:example.org".into(), "$history-entry-44".into())],
    );
}

#[gpui_kit::test]
fn the_pencil_and_create_menu_share_the_new_message_chooser(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #general")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Leave this draft here", cx);
        window.click("workspace-new-message", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("new-message-heading").label(),
            Some("New message")
        );
        assert_eq!(
            window.find_by_label("Search channels or people").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("new-message-heading").is_none());
        assert_eq!(window.find("workspace-new-message").focused(), Some(true));
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some("Leave this draft here")
        );
        window.click("workspace-create-menu", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("new-message-heading").is_some());
        window.input("jordan", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open Jordan Lee, DM");
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("new-message-heading").is_none());
        assert_eq!(
            window.find_by_label("Message Jordan Lee").focused(),
            Some(true)
        );
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("workspace-new-message", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("conversation-sidebar").is_none());
        window.find("new-message-heading");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("conversation-sidebar").is_some());
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some("Leave this draft here")
        );
    })
    .unwrap();
}

fn open_conversation_details(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.click("room-overflow", cx);
    window.render_frame(cx);
    let item = window
        .within("popup-menu")
        .find_by_label("Conversation details")
        .path()
        .last()
        .unwrap()
        .clone();
    window.click(item, cx);
}

#[gpui_kit::test]
fn conversation_tabs_keep_the_draft_and_fit_narrow_windows(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    let draft = "Keep this draft when viewing details";

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("workspace-heading").label(), Some("#general"));
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        let input = window
            .find_by_label("Message #general")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input(draft, cx);
        window.click("conversation-messages-tab", cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(window.find("conversation-files-tab").focused(), Some(true));
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(window.find("conversation-pins-tab").focused(), Some(true));
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-messages-tab").focused(),
            Some(true)
        );
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert!(window.try_find("conversation-details-tab").is_none());
        open_conversation_details(window, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-view-panel").label(),
            Some("Details")
        );
        assert!(window.try_find("message-composer").is_none());
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(360.), px(620.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let header = window.find("workspace-header").bounds();
        let navigation = window.find("open-channel-navigation").bounds();
        assert!(navigation.left() >= header.left() && navigation.right() <= header.right());
        let search = window.find("top-bar-conversation-search").bounds();
        let top_bar = window.find("workspace-top-bar").bounds();
        assert!(search.left() >= top_bar.left() && search.right() <= top_bar.right());
        assert!(search.bottom() <= header.top());
        assert!(window.try_find("conversation-details-tab").is_none());
        window.find("conversation-details");
        for id in [
            "conversation-messages-tab",
            "conversation-files-tab",
            "conversation-bookmarks-tab",
            "conversation-pins-tab",
            "room-message-search",
            "room-overflow",
        ] {
            let bounds = window.find(id).bounds();
            assert!(
                bounds.left() >= header.left() && bounds.right() <= header.right(),
                "{id}: {bounds:?}"
            );
        }
        window.click("conversation-pins-tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("conversation-pins-tab").selected(), Some(true));
        window.find("pins-empty");
        window.click("conversation-messages-tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some(draft)
        );

        window.click("room-overflow", cx);
        window.render_frame(cx);
        window
            .within("popup-menu")
            .find_by_label("Copy Matrix room ID");
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("conversation-details");
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-heading").label(), Some("#product"));
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert_eq!(window.find_by_label("Message #product").value(), Some(""));
    })
    .unwrap();
}

#[gpui_kit::test]
fn isolates_multiline_drafts_and_undo_across_channels(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    let general_draft = " café 📝\n第二行 ";
    let product_draft = "Product draft\nnext line";

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let focus_composer =
            |label: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                let id = window.find_by_label(label).path().last().unwrap().clone();
                window.within("message-composer").click(id, cx);
                assert_eq!(window.find_by_label(label).focused(), Some(true));
            };
        focus_composer("Message #general", window, cx);
        window.input(general_draft, cx);

        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some(general_draft)
        );

        window.click(("room", 1usize), cx);
        window.render_frame(cx);
        focus_composer("Message #product", window, cx);
        assert_eq!(window.find_by_label("Message #product").value(), Some(""));
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
        assert_eq!(window.find_by_label("Message #product").value(), Some(""));
        window.input(product_draft, cx);

        for (index, label, expected) in [
            (0usize, "Message #general", general_draft),
            (1usize, "Message #product", product_draft),
        ] {
            window.click(("room", index), cx);
            window.render_frame(cx);
            assert_eq!(window.find_by_label(label).value(), Some(expected));
        }
    })
    .expect("each channel should retain only its own draft");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
#[should_panic(expected = "not implemented")]
fn dragging_the_title_bar_with_preferences_open_reaches_the_window_move(cx: &mut TestAppContext) {
    // GPUI's headless platform panics on a window move. This checks the
    // real event route up to the platform call, without moving a native window.
    cx.update(gpui_kit::init);
    let handle = open_test_workspace(cx, 1180., demo_presentation(), Rc::default());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.find("preferences-content");
        let bar = window.find("workspace-top-bar").bounds();
        let start = point(bar.right() - px(24.), bar.top() + px(18.));
        window.drag(start, start + point(px(40.), px(20.)), cx);
    })
    .unwrap();
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn dragging_inside_preferences_does_not_move_the_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let handle = open_test_workspace(cx, 620., demo_presentation(), Rc::default());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        let start = window.find("preferences-content").bounds().center();
        window.drag(start, start + point(px(20.), px(40.)), cx);
        window.render_frame(cx);
        window.find("preferences-content");
        window.click("close", cx);
        window.render_frame(cx);
        assert!(window.try_find("preferences-content").is_none());
    })
    .unwrap();
}

fn open_test_workspace(
    cx: &mut TestAppContext,
    width: f32,
    presentation: WorkspacePresentation,
    store: Rc<TestAppearanceStore>,
) -> AnyWindowHandle {
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    presentation,
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    store,
                    window,
                    cx,
                )
            })
        })
        .expect("test workspace window should open")
    });
    cx.run_until_parked();
    window
}

#[derive(Default)]
struct TestAppearanceStore {
    preference: Cell<AppearancePreference>,
    fail_next_save: Cell<bool>,
    fail_load: bool,
}

impl AppearancePreferenceStore for TestAppearanceStore {
    fn load(&self) -> AppearanceStorageFuture<AppearancePreference> {
        let result = if self.fail_load {
            Err(AppearanceStorageUnavailable)
        } else {
            Ok(self.preference.get())
        };
        Box::pin(std::future::ready(result))
    }

    fn save(&self, preference: AppearancePreference) -> AppearanceStorageFuture<()> {
        let result = if self.fail_next_save.replace(false) {
            Err(AppearanceStorageUnavailable)
        } else {
            self.preference.set(preference);
            Ok(())
        };
        Box::pin(std::future::ready(result))
    }
}

#[gpui_kit::test]
fn selects_message_text_and_composes_multiline_unicode(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    let selected = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let content = window.find(("message-content", 0usize)).bounds();
            let selection_y = content.top() + px(36.);
            window.drag(
                point(content.left() + px(4.), selection_y),
                point(
                    (content.left() + px(240.)).min(content.right() - px(4.)),
                    selection_y,
                ),
                cx,
            );
            let selected = TextSelection::selected_text(window, cx).trim().to_owned();
            assert!(
                !selected.is_empty(),
                "dragging a message should select text"
            );
            assert!(
                "Good morning! The research notes from yesterday are in the project folder."
                    .contains(&selected),
                "selection should contain only rendered message content",
            );

            cx.write_to_clipboard(ClipboardItem::new_string("stale clipboard".into()));
            window.dispatch_action(Box::new(Copy), cx);
            selected
        })
        .expect("message selection should remain interactive");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text())),
        Some(selected),
    );

    cx.update_window(window, |_, window, cx| {
        TextSelection::clear(window, cx);
        let composer = window.find_by_label("Message #general");
        let composer_id = composer
            .path()
            .last()
            .expect("composer should expose its input id")
            .clone();
        window
            .within("message-composer")
            .click(composer_id.clone(), cx);
        window.input("Hello 🌍", cx);
        window.press("shift-enter", cx);
        window.input("こんにちは", cx);
        assert_eq!(
            window
                .within("message-composer")
                .find(composer_id.clone())
                .value(),
            Some("Hello 🌍\nこんにちは"),
        );

        let textarea = window
            .focused_input(cx)
            .and_then(|input| input.as_textarea().cloned())
            .expect("the composer should own the focused Textarea state");
        let bounds = window
            .within("message-composer")
            .find(composer_id.clone())
            .bounds();
        let mut input = TestInput::new(ElementInputHandler::new(bounds, textarea), window);
        input.compose_text(None, "に", None, cx);
        assert!(input.marked_text_range(cx).is_some());
        // A toolbar interaction must not replace in-progress IME text.
        drop(input);
        window.click("composer-bold", cx);
        let textarea = window
            .focused_input(cx)
            .unwrap()
            .as_textarea()
            .unwrap()
            .clone();
        let mut input = TestInput::new(ElementInputHandler::new(bounds, textarea), window);
        assert!(input.marked_text_range(cx).is_some());
        input.commit_text("日本語", cx);
        drop(input);
        window.render_frame(cx);
        assert_eq!(
            window.within("message-composer").find(composer_id).value(),
            Some("Hello 🌍\nこんにちは日本語"),
        );
    })
    .expect("composer input should remain interactive");
}

#[gpui_kit::test]
fn formats_composer_text_with_pointer_keyboard_and_undo(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for width in [1180., 280.] {
        let window = open_test_workspace(
            cx,
            width,
            demo_presentation(),
            Rc::new(TestAppearanceStore::default()),
        );
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let input = window
                .find_by_label("Message #general")
                .path()
                .last()
                .unwrap()
                .clone();
            let toolbar = window.find("composer-formatting").bounds();
            let code = window.find("composer-code-block").bounds();
            assert!(code.right() <= toolbar.right() && code.bottom() <= toolbar.bottom());

            window.within("message-composer").click(input, cx);
            cx.write_to_clipboard(ClipboardItem::new_string("Café 🌍\n日本語".into()));
            let modifier = if cfg!(target_os = "macos") {
                "cmd"
            } else {
                "ctrl"
            };
            window.press(&format!("{modifier}-v"), cx);
            assert_eq!(
                window.find_by_label("Message #general").value(),
                Some("Café 🌍\n日本語")
            );
            window.press(&format!("{modifier}-a"), cx);
            window.click("composer-numbered", cx);
            assert_eq!(
                window.find_by_label("Message #general").value(),
                Some("1. Café 🌍\n2. 日本語")
            );
            assert_eq!(
                window.find_by_label("Message #general").focused(),
                Some(true)
            );
            window.press(&format!("{modifier}-z"), cx);
            assert_eq!(
                window.find_by_label("Message #general").value(),
                Some("Café 🌍\n日本語")
            );

            window.press(&format!("{modifier}-a"), cx);
            window.press(&format!("{modifier}-b"), cx);
            assert_eq!(
                window.find_by_label("Message #general").value(),
                Some("**Café 🌍**\n**日本語**")
            );
            window.press(&format!("{modifier}-z"), cx);
            window.press(&format!("{modifier}-a"), cx);
            window.press(&format!("{modifier}-shift-k"), cx);
            window.input("https://example.test", cx);
            assert_eq!(
                window.find_by_label("Message #general").value(),
                Some("[Café 🌍 日本語](https://example.test)")
            );
            window.press("shift-tab", cx);
            assert_eq!(window.find("composer-code-block").focused(), Some(true));
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn keeps_short_histories_near_the_composer_at_both_widths(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let short = history_fixture_page(2..4, Some("before-2"));
    let earlier = history_fixture_page(0..2, None);
    adapter.history.borrow_mut().extend([
        (
            "!studio:example.org",
            Box::pin(async move { Ok(short) }) as RoomHistoryFuture,
        ),
        (
            "!studio:example.org",
            Box::pin(async move { Ok(earlier) }) as RoomHistoryFuture,
        ),
    ]);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();

    for (width, latest) in [(1180., 1usize), (620., 3)] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let timeline = window.find("timeline").bounds();
            let first = window.find(("message-content", 0usize)).bounds();
            let last = window.find(("message-content", latest)).bounds();
            assert!(first.top() < last.top(), "messages must stay chronological");
            assert!(
                first.top() > timeline.top(),
                "space belongs above the first message"
            );
            assert!(
                last.bottom() >= timeline.bottom() - px(24.),
                "the latest message belongs near the composer at {width}px"
            );
            if latest == 1 {
                window.click("load-earlier-history", cx);
            } else {
                assert!(window.try_find("earlier-history-end").is_some());
            }
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(adapter.requested_history.borrow().len(), 2);
}

#[gpui_kit::test]
fn keeps_large_variable_height_timelines_bounded_while_scrolling(cx: &mut TestAppContext) {
    const MESSAGE_COUNT: usize = 1_000;

    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    large_timeline_presentation(MESSAGE_COUNT),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("large-timeline test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let initially_mounted = mounted_message_indices(window, MESSAGE_COUNT);
        assert!(initially_mounted.contains(&0));
        assert!(
            initially_mounted.len() < 20,
            "the initial frame should mount a bounded visible range, got {} rows",
            initially_mounted.len(),
        );
        assert!(window.try_find(("message-content", 500usize)).is_none());

        window.scroll(
            "timeline",
            ScrollDelta::Pixels(point(px(0.), px(-25_000.))),
            cx,
        );
        window.render_frame(cx);

        let deeply_mounted = mounted_message_indices(window, MESSAGE_COUNT);
        assert!(
            deeply_mounted.len() < 20,
            "a deep frame should keep a bounded visible range, got {} rows",
            deeply_mounted.len(),
        );
        assert!(
            deeply_mounted.iter().any(|index| *index > 100),
            "a deep scroll should render messages well beyond the initial range",
        );
        assert!(window.try_find(("message-content", 0usize)).is_none());

        window.render_frame(cx);
        assert_eq!(
            mounted_message_indices(window, MESSAGE_COUNT),
            deeply_mounted,
            "an ordinary rerender should preserve the visible timeline range",
        );
    })
    .expect("large timeline should remain scrollable");
}

#[gpui_kit::test]
fn restores_a_saved_account_before_showing_sign_in(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        fixed_session_restorer(Ok(Some(authenticated_account()))),
                        fixed_session_sign_out(Ok(SignOutOutcome::new(
                            RemoteSignOutStatus::Confirmed,
                        ))),
                        available_local_matrix_data(Ok(())),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("homeserver-connection").len(), 0);
        assert!(window.try_find("workspace-sign-in").is_none());
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Restoring your signed-in Matrix session…")
        );
    })
    .expect("restoring state should render");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("homeserver-connection").len(), 0);
        assert!(window.try_find("account-session").is_none());
        for _ in 0..24 {
            if window.find("workspace-account-menu").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        let account = authenticated_account();
        assert_eq!(
            window
                .find_all_by_label(&format!("{} · {}", account.user_id(), account.homeserver()))
                .len(),
            1
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .expect("restored account should render");

    cx.update_window(window, |_, window, cx| {
        choose_account_action("Sign out", window, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Signing out while keeping local encrypted data…")
        );
    })
    .expect("sign-out progress should render");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("homeserver-connection").len(), 0);
        window.find("workspace-sign-in");
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Signed out. Local encrypted Matrix data was kept on this device")
        );
    })
    .expect("signed-out state should render");
}

#[gpui_kit::test]
fn shows_sign_out_failure_and_retry_after_leaving_narrow_navigation(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let adapter = room_requests([
        Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture,
    ]);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(360., 760.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    AccountSessionServices::new(
                        fixed_authenticator(Ok(authenticated_account())),
                        fixed_session_restorer(Ok(Some(authenticated_account()))),
                        fixed_session_sign_out(Err(SignOutError::LocalCredentialRemovalFailed)),
                        no_local_matrix_data(),
                        Some(adapter),
                        None,
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("account-session").is_none());
        choose_account_action("Sign out", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("homeserver-input").is_none());
        assert!(window.try_find("conversation-sidebar").is_none());
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Local session credentials could not be removed. Try signing out again")
        );
        assert_eq!(window.find("matrix-sign-out").label(), Some("Sign out"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn confirms_only_the_selected_accounts_local_data(cx: &mut TestAppContext) {
    let accounts = retained_fixture_accounts();
    let (service, removals) = recording_local_matrix_data(accounts.clone(), Ok(()));
    let window = open_retained_data_workspace(cx, service);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("remove-retained-account", 0usize), cx);
        window.render_frame(cx);
        assert!(window.try_find("matrix-local-data-confirmation").is_some());
        assert_eq!(
            window.find("matrix-cancel-local-data-removal").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("matrix-local-data-confirmation").is_none());
        assert!(removals.borrow().is_empty());
        window.click(("remove-retained-account", 1usize), cx);
        window.render_frame(cx);
        window.click("matrix-confirm-local-data-removal", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("retained-account-status").label(),
            Some("Removing local Matrix data…")
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(&*removals.borrow(), &accounts[1..]);
        assert!(window.try_find(("retained-account", 0usize)).is_some());
        assert!(window.try_find(("retained-account", 1usize)).is_none());
        assert!(window.try_find("account-session").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn failed_local_data_removal_can_retry_the_same_confirmed_account(cx: &mut TestAppContext) {
    let accounts = retained_fixture_accounts();
    let (service, removals) = recording_local_matrix_data(
        accounts.clone(),
        Err(LocalMatrixDataError::StorageUnavailable),
    );
    let window = open_retained_data_workspace(cx, service);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("remove-retained-account", 0usize), cx);
        window.render_frame(cx);
        window.click("matrix-confirm-local-data-removal", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("retained-account-status").label(),
            Some("Couldn’t remove the local data. Try again.")
        );
        assert!(window.try_find("matrix-local-data-confirmation").is_some());
        assert_eq!(&*removals.borrow(), &accounts[..1]);
        window.click("matrix-confirm-local-data-removal", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        &*removals.borrow(),
        &[accounts[0].clone(), accounts[0].clone()]
    );
}

#[gpui_kit::test]
fn clears_cached_messages_only_for_the_active_account(cx: &mut TestAppContext) {
    let cleared = Rc::new(RefCell::new(Vec::new()));
    let removals = Rc::new(RefCell::new(Vec::new()));
    let service = Rc::new(FixedLocalMatrixData {
        accounts: retained_fixture_accounts(),
        result: Ok(()),
        removals: removals.clone(),
        cleared: cleared.clone(),
    });
    let window = open_retained_data_workspace(cx, service);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("clear-matrix-message-cache", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("matrix-cancel-local-data-removal").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("clear-matrix-message-cache").focused(),
            Some(true)
        );
        assert!(cleared.borrow().is_empty());
        window.click("clear-matrix-message-cache", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("matrix-confirm-local-data-removal").label(),
            Some("Clear messages")
        );
        window.click("matrix-confirm-local-data-removal", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(&*cleared.borrow(), &[authenticated_account()]);
        assert!(removals.borrow().is_empty());
        assert!(window.try_find(("retained-account", 0usize)).is_some());
        assert_eq!(
            window.find("retained-account-status").label(),
            Some("Cached messages cleared.")
        );
    })
    .unwrap();
}

fn open_retained_data_workspace(
    cx: &mut TestAppContext,
    service: Rc<dyn LocalMatrixData>,
) -> AnyWindowHandle {
    cx.update(gpui_kit::init);
    let account = authenticated_account();
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(360., 760.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(account.clone())),
                        fixed_session_restorer(Ok(Some(account))),
                        no_session_sign_out(),
                        service,
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Local Matrix data…", window, cx);
    })
    .unwrap();
    window
}

#[gpui_kit::test]
fn preserves_the_sign_in_path_after_a_restore_failure(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(620., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        fixed_session_restorer(Err(SessionRestoreError::CorruptSession)),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("homeserver-connection").len(), 0);
        window.find("workspace-sign-in");
        assert_eq!(window.find_all("matrix-password").len(), 0);
        assert_eq!(
            window.find("account-session-status").label(),
            Some(
                "The saved session is unreadable. Sign in again; local encrypted data was preserved"
            )
        );
    })
    .expect("safe restore failure should render");
}

#[gpui_kit::test]
fn checks_a_homeserver_without_blocking_the_workspace(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(760., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-input", cx);
        window.input("matrix.example.org", cx);
        assert_eq!(window.find("homeserver-input").focused(), Some(true));
        assert_eq!(
            window.find("homeserver-input").value(),
            Some("matrix.example.org")
        );

        window.click("homeserver-check", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("homeserver-status").label(),
            Some("Discovering and checking the server…")
        );
        assert!(
            window.find("homeserver-status").bounds().top()
                >= window.find("homeserver-controls").bounds().bottom()
        );
        assert_eq!(window.find_all("message-composer").len(), 1);
        assert_eq!(window.find_all("account-session").len(), 0);
    })
    .expect("workspace frame should render");

    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("homeserver-status").label(),
            Some("Server available at https://matrix.example.org/")
        );
        assert_eq!(window.find_all("account-session").len(), 1);
    })
    .expect("workspace success state should render");
}

#[gpui_kit::test]
fn signs_in_with_a_masked_password_on_desktop_and_narrow_layouts(cx: &mut TestAppContext) {
    for width in [1180., 620.] {
        cx.update(gpui_kit::init);
        let (authenticator, calls) = recording_authenticator(Ok(authenticated_account()));
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
                cx.new(|cx| {
                    WorkspaceScreen::new(
                        demo_presentation(),
                        fixed_discovery(Ok(discovery_result())),
                        AccountSessionServices::new(
                            authenticator,
                            no_session_restorer(),
                            no_session_sign_out(),
                            no_local_matrix_data(),
                            Some(room_requests([
                                Box::pin(async { Ok(vec![joined_channel()]) })
                                    as FixtureRoomListFuture,
                            ])),
                            None,
                        ),
                        Rc::new(TestAppearanceStore::default()),
                        window,
                        cx,
                    )
                })
            })
            .expect("workspace test window should open")
        });
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            open_workspace_sign_in(window, cx);
            window.click("homeserver-check", cx);
        })
        .expect("discovery should start");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all("account-session").len(), 1);
            window.click("matrix-username", cx);
            window.input("@alice:example.org", cx);
            assert_eq!(window.find("matrix-username").focused(), Some(true));
            window.click("matrix-password", cx);
            window.input("synthetic-password", cx);
            assert_eq!(window.find("matrix-password").focused(), Some(true));
            assert_eq!(
                window.find("matrix-password").value(),
                None,
                "the password must stay out of accessibility and test output",
            );
            window.click("matrix-password-sign-in", cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("account-session-status").label(),
                Some("Signing in securely…")
            );
        })
        .expect("password sign-in should start");

        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(calls.get(), 1);
            assert!(window.try_find("account-session").is_none());
            assert_eq!(window.find_all("matrix-password").len(), 0);
            assert!(window.find_all("workspace-without-selection").len() == 1);
            if width == 620. {
                window.click("open-channel-navigation", cx);
                window.render_frame(cx);
                assert_eq!(window.find_all("conversation-pane").len(), 0);
            }
            assert_eq!(window.find_all(("room", 1usize)).len(), 0);
            window.click(("room", 0usize), cx);
            window.render_frame(cx);
            assert_eq!(window.find_all("channel-history-loading").len(), 1);
            assert_eq!(window.find_all("channel-without-messages").len(), 0);
            assert_eq!(window.find_all("message-composer").len(), 1);
        })
        .expect("authenticated channels should render");
    }
}

#[gpui_kit::test]
fn advertises_and_cancels_sso_then_allows_a_fresh_attempt(cx: &mut TestAppContext) {
    for (width, restored, from_switcher) in [
        (1180., true, true),
        (1180., false, true),
        (620., false, true),
        (620., false, false),
    ] {
        cx.update(gpui_kit::init);
        let narrow = width == 620.;
        let open_sign_in = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            if from_switcher {
                choose_add_workspace(window, cx);
            } else {
                open_workspace_sign_in(window, cx);
            }
        };
        let cancelled = Rc::new(Cell::new(false));
        let signal = DropSignal(cancelled.clone());
        let new_account =
            AuthenticatedAccount::new("@bob:second.test".into(), "https://second.test/".into());
        let signed_in = new_account.clone();
        let save_finished = Rc::new(Cell::new(false));
        let waiting_for_save = Rc::new(Cell::new(None::<Waker>));
        let finish_sign_in = poll_fn({
            let save_finished = save_finished.clone();
            let waiting_for_save = waiting_for_save.clone();
            move |cx| {
                if save_finished.get() {
                    Poll::Ready(Ok(SsoSignInOutcome::Authenticated(signed_in.clone())))
                } else {
                    waiting_for_save.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            }
        });
        let attempts: [SsoSignInFuture; 2] = [
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
            Box::pin(finish_sign_in),
        ];
        let adapter = Rc::new(SsoFixture {
            attempts: RefCell::new(attempts.into_iter().collect()),
            requests: RefCell::default(),
            attempt: RefCell::default(),
        });
        let providers = from_switcher
            .then(|| SignInProvider::new("oidc-gitlab".into(), "GitLab".into()))
            .into_iter()
            .collect();
        let discovery = HomeserverDiscoveryResult::new(
            "https://matrix.example.org/".into(),
            vec!["v1.11".into()],
        )
        .with_sign_in_capabilities(SignInCapabilities::new(
            from_switcher,
            true,
            providers,
            false,
        ));
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
                cx.new(|cx| {
                    let mut services = AccountSessionServices::new(
                        fixed_authenticator(Ok(authenticated_account())),
                        fixed_session_restorer(Ok(restored.then(authenticated_account))),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                        None,
                        Some(adapter.clone()),
                    );
                    if from_switcher {
                        services =
                            services.with_account_directory(Rc::new(FixtureAccountDirectory {
                                accounts: restored
                                    .then(authenticated_account)
                                    .into_iter()
                                    .collect(),
                                fail_next: Cell::new(false),
                            }));
                    }
                    WorkspaceScreen::new(
                        demo_presentation(),
                        fixed_discovery(Ok(discovery)),
                        services,
                        Rc::new(TestAppearanceStore::default()),
                        window,
                        cx,
                    )
                })
            })
            .expect("workspace test window")
        });
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("homeserver-check").is_none());
            open_sign_in(window, cx);
        })
        .expect("open the shared sign-in dialog");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.has_active_dialog(cx));
            assert_eq!(window.find_all("homeserver-input").len(), 1);
            assert_eq!(
                window.find_by_label("Matrix homeserver").focused(),
                Some(true)
            );
            window.input("matrix.example.org", cx);
            window.click("homeserver-check", cx);
        })
        .expect("discover SSO methods");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let label = if from_switcher {
                "Continue with GitLab"
            } else {
                "Continue in browser"
            };
            assert_eq!(window.find_all_by_label(label).len(), 1);
            assert_eq!(window.find_all("matrix-password").len(), 0);
            assert_eq!(
                window.find_all("matrix-choose-password").len(),
                usize::from(from_switcher)
            );
            window.click(("matrix-sso-sign-in", 0usize), cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("account-session-status").label(),
                Some("Complete sign-in in your browser…")
            );
        })
        .expect("start advertised SSO");
        cx.run_until_parked();
        assert!(!cancelled.get());
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.press("escape", cx);
            window.render_frame(cx);
            assert_eq!(window.find_all("matrix-cancel-sso").len(), 0);
        })
        .expect("cancel the pending attempt");
        cx.run_until_parked();
        assert!(cancelled.get());
        assert!(!adapter.attempt.borrow().as_ref().unwrap().try_commit());
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(!window.has_active_dialog(cx));
            let trigger = match (from_switcher, narrow) {
                (true, true) => "open-channel-navigation",
                (true, false) => "workspace-switcher",
                (false, _) => "workspace-sign-in",
            };
            assert_eq!(window.find(trigger).focused(), Some(true));
            assert!(window.try_find("homeserver-input").is_none());
            open_sign_in(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_by_label("Matrix homeserver").value(), Some(""));
            window.click("homeserver-check", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(("matrix-sso-sign-in", 0usize), cx);
        })
        .expect("retry SSO");
        cx.run_until_parked();
        assert!(adapter.attempt.borrow().as_ref().unwrap().try_commit());
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.press("escape", cx);
            for id in [
                "close",
                "cancel-add-account",
                "matrix-cancel-sso",
                "homeserver-check",
            ] {
                window.render_frame(cx);
                assert!(window.has_active_dialog(cx));
                window.click(id, cx);
            }
            window.render_frame(cx);
            assert!(window.has_active_dialog(cx));
            window.find_by_label("Complete sign-in in your browser…");
        })
        .expect("the in-progress save must finish before the dialog can close");
        save_finished.set(true);
        waiting_for_save.take().expect("sign-in is saving").wake();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("account-session").is_none());
            assert!(window.find_all(("matrix-sso-sign-in", 0usize)).is_empty());
            assert!(!window.has_active_dialog(cx));
            if from_switcher {
                if narrow {
                    window.click("open-channel-navigation", cx);
                    window.render_frame(cx);
                }
                open_account_picker(window, cx);
                window.find_by_label("second.test · @bob:second.test");
            }
        })
        .expect("render the authenticated account");
        let requests = adapter.requests.borrow();
        assert_eq!(requests.len(), 2);
        assert!(
            requests
                .iter()
                .all(|(host, provider)| host == "https://matrix.example.org/"
                    && provider.as_deref() == from_switcher.then_some("oidc-gitlab"))
        );
    }
}

#[gpui_kit::test]
fn offers_an_advertised_password_after_browser_sign_in_fails(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (authenticator, calls) = recording_authenticator(Ok(authenticated_account()));
    let unavailable =
        Box::pin(async { Err(SsoSignInError::BrowserUnavailable) }) as SsoSignInFuture;
    let sso = Rc::new(SsoFixture {
        attempts: RefCell::new(VecDeque::from([unavailable])),
        requests: RefCell::default(),
        attempt: RefCell::default(),
    });
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(620., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    WorkspacePresentation::new(
                        WorkspaceSnapshot::new("Matrix Workspace", vec![], None).unwrap(),
                    ),
                    fixed_discovery(Ok(discovery_result())),
                    AccountSessionServices::new(
                        authenticator,
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                        None,
                        Some(sso),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-check", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("matrix-password").is_none());
        for _ in 0..15 {
            if window.find("matrix-choose-password").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("matrix-choose-password").focused(), Some(true));
        window.press("space", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Matrix username").focused(),
            Some(true)
        );
        window.find("matrix-password");
        window.find(("matrix-sso-sign-in", 0usize));
        assert!(window.try_find("matrix-choose-password").is_none());
        window.click("homeserver-check", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("matrix-choose-password");
        assert!(window.try_find("matrix-password").is_none());
        window.click(("matrix-sso-sign-in", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label(
            "The sign-in page could not open. Check your default browser and try again",
        );
        window.click("matrix-username", cx);
        window.input("alice", cx);
        window.click("matrix-password", cx);
        window.input("synthetic-test-password", cx);
        window.click("matrix-password-sign-in", cx);
        window.render_frame(cx);
        window.find("matrix-password");
        window.find_by_label("Signing in securely…");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(calls.get(), 1);
        assert!(!window.has_active_dialog(cx));
        assert!(window.try_find("workspace-sign-in").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn can_dismiss_the_dialog_when_a_browser_handoff_expires(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let callback_eligible = Rc::new(Cell::new(true));
    let handoff_expired = Rc::new(Cell::new(false));
    let handoff = {
        let callback_eligible = callback_eligible.clone();
        let handoff_expired = handoff_expired.clone();
        SsoSignInOutcome::Redirecting(Box::new(move || {
            if !handoff_expired.get() {
                return Err(SsoSignInError::CallbackUnavailable);
            }
            callback_eligible.set(false);
            Ok(())
        }))
    };
    let redirect = Box::pin(async { Ok(handoff) }) as SsoSignInFuture;
    let adapter = Rc::new(SsoFixture {
        attempts: RefCell::new(VecDeque::from([redirect])),
        requests: RefCell::default(),
        attempt: RefCell::default(),
    });
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                let services = AccountSessionServices::new(
                    fixed_authenticator(Ok(authenticated_account())),
                    no_session_restorer(),
                    no_session_sign_out(),
                    no_local_matrix_data(),
                    None,
                    Some(adapter.clone()),
                )
                .with_account_directory(Rc::new(FixtureAccountDirectory {
                    accounts: Vec::new(),
                    fail_next: Cell::new(false),
                }));
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    services,
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_add_workspace(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("homeserver-check", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("matrix-sso-sign-in", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(adapter.attempt.borrow().as_ref().unwrap().try_commit());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(callback_eligible.get());
        assert!(window.has_active_dialog(cx));
        window.find_by_label("Browser sign-in is still active. You can cancel when it expires.");

        handoff_expired.set(true);
        window.click("cancel-add-account", cx);
        window.render_frame(cx);
        assert!(!callback_eligible.get());
        assert!(!window.has_active_dialog(cx));
        assert_eq!(window.find("workspace-switcher").focused(), Some(true));
        choose_add_workspace(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        assert_eq!(window.find_by_label("Matrix homeserver").value(), Some(""));
    })
    .unwrap();
}

struct SsoFixture {
    attempts: RefCell<VecDeque<SsoSignInFuture>>,
    requests: RefCell<Vec<(String, Option<String>)>>,
    attempt: RefCell<Option<SignInAttempt>>,
}

impl SsoAuthenticator for SsoFixture {
    fn authenticate_sso(
        &self,
        homeserver: String,
        provider_id: Option<String>,
        attempt: SignInAttempt,
    ) -> SsoSignInFuture {
        self.requests.borrow_mut().push((homeserver, provider_id));
        self.attempt.replace(Some(attempt));
        self.attempts
            .borrow_mut()
            .pop_front()
            .expect("expected sign-in attempt")
    }
}

#[gpui_kit::test]
fn retries_joined_channels_and_distinguishes_an_empty_result(cx: &mut TestAppContext) {
    let window = open_restored_workspace(
        cx,
        room_requests([
            Box::pin(async { Err(RoomDirectoryError::Unavailable) }) as FixtureRoomListFuture,
            Box::pin(async { Ok(Vec::new()) }),
        ]),
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("workspace-channels-unavailable").len(), 1);
        assert_eq!(window.find_all("workspace-without-channels").len(), 0);
        window.click("retry-joined-rooms", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("workspace-loading-channels").len(), 1);
    })
    .expect("failed and loading states should render");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("workspace-without-channels").len(), 1);
        assert_eq!(window.find_all("retry-joined-rooms").len(), 0);
    })
    .expect("empty results should render");
}

#[gpui_kit::test]
fn clears_joined_channels_on_sign_out(cx: &mut TestAppContext) {
    let window = open_restored_workspace(
        cx,
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]),
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-history-loading").len(), 1);
        choose_account_action("Sign out", window, cx);
        window.render_frame(cx);
        assert_eq!(window.find_all(("room", 0usize)).len(), 0);
        assert_eq!(window.find_all("channel-history-loading").len(), 0);
    })
    .expect("sign-out should clear the previous account before it completes");
}

#[gpui_kit::test]
fn cancels_joined_channel_loading_on_sign_out(cx: &mut TestAppContext) {
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    let window = open_restored_workspace(
        cx,
        room_requests([Box::pin(async move {
            let _signal = signal;
            pending().await
        }) as FixtureRoomListFuture]),
    );
    cx.run_until_parked();
    assert!(!cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("workspace-loading-channels").len(), 1);
        choose_account_action("Sign out", window, cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("workspace-loading-channels").len(), 0);
    })
    .expect("sign-out should clear the loading state");
    cx.run_until_parked();
    assert!(cancelled.get());
}

#[gpui_kit::test]
fn switches_and_retries_recent_channel_history(cx: &mut TestAppContext) {
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    let reader = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new(
                "!engineering:example.org",
                "engineering",
                "Build status",
                0,
                Vec::new(),
            ),
        ])
    }) as FixtureRoomListFuture]);
    let requests: [(&str, RoomHistoryFuture); 5] = [
        (
            "!studio:example.org",
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
        ),
        (
            "!engineering:example.org",
            Box::pin(async { Err(RoomHistoryError::RequestFailed) }),
        ),
        (
            "!engineering:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: (0..30)
                            .map(|index| {
                                Message::new(
                                    format!("$demo{index}"),
                                    "@tom:example.org",
                                    "00:00 UTC",
                                    format!("Synthetic update {index}"),
                                )
                            })
                            .collect(),
                        has_unavailable_encrypted_events: true,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            "!studio:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: Vec::new(),
                        has_unavailable_encrypted_events: false,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            "!engineering:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: Vec::new(),
                        has_unavailable_encrypted_events: true,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
    ];
    reader.history.borrow_mut().extend(requests);
    let window = open_restored_workspace(cx, reader);
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-history-loading").len(), 1);
    })
    .expect("selected history should start loading");
    cx.run_until_parked();
    assert!(!cancelled.get());
    cx.update_window(window, |_, window, cx| window.click(("room", 1usize), cx))
        .expect("switch channels");
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-history-failed").len(), 1);
        window.click("retry-room-history", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-history-loading").len(), 1);
    })
    .expect("history failure should be retryable");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all(("message-content", 29usize)).len(), 1);
        assert_eq!(
            window
                .find_all(("status-banner", WorkspaceStatus::EncryptedHistory as usize))
                .len(),
            1
        );
        assert_eq!(window.find_all("message-composer").len(), 1);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(window.find_all(("message-content", 29usize)).len(), 0);
    })
    .expect("loaded history should render and clear on switch");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-recent-history-empty").len(), 1);
        window.click(("room", 1usize), cx);
    })
    .expect("empty recent history should have its own state");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("channel-recent-history-empty").len(), 0);
        assert_eq!(window.find_all("channel-history-encrypted").len(), 1);
    })
    .expect("unavailable encrypted history should have its own state");
}

#[gpui_kit::test]
fn rejects_empty_credentials_without_calling_the_adapter(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (authenticator, calls) = recording_authenticator(Ok(authenticated_account()));
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        authenticator,
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-check", cx);
    })
    .expect("discovery should start");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("matrix-password-sign-in", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Enter a username and password")
        );
        assert_eq!(calls.get(), 0);
    })
    .expect("local validation should render");
}

#[gpui_kit::test]
fn checking_another_server_cancels_password_sign_in(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let cancelled = Rc::new(Cell::new(false));
    let authenticator = Rc::new(PendingAuthenticator(cancelled.clone()));
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    account_session_services(
                        authenticator,
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-check", cx);
    })
    .expect("discovery should start");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("matrix-username", cx);
        window.input("alice", cx);
        window.click("matrix-password", cx);
        window.input("synthetic-password", cx);
        window.click("matrix-password-sign-in", cx);
    })
    .expect("sign-in should start");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Signing in securely…")
        );
        window.click("homeserver-check", cx);
    })
    .expect("a new server check should start");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(cancelled.get());
        assert_eq!(
            window.find("account-session-status").label(),
            Some("Use your Matrix ID or username. The password is sent only to this homeserver.")
        );
    })
    .expect("latest server state should own authentication");
}

#[gpui_kit::test]
fn shows_safe_password_sign_in_failures(cx: &mut TestAppContext) {
    for (width, error, expected) in [
        (
            1180.,
            PasswordSignInError::InvalidCredentials,
            "The username or password is incorrect",
        ),
        (
            620.,
            PasswordSignInError::ConnectionFailed,
            "The homeserver could not be reached. Check the connection and try again",
        ),
    ] {
        cx.update(gpui_kit::init);
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
                cx.new(|cx| {
                    WorkspaceScreen::new(
                        demo_presentation(),
                        fixed_discovery(Ok(discovery_result())),
                        account_session_services(
                            fixed_authenticator(Err(error)),
                            no_session_restorer(),
                            no_session_sign_out(),
                            no_local_matrix_data(),
                        ),
                        Rc::new(TestAppearanceStore::default()),
                        window,
                        cx,
                    )
                })
            })
            .expect("workspace test window should open")
        });
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            open_workspace_sign_in(window, cx);
            window.click("homeserver-check", cx);
        })
        .expect("discovery should start");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("matrix-username", cx);
            window.input("alice", cx);
            window.click("matrix-password", cx);
            window.input("synthetic-password", cx);
            window.click("matrix-password-sign-in", cx);
        })
        .expect("sign-in should start");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("account-session-status").label(),
                Some(expected)
            );
        })
        .expect("safe failure should render");
    }
}

#[gpui_kit::test]
fn shows_safe_homeserver_errors(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(620., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Err(HomeserverDiscoveryError::InvalidInput)),
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-check", cx);
    })
    .expect("workspace frame should render");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("homeserver-status").label(),
            Some("Enter a server name or secure Matrix homeserver URL")
        );
    })
    .expect("workspace error state should render");
}

#[gpui_kit::test]
fn a_new_check_cancels_the_previous_request(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let first_request_cancelled = Rc::new(Cell::new(false));
    let discovery = Rc::new(SupersedingDiscovery {
        calls: Cell::new(0),
        first_request_cancelled: first_request_cancelled.clone(),
    });
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::new(
                    demo_presentation(),
                    discovery,
                    account_session_services(
                        fixed_authenticator(Ok(authenticated_account())),
                        no_session_restorer(),
                        no_session_sign_out(),
                        no_local_matrix_data(),
                    ),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                )
            })
        })
        .expect("workspace test window should open")
    });
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_workspace_sign_in(window, cx);
        window.click("homeserver-check", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("homeserver-status").label(),
            Some("Discovering and checking the server…")
        );
    })
    .expect("workspace frame should render");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.click("homeserver-check", cx);
    })
    .expect("second request should start");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(first_request_cancelled.get());
        assert_eq!(
            window.find("homeserver-status").label(),
            Some("Server available at https://matrix.example.org/")
        );
    })
    .expect("latest request result should render");
}

#[gpui_kit::test]
fn shows_unavailable_and_unsupported_sign_in_methods(cx: &mut TestAppContext) {
    let cases = [
        (
            1180.,
            discovery_result_without_sign_in_methods(),
            "Server available at https://matrix.example.org/ · Sign-in methods unavailable; check again",
        ),
        (
            620.,
            discovery_result_with_unsupported_sign_in(),
            "Server available at https://matrix.example.org/ · No supported sign-in method advertised",
        ),
    ];

    for (width, result, expected) in cases {
        cx.update(gpui_kit::init);
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(window_options(width, 780.), cx, |window, cx| {
                cx.new(|cx| {
                    WorkspaceScreen::new(
                        demo_presentation(),
                        fixed_discovery(Ok(result)),
                        account_session_services(
                            fixed_authenticator(Ok(authenticated_account())),
                            no_session_restorer(),
                            no_session_sign_out(),
                            no_local_matrix_data(),
                        ),
                        Rc::new(TestAppearanceStore::default()),
                        window,
                        cx,
                    )
                })
            })
            .expect("workspace test window should open")
        });
        cx.run_until_parked();

        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            open_workspace_sign_in(window, cx);
            window.click("homeserver-check", cx);
        })
        .expect("workspace frame should render");
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("homeserver-status").label(), Some(expected));
            assert_eq!(window.find_all("account-session").len(), 0);
        })
        .expect("sign-in availability should render");
    }
}

#[gpui_kit::test]
fn renders_the_component_gallery(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1040., 820.), cx, |window, cx| {
            cx.new(|cx| ComponentGallery::new(window, cx))
        })
        .expect("gallery test window should open")
    });

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("component-gallery").len(), 1);
        assert_eq!(window.find_all_by_label("No channels to show").len(), 1);
        assert_eq!(window.find_all_by_label("Choose a conversation").len(), 1);
        assert_eq!(window.find_all_by_label("No messages yet").len(), 1);
        assert_eq!(window.find_all(("status-banner", 0usize)).len(), 1);
        assert_eq!(window.find_all(("status-banner", 1usize)).len(), 1);
        assert_eq!(window.find_all(("status-banner", 2usize)).len(), 1);
        assert_eq!(window.find_all("account-session").len(), 2);
    })
    .expect("gallery frame should render");

    cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
    cx.simulate_window_resize(window, size(px(620.), px(820.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        assert_eq!(window.find_all("component-gallery").len(), 1);
        assert_eq!(window.find_all(("status-banner", 0usize)).len(), 1);
        assert_eq!(window.find_all("account-session").len(), 2);
        assert_eq!(window.find_all("conversation-sidebar").len(), 1);
        assert_eq!(window.find_all("message-composer").len(), 1);
    })
    .expect("the narrow dark gallery should render shared components");
}

fn large_timeline_presentation(message_count: usize) -> WorkspacePresentation {
    let messages = (0..message_count)
        .map(|index| {
            let body = match index % 3 {
                0 => format!("Short synthetic message {index}."),
                1 => format!(
                    "Medium synthetic message {index}. {}",
                    "This line exercises variable row measurement. ".repeat(4),
                ),
                _ => format!(
                    "Long synthetic message {index}. {}",
                    "This longer content wraps across several lines in the timeline. ".repeat(12),
                ),
            };
            Message::new(
                format!("$large-{index}"),
                format!("Member {}", index % 12),
                "10:24",
                body,
            )
        })
        .collect();
    let workspace = WorkspaceSnapshot::new(
        "Scale test",
        vec![Room::new(
            "large-room",
            "large-room",
            "Synthetic variable-height timeline",
            0,
            messages,
        )],
        Some("large-room".into()),
    )
    .expect("large timeline fixture should select its room");

    WorkspacePresentation::new(workspace)
}

fn mounted_message_indices(window: &mut gpui_kit::Window, message_count: usize) -> Vec<usize> {
    (0..message_count)
        .filter(|index| window.try_find(("message-content", *index)).is_some())
        .collect()
}

fn window_options(width: f32, height: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Point::default(),
            size: size(px(width), px(height)),
        })),
        ..Default::default()
    }
}

fn open_restored_workspace(
    cx: &mut TestAppContext,
    room_access: Rc<dyn RoomAccess>,
) -> AnyWindowHandle {
    open_restored_workspace_with_services(cx, room_access, |services| services)
}

fn open_restored_workspace_with_services(
    cx: &mut TestAppContext,
    room_access: Rc<dyn RoomAccess>,
    configure: impl FnOnce(AccountSessionServices) -> AccountSessionServices,
) -> AnyWindowHandle {
    open_restored_workspace_with_screen(cx, room_access, configure, |screen, _, _| screen)
}

fn open_restored_workspace_with_screen(
    cx: &mut TestAppContext,
    room_access: Rc<dyn RoomAccess>,
    configure: impl FnOnce(AccountSessionServices) -> AccountSessionServices,
    setup: impl FnOnce(
        WorkspaceScreen,
        &mut gpui_kit::Window,
        &mut gpui_kit::Context<WorkspaceScreen>,
    ) -> WorkspaceScreen,
) -> AnyWindowHandle {
    cx.update(gpui_kit::init);
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                let services = AccountSessionServices::new(
                    fixed_authenticator(Ok(authenticated_account())),
                    fixed_session_restorer(Ok(Some(authenticated_account()))),
                    fixed_session_sign_out(Ok(SignOutOutcome::new(RemoteSignOutStatus::Confirmed))),
                    no_local_matrix_data(),
                    Some(room_access),
                    None,
                );
                let screen = WorkspaceScreen::new(
                    demo_presentation(),
                    fixed_discovery(Ok(discovery_result())),
                    configure(services),
                    Rc::new(TestAppearanceStore::default()),
                    window,
                    cx,
                );
                setup(screen, window, cx)
            })
        })
        .expect("workspace test window should open")
    });
    window
}

fn joined_channel() -> Room {
    Room::new(
        "!studio:example.org",
        "studio",
        "Design reviews",
        3,
        Vec::new(),
    )
}

type SavedDrafts = Rc<RefCell<HashMap<(AuthenticatedAccount, String), ConversationDraft>>>;

#[derive(Default)]
struct FixtureDraftStore {
    drafts: SavedDrafts,
    next_read: RefCell<Option<LoadDraftFuture>>,
    next_write: RefCell<Option<SaveDraftFuture>>,
    write_error: Cell<Option<DraftStorageError>>,
}

impl ConversationDraftStore for FixtureDraftStore {
    fn load_draft(&self, account: AuthenticatedAccount, room_id: String) -> LoadDraftFuture {
        if let Some(read) = self.next_read.borrow_mut().take() {
            return read;
        }
        let draft = self.drafts.borrow().get(&(account, room_id)).cloned();
        Box::pin(async move { Ok(draft) })
    }

    fn save_draft(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        draft: ConversationDraft,
    ) -> SaveDraftFuture {
        if let Some(write) = self.next_write.borrow_mut().take() {
            return write;
        }
        if let Some(error) = self.write_error.get() {
            return Box::pin(async move { Err(error) });
        }
        let drafts = self.drafts.clone();
        Box::pin(async move {
            let key = (account, room_id);
            if draft.is_empty() {
                drafts.borrow_mut().remove(&key);
            } else {
                drafts.borrow_mut().insert(key, draft);
            }
            Ok(())
        })
    }
}

#[gpui_kit::test]
fn reload_waits_for_draft_writes_and_never_reloads_automatically(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let store = Rc::new(FixtureDraftStore::default());
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_draft_store(store.clone())
    });
    let changed = Rc::new(Cell::new(Some(false)));
    let reloads = Rc::new(Cell::new(0));
    cx.update_window(window, |_, window, cx| {
        gpui_kit::base::Root::read(window, cx)
            .view()
            .clone()
            .downcast::<WorkspaceScreen>()
            .ok()
            .unwrap()
            .update(cx, |screen, cx| {
                let changed = changed.clone();
                let reloads = reloads.clone();
                screen.watch_for_update(
                    move || std::future::ready(changed.get()),
                    move || {
                        reloads.set(reloads.get() + 1);
                        false
                    },
                    cx,
                );
            });
    })
    .unwrap();
    cx.run_until_parked();
    let ready = Rc::new(Cell::new(false));
    let waker = Rc::new(RefCell::new(None::<Waker>));
    store.write_error.set(Some(DraftStorageError::Unavailable));
    *store.next_write.borrow_mut() = Some(Box::pin(poll_fn({
        let ready = ready.clone();
        let waker = waker.clone();
        move |cx| {
            if ready.get() {
                Poll::Ready(Err(DraftStorageError::Unavailable))
            } else {
                *waker.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("reload-summit").is_none());
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        let editor = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(editor, cx);
        window.input("Unsent update fixture", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        waker.borrow().is_some(),
        "the test draft write should be pending"
    );
    changed.set(Some(true));
    cx.executor().advance_clock(Duration::from_secs(31));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("reload-summit").is_some());
        assert!(window.try_find_by_label("Saving drafts…").is_some());
        window.click("reload-summit", cx);
    })
    .unwrap();
    assert_eq!(reloads.get(), 0);
    ready.set(true);
    waker.borrow_mut().take().unwrap().wake();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("A draft couldn’t be saved. Save or copy it before reloading.")
                .is_some()
        );
        window.click("reload-summit", cx);
        store.write_error.set(None);
        let editor = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(editor, cx);
        window.input(" safely", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(reloads.get(), 0);
    assert_eq!(
        store.drafts.borrow()[&(authenticated_account(), joined_channel().id)].text,
        "Unsent update fixture safely",
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("reload-summit", cx);
        window.render_frame(cx);
        assert!(window.try_find_by_label("Retry reload").is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent update fixture safely")
        );
    })
    .unwrap();
    assert_eq!(reloads.get(), 1);
}

#[gpui_kit::test]
fn restores_the_saved_reply_and_keeps_new_text_when_a_read_arrives_late(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    let store = Rc::new(FixtureDraftStore::default());
    let stored = ConversationDraft::new("Synthetic saved draft".into(), Some("$parent".into()));
    let account = authenticated_account();
    store.drafts.borrow_mut().insert(
        (account.clone(), "!studio:example.org".into()),
        stored.clone(),
    );
    let different_account =
        AuthenticatedAccount::new(account.user_id().into(), "https://different.test".into());
    store.drafts.borrow_mut().insert(
        (different_account.clone(), "!other:example.org".into()),
        stored.clone(),
    );
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_draft_store(store.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    let late = Rc::new(RefCell::new(None::<Waker>));
    let ready = Rc::new(Cell::new(false));
    *store.next_read.borrow_mut() = Some(Box::pin(poll_fn({
        let late = late.clone();
        let ready = ready.clone();
        let stored = stored.clone();
        move |cx| {
            if ready.get() {
                Poll::Ready(Ok(Some(stored.clone())))
            } else {
                *late.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    })));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some(stored.text.as_str())
        );
        assert_eq!(window.find_all_by_label("Remove reply reference").len(), 1);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Message #other").value(), Some(""));
        let input = window
            .find_by_label("Message #other")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("A newer edit", cx);
    })
    .unwrap();
    ready.set(true);
    late.borrow_mut()
        .take()
        .expect("delayed read was polled")
        .wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #other").value(),
            Some("A newer edit")
        );
        assert!(
            window
                .find_all_by_label("Remove reply reference")
                .is_empty()
        );
    })
    .unwrap();
    assert_eq!(
        store
            .drafts
            .borrow()
            .get(&(account, "!other:example.org".into()))
            .unwrap()
            .text,
        "A newer edit"
    );
    assert_eq!(
        store
            .drafts
            .borrow()
            .get(&(different_account, "!other:example.org".into())),
        Some(&stored)
    );
    store.write_error.set(Some(DraftStorageError::Unavailable));
    cx.update_window(window, |_, window, cx| {
        window.input(" kept in memory", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #other").value(),
            Some("A newer edit kept in memory")
        );
        assert_eq!(window.find_all("composer-draft-storage-error").len(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn composer_emoji_replaces_a_selection_and_preserves_a_saved_reply(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let store = Rc::new(FixtureDraftStore::default());
    let key = (authenticated_account(), "!studio:example.org".into());
    let reply = "$previous".to_owned();
    store.drafts.borrow_mut().insert(
        key.clone(),
        ConversationDraft::new("Hello 🌍".into(), Some(reply.clone())),
    );
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_draft_store(store.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.press("tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("composer-emoji").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("composer-emoji-choice-Thumbs up").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("composer-emoji-choice-Thumbs up").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Hello 🌍")
        );
        assert_eq!(window.find("composer-emoji").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("composer-emoji-choice-Thumbs up").focused(),
            Some(true)
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Message #studio").value(), Some("👍"));
        assert_eq!(
            window.find_by_label("Message #studio").focused(),
            Some(true)
        );
        assert_eq!(window.find_all_by_label("Remove reply reference").len(), 1);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        store.drafts.borrow().get(&key),
        Some(&ConversationDraft::new("👍".into(), Some(reply)))
    );
}

#[gpui_kit::test]
fn selects_a_room_member_from_the_composer_and_saves_the_mention(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let expected = RoomParticipant::new("@bob:example.org".into(), Some("Bob Chen"));
    let another = RoomParticipant::new("@carol:example.org".into(), Some("Carol"));
    let members = vec![another, expected.clone()];
    adapter.participants.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomMentionTargets {
                members,
                can_mention_room: true,
            })
        }),
    ));
    let store = Rc::new(FixtureDraftStore::default());
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_draft_store(store.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        window.click("composer-mention", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Find room members").focused(),
            Some(true)
        );
        assert!(window.try_find("mention-entire-room").is_some());
        window.input("bob", cx);
        window.render_frame(cx);
        assert!(
            window
                .try_find("mention-person-@carol:example.org")
                .is_none()
        );
        assert!(window.try_find("mention-entire-room").is_none());
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("mention-person-@bob:example.org").focused(),
            Some(true)
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").focused(),
            Some(true)
        );
        assert!(window.try_find("composer-mention-picker").is_none());
        window.input(" please check", cx);
        window.click("composer-bullets", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let key = (authenticated_account(), "!studio:example.org".into());
    let expected = format!("{} please check", MessageMention::user_markdown(&expected));
    assert_eq!(
        store.drafts.borrow().get(&key).unwrap().text,
        format!("- {expected}")
    );
    cx.update_window(window, |_, window, cx| {
        let editor = window
            .focused_input(cx)
            .unwrap()
            .as_textarea()
            .unwrap()
            .clone();
        assert_eq!(editor.read(cx).tokens().len(), 1);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-z"
            } else {
                "ctrl-z"
            },
            cx,
        );
        assert_eq!(editor.read(cx).tokens().len(), 1);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.drafts.borrow().get(&key).unwrap().text, expected);
}

#[gpui_kit::test]
fn sends_a_multiline_draft_once_and_retries_with_the_same_matrix_transaction(
    cx: &mut TestAppContext,
) {
    use matrix_workspace_core::{MessageAlertSound, SummitSound};

    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: Vec::new(),
                    has_unavailable_encrypted_events: false,
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let body = "Hello 🌍\nこんにちは";
    let results: [SendTextFuture; 2] = [
        Box::pin(async { Err(SendTextError::RequestFailed) }),
        Box::pin(async move {
            Ok(Message::new(
                "$sent",
                "@alice:example.org",
                "Just now",
                body,
            ))
        }),
    ];
    adapter.sends.borrow_mut().extend(results);
    let store = Rc::new(FixtureDraftStore::default());
    let key = (authenticated_account(), "!studio:example.org".into());
    let audio = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    audio.preferences.borrow_mut().insert(
        key.0.clone(),
        MessageAlertPreferences {
            sent_sound: MessageAlertSound::Custom(SummitSound::Flint),
            ..Default::default()
        },
    );
    let window = open_restored_workspace_with_services(cx, adapter.clone(), |services| {
        services
            .with_draft_store(store.clone())
            .with_message_alerts(audio.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .expect("open channel");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .expect("composer id")
            .clone();
        window.within("message-composer").click(input, cx);
        window.press("enter", cx);
        window.input("Hello 🌍", cx);
        window.press("shift-enter", cx);
        window.input("こんにちは", cx);
        assert_eq!(window.find_by_label("Message #studio").value(), Some(body));
        window.press("enter", cx);
        window.press("enter", cx);
    })
    .expect("type and submit a multiline draft");
    cx.run_until_parked();
    assert_eq!(audio.previewed_sound.get(), None);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(adapter.sent.borrow().len(), 1);
        assert_eq!(window.find_all("composer-send-failed").len(), 1);
        assert_eq!(window.find_by_label("Message #studio").value(), Some(body));
        assert_eq!(store.drafts.borrow().get(&key).unwrap().text, body);
        window.click("composer-send", cx);
    })
    .expect("keep the draft and retry");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("composer-send-failed").len(), 0);
        assert_eq!(window.find_by_label("Message #studio").value(), Some(""));
        assert_eq!(window.find_all(("message-content", 0usize)).len(), 1);
    })
    .expect("show the Matrix acknowledgement");
    assert_eq!(audio.previewed_sound.get(), Some(SummitSound::Flint));
    assert!(!store.drafts.borrow().contains_key(&key));
    let sent = adapter.sent.borrow();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].transaction_id(), sent[1].transaction_id());
    assert!(
        sent.iter()
            .all(|request| request.body() == body && request.room_id() == "!studio:example.org")
    );
}

#[gpui_kit::test]
fn attaches_a_file_only_after_confirmation_and_retries_without_losing_the_draft(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().extend([
        (
            "!studio:example.org",
            Box::pin(async { Ok(RoomHistoryPage::default()) }) as RoomHistoryFuture,
        ),
        (
            "!other:example.org",
            Box::pin(async { Ok(RoomHistoryPage::default()) }) as RoomHistoryFuture,
        ),
    ]);
    let file = tempfile::tempdir().unwrap();
    let path = file.path().join("turnover.txt");
    let contents = b"Synthetic handoff";
    std::fs::write(&path, contents).unwrap();
    let results: [SendAttachmentFuture; 2] = [
        Box::pin(async { Err(SendAttachmentError::RequestFailed) }),
        Box::pin(async {
            Ok(
                Message::new("$receipt", "@alice:example.org", "09:12", "turnover.txt")
                    .with_attachment(AttachmentInfo::new("turnover.txt", Some(17))),
            )
        }),
    ];
    adapter.uploads.borrow_mut().extend(results);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    for _ in 0..24 {
        let reached = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                if window.find("composer-attach").focused() == Some(true) {
                    window.press("enter", cx);
                    true
                } else {
                    window.press("tab", cx);
                    false
                }
            })
            .unwrap();
        cx.run_until_parked();
        if reached {
            break;
        }
    }
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-remove-attachment").is_none());
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("A separate draft", cx);
        window.click("composer-attach", cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("attachment-card").is_some());
        assert!(adapter.uploaded.borrow().is_empty());
        window.click("composer-remove-attachment", cx);
        window.render_frame(cx);
        assert!(window.try_find("attachment-card").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A separate draft")
        );
        window.click("composer-attach", cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-send-failed").is_some());
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-send-failed").is_none());
        assert!(window.try_find("composer-remove-attachment").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A separate draft")
        );
        assert!(window.try_find("attachment-card").is_some());
        window.click("composer-attach", cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-remove-attachment").is_none());
    })
    .unwrap();
    let uploaded = adapter.uploaded.borrow();
    assert_eq!(uploaded.len(), 2);
    assert_eq!(uploaded[0].transaction_id(), uploaded[1].transaction_id());
    assert!(
        uploaded.iter().all(
            |request| request.room_id() == "!studio:example.org" && request.bytes() == contents
        )
    );
}

#[gpui_kit::test]
fn typing_is_ephemeral_and_scoped_to_the_focused_conversation(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let release = Rc::new(Cell::new(false));
    let waker = Rc::new(Cell::new(None));
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn({
            let release = release.clone();
            let waker = waker.clone();
            move |cx| {
                if !release.get() {
                    waker.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    typing_updates: vec![
                        RoomTypingUpdate {
                            room_id: "!other:example.org".into(),
                            participant_count: 1,
                            participant_labels: vec!["Charlie".into()],
                        },
                        RoomTypingUpdate {
                            room_id: "!studio:example.org".into(),
                            participant_count: 1,
                            participant_labels: vec!["Bob Chen".into()],
                        },
                    ],
                    ..RoomSyncBatch::default()
                }))
            }
        })));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.update_window(window, |_, window, _| window.activate_window())
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(adapter.typing_notices.borrow().is_empty());
    release.set(true);
    waker.take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("composer-typing-status").label(),
            Some("Bob Chen is typing…")
        );
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("A synthetic draft", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        adapter.typing_notices.borrow().as_slice(),
        [("!studio:example.org".into(), true)]
    );
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    assert_eq!(
        adapter.typing_notices.borrow().as_slice(),
        [
            ("!studio:example.org".into(), true),
            ("!studio:example.org".into(), false)
        ]
    );
    cx.executor().advance_clock(Duration::from_secs(32));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-typing-status").is_none());
        window.click(("room", 1usize), cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A synthetic draft")
        );
    })
    .unwrap();
    assert_eq!(adapter.typing_notices.borrow().len(), 2);
}

#[gpui_kit::test]
fn groups_nearby_messages_and_keeps_each_time_and_action_available(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            let timestamp = |minute: &str, date: &str, epoch: u64| {
                matrix_workspace_core::MessageTimestamp::new(
                    format!("{date} 09:{minute} UTC"),
                    format!("09:{minute}"),
                )
                .with_calendar_time(epoch, date.to_owned())
            };
            let first = Message::new(
                "$first",
                "@alex:example.org",
                timestamp("12", "Wednesday", 1_000),
                "First note",
            );
            let mut next = Message::new(
                "$next",
                "@alex:example.org",
                timestamp("13", "Wednesday", 61_000),
                "Second note",
            );
            next.set_display_name(Some("Alex Chen"));
            let tomorrow = Message::new(
                "$tomorrow",
                "@alex:example.org",
                timestamp("12", "Thursday", 86_401_000),
                "New day",
            );
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![first, next, tomorrow],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    for width in [1180., 360.] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let dates = window.find_all("timeline-date");
            let labels: Vec<_> = dates.iter().filter_map(|date| date.label()).collect();
            assert_eq!(labels, ["Wednesday", "Thursday"]);
            let first = window.find(("message-content", 0usize)).bounds();
            let second = window.find(("message-content", 1usize)).bounds();
            assert!(second.size.height < first.size.height);
            let details = window.within("$next").find("message-details");
            assert_eq!(
                details.label(),
                Some("Message details · Alex Chen · Wednesday 09:13 UTC")
            );
            assert!(window.try_find("message-react-$next").is_some());
        })
        .unwrap();
    }
}

struct FixtureMemberAvatars {
    requests: RefCell<Vec<(AuthenticatedAccount, String, String)>>,
    payload: Vec<u8>,
    pending_cancelled: Rc<Cell<bool>>,
}

impl FixtureMemberAvatars {
    fn new() -> Self {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(32, 32, image::Rgb([13, 117, 200]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        Self {
            requests: RefCell::default(),
            payload: png.into_inner(),
            pending_cancelled: Rc::default(),
        }
    }
}

impl MemberAvatars for FixtureMemberAvatars {
    fn load_member_avatar(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        source: MemberAvatar,
    ) -> LoadProfilePictureFuture {
        let first = account == authenticated_account();
        self.requests
            .borrow_mut()
            .push((account, room_id, source.as_mxc().to_owned()));
        if !first {
            return Box::pin(async { Ok(ProfilePicture::Unset) });
        }
        match source.as_mxc() {
            "mxc://example.org/broken" => {
                Box::pin(async { Ok(ProfilePicture::Thumbnail(b"not a raster".to_vec())) })
            }
            "mxc://example.org/pending" => {
                let signal = DropSignal(self.pending_cancelled.clone());
                Box::pin(async move {
                    let _signal = signal;
                    pending().await
                })
            }
            "mxc://example.org/new" => {
                let bytes = self.payload.clone();
                Box::pin(async move { Ok(ProfilePicture::Thumbnail(bytes)) })
            }
            source => panic!("unexpected avatar reference in synthetic fixture: {source}"),
        }
    }
}

#[gpui_kit::test]
fn timeline_author_photos_share_visible_requests_and_release_them_on_room_switch(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().extend([
        (
            "!studio:example.org",
            Box::pin(async {
                let messages =
                    [
                        ("$1", "maya", Some("old")),
                        ("$2", "sam", None),
                        ("$3", "maya", Some("new")),
                        ("$4", "max", Some("broken")),
                        ("$5", "alex", Some("pending")),
                    ]
                    .into_iter()
                    .map(|(event, author, avatar)| {
                        let mut message = Message::new(
                            event,
                            format!("@{author}:example.org"),
                            "09:12",
                            "Synthetic note",
                        );
                        message.set_author_avatar(avatar.and_then(|id| {
                            MemberAvatar::from_mxc(&format!("mxc://example.org/{id}"))
                        }));
                        message
                    })
                    .collect();
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }) as RoomHistoryFuture,
        ),
        (
            "!other:example.org",
            Box::pin(async { Ok(RoomHistoryPage::default()) }),
        ),
    ]);
    let avatars = Rc::new(FixtureMemberAvatars::new());
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_member_avatars(avatars.clone())
    });
    cx.run_until_parked();
    assert!(avatars.requests.borrow().is_empty());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("avatar-photo").len(), 2);
        let requests = avatars.requests.borrow();
        assert!(
            requests
                .iter()
                .all(|(account, room, _)| account == &authenticated_account()
                    && room == "!studio:example.org")
        );
        assert_eq!(
            requests
                .iter()
                .map(|(_, _, source)| source.as_str())
                .collect::<Vec<_>>(),
            [
                "mxc://example.org/new",
                "mxc://example.org/broken",
                "mxc://example.org/pending",
            ]
        );
        drop(requests);
        assert!(!avatars.pending_cancelled.get());
        window.click(("room", 1usize), cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(avatars.pending_cancelled.get());
}

#[gpui_kit::test]
fn dm_sidebar_photos_follow_visibility_room_identity_and_account(cx: &mut TestAppContext) {
    let direct = |index, name, reference: Option<&str>| {
        Room::new(format!("!dm-{index}:example.org"), name, "", 3, Vec::new())
            .with_kind(matrix_workspace_core::RoomKind::Direct)
            .with_direct_peer_avatar(reference.and_then(MemberAvatar::from_mxc))
    };
    let new = "mxc://example.org/new";
    let broken = "mxc://example.org/broken";
    let pending = "mxc://example.org/pending";
    let mut first_rooms = vec![joined_channel(), direct(0, "Sam Lee", Some(new))];
    first_rooms.extend((1..49).map(|index| direct(index, "Synthetic person", None)));
    first_rooms.push(direct(49, "Sam Lee", Some(pending)));
    let second_rooms = vec![direct(0, "Sam Lee", Some(new))];
    let mut updated_rooms = first_rooms.clone();
    updated_rooms[1] = direct(0, "Sam Lee", Some(broken));
    let adapter = room_requests([
        Box::pin(async { Ok(first_rooms) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(second_rooms) }),
    ]);
    let second =
        AuthenticatedAccount::new("@two:example.org".into(), "https://two.example.org/".into());
    adapter.expected_accounts.borrow_mut().push(second.clone());
    let signal = Rc::new(Cell::new(None::<Waker>));
    let release = Rc::new(Cell::new(false));
    adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let signal = signal.clone();
        let release = release.clone();
        move |cx| {
            if !release.get() {
                signal.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                directory: Some(RoomDirectory {
                    joined: updated_rooms.clone(),
                    ..RoomDirectory::default()
                }),
                ..RoomSyncBatch::default()
            }))
        }
    })));
    let avatars = Rc::new(FixtureMemberAvatars::new());
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services
            .with_member_avatars(avatars.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![authenticated_account(), second.clone()],
                fail_next: Cell::new(false),
            }))
    });
    cx.simulate_window_resize(window, size(px(1180.), px(390.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all("avatar-photo").len(), 1);
        assert!(
            avatars
                .requests
                .borrow()
                .iter()
                .all(|(_, room, _)| room == "!dm-0:example.org")
        );
        window.click("rail-dms", cx);
        window.render_frame(cx);
        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(-5000.))),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        avatars
            .requests
            .borrow()
            .iter()
            .any(|(_, room, reference)| room == "!dm-49:example.org" && reference == pending)
    );
    assert!(!avatars.pending_cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.scroll(
            "conversation-sidebar-list",
            ScrollDelta::Pixels(point(px(0.), px(5000.))),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(avatars.pending_cancelled.get());

    // A changed member reference must not move the row or retain the old image.
    release.set(true);
    signal.take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("avatar-photo").is_none());
        assert!(
            avatars
                .requests
                .borrow()
                .iter()
                .any(|(_, room, reference)| room == "!dm-0:example.org" && reference == broken)
        );
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("avatar-photo").is_none());
        window.find_by_label("Open Sam Lee");
    })
    .unwrap();
    assert!(
        avatars
            .requests
            .borrow()
            .contains(&(second, "!dm-0:example.org".into(), new.into()))
    );
}

#[gpui_kit::test]
fn restores_the_unread_boundary_and_marks_only_the_selected_room(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        let mut room = joined_channel();
        room.read_state = RoomReadState {
            unread_count: 21,
            marker: Some("$line-4".into()),
        };
        Ok(vec![
            room,
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: (0..26)
                        .map(|index| {
                            Message::new(
                                format!("$line-{index}"),
                                "@bob:example.org",
                                "09:12",
                                format!("Fixture message {index}"),
                            )
                        })
                        .collect(),
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let status: [MarkRoomReadFuture; 2] = [
        Box::pin(async { Err(MarkRoomReadError::RequestFailed) }),
        Box::pin(async { Ok(()) }),
    ];
    adapter.read_receipts.borrow_mut().extend(status);
    let release = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None));
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn({
            let release = release.clone();
            let waiting = waiting.clone();
            move |cx| {
                if !release.get() {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    read_updates: vec![
                        RoomReadUpdate {
                            room_id: "!studio:example.org".into(),
                            state: RoomReadState {
                                unread_count: 0,
                                marker: Some("$line-25".into()),
                            },
                        },
                        RoomReadUpdate {
                            room_id: "!other:example.org".into(),
                            state: RoomReadState {
                                unread_count: 2,
                                marker: None,
                            },
                        },
                    ],
                    ..RoomSyncBatch::default()
                }))
            }
        })));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("timeline-unread-divider").label(),
            Some("New messages")
        );
        assert_eq!(
            window.find("conversation-read-status").label(),
            Some("21 unread messages")
        );
        assert!(adapter.marked_read.borrow().is_empty());
        window.click("mark-conversation-read", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-read-status").label(),
            Some("Could not mark messages as read.")
        );
        window.click("mark-conversation-read", cx);
    })
    .unwrap();
    cx.run_until_parked();
    release.set(true);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("conversation-read-status").is_none());
        assert!(window.try_find("timeline-unread-divider").is_none());
    })
    .unwrap();
    let expected = ("!studio:example.org".into(), "$line-25".into());
    assert_eq!(
        adapter.marked_read.borrow().as_slice(),
        [expected.clone(), expected]
    );
}

#[gpui_kit::test]
fn moves_public_group_read_receipts_without_broadcasting_local_activity(cx: &mut TestAppContext) {
    use matrix_workspace_core::{PublicReadReceipt, RoomKind};

    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel().with_kind(RoomKind::Group),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    let receipt = |event_id: &str, timestamp_millis| PublicReadReceipt {
        event_id: event_id.into(),
        reader_id: "@bob:example.org".into(),
        reader_label: "Avery Pyg".into(),
        timestamp_millis: Some(timestamp_millis),
    };
    let initial = receipt("$first", 1);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: ["$first", "$second"]
                        .into_iter()
                        .map(|id| Message::new(id, "@alex:example.org", "09:12", "Synthetic note"))
                        .collect(),
                    public_receipts: vec![initial],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let latest = receipt("$second", 2);
    let signal = Rc::new(Cell::new(None::<Waker>));
    let release = Rc::new(Cell::new(false));
    adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let signal = signal.clone();
        let release = release.clone();
        move |cx| {
            if !release.get() {
                signal.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                timelines: vec![RoomTimelineUpdate {
                    room_id: "!studio:example.org".into(),
                    timeline: RoomTimeline {
                        public_receipts: vec![latest.clone()],
                        ..RoomTimeline::default()
                    },
                }],
                ..RoomSyncBatch::default()
            }))
        }
    })));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    for width in [1180., 360.] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let receipt = window.find(("message-read-receipt", 0usize));
            assert_eq!(receipt.label(), Some("Read by Avery Pyg"));
            let bounds = receipt.bounds();
            assert!(bounds.size.height >= px(20.));
            assert!(bounds.right() <= px(width));
            let next_row = window.find(("message-content", 1usize)).bounds();
            assert!(bounds.bottom() <= next_row.top());
            assert!(window.try_find(("message-read-receipt", 1usize)).is_none());
        })
        .unwrap();
    }

    release.set(true);
    signal.take().unwrap().wake();
    cx.run_until_parked();
    for width in [1180., 360.] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find(("message-read-receipt", 0usize)).is_none());
            let receipt = window.find(("message-read-receipt", 1usize));
            assert_eq!(receipt.label(), Some("Read by Avery Pyg"));
            let bounds = receipt.bounds();
            assert!(bounds.size.height >= px(20.));
            assert!(bounds.right() <= px(width));
            let composer = window.find("message-composer").bounds();
            assert!(bounds.bottom() <= composer.top());
        })
        .unwrap();
    }
    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert!(window.try_find(("message-read-receipt", 1usize)).is_none());
    })
    .unwrap();
    assert!(adapter.marked_read.borrow().is_empty());
}

#[gpui_kit::test]
fn opens_the_full_size_image_and_cancels_its_download_when_closed(cx: &mut TestAppContext) {
    use image::{ExtendedColorType, ImageEncoder as _, codecs::png::PngEncoder};

    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![
                        Message::new("$image", "@bob:example.org", "09:12", "diagram.png")
                            .with_attachment(
                                AttachmentInfo::new("diagram.png", Some(128))
                                    .with_kind(AttachmentKind::Image),
                            ),
                        Message::new("$unknown-size", "@bob:example.org", "09:13", "unknown.png")
                            .with_attachment(
                                AttachmentInfo::new("unknown.png", None)
                                    .with_kind(AttachmentKind::Image),
                            ),
                    ],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(&[255, 0, 0, 255], 1, 1, ExtendedColorType::Rgba8)
        .unwrap();
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    let thumbnail_bytes = png.clone();
    let results: [DownloadAttachmentFuture; 4] = [
        Box::pin(async move { Ok(thumbnail_bytes) }),
        Box::pin(async move {
            let _signal = signal;
            pending().await
        }),
        Box::pin(async move { Ok(png) }),
        Box::pin(async { Ok(b"This is not a raster image".to_vec()) }),
    ];
    adapter.downloads.borrow_mut().extend(results);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(adapter.downloaded.borrow().len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("attachment-thumbnail-image").label(),
            Some("diagram.png"),
        );
        assert_eq!(
            window.find("attachment-thumbnail-status").label(),
            Some("Open image to preview"),
        );
        let ready = window.within(("message-content", 0usize));
        assert!(ready.try_find("attachment-card").is_none());
        ready.find("save-attachment-$image");
        let ready_height = ready.find("inline-image-attachment").bounds().size.height;
        let unavailable = window.within(("message-content", 1usize));
        unavailable.find("attachment-card");
        assert_eq!(
            ready_height,
            unavailable
                .find("inline-image-attachment")
                .bounds()
                .size
                .height,
        );
    })
    .unwrap();
    let open_preview = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("preview-attachment-$image", cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    open_preview(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("attachment-image-preview-status").label(),
            Some("Loading image…")
        );
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    open_preview(cx);
    cx.executor().advance_clock(Duration::from_millis(350));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("attachment-image-preview").label(),
            Some("Preview of diagram.png")
        );
        assert_image_preview_footer(window);
        window.click("close-attachment-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    open_preview(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("attachment-image-preview-status")
                .label()
                .unwrap()
                .contains("You can still save the file")
        );
        assert!(window.try_find("save-previewed-attachment").is_some());
    })
    .unwrap();
    let downloaded = adapter.downloaded.borrow();
    assert_eq!(downloaded.len(), 4);
    assert!(
        downloaded
            .iter()
            .all(|(room, event)| room == "!studio:example.org" && event == "$image")
    );
}

fn assert_image_preview_footer(window: &gpui_kit::Window) {
    let image = window.find("attachment-image-preview").bounds();
    let footer = window.find("attachment-preview-actions").bounds();
    let save = window.find("save-previewed-attachment").bounds();
    let close = window.find("close-attachment-preview").bounds();
    assert!(image.bottom() <= footer.top());
    assert!(footer.contains(&save.origin) && save.bottom() <= footer.bottom());
    assert!(save.right() < close.left() && close.right() <= footer.right());
    let scale = window.scale_factor();
    assert!(
        window.painted_quads().iter().any(|quad| {
            let paint = quad.bounds.map(|value| px(value.0 / scale));
            (paint.size.width - save.size.width).abs() <= px(1.)
                && (paint.size.height - save.size.height).abs() <= px(1.)
                && paint.contains(&save.center())
                && quad
                    .background
                    .as_solid()
                    .is_some_and(|color| color.a == 1.)
        }),
        "Save image should have an opaque fill"
    );
}

#[gpui_kit::test]
fn narrow_gif_preview_keeps_solid_save_controls_in_light_and_dark(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            let mut page = RoomHistoryPage::default();
            page.timeline.messages.push(
                Message::new("$animated", "Maya", "09:57", "synthetic.gif").with_attachment(
                    AttachmentInfo::new("synthetic.gif", None).with_kind(AttachmentKind::Image),
                ),
            );
            Ok(page)
        }),
    ));
    for _ in 0..2 {
        source
            .downloads
            .borrow_mut()
            .push_back(Box::pin(async { Ok(giphy::animated_gif()) }));
    }
    let window = open_restored_workspace(cx, source);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(360.), px(570.)));
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| Theme::change(mode, None, cx));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("preview-attachment-$animated", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(350));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_image_preview_footer(window);
            for _ in 0..12 {
                if window.find("save-previewed-attachment").focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
            }
            assert_eq!(
                window.find("save-previewed-attachment").focused(),
                Some(true)
            );
            window.press("tab", cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("close-attachment-preview").focused(),
                Some(true)
            );
            window.press("space", cx);
            window.render_frame(cx);
            assert!(window.try_find("attachment-image-preview").is_none());
        })
        .unwrap();
        cx.executor().advance_clock(Duration::from_millis(350));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("attachment-preview-actions").is_none());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn inline_thumbnails_cancel_on_room_switch_and_show_missing_keys_without_hiding_save(
    cx: &mut TestAppContext,
) {
    let studio = "!studio:example.org";
    let other = "!other:example.org";
    let adapter = room_requests([Box::pin(async move {
        Ok(vec![
            joined_channel(),
            Room::new(other, "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    for (room, event) in [(studio, "$first-image"), (other, "$second-image")] {
        let file = AttachmentInfo::new("synthetic.png", Some(128)).with_kind(AttachmentKind::Image);
        let mut page = RoomHistoryPage::default();
        page.timeline.messages.push(
            Message::new(event, "@bob:example.org", "09:12", "synthetic.png").with_attachment(file),
        );
        adapter
            .history
            .borrow_mut()
            .push_back((room, Box::pin(async move { Ok(page) })));
    }
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    adapter
        .downloads
        .borrow_mut()
        .push_back(Box::pin(async move {
            let _signal = signal;
            pending().await
        }));
    adapter.downloads.borrow_mut().push_back(Box::pin(async {
        Err(DownloadAttachmentError::MissingKeys)
    }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("attachment-thumbnail-status").label(),
            Some("Loading image…"),
        );
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("preview-attachment-$first-image").is_none());
        let status = window.find("attachment-thumbnail-status");
        assert_eq!(
            status.label(),
            Some("Recover this Matrix account's history to access the encrypted attachment."),
        );
        assert!(window.try_find("save-attachment-$second-image").is_some());
        let frame = window.find("attachment-thumbnail").bounds();
        let bounds = status.bounds();
        assert_eq!(
            window.find("inline-image-attachment").bounds().size.height,
            px(160.)
        );
        window.find("attachment-card");
        assert!(bounds.left() >= frame.left() && bounds.right() <= frame.right());
        assert!(
            bounds.size.height > px(24.),
            "long status text wraps onto multiple lines"
        );
    })
    .unwrap();
    assert!(cancelled.get());
    assert_eq!(adapter.downloaded.borrow().len(), 2);
}

#[gpui_kit::test]
fn saves_an_attachment_only_after_choosing_a_destination_and_retries(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![
                        Message::new("$file", "@bob:example.org", "09:12", "handoff.txt")
                            .with_attachment(AttachmentInfo::new("handoff.txt", Some(17))),
                    ],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let results: [DownloadAttachmentFuture; 2] = [
        Box::pin(async { Err(DownloadAttachmentError::RequestFailed) }),
        Box::pin(async { Ok(b"Synthetic handoff".to_vec()) }),
    ];
    adapter.downloads.borrow_mut().extend(results);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(adapter.downloaded.borrow().is_empty());
    let save_id = "save-attachment-$file";
    for _ in 0..24 {
        let reached = cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                if window.find(save_id).focused() == Some(true) {
                    window.press("enter", cx);
                    true
                } else {
                    window.press("tab", cx);
                    false
                }
            })
            .unwrap();
        cx.run_until_parked();
        if reached {
            break;
        }
    }
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert!(adapter.downloaded.borrow().is_empty());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("saved.txt");
    for retry in [false, true] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.try_find("attachment-download-failed").is_some(),
                retry
            );
            window.click(save_id, cx);
        })
        .unwrap();
        assert!(cx.did_prompt_for_new_path());
        assert!(!path.exists());
        cx.simulate_new_path_selection(|_| Some(path.clone()));
        cx.run_until_parked();
    }
    assert_eq!(std::fs::read(path).unwrap(), b"Synthetic handoff");
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    adapter
        .downloads
        .borrow_mut()
        .push_back(Box::pin(async move {
            let _signal = signal;
            pending().await
        }));
    let stale = directory.path().join("stale.txt");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(save_id, cx);
    })
    .unwrap();
    cx.simulate_new_path_selection(|_| Some(stale.clone()));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    assert!(!stale.exists());
    let downloaded = adapter.downloaded.borrow();
    assert_eq!(downloaded.len(), 3);
    assert_eq!(
        downloaded[0],
        ("!studio:example.org".into(), "$file".into())
    );
    assert_eq!(downloaded[0], downloaded[1]);
    assert_eq!(downloaded[0], downloaded[2]);
}

#[gpui_kit::test]
fn sent_acknowledgement_stays_with_its_channel_and_preserves_the_next_draft(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    let acknowledged = Message::new(
        "$sent",
        "@alice:example.org",
        "Just now",
        "Sent from studio",
    );
    let server_history = acknowledged.clone();
    let histories: [(&str, RoomHistoryFuture); 3] = [
        (
            "!studio:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: Vec::new(),
                        has_unavailable_encrypted_events: false,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            "!other:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: Vec::new(),
                        has_unavailable_encrypted_events: false,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            "!studio:example.org",
            Box::pin(async move {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: vec![server_history],
                        has_unavailable_encrypted_events: false,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
    ];
    adapter.history.borrow_mut().extend(histories);
    let release = Rc::new(Cell::new(false));
    let wait = Rc::new(Cell::<Option<std::task::Waker>>::new(None));
    adapter
        .sends
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn({
            let release = release.clone();
            let wait = wait.clone();
            move |cx| {
                if release.get() {
                    std::task::Poll::Ready(Ok(acknowledged.clone()))
                } else {
                    wait.set(Some(cx.waker().clone()));
                    std::task::Poll::Pending
                }
            }
        })));
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .expect("open the first channel");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .expect("composer id")
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Sent from studio", cx);
        window.press("enter", cx);
    })
    .expect("submit the studio draft");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .expect("switch channels while delivery is pending");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #other")
            .path()
            .last()
            .expect("composer id")
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Keep this draft", cx);
        assert_eq!(
            window.find_by_label("Message #other").value(),
            Some("Keep this draft")
        );
    })
    .expect("edit a draft in the other channel");
    cx.run_until_parked();
    release.set(true);
    wait.take().expect("delivery clock waiter").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #other").value(),
            Some("Keep this draft")
        );
        assert!(window.find_all(("message-content", 0usize)).is_empty());
        window.click(("room", 0usize), cx);
    })
    .expect("the acknowledgement never affects the other room");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Message #studio").value(), Some(""));
        assert_eq!(window.find_all(("message-content", 0usize)).len(), 1);
        assert!(window.find_all(("message-content", 1usize)).is_empty());
    })
    .expect("reconcile the acknowledgement with the server echo");
}

#[gpui_kit::test]
fn detailed_message_metadata_remains_available_with_a_compact_header(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let timestamp =
        matrix_workspace_core::MessageTimestamp::new("2026-12-03 09:12 UTC".into(), "09:12".into());
    let mut message = Message::new("$metadata", "@bob:example.org", timestamp, "Peer message")
        .with_formatted_body(FormattedMessageBody::from_html(
            r#"<p>Peer message: <a href="https://example.test/guide">guide</a>
            <a href="javascript:ignored">unsafe</a></p>"#,
        ));
    message.set_display_name(Some("Bob from Design"));
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async move {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![message],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let details = window.find("message-details");
        assert_eq!(
            details.label(),
            Some("Message details · 2026-12-03 09:12 UTC")
        );
        assert!(details.bounds().size.width < px(60.));
        window.click("message-details", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Message details").len(), 1);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for _ in 0..24 {
            if window.find("message-details").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("message-details").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Message details").len(), 1);
        assert!(window.find_all_by_label("javascript:ignored").is_empty());
        window.press("down", cx);
        assert_eq!(
            window
                .find_by_label("https://example.test/guide")
                .selected(),
            Some(true),
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn formatted_list_leaves_normal_spacing_before_the_next_message(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut html = String::from("<ul>\n");
    for _ in 0..8 {
        html.push_str("  <li><p><strong>Fixture update</strong> covers the work scheduled for the next sprint and the checks we plan to finish this week.</p></li>\n");
    }
    html.push_str("  <li><p>Last fixture item.</p></li>\n</ul>");
    let messages = vec![
        Message::new("$formatted", "Maya", "10:24", "Fixture updates")
            .with_formatted_body(FormattedMessageBody::from_html(&html)),
        Message::new("$next", "Jordan", "10:25", "Next fixture message."),
    ];
    let presentation = WorkspacePresentation::new(
        WorkspaceSnapshot::new(
            "Fixture workspace",
            vec![Room::new("fixture", "fixture", "", 0, messages)],
            Some("fixture".into()),
        )
        .unwrap(),
    );
    let window = open_test_workspace(
        cx,
        1180.,
        presentation,
        Rc::new(TestAppearanceStore::default()),
    );
    for width in [1180., 620., 1180.] {
        cx.simulate_window_resize(window, size(px(width), px(1020.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let bottom = gpui_kit::base::test_support::texts(window)
                .into_iter()
                .find(|text| text.text() == "Last fixture item." && text.visible())
                .expect("last list item should be painted")
                .bounds()
                .bottom();
            let following = window.find(("message-content", 1usize)).bounds().top();
            let gap = following - bottom;
            assert!(
                gap >= px(0.) && gap <= px(24.),
                "gap at width {width}: {gap:?}"
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn formatted_headings_and_lists_end_above_the_next_message(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut html = String::new();
    for team in ["Design", "Documentation", "Operations"] {
        html.push_str(&format!("<h2>{team}</h2><h3>Last week</h3><ul>"));
        html.push_str(
            "<li><strong>Drafted</strong> the example workflow.</li><li>Reviewed notes.</li></ul>",
        );
        html.push_str("<h3>This week</h3><ul><li>Check each supported layout against the fixture, including wrapped phrases and compact windows.</li><li>Confirm the next revision.</li></ul>");
    }
    html.push_str("<ul><li>Last synthetic bullet.</li></ul>");
    let presentation = WorkspacePresentation::new(
        WorkspaceSnapshot::new(
            "Fixture workspace",
            vec![Room::new(
                "fixture",
                "fixture",
                "",
                0,
                vec![
                    Message::new("$formatted", "Maya", "10:24", "Fixture updates")
                        .with_formatted_body(FormattedMessageBody::from_html(&html)),
                    Message::new("$next", "Jordan", "10:25", "Next fixture message."),
                ],
            )],
            Some("fixture".into()),
        )
        .unwrap(),
    );
    let window = open_test_workspace(
        cx,
        1180.,
        presentation,
        Rc::new(TestAppearanceStore::default()),
    );
    for width in [1180., 620., 1180.] {
        cx.simulate_window_resize(window, size(px(width), px(1420.)));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let last_bullet = gpui_kit::base::test_support::texts(window)
                .into_iter()
                .find(|text| text.text() == "Last synthetic bullet.")
                .expect("last list item should be painted");
            let bottom = last_bullet.bounds().bottom();
            let following = window.find(("message-content", 1usize)).bounds().top();
            let gap = following - bottom;
            assert!(
                gap >= px(0.) && gap <= px(24.),
                "gap at width {width}: {gap:?}"
            );
            assert!(last_bullet.visible());
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn formatted_code_keeps_its_width_and_copies_the_full_block(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for (width, appearance) in [
        (1180., AppearancePreference::Light),
        (620., AppearancePreference::Light),
        (1180., AppearancePreference::Dark),
        (620., AppearancePreference::Dark),
    ] {
        let window = open_test_workspace(
            cx,
            width,
            demo_presentation(),
            Rc::new(TestAppearanceStore {
                preference: Cell::new(appearance),
                ..Default::default()
            }),
        );
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                cx.theme().is_dark(),
                appearance == AppearancePreference::Dark
            );
            if width == 620. {
                window.click("open-channel-navigation", cx);
                window.render_frame(cx);
            }
            let room = window
                .find_by_label("Open #engineering")
                .path()
                .last()
                .unwrap()
                .clone();
            window.click(room, cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let body = window.find(("message-content", 0usize)).bounds();
            let copy = window.find_all_by_label("Copy code");
            assert_eq!(copy.len(), 2);
            assert!(copy[0].bounds().right() <= body.right());
            window.click_at(
                ("message-content", 0usize),
                copy[0].bounds().center() - body.origin,
                cx,
            );
            let code_bounds = |window: &gpui_kit::Window| {
                gpui_kit::base::test_support::texts(window)
                    .into_iter()
                    .find(|text| text.text().starts_with("let status = release_checklist."))
                    .unwrap()
                    .bounds()
            };
            let before = code_bounds(window);
            window.dispatch_event(
                ScrollEvent {
                    position: point(before.left() + px(16.), before.top() + px(8.)),
                    delta: ScrollDelta::Pixels(point(px(-200.), px(0.))),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            let after = code_bounds(window);
            assert!(
                after.left() < before.left(),
                "long code should scroll horizontally"
            );
            assert_eq!(
                after.top(),
                before.top(),
                "code scrolling must not move the timeline"
            );
        })
        .unwrap();
        cx.run_until_parked();
        let clipboard = cx
            .update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .unwrap();
        assert!(clipboard.starts_with("let status = release_checklist."));
        assert!(clipboard.contains("assert!(status.ready());"));
    }
}

#[gpui_kit::test]
fn emoji_reactions_group_peers_retry_and_remove_only_the_active_accounts_event(
    cx: &mut TestAppContext,
) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let emoji = "✅";
    let target = "$post";
    let reaction = |event: &str, sender: &str| {
        MessageReaction::new(event.into(), target.into(), sender.into(), emoji.into()).unwrap()
    };
    let mut peer = reaction("$peer-reaction", "@bob:example.org");
    peer.set_display_name(Some("Bob Chen"));
    let mine = reaction("$my-reaction", "@alice:example.org");
    let mine_again = reaction("$my-next-reaction", "@alice:example.org");
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async move {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![Message::new(
                        target,
                        "@bob:example.org",
                        "09:12",
                        "Original peer message",
                    )],
                    reactions: vec![peer],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    adapter
        .reactions
        .borrow_mut()
        .push_back(Box::pin(async { Err(ReactionError::RequestFailed) }));
    adapter
        .reactions
        .borrow_mut()
        .push_back(Box::pin(async move { Ok(mine) }));
    adapter
        .reactions
        .borrow_mut()
        .push_back(Box::pin(async move { Ok(mine_again) }));
    adapter
        .deletions
        .borrow_mut()
        .push_back(Box::pin(async { Ok(()) }));
    adapter
        .deletions
        .borrow_mut()
        .push_back(Box::pin(async { Ok(()) }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    let reaction_id = format!("reaction-{target}-{emoji}");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(reaction_id.clone()).label(),
            Some("✅ · 1 · Add your reaction · Bob Chen")
        );
        let body = window.find(("message-content", 0usize)).bounds();
        window.hover(("message-content", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(window.find(("message-content", 0usize)).bounds(), body);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("quick-reaction-$post-✅").is_none());
        for _ in 0..24 {
            if window.find("message-react-$post").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find("message-react-$post").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.click("reaction-choice-Check mark", cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(reaction_id.clone()).label(),
            Some("✅ · 1 · Add your reaction · Bob Chen")
        );
        window.click("retry-reaction", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("retry-reaction").is_none());
        assert_eq!(
            window.find(reaction_id.clone()).label(),
            Some("✅ · 2 · Remove your reaction · alice, Bob Chen")
        );
        window.click(reaction_id.clone(), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(reaction_id.clone()).label(),
            Some("✅ · 1 · Add your reaction · Bob Chen")
        );
        window.click("quick-reaction-$post-✅", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(reaction_id.clone()).label(),
            Some("✅ · 2 · Remove your reaction · alice, Bob Chen")
        );
        window.click("quick-reaction-$post-✅", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(reaction_id).label(),
            Some("✅ · 1 · Add your reaction · Bob Chen")
        );
    })
    .unwrap();
    let sent = adapter.reacted.borrow();
    assert_eq!(sent.len(), 3);
    assert_eq!(sent[0].transaction_id(), sent[1].transaction_id());
    assert_ne!(sent[1].transaction_id(), sent[2].transaction_id());
    assert_eq!(sent[0].target_id(), target);
    assert_eq!(sent[0].key(), emoji);
    let deleted = adapter.deleted.borrow();
    assert_eq!(deleted.len(), 2);
    assert_eq!(deleted[0].target_id, "$my-reaction");
    assert_eq!(deleted[1].target_id, "$my-next-reaction");
}

#[gpui_kit::test]
fn replies_keep_their_draft_context_and_jump_to_the_original_message(cx: &mut TestAppContext) {
    let studio = "!studio:example.org";
    let engineering = "!engineering:example.org";
    let adapter = room_requests([Box::pin(async move {
        Ok(vec![
            joined_channel(),
            Room::new(engineering, "engineering", "Build status", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    for room in [studio, engineering, studio] {
        adapter.history.borrow_mut().push_back((
            room,
            Box::pin(async move {
                let mut page = RoomHistoryPage::default();
                if room == studio {
                    page.timeline.messages.push(Message::new(
                        "$peer",
                        "@bob:example.org",
                        "09:12",
                        "Original peer message",
                    ));
                }
                Ok(page)
            }),
        ));
    }
    adapter
        .sends
        .borrow_mut()
        .push_back(Box::pin(async { Err(SendTextError::RequestFailed) }));
    adapter.sends.borrow_mut().push_back(Box::pin(async {
        Ok(
            Message::new("$reply", "@alice:example.org", "09:14", "My draft reply")
                .replying_to(Some("$peer".into())),
        )
    }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    let reference = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.click("message-reply-$peer", cx);
    };
    cx.update_window(window, |_, window, cx| reference(window, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").focused(),
            Some(true)
        );
        window.input("My draft reply", cx);
        window.click("cancel-reply-reference", cx);
        window.render_frame(cx);
        assert!(window.try_find("cancel-reply-reference").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("My draft reply")
        );
        reference(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 1usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cancel-reply-reference").is_none());
        assert_eq!(
            window.find_by_label("Message #engineering").value(),
            Some("")
        );
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cancel-reply-reference").is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("My draft reply")
        );
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-send-failed").is_some());
        assert!(window.try_find("cancel-reply-reference").is_some());
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cancel-reply-reference").is_none());
        assert!(window.try_find("composer-send-failed").is_none());
        assert_eq!(window.find_by_label("Message #studio").value(), Some(""));
        window.click("reply-reference-$reply", cx);
        window.render_frame(cx);
        assert_eq!(window.find("timeline").focused(), Some(true));
        assert!(window.try_find(("message-content", 0usize)).is_some());
    })
    .unwrap();
    let requests = adapter.sent.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].draft().reply_to.as_deref(), Some("$peer"));
    assert_eq!(requests[0].transaction_id(), requests[1].transaction_id());
}

#[gpui_kit::test]
fn narrow_reply_cards_show_sanitized_context_and_do_not_link_missing_targets(
    cx: &mut TestAppContext,
) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let reply = |id, target: &str| {
        Message::new(id, "@alice:example.org", "09:14", "Synthetic reply")
            .replying_to(Some(target.into()))
    };
    let mut loaded = Message::new("$loaded", "@bob:example.org", "09:12", "**Safe excerpt**")
        .with_formatted_body(FormattedMessageBody::from_html(
            "<mx-reply>Unrelated fallback</mx-reply><p><strong>Safe excerpt</strong></p>",
        ));
    loaded.set_display_name(Some("Bob Chen"));
    let mut page = RoomHistoryPage::default();
    page.timeline.messages = vec![
        loaded,
        Message::new(
            "$deleted",
            "@bob:example.org",
            "09:12",
            "Do not repeat this",
        ),
        reply("$shown", "$loaded"),
        reply("$gone", "$deleted"),
        reply("$unavailable", "$older"),
    ];
    page.timeline.redactions = vec!["$deleted".into()];
    adapter
        .history
        .borrow_mut()
        .push_back(("!studio:example.org", Box::pin(async move { Ok(page) })));
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("reply-reference-$shown").label(),
            Some("Jump to original message · Reply to Bob Chen · Safe excerpt"),
        );
        assert!(window.try_find("reply-reference-$gone").is_none());
        assert!(window.try_find("reply-reference-$unavailable").is_none());
        assert_eq!(
            window.find_all_by_label("Original message deleted").len(),
            1
        );
        assert_eq!(
            window
                .find_all_by_label("Original message unavailable")
                .len(),
            1
        );
        window.click("message-reply-$loaded", cx);
        assert_eq!(
            window.find_by_label("Message #studio").focused(),
            Some(true)
        );
        assert_eq!(
            window
                .find_all_by_label("Reply to Bob Chen · Safe excerpt")
                .len(),
            2
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn confirms_message_deletion_and_can_retry_without_hiding_an_unremoved_message(
    cx: &mut TestAppContext,
) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![
                        Message::new(
                            "$own",
                            "@alice:example.org",
                            "09:12",
                            "Keep until confirmed",
                        ),
                        Message::new("$peer", "@bob:example.org", "09:13", "Other message"),
                    ],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    adapter
        .deletions
        .borrow_mut()
        .push_back(Box::pin(async { Err(RedactMessageError::RequestFailed) }));
    adapter
        .deletions
        .borrow_mut()
        .push_back(Box::pin(async { Ok(()) }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    let open = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.click("message-actions-$own", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    };
    cx.update_window(window, |_, window, cx| open(window, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("cancel-message-deletion").focused(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("delete-message-dialog").is_none());
        assert!(window.try_find("message-actions-$own").is_some());
        open(window, cx);
    })
    .unwrap();
    assert!(adapter.deleted.borrow().is_empty());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.click("confirm-message-deletion", cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("delete-message-error").label(),
            Some("Couldn’t delete the message. Try again.")
        );
        assert!(window.try_find("message-actions-$own").is_some());
        window.click("confirm-message-deletion", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("delete-message-dialog").is_none());
        assert!(window.try_find("message-actions-$own").is_none());
        assert_eq!(mounted_message_indices(window, 3), [0, 1]);
    })
    .unwrap();
    let requests = adapter.deleted.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].target_id, "$own");
    assert_eq!(requests[0].transaction_id(), requests[1].transaction_id());
}

#[gpui_kit::test]
fn edits_own_messages_and_keeps_drafts_and_edit_text_on_retry(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![
                        Message::new(
                            "$own",
                            "@alice:example.org",
                            "09:12",
                            "Original fixture message",
                        ),
                        Message::new("$peer", "@bob:example.org", "09:13", "Peer fixture message"),
                    ],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    adapter
        .edits
        .borrow_mut()
        .push_back(Box::pin(async { Err(EditMessageError::RequestFailed) }));
    adapter.edits.borrow_mut().push_back(Box::pin(async {
        Ok(MessageEdit {
            event_id: "$edit".into(),
            target_id: "$own".into(),
            sender: "@alice:example.org".into(),
            origin_millis: 140,
            body: "Updated fixture message".into(),
            formatted: None,
        })
    }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    let open_editor = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.render_frame(cx);
        window.click("message-actions-$own", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    };
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Unsent channel draft", cx);
        open_editor(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Edited message").focused(), Some(true));
        assert_eq!(
            window.find_by_label("Edited message").value(),
            Some("Original fixture message")
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("edit-message-dialog").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent channel draft")
        );
        open_editor(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("Updated fixture message", cx);
        window.click("save-message-edit", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edit-message-error").is_some());
        assert_eq!(
            window.find_by_label("Edited message").value(),
            Some("Updated fixture message")
        );
        window.click("save-message-edit", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edit-message-dialog").is_none());
        assert_eq!(mounted_message_indices(window, 3), [0, 1]);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent channel draft")
        );
        open_editor(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Edited message").value(),
            Some("Updated fixture message")
        );
    })
    .unwrap();
    let requests = adapter.edited.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].target_id(), "$own");
    assert_eq!(requests[0].text().body(), "Updated fixture message");
    assert_eq!(
        requests[0].text().transaction_id(),
        requests[1].text().transaction_id()
    );
}

#[gpui_kit::test]
fn closes_a_pending_edit_and_keeps_the_draft_when_the_room_disappears(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![Message::new(
                        "$own",
                        "@alice:example.org",
                        "09:12",
                        "Original",
                    )],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    adapter.edits.borrow_mut().push_back(Box::pin(async move {
        let _signal = signal;
        pending().await
    }));
    let queue_directory = |directory| {
        let release = Rc::new(Cell::new(false));
        let wake = Rc::new(Cell::new(None::<Waker>));
        let ready = release.clone();
        let waiting = wake.clone();
        let mut directory = Some(directory);
        adapter
            .updates
            .borrow_mut()
            .push_back(Box::pin(poll_fn(move |cx| {
                if ready.get() {
                    Poll::Ready(Ok(RoomSyncBatch {
                        directory: directory.take(),
                        ..RoomSyncBatch::default()
                    }))
                } else {
                    waiting.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })));
        (release, wake)
    };
    let (departed, wake_departure) = queue_directory(RoomDirectory::default());
    let (rejoined, wake_rejoin) = queue_directory(RoomDirectory {
        joined: vec![joined_channel()],
        ..RoomDirectory::default()
    });
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .expect("composer id")
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Unsent studio draft", cx);
        window.click("message-actions-$own", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.input("Updated ", cx);
        window.click("save-message-edit", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("edit-message-dialog").is_some());
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!cancelled.get());
    departed.set(true);
    wake_departure.take().expect("sync is waiting").wake();
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edit-message-dialog").is_none());
        assert!(window.try_find("message-actions-$own").is_none());
    })
    .unwrap();

    rejoined.set(true);
    wake_rejoin.take().expect("sync is waiting").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent studio draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn earlier_history_retries_deduplicates_and_preserves_the_visible_row(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let room = "!studio:example.org";
    let first = history_fixture_page(30..60, Some("before-30"));
    let mut overlapping = history_fixture_page(24..31, Some("before-24"));
    overlapping.timeline.messages[0] = history_fixture_message(24).with_formatted_body(
        FormattedMessageBody::from_html(
            "<ul>\n  <li><p><strong>Earlier</strong> update.</p></li>\n  <li>Decision and next steps.</li>\n</ul>",
        ),
    );
    overlapping
        .timeline
        .messages
        .insert(2, history_fixture_message(25));
    let waiting = Rc::new(Cell::new(None));
    let released = Rc::new(Cell::new(false));
    let read = waiting.clone();
    let ready = released.clone();
    let mut page = Some(overlapping);
    let runs: [(&str, RoomHistoryFuture); 5] = [
        (room, Box::pin(async move { Ok(first) })),
        (
            room,
            Box::pin(async { Err(RoomHistoryError::RequestFailed) }),
        ),
        (
            room,
            Box::pin(std::future::poll_fn(move |cx| {
                if ready.get() {
                    Poll::Ready(Ok(page.take().expect("return this page once")))
                } else {
                    read.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })),
        ),
        (
            room,
            Box::pin(async { Ok(history_fixture_page(24..25, Some("before-12"))) }),
        ),
        (
            room,
            Box::pin(async { Ok(history_fixture_page(0..24, None)) }),
        ),
    ];
    adapter.history.borrow_mut().extend(runs);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 29usize)).is_some());
        window.scroll(
            "timeline",
            ScrollDelta::Pixels(point(px(0.), px(2500.))),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    let original_top = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let top = window.find(("message-content", 0usize)).bounds().top();
            window.click("retry-earlier-history", cx);
            window.render_frame(cx);
            assert!(window.try_find("earlier-history-loading").is_some());
            assert_eq!(window.find("timeline").focused(), Some(true));
            window.press("pageup", cx);
            top
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(adapter.requested_history.borrow().len(), 3);

    released.set(true);
    waiting.take().expect("retry is waiting").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let anchored = window.find(("message-content", 6usize)).bounds().top();
        assert_eq!(anchored, original_top);
        assert_eq!(window.find("timeline").focused(), Some(true));
        window.press("home", cx);
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 0usize)).is_some());
        window.click("load-earlier-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 0usize)).is_some());
        window.click("load-earlier-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 24usize)).is_some());
        window.press("home", cx);
        window.render_frame(cx);
        assert!(window.try_find("earlier-history-end").is_some());
        assert!(window.try_find(("message-content", 0usize)).is_some());
    })
    .unwrap();
    let positions = adapter.requested_history.borrow();
    assert_eq!(
        positions
            .iter()
            .map(|(_, request)| request.clone())
            .collect::<Vec<_>>(),
        [
            RoomHistoryRequest::Recent,
            RoomHistoryRequest::Before("before-30".into()),
            RoomHistoryRequest::Before("before-30".into()),
            RoomHistoryRequest::Before("before-24".into()),
            RoomHistoryRequest::Before("before-12".into()),
        ]
    );
}

#[gpui_kit::test]
fn switching_rooms_and_signing_out_drop_earlier_history_requests(cx: &mut TestAppContext) {
    let studio = "!studio:example.org";
    let engineering = "!engineering:example.org";
    let adapter = room_requests([Box::pin(async move {
        Ok(vec![
            joined_channel(),
            Room::new(engineering, "engineering", "Build status", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    let switch_room = Rc::new(Cell::new(false));
    let sign_out = Rc::new(Cell::new(false));
    for (room, cancellation) in [(studio, &switch_room), (engineering, &sign_out)] {
        let signal = DropSignal(cancellation.clone());
        let mut requests = adapter.history.borrow_mut();
        requests.push_back((
            room,
            Box::pin(async { Ok(history_fixture_page(30..60, Some("older"))) }),
        ));
        requests.push_back((
            room,
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
        ));
    }
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    for (index, cancelled) in [(0usize, &switch_room), (1usize, &sign_out)] {
        cx.update_window(window, |_, window, cx| window.click(("room", index), cx))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.scroll(
                "timeline",
                ScrollDelta::Pixels(point(px(0.), px(2500.))),
                cx,
            );
            window.render_frame(cx);
            assert!(window.try_find("earlier-history-loading").is_some());
        })
        .unwrap();
        cx.run_until_parked();
        assert!(!cancelled.get());
    }
    assert!(switch_room.get());
    cx.update_window(window, |_, window, cx| {
        choose_account_action("Sign out", window, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(sign_out.get());
}

#[gpui_kit::test]
fn a_sync_gap_discards_retained_history_for_the_affected_room(cx: &mut TestAppContext) {
    let studio = "!studio:example.org";
    let other = "!other:example.org";
    let adapter = room_requests([Box::pin(async move {
        Ok(vec![
            joined_channel(),
            Room::new(other, "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().extend([
        (
            studio,
            Box::pin(async { Ok(history_fixture_page(0..3, None)) }) as RoomHistoryFuture,
        ),
        (
            other,
            Box::pin(async { Ok(history_fixture_page(10..13, None)) }),
        ),
        (
            studio,
            Box::pin(async { Ok(history_fixture_page(30..33, Some("before-30"))) }),
        ),
    ]);
    let released = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    let ready = released.clone();
    let waiter = waiting.clone();
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(poll_fn(move |cx| {
            if ready.get() {
                Poll::Ready(Ok(RoomSyncBatch {
                    history_gaps: vec![studio.into()],
                    ..RoomSyncBatch::default()
                }))
            } else {
                waiter.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        })));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    for index in [0usize, 1] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(("room", index), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    released.set(true);
    waiting.take().expect("sync is waiting for its gap").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(adapter.requested_history.borrow().len(), 3);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let painted = gpui_kit::base::test_support::texts(window);
        assert!(
            painted
                .iter()
                .any(|text| text.text().starts_with("History entry 30"))
        );
        assert!(
            painted
                .iter()
                .all(|text| !text.text().starts_with("History entry 0"))
        );
    })
    .unwrap();
}

fn history_fixture_page(
    indices: std::ops::Range<usize>,
    previous: Option<&str>,
) -> RoomHistoryPage {
    RoomHistoryPage {
        source: MatrixDataSource::Homeserver,
        timeline: RoomTimeline {
            messages: indices.map(history_fixture_message).collect(),
            ..RoomTimeline::default()
        },
        previous: previous.map(str::to_owned),
    }
}

fn history_fixture_message(index: usize) -> Message {
    let body = if index.is_multiple_of(3) {
        format!("History entry {index}\nMore context on the next line")
    } else {
        format!("History entry {index}")
    };
    Message::new(format!("$history-entry-{index}"), "Fixture", "09:12", body)
}

#[gpui_kit::test]
fn live_messages_follow_the_bottom_and_preserve_earlier_reading_position(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let message = |index| Message::new(format!("$message-{index}"), "Fixture", "09:12", "Hello");
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async move {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: (0..45).map(message).collect(),
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let visible_updates = [vec![message(44), message(45)], vec![message(46)]];
    let released = Rc::new(Cell::new(0));
    let waiting = Rc::new(Cell::new(None));
    for (index, messages) in visible_updates.into_iter().enumerate() {
        let released = released.clone();
        let waiting = waiting.clone();
        let mut batch = Some(vec![RoomTimelineUpdate {
            room_id: "!studio:example.org".into(),
            timeline: RoomTimeline {
                messages,
                ..RoomTimeline::default()
            },
        }]);
        adapter
            .updates
            .borrow_mut()
            .push_back(Box::pin(std::future::poll_fn(move |cx| {
                if released.get() > index {
                    Poll::Ready(Ok(RoomSyncBatch {
                        timelines: batch.take().expect("deliver the batch once"),
                        ..RoomSyncBatch::default()
                    }))
                } else {
                    waiting.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })));
    }

    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .expect("open channel");
    cx.run_until_parked();
    let before = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find(("message-content", 44usize)).is_some());
            window.scroll(
                "timeline",
                ScrollDelta::Pixels(point(px(0.), px(25_000.))),
                cx,
            );
            window.render_frame(cx);
            let visible = mounted_message_indices(window, 45);
            assert!(visible.contains(&0));
            open_conversation_details(window, cx);
            window.render_frame(cx);
            assert!(window.try_find("timeline").is_none());
            window.click("conversation-messages-tab", cx);
            window.render_frame(cx);
            assert_eq!(mounted_message_indices(window, 45), visible);
            visible
        })
        .expect("read earlier messages");

    released.set(1);
    waiting
        .take()
        .expect("sync is waiting for its first batch")
        .wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(mounted_message_indices(window, 47), before);
        window.scroll(
            "timeline",
            ScrollDelta::Pixels(point(px(0.), px(-25_000.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 45usize)).is_some());
        assert!(window.try_find(("message-content", 46usize)).is_none());
    })
    .expect("apply one new row and preserve scroll");

    released.set(2);
    waiting
        .take()
        .expect("sync is waiting for its next batch")
        .wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(("message-content", 46usize)).is_some());
        assert!(window.try_find(("message-content", 47usize)).is_none());
    })
    .expect("follow new messages when at the bottom");
}

#[gpui_kit::test]
fn reconnects_with_the_draft_and_cancels_live_sync_on_sign_out(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    let updates: [RoomSyncFuture; 4] = [
        Box::pin(async { Err(RoomSyncError::Unavailable) }),
        Box::pin(async { Err(RoomSyncError::StorageUnavailable) }),
        Box::pin(async { Ok(RoomSyncBatch::default()) }),
        Box::pin(async move {
            let _signal = signal;
            pending().await
        }),
    ];
    adapter.updates.borrow_mut().extend(updates);
    let window = open_restored_workspace(cx, adapter);
    let offline = ("status-banner", WorkspaceStatus::Offline as usize);
    let storage_unavailable = (
        "status-banner",
        WorkspaceStatus::StorageUnavailable as usize,
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(offline).is_some());
        window.click(("room", 0usize), cx);
    })
    .expect("open the channel while reconnecting");
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Keep this draft offline", cx);
    })
    .expect("write a draft offline");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(offline).is_none());
        assert!(window.try_find(storage_unavailable).is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft offline")
        );
    })
    .expect("show local storage failure while preserving the conversation");
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(offline).is_none());
        assert!(window.try_find(storage_unavailable).is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft offline")
        );
        assert!(!cancelled.get());
        choose_account_action("Sign out", window, cx);
    })
    .expect("show connectivity again and keep the draft until sign-out");
    cx.run_until_parked();
    assert!(cancelled.get());
}

#[gpui_kit::test]
fn keyboard_opens_a_joined_direct_conversation_without_a_channel_prefix(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            Room::new("!maya:example.org", "Maya Chen", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Direct),
            joined_channel(),
        ])
    }) as FixtureRoomListFuture]);
    for room in ["!studio:example.org", "!maya:example.org"] {
        adapter
            .history
            .borrow_mut()
            .push_back((room, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("direct-messages-section").is_some());
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        assert_eq!(
            window.find_by_label("Direct message actions").focused(),
            Some(true)
        );
        window.press("tab", cx);
        assert_eq!(window.find_by_label("Open Maya Chen").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Message Maya Chen").value(), Some(""));
        assert!(window.find_all_by_label("Message #Maya Chen").is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn conversation_finder_uses_local_results_and_preserves_a_draft(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!person:example.org", "Shared Person", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Direct),
            Room::new("!group:example.org", "Shared Project", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Group),
            Room::new("!namesake:example.org", "Shared Person", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    for room in [
        "!studio:example.org",
        "!group:example.org",
        "!person:example.org",
        "!studio:example.org",
    ] {
        adapter
            .history
            .borrow_mut()
            .push_back((room, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Keep this conversation draft", cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-k"
            } else {
                "ctrl-k"
            },
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("workspace-conversation-finder").is_some());
        assert_eq!(
            window
                .find_by_label("Search channels, DMs and groups")
                .focused(),
            Some(true),
        );
        window.input("missing", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_by_label("Search channels, DMs and groups")
                .value(),
            Some("missing"),
        );
        assert!(window.try_find("conversation-finder-empty").is_some());
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("SHARED", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Open Shared Person, DM").len(), 1);
        assert_eq!(
            window.find_all_by_label("Open Shared Project, Group").len(),
            1
        );
        window.find_by_label("Open #Shared Person, Channel");
        assert!(window.try_find("conversation-finder-empty").is_none());
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("workspace-conversation-finder").is_none());
        assert_eq!(
            window.find_by_label("Message Shared Project").focused(),
            Some(true)
        );
        window.click("rail-dms", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("workspace-conversation-search").label(),
            Some("Find a DM")
        );
        window.click("workspace-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_by_label("Search direct messages and groups")
                .focused(),
            Some(true),
        );
        window.find_by_label("Open Shared Person, DM");
        window.find_by_label("Open Shared Project, Group");
        assert!(
            window
                .find_all_by_label("Open #Shared Person, Channel")
                .is_empty()
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("workspace-conversation-finder").is_none());
        assert_eq!(
            window.find("workspace-conversation-search").focused(),
            Some(true)
        );
    })
    .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("top-bar-conversation-search", cx);
        window.render_frame(cx);
        window.find_by_label("Search channels, DMs and groups");
        window.find_by_label("Open #Shared Person, Channel");
        window.press("escape", cx);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("workspace-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_by_label("Search direct messages and groups")
                .value(),
            Some(""),
        );
        window.input("studio", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-finder-empty").label(),
            Some("No matching DMs or groups"),
        );
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("shared person", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open Shared Person, DM");
        assert!(
            window
                .find_all_by_label("Open #Shared Person, Channel")
                .is_empty()
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("workspace-conversation-finder").is_none());
        assert_eq!(
            window.find_by_label("Message Shared Person").focused(),
            Some(true)
        );
        assert!(window.try_find("workspace-top-bar").is_some());
        window.click("top-bar-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("#StuDio", cx);
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Open #studio, Channel").len(), 1);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this conversation draft")
        );
        assert_eq!(
            window.find_by_label("Message #studio").focused(),
            Some(true)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn unread_dm_filter_preserves_the_open_draft_and_recovers_focus_on_sync(cx: &mut TestAppContext) {
    use matrix_workspace_core::RoomKind;

    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!read:example.org", "Read DM", "", 0, Vec::new())
                .with_kind(RoomKind::Direct),
            Room::new("!unread:example.org", "Unread DM", "", 1, Vec::new())
                .with_kind(RoomKind::Direct),
            Room::new("!group:example.org", "Unread group", "", 2, Vec::new())
                .with_kind(RoomKind::Group),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!read:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let released = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None));
    let ready = released.clone();
    let waiter = waiting.clone();
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(poll_fn(move |cx| {
            if !ready.get() {
                waiter.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                read_updates: ["!unread:example.org", "!group:example.org"]
                    .map(|room_id| RoomReadUpdate {
                        room_id: room_id.into(),
                        state: RoomReadState::default(),
                    })
                    .into(),
                ..RoomSyncBatch::default()
            }))
        })));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.click("rail-dms", cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message Read DM")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Retain this draft", cx);
        window.click("unread-dm-filter", cx);
        window.render_frame(cx);
        assert!(window.find_all_by_label("Open Read DM").is_empty());
        window.find_by_label("Open Unread group");
        for _ in 0..4 {
            window.press("tab", cx);
            if window.find_by_label("Open Unread DM").focused() == Some(true) {
                break;
            }
        }
        assert_eq!(window.find_by_label("Open Unread DM").focused(), Some(true));
    })
    .unwrap();
    released.set(true);
    waiting.take().expect("wait for a sync update").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("unread-dm-filter").focused(), Some(true));
        assert!(window.find_all_by_label("Open Unread DM").is_empty());
        assert_eq!(
            window.find_by_label("Message Read DM").value(),
            Some("Retain this draft")
        );
        window.click("workspace-conversation-search", cx);
        window.render_frame(cx);
        window.find_by_label("Open Read DM, DM");
        window.press("escape", cx);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        assert!(window.try_find("direct-messages-empty").is_some());
        let header = window.find("sidebar-destination-header").bounds();
        assert!(window.find("unread-dm-filter").bounds().right() <= header.right());
        window.click("clear-unread-dm-filter", cx);
        window.render_frame(cx);
        window.find_by_label("Open Read DM");
        assert_eq!(window.find("unread-dm-filter").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("clear-unread-dm-filter").is_some());
    })
    .unwrap();
    assert!(adapter.marked_read.borrow().is_empty());
}

#[gpui_kit::test]
fn long_workspace_names_leave_intermediate_sidebar_actions_in_reach(cx: &mut TestAppContext) {
    let long_workspace = AuthenticatedAccount::new(
        "@reviewer:example.test".into(),
        "https://matrix.workspace-with-a-long-homeserver-name.example.test/".into(),
    );
    let rooms = room_requests([
        Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    rooms
        .expected_accounts
        .borrow_mut()
        .push(long_workspace.clone());
    rooms.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_account_directory(Rc::new(FixtureAccountDirectory {
            accounts: vec![authenticated_account(), long_workspace],
            fail_next: Cell::new(false),
        }))
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Keep the workspace draft", cx);
    })
    .unwrap();

    for (width, workspace_in_rail, browse_first) in [
        (1180., true, false),
        (960., true, false),
        (959., false, false),
        (900., false, false),
        (760., false, false),
        (759., false, true),
        (620., false, true),
    ] {
        cx.simulate_window_resize(window, size(px(width), px(650.)));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            if browse_first {
                window.click("open-channel-navigation", cx);
                window.render_frame(cx);
            }
            let sidebar = window.find("conversation-sidebar").bounds();
            let switcher = window.find("workspace-switcher").bounds();
            let account = window.find("workspace-account-menu").bounds();
            let sidebar_actions = [
                (
                    "workspace-preferences",
                    window.find("workspace-preferences").bounds(),
                ),
                (
                    "workspace-new-message",
                    window.find("workspace-new-message").bounds(),
                ),
            ];
            let mut cursor = sidebar.left();
            if workspace_in_rail {
                assert!(switcher.size.width > px(0.) && switcher.right() <= sidebar.left());
                assert!(account.size.width > px(0.) && account.right() <= sidebar.left());
            } else {
                assert!(switcher.size.width > px(0.) && switcher.left() >= cursor);
                cursor = switcher.right();
            }
            for (id, button) in sidebar_actions {
                assert!(
                    button.left() >= cursor,
                    "{id} overlaps the previous control at {width} px"
                );
                assert!(
                    button.size.width > px(0.) && button.right() <= sidebar.right(),
                    "{id} extends outside the {sidebar:?} sidebar at {width} px: {button:?}"
                );
                cursor = button.right();
            }
            if !workspace_in_rail {
                assert!(account.size.width > px(0.) && account.left() >= cursor);
                assert!(
                    account.right() <= sidebar.right(),
                    "profile clips at {width} px"
                );
            }
            if browse_first {
                window.press("escape", cx);
                window.render_frame(cx);
                assert_eq!(window.find("open-channel-navigation").focused(), Some(true));
            }
            assert_eq!(
                window.find_by_label("Message #studio").value(),
                Some("Keep the workspace draft"),
                "draft lost after resizing to {width} px"
            );
        })
        .unwrap();
    }
    cx.simulate_window_resize(window, size(px(900.), px(650.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.find("preferences-content");
        window.press("escape", cx);
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Sign out");
        window.press("escape", cx);
        window.render_frame(cx);
        window.click("workspace-new-message", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("new-message-heading");
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-new-message").focused(), Some(true));
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep the workspace draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn keyboard_account_switching_keeps_drafts_and_cancels_the_old_sync(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@bob:second.test".into(), "https://second.test/".into());
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![first.clone(), second.clone()],
        fail_next: Cell::new(true),
    });
    let rooms = room_requests([
        Box::pin(async {
            Ok(vec![
                joined_channel(),
                Room::new("!person:example.org", "other", "", 0, Vec::new())
                    .with_kind(matrix_workspace_core::RoomKind::Direct),
            ])
        }) as FixtureRoomListFuture,
        Box::pin(async {
            Ok(vec![Room::new(
                "!other:second.test",
                "other",
                "",
                0,
                Vec::new(),
            )])
        }),
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second);
    let first_space = MatrixSpace {
        id: "!team:example.org".into(),
        name: "First team".into(),
        child_ids: vec!["!studio:example.org".into()],
    };
    rooms.spaces.borrow_mut().push(first_space.clone());
    for id in [
        "!studio:example.org",
        "!other:second.test",
        "!studio:example.org",
    ] {
        rooms
            .history
            .borrow_mut()
            .push_back((id, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    rooms.updates.borrow_mut().push_back(Box::pin(async move {
        let _signal = signal;
        pending().await
    }));

    let window = open_restored_workspace_with_services(cx, rooms.clone(), |services| {
        services.with_account_directory(directory)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Collapse Space First team");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("First account draft", cx);
        window.click("rail-dms", cx);
        window.render_frame(cx);
        window.click("workspace-conversation-search", cx);
        window.render_frame(cx);
        window.find_by_label("Open other, DM");
        window.press("escape", cx);
        window.render_frame(cx);
        window.click("unread-dm-filter", cx);
        window.render_frame(cx);
        assert_eq!(window.find("unread-dm-filter").checked(), Some(true));
        window.click("rail-home", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("account-activation-failed").is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("First account draft")
        );
        assert!(!cancelled.get());
        window.click("rail-dms", cx);
        window.render_frame(cx);
        assert_eq!(window.find("unread-dm-filter").checked(), Some(true));
        window.click("rail-home", cx);
        window.render_frame(cx);
        *rooms.spaces.borrow_mut() = vec![MatrixSpace {
            id: "!team:second.test".into(),
            name: "Second team".into(),
            child_ids: vec!["!other:second.test".into()],
        }];
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("account-activation-failed").is_none());
        assert!(window.find_all_by_label("Message #studio").is_empty());
        assert!(
            window
                .find_all_by_label("Collapse Space First team")
                .is_empty()
        );
        window.find_by_label("Collapse Space Second team");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Message #other").value(), Some(""));
        window.click("rail-dms", cx);
        window.render_frame(cx);
        assert_eq!(window.find("unread-dm-filter").checked(), Some(false));
        window.click("workspace-conversation-search", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-finder-empty").label(),
            Some("No direct messages or groups yet"),
        );
        assert!(window.find_all_by_label("Open other, DM").is_empty());
        assert!(window.find_all_by_label("Open #other, Channel").is_empty());
        window.press("enter", cx);
        window.render_frame(cx);
        window.find("workspace-conversation-finder");
        window.press("escape", cx);
        window.render_frame(cx);
        window.find_by_label("Message #other");
        *rooms.spaces.borrow_mut() = vec![first_space];
        open_conversation_details(window, cx);
        window.render_frame(cx);
        assert!(window.try_find("conversation-details").is_some());
        window.click("workspace-new-message", cx);
        window.render_frame(cx);
        assert!(window.try_find("new-message-heading").is_some());
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("First account draft")
        );
        assert!(window.find_all_by_label("Message #other").is_empty());
        assert!(
            window
                .find_all_by_label("Collapse Space Second team")
                .is_empty()
        );
        window.find_by_label("Collapse Space First team");
    })
    .unwrap();
}

#[gpui_kit::test]
fn opens_and_cancels_adding_an_account_from_narrow_navigation(cx: &mut TestAppContext) {
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    rooms.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let accounts = std::iter::once(authenticated_account())
        .chain((0..12).map(|number| {
            AuthenticatedAccount::new(
                format!("@alice:workspace-{number}.test"),
                format!("https://workspace-{number}.test/"),
            )
        }))
        .collect();
    let directory = Rc::new(FixtureAccountDirectory {
        accounts,
        fail_next: Cell::new(false),
    });
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_account_directory(directory)
    });
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("A draft for this workspace", cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("up", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Matrix homeserver").focused(),
            Some(true)
        );
        assert!(window.try_find("homeserver-status").is_none());
        assert!(window.try_find("dialog-0").is_some());
        assert_eq!(window.find_all("homeserver-input").len(), 1);
        assert!(window.try_find("conversation-sidebar").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A draft for this workspace")
        );
        window.input("matrix.example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Matrix password");
        window.click("cancel-add-account", cx);
        window.render_frame(cx);
        assert!(window.try_find("homeserver-input").is_none());
        assert_eq!(window.find("open-channel-navigation").focused(), Some(true));
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A draft for this workspace")
        );
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("up", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Matrix homeserver").value(), Some(""));
        window.click("close", cx);
        window.render_frame(cx);
        assert!(window.try_find("dialog-0").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A draft for this workspace")
        );
    })
    .unwrap();
}

fn open_account_picker(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.click("workspace-switcher", cx);
    window.render_frame(cx);
    assert_eq!(window.find_all_by_label("Add workspace").len(), 1);
    assert!(window.find_all_by_label("Sign out").is_empty());
}

fn choose_add_workspace(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    if window.try_find("workspace-switcher").is_none() {
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
    }
    open_account_picker(window, cx);
    let add = window
        .find_by_label("Add workspace")
        .path()
        .last()
        .unwrap()
        .clone();
    window.click(add, cx);
}

fn open_workspace_sign_in(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.click("workspace-sign-in", cx);
    window.render_frame(cx);
}

fn open_account_menu(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    if window.try_find("workspace-account-menu").is_none() {
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
    }
    window.click("workspace-account-menu", cx);
    window.render_frame(cx);
}

fn choose_account_action(label: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    open_account_menu(window, cx);
    let item = window.find_by_label(label).path().last().unwrap().clone();
    window.click(item, cx);
}

fn open_notification_preferences(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.click("workspace-preferences", cx);
    window.render_frame(cx);
    window.click("preferences-category-notifications", cx);
}

#[derive(Default)]
struct FixtureRoomNotificationRules {
    modes: RefCell<HashMap<(AuthenticatedAccount, String), RoomNotificationMode>>,
    fail_next: Cell<bool>,
    writes: RefCell<Vec<(AuthenticatedAccount, String, RoomNotificationMode)>>,
}

impl RoomNotificationRules for FixtureRoomNotificationRules {
    fn room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomNotificationFuture {
        let mode = self
            .modes
            .borrow()
            .get(&(account, room_id))
            .copied()
            .unwrap_or(RoomNotificationMode::AllMessages);
        Box::pin(async move { Ok(mode) })
    }

    fn set_room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        mode: RoomNotificationMode,
    ) -> RoomNotificationFuture {
        self.writes
            .borrow_mut()
            .push((account.clone(), room_id.clone(), mode));
        if self.fail_next.replace(false) {
            return Box::pin(async { Err(RoomNotificationError::SaveFailed) });
        }
        self.modes.borrow_mut().insert((account, room_id), mode);
        Box::pin(async move { Ok(mode) })
    }
}

#[gpui_kit::test]
fn conversation_notification_rules_share_header_and_preferences_and_follow_sync(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!other:example.org", "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    for room in ["!studio:example.org", "!other:example.org"] {
        adapter
            .history
            .borrow_mut()
            .push_back((room, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let release = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let release = release.clone();
        let waiting = waiting.clone();
        move |cx| {
            if !release.get() {
                waiting.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                notification_rules_changed: true,
                ..RoomSyncBatch::default()
            }))
        }
    })));
    let rules = Rc::new(FixtureRoomNotificationRules::default());
    rules.fail_next.set(true);
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_room_notification_rules(rules.clone())
    });
    let choose = |label, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        let choice = window.find_by_label(label).path().last().unwrap().clone();
        window.click(choice, cx);
    };
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("conversation-notification-rule").is_none());
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-notification-rule").label(),
            Some("Conversation notifications: All messages")
        );
        window.click("conversation-notification-rule", cx);
        window.render_frame(cx);
        choose("Mute", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("conversation-notification-error");
        assert_eq!(
            window.find("conversation-notification-rule").label(),
            Some("Conversation notifications: Not confirmed")
        );
        window.click("conversation-notification-rule", cx);
        window.render_frame(cx);
        choose("Check notification rule again", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_notification_preferences(window, cx);
        window.render_frame(cx);
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-430.))),
            cx,
        );
        window.render_frame(cx);
        let mut section = window.within("preferences-content");
        assert_eq!(
            section.find("conversation-notification-rule").label(),
            Some("Conversation notifications: All messages")
        );
        section.click("conversation-notification-rule", cx);
        window.render_frame(cx);
        choose("Mute", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let section = window.within("preferences-content");
        assert_eq!(
            section.find("conversation-notification-rule").label(),
            Some("Conversation notifications: Mute")
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-notification-rule").label(),
            Some("Conversation notifications: Mute")
        );
        assert!(window.try_find("conversation-notification-error").is_none());
    })
    .unwrap();
    let target = (authenticated_account(), "!studio:example.org".to_owned());
    assert_eq!(
        rules.writes.borrow().as_slice(),
        [
            (
                target.0.clone(),
                target.1.clone(),
                RoomNotificationMode::Mute
            ),
            (
                target.0.clone(),
                target.1.clone(),
                RoomNotificationMode::Mute
            ),
        ]
    );
    rules
        .modes
        .borrow_mut()
        .insert(target, RoomNotificationMode::MentionsOnly);
    release.set(true);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-notification-rule").label(),
            Some("Conversation notifications: Mentions only")
        );
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-notification-rule").label(),
            Some("Conversation notifications: All messages")
        );
    })
    .unwrap();
}

#[derive(Default)]
struct FixtureNotificationDock {
    badge: Cell<bool>,
    attention: Cell<Option<DockBounce>>,
}

impl NotificationDock for FixtureNotificationDock {
    fn set_unread_badge(&self, visible: bool) {
        self.badge.set(visible);
    }

    fn bounce(&self, mode: DockBounce) {
        self.attention.set(Some(mode));
    }

    fn stop_bounce(&self) {
        self.attention.set(None);
    }
}

struct FixtureMessageAlerts {
    permission: Rc<Cell<MessageAlertPermission>>,
    refreshed_permission: Cell<Option<MessageAlertPermission>>,
    preferences: RefCell<HashMap<AuthenticatedAccount, MessageAlertPreferences>>,
    pending_pauses: RefCell<HashMap<AuthenticatedAccount, Vec<PendingNotificationPause>>>,
    damaged: RefCell<HashMap<AuthenticatedAccount, InvalidMessageAlertSchedule>>,
    deferred_pause_save: RefCell<Option<MessageAlertFuture<bool>>>,
    fail_next_save: Cell<bool>,
    fail_next_read: Cell<bool>,
    fail_next_load: Cell<bool>,
    cached_policy: Cell<bool>,
    requests: Cell<usize>,
    delivered: Cell<usize>,
    reject_next_example: Cell<bool>,
    previewed_sound: Cell<Option<matrix_workspace_core::SummitSound>>,
    reject_next_sound: Cell<bool>,
    ringing: Rc<Cell<Option<matrix_workspace_core::CallRingtone>>>,
    dock: Option<FixtureNotificationDock>,
    last_delivery: RefCell<
        Option<(
            &'static str,
            Option<String>,
            matrix_workspace_core::MessageAlertSound,
        )>,
    >,
}

impl MessageAlertBackend for FixtureMessageAlerts {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<MessageAlertPreferencesRead> {
        let read = if self.fail_next_load.replace(false) {
            Err(MessageAlertReadError::Unavailable)
        } else {
            self.read_preferences(&account)
        };
        Box::pin(async move { read })
    }

    fn current_preferences(
        &self,
        account: &AuthenticatedAccount,
        cached: MessageAlertPreferencesRead,
    ) -> MessageAlertPreferencesRead {
        if self.fail_next_read.replace(false) {
            return Err(MessageAlertReadError::Unavailable);
        }
        if self.cached_policy.get() {
            cached
        } else {
            self.read_preferences(account)
        }
    }

    fn record_pending_pause(
        &self,
        account: AuthenticatedAccount,
        pause: PendingNotificationPause,
    ) -> MessageAlertFuture<bool> {
        let mut pending = self.pending_pauses.borrow_mut();
        let for_account = pending.entry(account).or_default();
        if !for_account.contains(&pause) {
            for_account.push(pause);
        }
        Box::pin(async { true })
    }

    fn load_pending_pauses(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Result<Vec<PendingNotificationPause>, MessageAlertReadError>> {
        let pending = self
            .pending_pauses
            .borrow()
            .get(&account)
            .cloned()
            .unwrap_or_default();
        Box::pin(async move { Ok(pending) })
    }

    fn clear_pending_pauses(
        &self,
        account: AuthenticatedAccount,
        pauses: Vec<PendingNotificationPause>,
    ) -> MessageAlertFuture<bool> {
        if let Some(pending) = self.pending_pauses.borrow_mut().get_mut(&account) {
            pending.retain(|pause| !pauses.contains(pause));
        }
        Box::pin(async { true })
    }

    fn repair_schedule(
        &self,
        account: AuthenticatedAccount,
        field: MessageAlertScheduleField,
    ) -> MessageAlertFuture<bool> {
        let mut damaged = self.damaged.borrow_mut();
        let Some(problem) = damaged
            .get_mut(&account)
            .filter(|problem| problem.contains(field))
        else {
            return Box::pin(async { false });
        };
        let saved = !self.fail_next_save.replace(false);
        if saved {
            let mut preferences = self.preferences.borrow_mut();
            let record = preferences.entry(account.clone()).or_default();
            match field {
                MessageAlertScheduleField::Pause => {
                    problem.pause = false;
                    record.paused_until = None;
                }
                MessageAlertScheduleField::WorkingHours => {
                    problem.working_hours = false;
                    record.working_hours = None;
                }
            }
            if !problem.pause && !problem.working_hours {
                damaged.remove(&account);
            }
        }
        Box::pin(async move { saved })
    }

    fn save_preference(
        &self,
        account: AuthenticatedAccount,
        change: MessageAlertChange,
    ) -> MessageAlertFuture<bool> {
        if matches!(change, MessageAlertChange::PauseUntil { .. })
            && let Some(save) = self.deferred_pause_save.borrow_mut().take()
        {
            return save;
        }
        let saved = !self.fail_next_save.replace(false)
            && (change == MessageAlertChange::Enabled(false)
                || self.read_preferences(&account).is_ok())
            && change.apply(self.preferences.borrow_mut().entry(account).or_default());
        Box::pin(async move { saved })
    }

    fn permission(&self) -> MessageAlertPermission {
        self.permission.get()
    }

    fn refresh_permission(&self) -> Option<MessageAlertFuture<MessageAlertPermission>> {
        let refreshed = self.refreshed_permission.take()?;
        let permission = self.permission.clone();
        Some(Box::pin(async move {
            permission.set(refreshed);
            refreshed
        }))
    }

    fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission> {
        self.requests.set(self.requests.get() + 1);
        let permission = match self.permission.get() {
            MessageAlertPermission::Requestable => MessageAlertPermission::Granted,
            permission => permission,
        };
        self.permission.set(permission);
        Box::pin(async move { permission })
    }

    fn dock(&self) -> Option<&dyn NotificationDock> {
        self.dock.as_ref().map(|dock| dock as &dyn NotificationDock)
    }

    fn show(&self, alert: matrix_workspace_core::MessageAlert<'_>) {
        self.delivered.set(self.delivered.get() + 1);
        self.last_delivery.replace(Some((
            alert.title(),
            alert.preview().map(str::to_owned),
            alert.sound(),
        )));
    }

    fn play_sound(&self, sound: matrix_workspace_core::SummitSound) -> MessageAlertFuture<bool> {
        self.previewed_sound.set(Some(sound));
        let started = !self.reject_next_sound.replace(false);
        Box::pin(async move { started })
    }

    fn start_ringtone(
        &self,
        tone: matrix_workspace_core::CallRingtone,
    ) -> Option<matrix_workspace_core::RingtonePlayback> {
        let ringing = self.ringing.clone();
        assert_eq!(ringing.replace(Some(tone)), None);
        Some(matrix_workspace_core::RingtonePlayback::new(move || {
            ringing.set(None)
        }))
    }

    fn show_example(
        &self,
        alert: matrix_workspace_core::MessageAlert<'static>,
    ) -> MessageAlertFuture<bool> {
        let submitted = !self.reject_next_example.replace(false);
        if submitted {
            self.show(alert);
        }
        Box::pin(async move { submitted })
    }
}

impl FixtureMessageAlerts {
    fn new(permission: MessageAlertPermission) -> Self {
        Self {
            permission: Rc::new(Cell::new(permission)),
            refreshed_permission: Cell::new(None),
            pending_pauses: RefCell::default(),
            preferences: RefCell::default(),
            damaged: RefCell::default(),
            deferred_pause_save: RefCell::default(),
            fail_next_save: Cell::new(false),
            fail_next_read: Cell::new(false),
            fail_next_load: Cell::new(false),
            cached_policy: Cell::new(false),
            requests: Cell::new(0),
            delivered: Cell::new(0),
            reject_next_example: Cell::new(false),
            previewed_sound: Cell::new(None),
            reject_next_sound: Cell::new(false),
            ringing: Rc::new(Cell::new(None)),
            dock: None,
            last_delivery: RefCell::default(),
        }
    }

    fn read_preferences(&self, account: &AuthenticatedAccount) -> MessageAlertPreferencesRead {
        if let Some(damage) = self.damaged.borrow().get(account) {
            return Err(MessageAlertReadError::InvalidSchedule(*damage));
        }
        Ok(self
            .preferences
            .borrow()
            .get(account)
            .copied()
            .unwrap_or_default())
    }
}

#[gpui_kit::test]
fn incoming_call_ringtone_stops_on_silence_expiry_and_a_later_decline(cx: &mut TestAppContext) {
    use matrix_workspace_core::{CallRingtone, IncomingCallAlert, MessageAlertSound};

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let account = authenticated_account();
    backend.preferences.borrow_mut().insert(
        account,
        MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        },
    );
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let released = Rc::new(Cell::new(0));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    let ring = |id: &str| IncomingCallAlert::Ring {
        room_id: "!studio:example.org".into(),
        event_id: id.into(),
        expires_at_millis: u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap() + 15_000,
    };
    for (index, alert) in [
        ring("$first"),
        ring("$first"),
        ring("$second"),
        ring("$third"),
        ring("$focused"),
        ring("$after-focus"),
        IncomingCallAlert::End {
            event_id: "$after-focus".into(),
        },
    ]
    .into_iter()
    .enumerate()
    {
        rooms.updates.borrow_mut().push_back(Box::pin(poll_fn({
            let released = released.clone();
            let waiting = waiting.clone();
            let mut alert = Some(alert);
            move |cx| {
                if released.get() <= index {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    call_alerts: alert.take().into_iter().collect(),
                    ..Default::default()
                }))
            }
        })));
    }
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    let deliver = |cx: &mut TestAppContext| {
        released.set(released.get() + 1);
        waiting.take().expect("next sync is waiting").wake();
        cx.run_until_parked();
    };
    cx.run_until_parked();
    deliver(cx);
    assert_eq!(backend.ringing.get(), Some(CallRingtone::Switchboard));
    assert_eq!(
        backend.last_delivery.borrow().as_ref(),
        Some(&("Incoming Matrix call", None, MessageAlertSound::Silent))
    );
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("silence-incoming-call", cx);
        window.render_frame(cx);
        assert!(window.try_find("silence-incoming-call").is_none());
    })
    .unwrap();
    assert_eq!(backend.ringing.get(), None);

    deliver(cx);
    assert_eq!(backend.ringing.get(), None);
    assert_eq!(backend.delivered.get(), 1);
    deliver(cx);
    assert_eq!(backend.ringing.get(), Some(CallRingtone::Switchboard));
    cx.executor().advance_clock(Duration::from_secs(16));
    cx.run_until_parked();
    assert_eq!(backend.ringing.get(), None);
    deliver(cx);
    assert_eq!(backend.ringing.get(), Some(CallRingtone::Switchboard));
    let toggle_focus = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("workspace-focus-mode", cx);
        })
        .unwrap();
    };
    toggle_focus(cx);
    assert_eq!(backend.ringing.get(), None);
    deliver(cx);
    assert_eq!(backend.ringing.get(), None);
    assert_eq!(backend.delivered.get(), 3);

    toggle_focus(cx);
    deliver(cx);
    assert_eq!(backend.ringing.get(), Some(CallRingtone::Switchboard));
    deliver(cx);
    assert_eq!(backend.ringing.get(), None);
    assert_eq!(backend.delivered.get(), 4);
}

#[gpui_kit::test]
fn repairs_only_the_unreadable_notification_field_and_reports_the_saved_result(
    cx: &mut TestAppContext,
) {
    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let account = authenticated_account();
    let pause_deadline = i64::MAX;
    backend.preferences.borrow_mut().insert(
        account.clone(),
        MessageAlertPreferences {
            enabled: true,
            paused_until: Some(pause_deadline),
            ..Default::default()
        },
    );
    backend.damaged.borrow_mut().insert(
        account.clone(),
        InvalidMessageAlertSchedule {
            pause: false,
            working_hours: true,
        },
    );
    backend.fail_next_save.set(true);
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_notification_preferences(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("message-alert-setting-status").label(),
            Some("Alerts are quiet until you repair the saved schedule.")
        );
        assert!(window.try_find("repair-notification-pause").is_none());
        assert!(window.try_find("toggle-message-alerts").is_none());
        window.click("repair-notification-hours", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notification-repair-status").label(),
            Some("Could not confirm the schedule repair.")
        );
        window.click("repair-notification-hours", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notification-repair-status").label(),
            Some("Schedule repair saved.")
        );
        assert_eq!(
            window.find("message-alert-setting-status").label(),
            Some("Message alerts are paused for this account.")
        );
        assert!(window.try_find("repair-notification-hours").is_none());
    })
    .unwrap();
    assert!(backend.preferences.borrow()[&account].enabled);
    assert_eq!(
        backend.preferences.borrow()[&account].paused_until,
        Some(pause_deadline)
    );
}

#[gpui_kit::test]
fn interrupted_notification_pause_is_visible_after_switching_workspaces(cx: &mut TestAppContext) {
    struct CancelledWrite(Rc<Cell<bool>>);
    impl Drop for CancelledWrite {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let preferences = MessageAlertPreferences {
        enabled: true,
        ..Default::default()
    };
    backend
        .preferences
        .borrow_mut()
        .extend([(first.clone(), preferences), (second.clone(), preferences)]);
    let was_cancelled = Rc::new(Cell::new(false));
    let guard = CancelledWrite(was_cancelled.clone());
    backend
        .deferred_pause_save
        .replace(Some(Box::pin(async move {
            let _guard = guard;
            pending().await
        })));
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(vec![joined_channel()]) }),
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second.clone());
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_message_alerts(backend.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![first.clone(), second.clone()],
                fail_next: Cell::new(false),
            }))
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "30 minutes", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.deferred_pause_save.borrow().is_none());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for _ in 0..2 {
            if window.find_all_by_label("Sign out").is_empty() {
                break;
            }
            window.press("escape", cx);
            window.render_frame(cx);
        }
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(was_cancelled.get());
    let newer = chrono::Local::now().timestamp() + 7200;
    backend
        .preferences
        .borrow_mut()
        .get_mut(&first)
        .unwrap()
        .paused_until = Some(newer);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Notifications · On");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Notifications · Pause unconfirmed");
        window.press("escape", cx);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        open_notification_preferences(window, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("toggle-message-alerts").label(),
            Some("Discard unconfirmed pause")
        );
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_ne!(
            window.find("toggle-message-alerts").label(),
            Some("Discard unconfirmed pause")
        );
    })
    .unwrap();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(newer)
    );
    assert_eq!(backend.preferences.borrow()[&second], preferences);
}

#[gpui_kit::test]
fn an_interrupted_pause_survives_recreating_the_workspace(cx: &mut TestAppContext) {
    let account = authenticated_account();
    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let original = MessageAlertPreferences {
        enabled: true,
        ..Default::default()
    };
    backend
        .preferences
        .borrow_mut()
        .insert(account.clone(), original);
    backend
        .deferred_pause_save
        .replace(Some(Box::pin(pending())));
    let open = |cx: &mut TestAppContext| {
        let rooms =
            room_requests(
                [Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture],
            );
        open_restored_workspace_with_services(cx, rooms, |services| {
            services.with_message_alerts(backend.clone())
        })
    };
    let first = open(cx);
    cx.run_until_parked();
    cx.update_window(first, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "30 minutes", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.deferred_pause_save.borrow().is_none());
    let original_request = backend.pending_pauses.borrow()[&account][0].clone();
    assert_eq!(backend.preferences.borrow()[&account], original);
    cx.update_window(first, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();

    // Another writer may successfully store a different pause after the interruption.
    let newer = original_request.deadline() + 1800;
    backend
        .preferences
        .borrow_mut()
        .get_mut(&account)
        .unwrap()
        .paused_until = Some(newer);
    let restored = open(cx);
    cx.run_until_parked();
    cx.update_window(restored, |_, window, cx| {
        window.render_frame(cx);
        open_notification_preferences(window, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("toggle-message-alerts").label(),
            Some("Discard unconfirmed pause")
        );
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.pending_pauses.borrow()[&account].is_empty());
    assert_eq!(
        backend.preferences.borrow()[&account].paused_until,
        Some(newer)
    );

    // An exact stored deadline is evidence of a committed pause after restart.
    backend
        .pending_pauses
        .borrow_mut()
        .insert(account.clone(), vec![original_request.clone()]);
    backend
        .preferences
        .borrow_mut()
        .get_mut(&account)
        .unwrap()
        .paused_until = Some(original_request.deadline());
    let confirmed = open(cx);
    cx.run_until_parked();
    cx.update_window(confirmed, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Notifications · Paused");
    })
    .unwrap();
    assert!(backend.pending_pauses.borrow()[&account].is_empty());
}

#[gpui_kit::test]
fn reloads_the_native_policy_after_a_write_is_refused(cx: &mut TestAppContext) {
    use chrono::TimeZone as _;

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    backend.cached_policy.set(true);
    let account = authenticated_account();
    let old = chrono::Local
        .with_ymd_and_hms(2099, 12, 7, 19, 57, 0)
        .unwrap()
        .timestamp();
    let newer = old + 3600;
    backend.preferences.borrow_mut().insert(
        account.clone(),
        MessageAlertPreferences {
            enabled: true,
            paused_until: Some(old),
            ..Default::default()
        },
    );
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    cx.run_until_parked();
    backend
        .preferences
        .borrow_mut()
        .get_mut(&account)
        .unwrap()
        .paused_until = Some(newer);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu(
            "Paused",
            "Resume notifications. Paused until Mon, 7 Dec at 19:57",
            window,
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&account].paused_until,
        Some(newer)
    );
    backend.damaged.borrow_mut().insert(
        account.clone(),
        InvalidMessageAlertSchedule {
            pause: false,
            working_hours: true,
        },
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu(
            "Paused",
            "Resume notifications. Paused until Mon, 7 Dec at 20:57",
            window,
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_notification_preferences(window, cx);
        window.render_frame(cx);
        window.find("repair-notification-hours");
    })
    .unwrap();
    assert_eq!(
        backend.preferences.borrow()[&account].paused_until,
        Some(newer)
    );
}

#[gpui_kit::test]
fn retries_working_hours_when_native_readback_was_temporarily_unavailable(cx: &mut TestAppContext) {
    use matrix_workspace_core::WorkingHours;

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    backend.cached_policy.set(true);
    let account = authenticated_account();
    backend.preferences.borrow_mut().insert(
        account.clone(),
        MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        },
    );
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "Edit working hours…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();

    backend.fail_next_save.set(true);
    backend.fail_next_load.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("09:00", cx);
        window.press("tab", cx);
        window.input("17:30", cx);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        backend.preferences.borrow()[&account]
            .working_hours
            .is_none()
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("notification-schedule-error");
        window.click("cancel-notification-schedule", cx);
        window.render_frame(cx);
        open_notification_preferences(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("toggle-message-alerts").label(),
            Some("Try again")
        );
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&account].working_hours,
        WorkingHours::new(540, 1050)
    );
}

#[gpui_kit::test]
fn focus_mode_uses_the_same_session_across_windows_and_preserves_a_narrow_draft(
    cx: &mut TestAppContext,
) {
    let review = Room::new("!review:example.org", "review", "", 4, Vec::new());
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel(), review]) }) as FixtureRoomListFuture
    ]);
    rooms.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let window = open_restored_workspace(cx, rooms);
    let other = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #review");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Keep this draft", cx);
        window.click("workspace-focus-mode", cx);
    })
    .unwrap();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.find_by_label("Open #review, 4 unread messages");
        window.click("rail-activity", cx);
        window.render_frame(cx);
        window.find("unread-conversations-section");
        window.find_by_label("Open #review, 4 unread messages");
    })
    .unwrap();
    cx.update_window(other, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find_by_label("Open #product, 4 unread messages")
                .is_some()
        );
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("workspace-rail").is_none());
        window.find("workspace-focus-mode");
        open_account_menu(window, cx);
        window.find_by_label("Turn off Focus mode");
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
        window.find_by_label("Open #review");
        window.click("back-to-conversation", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft")
        );
    })
    .unwrap();
    cx.update_window(other, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #product");
    })
    .unwrap();
}

#[gpui_kit::test]
fn focus_mode_suppresses_alerts_across_accounts_without_changing_their_policy(
    cx: &mut TestAppContext,
) {
    use chrono::TimeZone as _;
    use matrix_workspace_core::{IncomingMessageAlert, MessageAlertKind};

    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let deadline = chrono::Local
        .with_ymd_and_hms(2099, 12, 7, 19, 57, 0)
        .unwrap()
        .timestamp();
    let first_preferences = MessageAlertPreferences {
        enabled: true,
        paused_until: Some(deadline),
        ..Default::default()
    };
    let mut second_preferences = MessageAlertPreferences {
        enabled: true,
        ..Default::default()
    };
    second_preferences.dock.bounce = true;
    let mut backend = FixtureMessageAlerts::new(MessageAlertPermission::Granted);
    backend.dock = Some(FixtureNotificationDock::default());
    let backend = Rc::new(backend);
    backend.preferences.borrow_mut().extend([
        (first.clone(), first_preferences),
        (second.clone(), second_preferences),
    ]);
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second.clone());
    let released = Rc::new(Cell::new(0));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    for (index, event) in ["$paused", "$focused", "$blocked", "$focused", "$fresh"]
        .into_iter()
        .enumerate()
    {
        rooms.updates.borrow_mut().push_back(Box::pin(poll_fn({
            let released = released.clone();
            let waiting = waiting.clone();
            move |cx| {
                if released.get() <= index {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    message_alerts: vec![IncomingMessageAlert {
                        room_id: "!studio:example.org".into(),
                        event_id: event.into(),
                        kind: MessageAlertKind::MentionOrDirectMessage,
                    }],
                    ..RoomSyncBatch::default()
                }))
            }
        })));
        if index == 0 {
            // The first account waits for another batch until we switch away.
            rooms.updates.borrow_mut().push_back(Box::pin(pending()));
        }
    }
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_message_alerts(backend.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![first.clone(), second.clone()],
                fail_next: Cell::new(false),
            }))
    });
    let deliver = |count, cx: &mut TestAppContext| {
        released.set(count);
        waiting.take().unwrap().wake();
        cx.run_until_parked();
    };
    let dock = backend.dock.as_ref().unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(dock.badge.get());
        dock.attention.set(Some(DockBounce::Once));
        window.click("workspace-focus-mode", cx);
    })
    .unwrap();
    assert!(!dock.badge.get());
    assert_eq!(dock.attention.get(), None);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.render_frame(cx);
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
    })
    .unwrap();
    assert!(dock.badge.get());
    deliver(1, cx);
    assert_eq!(backend.delivered.get(), 0);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(!dock.badge.get());
        assert_eq!(
            window.find("workspace-account-menu").label(),
            Some("Profile and account for @alice:second.test"),
        );
        open_account_menu(window, cx);
        window.find_by_label("Turn off Focus mode");
        window.press("escape", cx);
    })
    .unwrap();
    deliver(2, cx);
    assert_eq!(backend.delivered.get(), 0);

    // Focus can still be changed when the OS blocks notification permission.
    backend.permission.set(MessageAlertPermission::Blocked);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Turn off Focus mode", window, cx);
    })
    .unwrap();
    deliver(3, cx);
    assert_eq!(backend.delivered.get(), 0);
    assert_eq!(backend.requests.get(), 0);

    backend.permission.set(MessageAlertPermission::Granted);
    deliver(4, cx);
    assert_eq!(backend.delivered.get(), 0);
    deliver(5, cx);
    assert_eq!(backend.delivered.get(), 1);
    assert_eq!(dock.attention.get(), Some(DockBounce::Once));
    assert_eq!(backend.preferences.borrow()[&first], first_preferences);
    assert_eq!(backend.preferences.borrow()[&second], second_preferences);
}

#[gpui_kit::test]
fn focus_mode_click_toggles_and_hover_keeps_the_duration_menu_available(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    let wait = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(700));
        cx.run_until_parked();
    };
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #product, 4 unread messages");
        assert!(window.try_find("focus-mode-panel").is_none());
        window.hover("rail-home", cx);
        window.hover("workspace-focus-mode", cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("focus-mode-panel");
        assert_eq!(window.find("workspace-focus-mode").focused(), Some(true));
        window.hover("focus-duration", cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("focus-duration", cx);
        window.render_frame(cx);
        let option = window
            .find_by_label("2 hours")
            .path()
            .last()
            .unwrap()
            .clone();
        window.hover(option, cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("focus-mode-panel");
        let option = window
            .find_by_label("2 hours")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(option, cx);
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #product");
        assert!(window.try_find("focus-mode-panel").is_none());
        window.hover("rail-home", cx);
        window.hover("workspace-focus-mode", cx);
    })
    .unwrap();
    wait(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn focus_mode_duration_replaces_the_timer_and_expires_in_a_compact_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = open_test_workspace(
        cx,
        620.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    let choose_duration = |label: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.click("focus-duration", cx);
        window.render_frame(cx);
        let option = window.find_by_label(label).path().last().unwrap().clone();
        window.click(option, cx);
    };
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, Until I turn it off")
        );
        let panel = window.find("focus-mode-panel").bounds();
        assert!(panel.left() >= px(0.) && panel.right() <= px(620.));
        choose_duration("30 minutes", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(15 * 60));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, 30 minutes")
        );
        choose_duration("1 hour", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(30 * 60));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, 1 hour")
        );
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_secs(31 * 60));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.click("workspace-focus-mode", cx);
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, Until I turn it off")
        );
        window.click("focus-availability-preferences", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        window.find("preferences-page");
        assert_eq!(window.find("preferences-back").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn focus_custom_duration_validates_cancels_and_cannot_extend_an_ended_session(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        620.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    let open_custom = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.press("down", cx);
        window.render_frame(cx);
        window.click("focus-duration", cx);
        window.render_frame(cx);
        let option = window
            .find_by_label("Custom…")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(option, cx);
    };
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-focus-mode", cx);
        open_custom(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find_by_label("Duration in minutes")
                .focused()
                .unwrap()
        );
        window.input("0", cx);
        window.click("save-focus-duration", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-custom-duration-error").label(),
            Some("Enter a duration between 1 and 10,080 minutes.")
        );
        window.click("cancel-focus-duration", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, Until I turn it off")
        );
        window.press("escape", cx);
        window.render_frame(cx);
        open_custom(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("7", cx);
        window.click("save-focus-duration", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-duration").label(),
            Some("Focus duration, 7 minutes")
        );
        window.press("escape", cx);
        window.render_frame(cx);
        open_custom(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Duration in minutes").value(),
            Some("7")
        );
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_secs(7 * 60));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-custom-duration-error").label(),
            Some("Focus ended. Start a new session to set its duration.")
        );
        window.click("save-focus-duration", cx);
        window.render_frame(cx);
        window.find("focus-custom-duration");
        window.click("cancel-focus-duration", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-mode-panel").is_none());
        assert!(window.try_find("focus-custom-duration").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn browser_alert_settings_require_permission_and_account_opt_in(cx: &mut TestAppContext) {
    use chrono::TimeZone as _;
    use matrix_workspace_core::{IncomingMessageAlert, WorkingHours};

    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Blocked));
    backend.preferences.borrow_mut().insert(
        second.clone(),
        MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        },
    );
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second.clone());
    let released = Rc::new(Cell::new(0));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    for (index, event) in [
        "$first-alert",
        "$save-failed",
        "$during-pause",
        "$after-resume",
        "$paused-elsewhere",
    ]
    .into_iter()
    .enumerate()
    {
        rooms.updates.borrow_mut().push_back(Box::pin(poll_fn({
            let released = released.clone();
            let waiting = waiting.clone();
            move |cx| {
                if released.get() <= index {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    message_alerts: vec![IncomingMessageAlert {
                        room_id: "!studio:example.org".into(),
                        event_id: event.into(),
                        kind: matrix_workspace_core::MessageAlertKind::ChannelMessage,
                    }],
                    ..RoomSyncBatch::default()
                }))
            }
        })));
    }
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_message_alerts(backend.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![first.clone(), second.clone()],
                fail_next: Cell::new(false),
            }))
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Blocked", "Notification preferences", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-notifications").focused(),
            Some(true),
        );
        assert_eq!(
            window.find("message-alert-setting-status").label(),
            Some("Notifications are blocked in your device or browser settings.")
        );
        window.click("toggle-message-alerts", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .unwrap();
    assert_eq!(backend.requests.get(), 0);
    assert!(!backend.preferences.borrow().contains_key(&first));

    backend.permission.set(MessageAlertPermission::Requestable);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Off", "Notification preferences", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend.permission.set(MessageAlertPermission::Blocked);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("toggle-message-alerts").label(),
            Some("Try again")
        );
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.preferences.borrow().contains_key(&first));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("message-alert-setting-status").label(),
            Some("Notifications are blocked in your device or browser settings.")
        );
    })
    .unwrap();
    backend.permission.set(MessageAlertPermission::Requestable);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(backend.requests.get(), 3);
    assert_eq!(
        backend.preferences.borrow().get(&first).map(|p| p.enabled),
        Some(true)
    );
    released.set(1);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(backend.delivered.get(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
        open_account_menu(window, cx);
        backend.fail_next_save.set(true);
        choose_alert_menu("On", "30 minutes", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.preferences.borrow()[&first].paused_until.is_none());
    released.set(2);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(backend.delivered.get(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Save failed", "Retry notification change", window, cx);
        backend.fail_next_read.set(true);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.fail_next_read.get());
    assert!(backend.preferences.borrow()[&first].paused_until.is_none());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Save failed", "Retry notification change", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.preferences.borrow()[&first].paused_until.is_some());
    released.set(3);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(backend.delivered.get(), 1);
    let external_deadline = chrono::Local
        .with_ymd_and_hms(2099, 12, 7, 19, 57, 0)
        .unwrap()
        .timestamp();
    backend
        .preferences
        .borrow_mut()
        .get_mut(&first)
        .unwrap()
        .paused_until = Some(external_deadline);
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        let submenu = window.within("submenu");
        let popup = submenu.find("popup-menu").bounds();
        let resume =
            submenu.find_by_label("Resume notifications. Paused until Mon, 7 Dec at 19:57");
        let action = resume.bounds();
        assert!(
            popup.left() >= px(0.) && popup.right() <= px(360.),
            "notification submenu must fit at 360 px: {popup:?}"
        );
        assert!(action.left() >= popup.left() && action.right() <= popup.right());
        let item = resume.path().last().unwrap().clone();
        window.within("submenu").hover(item, cx);
        window
            .within("submenu")
            .find_by_label("Resume notifications. Paused until Mon, 7 Dec at 19:57");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("submenu").is_none());
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Notifications · Paused");
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        let submenu = window.within("submenu");
        let resume =
            submenu.find_by_label("Resume notifications. Paused until Mon, 7 Dec at 19:57");
        assert!(resume.bounds().left() >= px(0.), "{:?}", resume.bounds());
        assert!(resume.bounds().right() <= px(620.));
        for hidden in [
            "30 minutes",
            "Custom…",
            "Edit working hours…",
            "Notification preferences",
        ] {
            assert!(submenu.try_find_by_label(hidden).is_none());
        }
        // A second tab replaced the pause while this menu still shows the old deadline.
        backend
            .preferences
            .borrow_mut()
            .get_mut(&first)
            .unwrap()
            .paused_until = Some(external_deadline + 3600);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(external_deadline + 3600)
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu(
            "Paused",
            "Resume notifications. Paused until Mon, 7 Dec at 20:57",
            window,
            cx,
        );
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.run_until_parked();
    assert!(backend.preferences.borrow()[&first].paused_until.is_none());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        window.find_by_label("Notifications · On");
        window.press("down", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.within("submenu").find_by_label("30 minutes");
        // Another window paused after this window rendered the available durations.
        backend
            .preferences
            .borrow_mut()
            .get_mut(&first)
            .unwrap()
            .paused_until = Some(external_deadline);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(external_deadline)
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu(
            "Paused",
            "Resume notifications. Paused until Mon, 7 Dec at 19:57",
            window,
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.preferences.borrow()[&first].paused_until.is_none());
    released.set(4);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(backend.delivered.get(), 2);

    // Use the native cache so the retry is refused at the storage boundary.
    backend.cached_policy.set(true);
    backend.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "2 hours", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let shorter = chrono::Local::now().timestamp() + 15 * 60;
    let hours = WorkingHours::new(8 * 60, 17 * 60);
    {
        let mut stored = backend.preferences.borrow_mut();
        let preference = stored.get_mut(&first).unwrap();
        preference.paused_until = Some(shorter);
        preference.working_hours = hours;
    }
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Save failed", "Retry notification change", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Pause not saved", "Notification preferences", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend.fail_next_save.set(true);
    backend.fail_next_load.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("disable-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("message-alert-setting-status").label(),
            Some("Could not turn off alerts. Try again or discard the unsaved pause to use your saved schedule.")
        );
        assert_eq!(
            window.find("toggle-message-alerts").label(),
            Some("Discard unsaved pause")
        );
        window.click("disable-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.preferences.borrow()[&first].enabled);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(false));
        window.click("toggle-message-alerts", cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend.cached_policy.set(false);
    {
        let mut stored = backend.preferences.borrow_mut();
        let preference = stored.get_mut(&first).unwrap();
        assert!(preference.enabled);
        assert_eq!(preference.paused_until, Some(shorter));
        assert_eq!(preference.working_hours, hours);
        preference.paused_until = None;
        preference.working_hours = None;
    }

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "Edit working hours…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // Another window can pause while the working-hours dialog is open.
    backend
        .preferences
        .borrow_mut()
        .get_mut(&first)
        .unwrap()
        .paused_until = Some(external_deadline);
    released.set(5);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(backend.delivered.get(), 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("09:00", cx);
        window.press("tab", cx);
        window.input("17:30", cx);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(external_deadline)
    );
    assert_eq!(
        backend.preferences.borrow()[&first].working_hours,
        WorkingHours::new(540, 1050)
    );
    {
        let mut stored = backend.preferences.borrow_mut();
        let preferences = stored.get_mut(&first).unwrap();
        preferences.working_hours = None;
        preferences.paused_until = None;
    }
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("On", "Custom…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend
        .preferences
        .borrow_mut()
        .get_mut(&first)
        .unwrap()
        .paused_until = Some(external_deadline);
    let before_custom = chrono::Utc::now().timestamp();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("0", cx);
        window.click("save-notification-schedule", cx);
        window.render_frame(cx);
        window.find("notification-schedule-error");
        window.press("backspace", cx);
        window.input("90", cx);
        window.click("save-notification-schedule", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("notification-schedule-error").label(),
            Some("Notifications are already paused. Resume them from your profile menu to set a new duration.")
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(external_deadline)
    );
    backend
        .preferences
        .borrow_mut()
        .get_mut(&first)
        .unwrap()
        .paused_until = None;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("save-notification-schedule", cx);
        // A different window saves after the form submits but before the task rechecks.
        backend
            .preferences
            .borrow_mut()
            .get_mut(&first)
            .unwrap()
            .paused_until = Some(external_deadline);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&first].paused_until,
        Some(external_deadline)
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notification-schedule-error").label(),
            Some("Notifications are already paused. Resume them from your profile menu to set a new duration.")
        );
        backend
            .preferences
            .borrow_mut()
            .get_mut(&first)
            .unwrap()
            .paused_until = None;
        backend.fail_next_save.set(true);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notification-schedule-error").label(),
            Some("Could not save your notification choice. Try again.")
        );
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let after_custom = chrono::Utc::now().timestamp();
    let deadline = backend.preferences.borrow()[&first].paused_until.unwrap();
    assert!((before_custom + 90 * 60..=after_custom + 90 * 60).contains(&deadline));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("notification-schedule").is_none());
        open_notification_preferences(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(false));
        window.press("escape", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        let notifications = window.find_by_label("Notifications · On");
        assert!(notifications.bounds().left() >= px(0.));
        assert!(notifications.bounds().right() <= px(360.));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        choose_alert_menu("On", "Notification preferences", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("preferences-back").focused(), Some(true));
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .unwrap();
    assert!(!backend.preferences.borrow()[&first].enabled);
    assert!(backend.preferences.borrow()[&second].enabled);
    assert!(backend.preferences.borrow()[&second].paused_until.is_none());
    assert_eq!(backend.requests.get(), 4);

    backend
        .refreshed_permission
        .set(Some(MessageAlertPermission::Unavailable));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Notifications · Off");
        window.within("popup-menu").find_by_label("Preferences");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-availability").focused(),
            Some(true)
        );
        assert!(window.try_find("message-alert-settings").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        open_account_menu(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        choose_alert_menu("Off", "Edit working hours…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("09:00", cx);
        window.press("tab", cx);
        window.input("17:30", cx);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&second].working_hours,
        WorkingHours::new(540, 1050)
    );
    assert!(backend.preferences.borrow()[&first].working_hours.is_none());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Off", "Edit working hours…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    backend.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("notification-schedule-error");
        window.click("cancel-notification-schedule", cx);
        window.render_frame(cx);
        open_account_menu(window, cx);
        choose_alert_menu("Save failed", "Notification preferences", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("disable-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.preferences.borrow()[&second].enabled);
    assert_eq!(
        backend.preferences.borrow()[&second].working_hours,
        WorkingHours::new(540, 1050)
    );
}

fn choose_alert_menu(
    summary: &str,
    action: &str,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    window.find_by_label(&format!("Notifications · {summary}"));
    window.press("down", cx);
    window.press("enter", cx);
    window.render_frame(cx);
    let mut submenu = window.within("submenu");
    let item = submenu.find_by_label(action).path().last().unwrap().clone();
    submenu.click(item, cx);
}

#[gpui_kit::test]
fn device_list_retries_scrolls_and_isolates_accounts(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@other:second.test".into(), "https://second.test".into());
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![first.clone(), second.clone()],
        fail_next: Cell::new(false),
    });
    let cancelled = Rc::new(Cell::new(false));
    let active = AccountDevice::new(
        "PRIMARY",
        Some("Synthetic Desktop"),
        true,
        DeviceVerification::Verified,
        None,
    );
    let others = (1..=16).map(|index| {
        AccountDevice::new(
            &format!("OTHER{index}"),
            None,
            false,
            DeviceVerification::Unavailable,
            None,
        )
    });
    let rows = std::iter::once(active).chain(others).collect::<Vec<_>>();
    let signal = DropSignal(cancelled.clone());
    let responses = VecDeque::from([
        (
            first.clone(),
            Box::pin(async { Err(DeviceRequestError::RequestFailed) }) as DeviceListFuture,
        ),
        (first.clone(), Box::pin(async { Ok(rows) })),
        (
            first,
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
        ),
        (second.clone(), Box::pin(async { Ok(Vec::new()) })),
    ]);
    let devices = Rc::new(FixtureDevices::with_lists(responses));
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_account_directory(directory)
            .with_devices(devices.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("matrix-device-list-status").is_some());
        window.click("refresh-matrix-devices", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let current = "Synthetic Desktop, PRIMARY, this device, Verified";
        assert!(
            window.find_by_label(current).bounds().top()
                >= window.find("matrix-device-list").bounds().top()
        );
        let last = "Unnamed device, OTHER16, Verification unavailable";
        assert!(
            window.find_by_label(last).bounds().top()
                > window.find("matrix-device-list").bounds().bottom()
        );
        for _ in 0..4 {
            if window.find("matrix-device-list").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
        }
        assert_eq!(window.find("matrix-device-list").focused(), Some(true));
        window.press("end", cx);
        window.render_frame(cx);
        let last_row = window.find_by_label(last).bounds();
        let list = window.find("matrix-device-list").bounds();
        assert!(last_row.top() >= list.top() && last_row.bottom() <= list.bottom() + px(1.), "last device should be inside the scroll viewport after End: row {last_row:?}, list {list:?}");
        window.click("refresh-matrix-devices", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Loading devices…").len(), 1);
        assert_eq!(window.find("close-matrix-devices").focused(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("matrix-devices-dialog").is_none());
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_all_by_label("Your homeserver returned no devices.")
                .len(),
            1
        );
        assert!(window.try_find("matrix-device-list").is_none());
    })
    .unwrap();
    assert!(devices.lists.borrow().is_empty());
}

#[gpui_kit::test]
fn current_device_rename_preserves_identity_and_lets_the_user_retry(cx: &mut TestAppContext) {
    let rows = vec![
        AccountDevice::new(
            "HERE",
            Some("Current session"),
            true,
            DeviceVerification::Verified,
            Some("2025-10-09 08:53 UTC".into()),
        ),
        AccountDevice::new(
            "PEER",
            Some("Other session"),
            false,
            DeviceVerification::Verified,
            None,
        ),
    ];
    let devices = Rc::new(FixtureDevices::with_lists(VecDeque::from([(
        authenticated_account(),
        Box::pin(async { Ok(rows) }) as DeviceListFuture,
    )])));
    devices
        .renames
        .borrow_mut()
        .extend([Err(DeviceRequestError::RequestFailed), Ok(())]);
    let rooms = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_devices(devices.clone())
    });
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Rename this device").len(), 1);
        window.click("rename-current-device", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Device name").value(),
            Some("Current session")
        );
        assert_eq!(window.find_by_label("Device name").focused(), Some(true));
        window.press("cmd-a", cx);
        window.input("Discard this change", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Rename this device").focused(),
            Some(true)
        );
        assert!(window.try_find("rename-device-pane").is_none());
        assert_eq!(devices.renames.borrow().len(), 2);
        window.press("space", cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Device name").focused(), Some(true));
        window.press("cmd-a", cx);
        window.input("Synthetic Travel Laptop", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Device name").value(),
            Some("Synthetic Travel Laptop")
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("rename-device-error").is_some());
        assert_eq!(
            window.find_by_label("Device name").value(),
            Some("Synthetic Travel Laptop")
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("rename-device-pane").is_none());
        assert_eq!(window.find_all_by_label("Synthetic Travel Laptop, HERE, this device, Verified, Last active 2025-10-09 08:53 UTC").len(), 1);
        assert_eq!(window.find_all_by_label("Other session, PEER, Verified").len(), 1);
    }).unwrap();
    assert!(devices.renames.borrow().is_empty());
}

#[gpui_kit::test]
fn revokes_only_the_confirmed_other_device_after_reauthentication(cx: &mut TestAppContext) {
    let rows = vec![
        AccountDevice::new(
            "HERE",
            Some("Current session"),
            true,
            DeviceVerification::Verified,
            None,
        ),
        AccountDevice::new(
            "PEER",
            Some("Travel browser"),
            false,
            DeviceVerification::Verified,
            None,
        ),
        AccountDevice::new(
            "THIRD",
            Some("Other session"),
            false,
            DeviceVerification::Verified,
            None,
        ),
    ];
    let devices = Rc::new(FixtureDevices::with_lists(VecDeque::from([(
        authenticated_account(),
        Box::pin(async { Ok(rows) }) as DeviceListFuture,
    )])));
    let rooms = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_devices(devices.clone())
    });
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find_all_by_label("Actions for device HERE")
                .is_empty()
        );
        window.click(("device-actions", 1usize), cx);
        window.render_frame(cx);
        let action = window
            .find_by_label("Sign out this device")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(action.clone(), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("cancel-device-revocation").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("device-revocation-pane").is_none());
        assert_eq!(devices.revocation_attempts.get(), 0);
        window.click(("device-actions", 1usize), cx);
        window.render_frame(cx);
        window.click(action, cx);
        window.render_frame(cx);
        window.click("confirm-device-revocation", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Matrix password").focused(),
            Some(true)
        );
        assert_eq!(devices.revocation_attempts.get(), 1);
        window.input("synthetic-wrong-password", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("device-revocation-error").is_some());
        assert!(window.find_by_label("Matrix password").value().is_none());
        window.input("synthetic-password", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Actions for device PEER").len(), 0);
        assert_eq!(
            window.find_all_by_label("Actions for device THIRD").len(),
            1
        );
        assert_eq!(
            window
                .find_all_by_label("Current session, HERE, this device, Verified")
                .len(),
            1
        );
        assert_eq!(window.find("close-matrix-devices").focused(), Some(true));
    })
    .unwrap();
    assert_eq!(devices.revocation_attempts.get(), 3);
}

#[derive(Default)]
struct FixtureDevices {
    lists: RefCell<VecDeque<(AuthenticatedAccount, DeviceListFuture)>>,
    renames: RefCell<VecDeque<Result<(), DeviceRequestError>>>,
    revocation_attempts: Cell<usize>,
}

impl FixtureDevices {
    fn with_lists(lists: VecDeque<(AuthenticatedAccount, DeviceListFuture)>) -> Self {
        Self {
            lists: RefCell::new(lists),
            ..Self::default()
        }
    }
}

impl AccountDevices for FixtureDevices {
    fn list_devices(&self, account: AuthenticatedAccount) -> DeviceListFuture {
        let (expected, result) = self.lists.borrow_mut().pop_front().unwrap();
        assert_eq!(account, expected);
        result
    }

    fn rename_current_device(
        &self,
        account: AuthenticatedAccount,
        expected_device_id: String,
        name: DeviceName,
    ) -> DeviceChangeFuture {
        assert_eq!(account, authenticated_account());
        assert_eq!(expected_device_id, "HERE");
        assert_eq!(name.as_str(), "Synthetic Travel Laptop");
        let result = self
            .renames
            .borrow_mut()
            .pop_front()
            .expect("expected rename");
        Box::pin(async move { result })
    }

    fn begin_device_revocation(&self, request: DeviceRevocation) -> DeviceRevocationFuture {
        assert_eq!(request.account(), &authenticated_account());
        assert_eq!(request.current(), "HERE");
        assert_eq!(request.target(), "PEER");
        assert_eq!(self.revocation_attempts.replace(1), 0);
        Box::pin(async move {
            Ok(DeviceRevocationProgress::Reauthenticate(
                DeviceRevocationChallenge::new(request, "synthetic-challenge".into(), None, true),
            ))
        })
    }

    fn continue_device_revocation(
        &self,
        challenge: &DeviceRevocationChallenge,
        authorization: DeviceRevocationAuthorization,
    ) -> DeviceRevocationFuture {
        let DeviceRevocationAuthorization::Password(password) = authorization else {
            panic!("expected masked password authorization");
        };
        assert_eq!(challenge.revocation().target(), "PEER");
        assert_eq!(challenge.session(), "synthetic-challenge");
        let attempts = self.revocation_attempts.get();
        self.revocation_attempts.set(attempts + 1);
        let result = if attempts == 1 {
            assert_eq!(password.as_str(), "synthetic-wrong-password");
            DeviceRevocationProgress::Reauthenticate(challenge.clone())
        } else {
            assert_eq!(password.as_str(), "synthetic-password");
            DeviceRevocationProgress::Removed
        };
        Box::pin(async move { Ok(result) })
    }
}

#[gpui_kit::test]
fn device_verification_requires_a_match_and_waits_for_the_peer(cx: &mut TestAppContext) {
    use DeviceVerificationDecision as Decision;

    let account = authenticated_account();
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![account.clone()],
        fail_next: Cell::new(false),
    });
    let rows = vec![
        AccountDevice::new(
            "HERE",
            Some("Current session"),
            true,
            DeviceVerification::Unverified,
            None,
        ),
        AccountDevice::new(
            "PEER",
            Some("Other session"),
            false,
            DeviceVerification::Unverified,
            None,
        ),
    ];
    let verified = vec![AccountDevice::new(
        "PEER",
        Some("Other session"),
        false,
        DeviceVerification::Verified,
        None,
    )];
    let retry_rows = rows.clone();
    let rows_after_cancel = rows.clone();
    let fixture = Rc::new(FixtureDevices::with_lists(VecDeque::from([
        (
            account.clone(),
            Box::pin(async { Ok(rows) }) as DeviceListFuture,
        ),
        (account.clone(), Box::pin(async { Ok(retry_rows) })),
        (account.clone(), Box::pin(async { Ok(rows_after_cancel) })),
        (account, Box::pin(async { Ok(verified) })),
    ])));
    let verifier = Rc::new(FixtureVerifier::default());
    let rooms = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_account_directory(directory)
            .with_devices(fixture.clone())
            .with_device_verifier(verifier.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_all_by_label("Verify device HERE").is_empty());
        window.click(("verify-device", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Emoji 1: Dog").len(), 1);
        assert_eq!(window.find_all_by_label("Emoji 7: Cat").len(), 1);
        window.click("matrix-device-emoji-mismatch", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        verifier.decisions.borrow().as_slice(),
        &[Decision::Mismatch]
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_all_by_label("Verification was cancelled.")
                .len(),
            1
        );
        window.click("back-from-device-verification", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("verify-device", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("matrix-devices-dialog").is_none());
        choose_account_action("Devices", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("verify-device", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("matrix-device-emoji-match", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_all_by_label("Waiting for confirmation on the other device…")
                .len(),
            1
        );
        assert!(
            window
                .find_all_by_label("Device verification completed.")
                .is_empty()
        );
    })
    .unwrap();
    verifier.peer_confirmed.set(true);
    verifier.wake_progress();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_all_by_label("Device verification completed.")
                .len(),
            1
        );
        window.click("back-from-device-verification", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_all_by_label("Verify device PEER").is_empty());
        assert_eq!(
            window
                .find_all_by_label("Other session, PEER, Verified")
                .len(),
            1
        );
    })
    .unwrap();
    assert_eq!(
        verifier.decisions.borrow().as_slice(),
        &[Decision::Mismatch, Decision::Cancel, Decision::Match]
    );
    assert!(fixture.lists.borrow().is_empty());
}

#[derive(Default)]
struct FixtureVerifier {
    decisions: RefCell<Vec<DeviceVerificationDecision>>,
    accepted: RefCell<Vec<DeviceVerificationAttempt>>,
    latest: Rc<Cell<Option<DeviceVerificationDecision>>>,
    peer_confirmed: Rc<Cell<bool>>,
    waiting: Rc<Cell<Option<std::task::Waker>>>,
    notices: Rc<RefCell<VecDeque<DeviceVerificationNotice>>>,
    waiting_for_notice: Rc<Cell<Option<std::task::Waker>>>,
}

impl FixtureVerifier {
    fn wake_progress(&self) {
        if let Some(waiter) = self.waiting.take() {
            waiter.wake();
        }
    }

    fn push_notice(&self, notice: DeviceVerificationNotice) {
        self.notices.borrow_mut().push_back(notice);
        if let Some(waiter) = self.waiting_for_notice.take() {
            waiter.wake();
        }
    }
}

impl DeviceVerifier for FixtureVerifier {
    fn wait_for_verification_notice(
        &self,
        _: AuthenticatedAccount,
    ) -> DeviceVerificationNoticeFuture {
        let notices = self.notices.clone();
        let waiting = self.waiting_for_notice.clone();
        Box::pin(std::future::poll_fn(move |cx| {
            if let Some(notice) = notices.borrow_mut().pop_front() {
                Poll::Ready(Ok(notice))
            } else {
                waiting.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        }))
    }

    fn start_verification(
        &self,
        account: AuthenticatedAccount,
        device_id: String,
    ) -> StartDeviceVerificationFuture {
        assert_eq!(device_id, "PEER");
        self.latest.set(None);
        Box::pin(async move {
            Ok(DeviceVerificationAttempt {
                account,
                local_device: "HERE".into(),
                peer_device: device_id,
                flow_id: "synthetic-flow".into(),
            })
        })
    }

    fn accept_verification(
        &self,
        attempt: DeviceVerificationAttempt,
    ) -> StartDeviceVerificationFuture {
        self.latest.set(None);
        self.accepted.borrow_mut().push(attempt.clone());
        Box::pin(async move { Ok(attempt) })
    }

    fn verification_progress(
        &self,
        attempt: DeviceVerificationAttempt,
        previous: Option<DeviceVerificationProgress>,
    ) -> DeviceVerificationProgressFuture {
        assert_eq!(attempt.flow_id, "synthetic-flow");
        let latest = self.latest.clone();
        let peer_confirmed = self.peer_confirmed.clone();
        let waiting = self.waiting.clone();
        Box::pin(async move {
            let progress = match previous {
                None => DeviceVerificationProgress::WaitingForDevice,
                Some(DeviceVerificationProgress::WaitingForDevice) => {
                    let mut emojis = [VerificationEmoji {
                        symbol: "🐶",
                        description: "Dog",
                    }; 7];
                    emojis[6] = VerificationEmoji {
                        symbol: "🐱",
                        description: "Cat",
                    };
                    DeviceVerificationProgress::CompareEmoji(Box::new(emojis))
                }
                Some(DeviceVerificationProgress::CompareEmoji(_)) => {
                    std::future::poll_fn(|cx| match latest.get() {
                        Some(
                            DeviceVerificationDecision::Mismatch
                            | DeviceVerificationDecision::Cancel,
                        ) => Poll::Ready(DeviceVerificationProgress::Cancelled),
                        Some(DeviceVerificationDecision::Match) => {
                            Poll::Ready(DeviceVerificationProgress::WaitingForConfirmation)
                        }
                        None => {
                            waiting.set(Some(cx.waker().clone()));
                            Poll::Pending
                        }
                    })
                    .await
                }
                Some(DeviceVerificationProgress::WaitingForConfirmation) => {
                    std::future::poll_fn(|cx| {
                        if peer_confirmed.get() {
                            Poll::Ready(DeviceVerificationProgress::Completed)
                        } else {
                            waiting.set(Some(cx.waker().clone()));
                            Poll::Pending
                        }
                    })
                    .await
                }
                _ => panic!("unexpected verification stage"),
            };
            Ok(progress)
        })
    }

    fn decide_verification(
        &self,
        attempt: DeviceVerificationAttempt,
        decision: DeviceVerificationDecision,
    ) -> DeviceVerificationDecisionFuture {
        assert_eq!(attempt.peer_device, "PEER");
        self.decisions.borrow_mut().push(decision);
        self.latest.set(Some(decision));
        self.wake_progress();
        Box::pin(async { Ok(()) })
    }
}

#[gpui_kit::test]
fn incoming_device_verification_can_be_declined_and_only_opens_on_acceptance(
    cx: &mut TestAppContext,
) {
    let account = authenticated_account();
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![account.clone()],
        fail_next: Cell::new(false),
    });
    let devices = Rc::new(FixtureDevices::default());
    let verifier = Rc::new(FixtureVerifier::default());
    let rooms = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_account_directory(directory)
            .with_devices(devices)
            .with_device_verifier(verifier.clone())
    });
    let attempt = DeviceVerificationAttempt {
        account: account.clone(),
        local_device: "HERE".into(),
        peer_device: "PEER".into(),
        flow_id: "synthetic-flow".into(),
    };
    let request = IncomingDeviceVerification {
        attempt: attempt.clone(),
        device: AccountDevice::new(
            "PEER",
            Some("Synthetic Element"),
            false,
            DeviceVerification::Unverified,
            None,
        ),
        remaining: Duration::from_secs(60),
    };
    cx.run_until_parked();
    let mut other_request = request.clone();
    other_request.attempt.account =
        AuthenticatedAccount::new(account.user_id().into(), "https://different.test".into());
    verifier.push_notice(DeviceVerificationNotice::Requested(Box::new(other_request)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("incoming-matrix-verification").is_none());
    })
    .unwrap();

    let mut expiring = request.clone();
    expiring.remaining = Duration::from_secs(2);
    verifier.push_notice(DeviceVerificationNotice::Requested(Box::new(expiring)));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("incoming-matrix-verification").is_none());
    })
    .unwrap();

    verifier.push_notice(DeviceVerificationNotice::Requested(Box::new(
        request.clone(),
    )));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_all_by_label("Device verification requested by Synthetic Element")
                .len(),
            1
        );
        assert!(window.try_find("verify-matrix-device").is_none());
        window.click("decline-matrix-device-verification", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        verifier.decisions.borrow().as_slice(),
        &[DeviceVerificationDecision::Cancel]
    );
    assert!(verifier.accepted.borrow().is_empty());

    verifier.push_notice(DeviceVerificationNotice::Requested(Box::new(
        request.clone(),
    )));
    verifier.push_notice(DeviceVerificationNotice::Finished(attempt.flow_id.clone()));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("incoming-matrix-verification").is_none());
    })
    .unwrap();

    verifier.push_notice(DeviceVerificationNotice::Requested(Box::new(request)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("accept-matrix-device-verification", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(verifier.accepted.borrow().as_slice(), &[attempt]);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("incoming-matrix-verification").is_none());
        assert_eq!(window.find_all_by_label("Emoji 1: Dog").len(), 1);
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        verifier.decisions.borrow().as_slice(),
        &[
            DeviceVerificationDecision::Cancel,
            DeviceVerificationDecision::Cancel
        ]
    );
}

#[gpui_kit::test]
fn profile_keeps_edits_on_failure_and_loads_each_accounts_display_name(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test".into());
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![first.clone(), second.clone()],
        fail_next: Cell::new(false),
    });
    let profile = Rc::new(FixtureProfile::default());
    let rooms = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second.clone());
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_account_directory(directory)
            .with_profile(profile.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("workspace-account-menu").label(),
            Some(format!("Profile and account for {}", first.user_id()).as_str()),
        );
        open_account_menu(window, cx);
        window.find_by_label("Profile");
        window.find_by_label("Account");
        window.find_by_label("Edit profile picture");
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("matrix-profile-error").is_some());
        window.click("retry-matrix-profile", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Display name").value(),
            Some("Original Profile")
        );
        assert_eq!(window.find_by_label("Display name").focused(), Some(true));
        window.press("cmd-a", cx);
        window.input("Updated Profile", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Display name").value(),
            Some("Updated Profile")
        );
        assert!(window.try_find("matrix-profile-error").is_some());
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        profile.saves.borrow().as_slice(),
        &[
            (first.clone(), Some("Updated Profile".into())),
            (first.clone(), Some("Updated Profile".into()))
        ]
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edit-matrix-profile").is_none());
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        assert_eq!(
            window.find("workspace-account-menu").label(),
            Some(format!("Profile and account for {}", second.user_id()).as_str()),
        );
        window.find_by_label(&format!("{} · {}", second.user_id(), second.homeserver()));
        assert!(
            window
                .find_all_by_label(&format!("{} · {}", first.user_id(), first.homeserver()))
                .is_empty()
        );
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Display name").value(),
            Some("Second Profile")
        );
        window.input("Cancelled", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("edit-matrix-profile").is_none());
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .unwrap();
    assert_eq!(
        profile.loads.borrow().as_slice(),
        &[first.clone(), first, second]
    );
    assert_eq!(profile.saves.borrow().len(), 2);
}

#[derive(Default)]
struct FixtureProfile {
    loads: RefCell<Vec<AuthenticatedAccount>>,
    saves: RefCell<Vec<(AuthenticatedAccount, Option<String>)>>,
    picture: Rc<RefCell<Option<Vec<u8>>>>,
    picture_loads: RefCell<Vec<AuthenticatedAccount>>,
    next_picture_request: RefCell<Option<LoadProfilePictureFuture>>,
    picture_attempts: Rc<RefCell<Vec<AuthenticatedAccount>>>,
    fail_next_thumbnail: Rc<Cell<bool>>,
    workspace_thumbnails:
        RefCell<HashMap<AuthenticatedAccount, matrix_workspace_core::WorkspaceThumbnail>>,
    next_workspace_thumbnail: RefCell<
        Option<(
            AuthenticatedAccount,
            matrix_workspace_core::LoadWorkspaceThumbnailFuture,
        )>,
    >,
}

impl AccountProfile for FixtureProfile {
    fn load_display_name(&self, account: AuthenticatedAccount) -> LoadDisplayNameFuture {
        let mut loads = self.loads.borrow_mut();
        let initial_failure = loads.is_empty();
        let name = if account == authenticated_account() {
            "Original Profile"
        } else {
            "Second Profile"
        };
        loads.push(account);
        Box::pin(async move {
            if initial_failure {
                Err(ProfileError::RequestFailed)
            } else {
                Ok(Some(name.into()))
            }
        })
    }

    fn save_display_name(
        &self,
        account: AuthenticatedAccount,
        update: DisplayNameEdit,
    ) -> SaveDisplayNameFuture {
        let mut saves = self.saves.borrow_mut();
        let initial_failure = saves.is_empty();
        saves.push((account, update.value().map(str::to_owned)));
        Box::pin(async move {
            if initial_failure {
                Err(ProfileError::RequestFailed)
            } else {
                Ok(())
            }
        })
    }

    fn load_profile_picture(
        &self,
        account: AuthenticatedAccount,
    ) -> matrix_workspace_core::ProfilePictureOperation {
        self.picture_loads.borrow_mut().push(account.clone());
        if let Some(request) = self.next_picture_request.borrow_mut().take() {
            return matrix_workspace_core::ProfilePictureOperation::uncached(request);
        }
        let picture = (account == authenticated_account())
            .then(|| self.picture.borrow().clone())
            .flatten()
            .map_or(ProfilePicture::Unset, ProfilePicture::Thumbnail);
        matrix_workspace_core::ProfilePictureOperation::uncached(Box::pin(
            async move { Ok(picture) },
        ))
    }

    fn save_profile_picture(
        &self,
        account: AuthenticatedAccount,
        update: ProfilePictureEdit,
        _: Option<matrix_workspace_core::WorkspaceThumbnail>,
    ) -> SaveProfilePictureFuture {
        let attempts = self.picture_attempts.clone();
        let picture = self.picture.clone();
        let fail_thumbnail = self.fail_next_thumbnail.clone();
        Box::pin(async move {
            if fail_thumbnail.replace(false) {
                return Err(ProfileError::CachedPictureUnavailable);
            }
            let mut attempts = attempts.borrow_mut();
            let failed = attempts.is_empty();
            attempts.push(account);
            if failed {
                return Err(ProfileError::RequestFailed);
            }
            *picture.borrow_mut() = match update {
                ProfilePictureEdit::ReplacePng(bytes) => Some(bytes),
                ProfilePictureEdit::Clear => None,
            };
            Ok(())
        })
    }

    fn load_workspace_thumbnail(
        &self,
        account: AuthenticatedAccount,
    ) -> matrix_workspace_core::LoadWorkspaceThumbnailFuture {
        if self
            .next_workspace_thumbnail
            .borrow()
            .as_ref()
            .is_some_and(|(id, _)| id == &account)
        {
            return self.next_workspace_thumbnail.borrow_mut().take().unwrap().1;
        }
        let saved = self.workspace_thumbnails.borrow().get(&account).cloned();
        Box::pin(async move { saved })
    }
}

#[gpui_kit::test]
fn profile_picture_keeps_the_staged_image_on_failure_and_can_clear_it(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    let profile = Rc::new(FixtureProfile::default());
    let window = open_restored_workspace_with_services(cx, adapter, |services| {
        services.with_profile(profile.clone())
    });
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("synthetic-profile.png");
    image::RgbImage::from_pixel(600, 400, image::Rgb([83, 39, 196]))
        .save(&path)
        .unwrap();
    cx.run_until_parked();

    for cancel in [true, false] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            choose_account_action("Edit profile picture", window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("profile-picture-status").label(),
                Some("No profile picture set.")
            );
            window.click("choose-profile-picture", cx);
        })
        .unwrap();
        cx.simulate_path_prompt_response(|_| Some(vec![path.clone()]));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("profile-picture-status").label(),
                Some("New picture selected.")
            );
            window.click(
                if cancel {
                    "cancel-profile-picture"
                } else {
                    "save-profile-picture"
                },
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(
            profile.picture_attempts.borrow().len(),
            usize::from(!cancel)
        );
    }
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-picture-error").is_some());
        assert_eq!(
            window.find("profile-picture-status").label(),
            Some("New picture selected.")
        );
        window.click("save-profile-picture", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let uploaded = image::load_from_memory(profile.picture.borrow().as_ref().unwrap()).unwrap();
    assert_eq!((uploaded.width(), uploaded.height()), (256, 171));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("edit-matrix-profile-picture").is_none());
        assert_eq!(window.find_all("avatar-photo").len(), 1);
        choose_account_action("Edit profile picture", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("remove-profile-picture", cx);
        assert_eq!(
            window.find("profile-picture-status").label(),
            Some("The picture will be removed when you save.")
        );
        profile.fail_next_thumbnail.set(true);
        window.click("save-profile-picture", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(profile.picture.borrow().is_some());
    assert_eq!(profile.picture_attempts.borrow().len(), 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("profile-picture-error").label(),
            Some("Couldn’t clear the saved workspace photo. Try again.")
        );
        window.click("save-profile-picture", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(profile.picture.borrow().is_none());
    assert_eq!(&*profile.picture_loads.borrow(), &[authenticated_account()]);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("avatar-photo").is_none());
    })
    .unwrap();
    assert_eq!(
        &*profile.picture_attempts.borrow(),
        &[
            authenticated_account(),
            authenticated_account(),
            authenticated_account()
        ]
    );
}

#[gpui_kit::test]
fn workspace_picker_restores_the_inactive_accounts_thumbnail(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let saved =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let invalid =
        AuthenticatedAccount::new("@alice:third.test".into(), "https://third.test/".into());
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(32, 32, image::Rgb([13, 117, 200]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let profile = Rc::new(FixtureProfile::default());
    let thumbnail = matrix_workspace_core::WorkspaceThumbnail::from_png(png.into_inner()).unwrap();
    profile.workspace_thumbnails.borrow_mut().insert(
        invalid.clone(),
        matrix_workspace_core::WorkspaceThumbnail::from_png(b"\x89PNG\r\n\x1a\ncorrupt".to_vec())
            .unwrap(),
    );
    let ready = Rc::new(Cell::new(false));
    let waiting = Rc::new(RefCell::new(None::<Waker>));
    let delayed = poll_fn({
        let ready = ready.clone();
        let waiting = waiting.clone();
        move |cx| {
            if ready.get() {
                Poll::Ready(Some(thumbnail.clone()))
            } else {
                *waiting.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    });
    profile
        .next_workspace_thumbnail
        .replace(Some((saved.clone(), Box::pin(delayed))));
    let rooms = room_requests([
        Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(saved.clone());
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_profile(profile.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![first.clone(), saved.clone(), invalid],
                fail_next: Cell::new(false),
            }))
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.find_by_label("second.test · @alice:second.test");
        assert!(window.find_all("avatar-photo").is_empty());
        window.press("down", cx);
        window.press("down", cx);
    })
    .unwrap();
    ready.set(true);
    waiting.borrow_mut().take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let second = window.find_by_label("second.test · @alice:second.test");
        let photos = window.find_all("avatar-photo");
        assert_eq!(photos.len(), 1);
        assert!(photos[0].path().starts_with(second.path()));
        assert_eq!(
            profile.picture_loads.borrow().as_slice(),
            std::slice::from_ref(&first)
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(&*profile.picture_loads.borrow(), &[first, saved]);
}

#[gpui_kit::test]
fn workspace_picker_keeps_photos_and_selection_scoped_to_the_account(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let first_label = "matrix.example.org · @alice:example.org";
    let second_label = "second.test · @alice:second.test";
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(32, 32, image::Rgb([13, 117, 200]))
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    for (bytes, display_photo) in [
        (Some(png.into_inner()), true),
        (Some(b"not an image".to_vec()), false),
        (None, false),
    ] {
        let rooms = room_requests([
            Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture,
            Box::pin(async { Ok(Vec::new()) }),
        ]);
        rooms.expected_accounts.borrow_mut().push(second.clone());
        let profile = Rc::new(FixtureProfile::default());
        let loading = bytes.is_none();
        let cancelled = Rc::new(Cell::new(false));
        if loading {
            let signal = DropSignal(cancelled.clone());
            profile
                .next_picture_request
                .replace(Some(Box::pin(async move {
                    let _signal = signal;
                    pending().await
                })));
        }
        profile.picture.replace(bytes);
        let window = open_restored_workspace_with_services(cx, rooms, |services| {
            services
                .with_profile(profile.clone())
                .with_account_directory(Rc::new(FixtureAccountDirectory {
                    accounts: vec![first.clone(), second.clone()],
                    fail_next: Cell::new(false),
                }))
        });
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find_all("avatar-photo").len(),
                usize::from(display_photo) * 2
            );
            open_account_picker(window, cx);
            assert_eq!(window.find_by_label(first_label).checked(), Some(true));
            assert_ne!(window.find_by_label(second_label).checked(), Some(true));
            assert_eq!(
                window.find_all("avatar-photo").len(),
                usize::from(display_photo) * 3
            );
            window.press("down", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(cancelled.get(), loading);
        cx.simulate_window_resize(window, size(px(620.), px(780.)));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("avatar-photo").is_none());
            window.click("open-channel-navigation", cx);
            window.render_frame(cx);
            open_account_picker(window, cx);
            let first_row = window.find_by_label(first_label);
            let second_row = window.find_by_label(second_label);
            assert_ne!(first_row.checked(), Some(true));
            assert_eq!(second_row.checked(), Some(true));
            let picker = window.find_by_label("Workspaces");
            assert!(picker.bounds().left() >= px(0.));
            assert!(picker.bounds().right() <= px(620.));
            let photos = window.find_all("avatar-photo");
            assert_eq!(photos.len(), usize::from(display_photo));
            if let Some(photo) = photos.first() {
                assert!(photo.path().starts_with(first_row.path()));
            }
            window.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let menus = window.find_all_by_label("Workspaces");
            assert!(menus.is_empty(), "{menus:?}");
            assert_eq!(window.find("workspace-switcher").focused(), Some(true));
        })
        .unwrap();
        assert_eq!(
            &*profile.picture_loads.borrow(),
            &[first.clone(), second.clone()]
        );
    }
}

struct FixtureAccountDirectory {
    accounts: Vec<AuthenticatedAccount>,
    fail_next: Cell<bool>,
}

impl AccountDirectory for FixtureAccountDirectory {
    fn saved_accounts(&self) -> SavedAccountsFuture {
        let accounts = self.accounts.clone();
        Box::pin(async move { Ok(accounts) })
    }

    fn activate_account(&self, account: AuthenticatedAccount) -> AccountActivationFuture {
        assert!(self.accounts.contains(&account));
        let fail = self.fail_next.replace(false);
        Box::pin(async move {
            if fail {
                Err(SessionRestoreError::RestoreFailed)
            } else {
                Ok(account)
            }
        })
    }
}

#[gpui_kit::test]
fn cached_rooms_remain_readable_until_history_refreshes_on_reconnect(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!empty:example.org", "empty", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.directory_source.set(MatrixDataSource::DeviceCache);
    let saved = Message::new("$saved", "Maya", "09:30", "Cached synthetic message");
    let cached = RoomHistoryPage {
        source: MatrixDataSource::DeviceCache,
        timeline: RoomTimeline {
            messages: vec![saved.clone()],
            ..RoomTimeline::default()
        },
        previous: Some("offline-edge".into()),
    };
    let cached_again = cached.clone();
    let reconnect = Rc::new(Cell::new(false));
    let sync_waker = Rc::new(Cell::new(None::<std::task::Waker>));
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn({
            let reconnect = reconnect.clone();
            let sync_waker = sync_waker.clone();
            move |cx| {
                if reconnect.get() {
                    Poll::Ready(Ok(RoomSyncBatch::default()))
                } else {
                    sync_waker.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            }
        })));
    let refresh = Rc::new(Cell::new(false));
    let refresh_waker = Rc::new(Cell::new(None::<std::task::Waker>));
    adapter.updates.borrow_mut().push_back(Box::pin(async {
        Ok(RoomSyncBatch {
            timelines: vec![RoomTimelineUpdate {
                room_id: "!studio:example.org".into(),
                timeline: RoomTimeline {
                    messages: vec![Message::new(
                        "$live",
                        "Nora",
                        "09:32",
                        "Message received during refresh",
                    )],
                    ..RoomTimeline::default()
                },
            }],
            ..RoomSyncBatch::default()
        })
    }));
    let pages: [(_, RoomHistoryFuture); 5] = [
        ("!studio:example.org", Box::pin(async { Ok(cached) })),
        (
            "!studio:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::DeviceCache,
                    timeline: RoomTimeline {
                        messages: vec![Message::new(
                            "$earlier",
                            "Maya",
                            "08:40",
                            "Older cached message",
                        )],
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            "!empty:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::DeviceCache,
                    ..RoomHistoryPage::default()
                })
            }),
        ),
        ("!studio:example.org", Box::pin(async { Ok(cached_again) })),
        (
            "!studio:example.org",
            Box::pin(std::future::poll_fn({
                let refresh = refresh.clone();
                let refresh_waker = refresh_waker.clone();
                move |cx| {
                    if refresh.get() {
                        Poll::Ready(Ok(RoomHistoryPage {
                            source: MatrixDataSource::Homeserver,
                            timeline: RoomTimeline {
                                messages: vec![
                                    saved.clone(),
                                    Message::new("$new", "Nora", "09:31", "New synthetic message"),
                                ],
                                ..RoomTimeline::default()
                            },
                            previous: Some("online-page".into()),
                        }))
                    } else {
                        refresh_waker.set(Some(cx.waker().clone()));
                        Poll::Pending
                    }
                }
            })),
        ),
    ];
    adapter.history.borrow_mut().extend(pages);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cached-room-history").is_some());
        assert!(window.try_find(("message-content", 0usize)).is_some());
        window.click("load-earlier-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("cached-room-history");
        assert_eq!(mounted_message_indices(window, 4), vec![0, 1]);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("channel-cached-history-empty").is_some());
        assert!(window.try_find("cached-room-history").is_none());
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Draft kept across reconnect", cx);
    })
    .unwrap();
    reconnect.set(true);
    sync_waker.take().unwrap().wake();
    cx.run_until_parked();
    assert_eq!(
        adapter.requested_history.borrow().last().unwrap().1,
        RoomHistoryRequest::Refresh
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(mounted_message_indices(window, 4), vec![0, 1]);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Draft kept across reconnect")
        );
    })
    .unwrap();
    refresh.set(true);
    refresh_waker.take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("load-earlier-history").is_some());
        assert!(window.try_find("cached-room-history").is_none());
        assert_eq!(mounted_message_indices(window, 4), vec![0, 1, 2]);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Draft kept across reconnect")
        );
    })
    .unwrap();
    assert!(adapter.history.borrow().is_empty());
}

#[gpui_kit::test]
fn refresh_retries_with_the_cached_timeline_and_unsent_draft(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let message = Message::new("$saved", "Maya", "09:30", "Cached synthetic message");
    let cached = RoomHistoryPage {
        source: MatrixDataSource::DeviceCache,
        timeline: RoomTimeline {
            messages: vec![message],
            ..RoomTimeline::default()
        },
        previous: None,
    };
    let ready = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None));
    let refresh = std::future::poll_fn({
        let ready = ready.clone();
        let waiting = waiting.clone();
        move |cx| {
            if ready.get() {
                Poll::Ready(Ok(RoomHistoryPage {
                    timeline: RoomTimeline {
                        has_unavailable_encrypted_events: true,
                        ..RoomTimeline::default()
                    },
                    ..RoomHistoryPage::default()
                }))
            } else {
                waiting.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        }
    });
    adapter.history.borrow_mut().extend([
        (
            "!studio:example.org",
            Box::pin(async { Ok(cached) }) as RoomHistoryFuture,
        ),
        (
            "!studio:example.org",
            Box::pin(async { Err(RoomHistoryError::RequestFailed) }) as RoomHistoryFuture,
        ),
        (
            "!studio:example.org",
            Box::pin(refresh) as RoomHistoryFuture,
        ),
    ]);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Unsent draft during history refresh", cx);
        window.click("refresh-cached-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cached-history-refreshing").is_none());
        assert!(window.try_find(("message-content", 0usize)).is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent draft during history refresh")
        );
        window.click("refresh-cached-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cached-history-refreshing").is_some());
        assert!(window.try_find(("message-content", 0usize)).is_some());
    })
    .unwrap();
    assert_eq!(
        adapter.requested_history.borrow().last().unwrap().1,
        RoomHistoryRequest::Refresh
    );
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cached-history-refreshing").is_some());
        assert!(window.try_find(("message-content", 0usize)).is_some());
    })
    .unwrap();
    ready.set(true);
    waiting.take().unwrap().wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("cached-history-refreshing").is_none());
        assert!(window.try_find("channel-history-encrypted").is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Unsent draft during history refresh")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn newly_received_invitation_retries_then_adds_the_room(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let released = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None));
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(std::future::poll_fn({
            let released = released.clone();
            let waiting = waiting.clone();
            move |cx| {
                if released.get() {
                    Poll::Ready(Ok(RoomSyncBatch {
                        directory: Some(RoomDirectory {
                            source: MatrixDataSource::Homeserver,
                            joined: vec![joined_channel()],
                            spaces: Vec::new(),
                            invitations: vec![launch_invitation()],
                        }),
                        ..RoomSyncBatch::default()
                    }))
                } else {
                    waiting.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            }
        })));
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let responses: [InvitationFuture; 2] = [
        Box::pin(async { Err(InvitationError::RequestFailed) }),
        Box::pin(async {
            Ok(Some(Room::new(
                "!launch:example.org",
                "Launch",
                "",
                0,
                Vec::new(),
            )))
        }),
    ];
    adapter.invitation_actions.borrow_mut().extend(responses);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        assert!(window.try_find("room-invitations").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    released.set(true);
    waiting.take().expect("wait for a sync invitation").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-invitations").is_some());
        assert!(window.find_by_label("Message #studio").value().is_some());
        let accept = window
            .find_by_label("Accept invitation to Launch")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(accept, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find_by_label("Could not respond. Try again.")
                .label()
                .is_some()
        );
        let accept = window
            .find_by_label("Accept invitation to Launch")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(accept, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-invitations").is_none());
        assert_eq!(window.find_all_by_label("Open #Launch").len(), 1);
        assert!(window.find_by_label("Message #studio").value().is_some());
    })
    .unwrap();
    assert_eq!(
        adapter.responded.borrow().as_slice(),
        &[
            ("!launch:example.org".into(), InvitationResponse::Accept),
            ("!launch:example.org".into(), InvitationResponse::Accept),
        ]
    );
}

#[gpui_kit::test]
fn sign_out_cancels_the_active_invitation_request(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    adapter.invitations.borrow_mut().push(launch_invitation());
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    adapter
        .invitation_actions
        .borrow_mut()
        .push_back(Box::pin(async move {
            let _signal = signal;
            pending().await
        }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let decline = window
            .find_by_label("Decline invitation to Launch")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(decline, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        adapter.responded.borrow().as_slice(),
        &[("!launch:example.org".into(), InvitationResponse::Decline)]
    );
    assert!(!cancelled.get());
    cx.update_window(window, |_, window, cx| {
        choose_account_action("Sign out", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("room-invitations").is_none());
    })
    .unwrap();
}

fn launch_invitation() -> RoomInvitation {
    RoomInvitation {
        room_id: "!launch:example.org".into(),
        name: "Launch".into(),
        inviter: Some("@maya:example.org".into()),
    }
}

#[gpui_kit::test]
fn opens_direct_chat_with_enter_and_preserves_the_channel_draft(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    for room in [
        "!studio:example.org",
        "!dm:example.org",
        "!studio:example.org",
    ] {
        adapter
            .history
            .borrow_mut()
            .push_back((room, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let responses: [DirectChatFuture; 2] = [
        Box::pin(async { Err(DirectChatError::RequestFailed) }),
        Box::pin(async {
            Ok(Room::new("!dm:example.org", "Maya Chen", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Direct))
        }),
    ];
    adapter.direct_chats.borrow_mut().extend(responses);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Keep this channel draft", cx);
        window.click("new-direct-message", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Matrix user ID").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("open-direct-chat-error").is_some());
        assert!(adapter.direct_peers.borrow().is_empty());
        window.input("@maya:example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("open-direct-chat-error").label(),
            Some("Could not open the conversation. Try again.")
        );
        window.click("cancel-direct-chat", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this channel draft")
        );
        window.click("new-direct-message", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("@maya:example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("direct-message-user-id").is_none());
        assert_eq!(window.find_by_label("Message Maya Chen").value(), Some(""));
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this channel draft")
        );
    })
    .unwrap();
    assert_eq!(
        adapter.direct_peers.borrow().as_slice(),
        &["@maya:example.org", "@maya:example.org"]
    );
}

#[gpui_kit::test]
fn creates_a_channel_with_enter_and_keeps_the_name_when_the_homeserver_denies_it(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!planning:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let responses: [ChannelCreationFuture; 2] = [
        Box::pin(async { Err(ChannelCreationError::PermissionDenied) }),
        Box::pin(async {
            Ok(Room::new(
                "!planning:example.org",
                "Project planning",
                "",
                0,
                Vec::new(),
            ))
        }),
    ];
    adapter.channel_requests.borrow_mut().extend(responses);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("new-channel", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Channel name").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("create-channel-error").label(),
            Some("Enter a channel name.")
        );
        assert!(adapter.channel_names.borrow().is_empty());
        window.input("  Project planning  ", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("create-channel-error").label(),
            Some("The homeserver denied channel creation."),
        );
        assert_eq!(
            window.find_by_label("Channel name").value(),
            Some("  Project planning  "),
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("channel-name").is_none());
        assert_eq!(
            window.find_by_label("Message #Project planning").focused(),
            Some(true)
        );
    })
    .unwrap();
    assert_eq!(
        adapter.channel_names.borrow().as_slice(),
        &["Project planning", "Project planning"],
    );
}

#[gpui_kit::test]
fn joins_by_alias_from_the_keyboard_and_preserves_input_after_a_refusal(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!support:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let requests: [ChannelJoinFuture; 2] = [
        Box::pin(async { Err(ChannelJoinError::PermissionDenied) }),
        Box::pin(async {
            Ok(Room::new(
                "!support:example.org",
                "support",
                "",
                0,
                Vec::new(),
            ))
        }),
    ];
    adapter.channel_joins.borrow_mut().extend(requests);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("new-channel", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find_by_label("Matrix room alias or room ID")
                .focused(),
            Some(true)
        );
        window.input("#support:example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("join-channel-error").label(),
            Some("The homeserver denied access. Ask a room member for an invitation."),
        );
        assert_eq!(
            window.find_by_label("Matrix room alias or room ID").value(),
            Some("#support:example.org")
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("channel-address").is_none());
        assert_eq!(
            window.find_by_label("Message #support").focused(),
            Some(true)
        );
        assert_eq!(window.find_all_by_label("Open #support").len(), 1);
    })
    .unwrap();
    assert_eq!(
        adapter.joined_addresses.borrow().as_slice(),
        &["#support:example.org", "#support:example.org"],
    );
}

#[gpui_kit::test]
fn opens_direct_and_group_conversations_from_the_dms_view(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!person:example.org", "Synthetic Person", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Direct),
            Room::new("!group:example.org", "Synthetic Group", "", 1, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Group),
        ])
    }) as FixtureRoomListFuture]);
    for id in [
        "!studio:example.org",
        "!person:example.org",
        "!group:example.org",
        "!studio:example.org",
    ] {
        adapter
            .history
            .borrow_mut()
            .push_back((id, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Channel draft", cx);
        window.click("rail-dms", cx);
        window.render_frame(cx);
        window.find_by_label("DMs, current view");
        assert_eq!(
            window.find("sidebar-destination-heading").label(),
            Some("DMs")
        );
        let header = window.find("sidebar-destination-header").bounds();
        let new_message = window
            .within("sidebar-destination-header")
            .find("new-direct-message")
            .bounds();
        assert!(new_message.bottom() <= header.bottom());
        assert!(header.bottom() <= window.find("conversation-sidebar-list").bounds().top());
        assert!(
            window
                .within("conversation-sidebar-list")
                .try_find("new-direct-message")
                .is_none()
        );
        window.find("direct-messages-section");
        window.find("group-conversations-section");
        assert!(window.find_all_by_label("Open #studio").is_empty());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Channel draft")
        );
        let direct = window
            .find_by_label("Open Synthetic Person")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(direct, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(900.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("rail-dms").is_none());
        assert_eq!(
            window.find("sidebar-nav-dms").label(),
            Some("DMs, current view")
        );
        window
            .within("sidebar-destination-header")
            .find("new-direct-message");
        window.find_by_label("Message Synthetic Person");
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Message Synthetic Person");
        window.find_by_label("Browse direct messages");
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.find("sidebar-nav-dms");
        window
            .within("sidebar-destination-header")
            .find("new-direct-message");
        let group = window
            .find_by_label("Open Synthetic Group")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(group, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Message Synthetic Group");
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("sidebar-nav-home", cx);
        window.render_frame(cx);
        window.find_by_label("Home, current view");
        assert!(window.try_find("sidebar-destination-heading").is_none());
        window
            .within("conversation-sidebar-list")
            .find("new-direct-message");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Channel draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn activity_tracks_unread_rooms_and_invitations_across_desktop_and_narrow(cx: &mut TestAppContext) {
    let mut studio = joined_channel();
    studio.read_state = RoomReadState::default();
    let review = Room::new("!review:example.org", "review", "", 4, Vec::new());
    let rooms = vec![studio, review];
    let joined = rooms.clone();
    let adapter = room_requests([Box::pin(async { Ok(joined) }) as FixtureRoomListFuture]);
    for room_id in [
        "!studio:example.org",
        "!review:example.org",
        "!studio:example.org",
    ] {
        adapter
            .history
            .borrow_mut()
            .push_back((room_id, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let update = Rc::new(Cell::new(None));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let update = update.clone();
        let waiting = waiting.clone();
        move |cx| {
            if let Some(update) = update.take() {
                Poll::Ready(Ok(update))
            } else {
                waiting.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        }
    })));

    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Studio draft", cx);
        window.click("rail-activity", cx);
        window.render_frame(cx);
        window.find_by_label("Activity, current view");
        assert_eq!(
            window.find("sidebar-destination-heading").label(),
            Some("Activity")
        );
        assert!(window.try_find("new-direct-message").is_none());
        window.find("unread-conversations-section");
        window.find_by_label("Open #review");
        assert!(window.find_all_by_label("Open #studio").is_empty());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Studio draft")
        );
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Browse activity");
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("sidebar-destination-heading").label(),
            Some("Activity")
        );
        for id in [
            "sidebar-nav-home",
            "sidebar-nav-dms",
            "sidebar-nav-activity",
        ] {
            window.press("tab", cx);
            assert_eq!(window.find(id).focused(), Some(true));
        }
        window.press("tab", cx);
        assert_eq!(window.find_by_label("Open #review").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("conversation-sidebar").is_none());
        window.find_by_label("Message #review");
    })
    .unwrap();

    update.set(Some(RoomSyncBatch {
        directory: Some(RoomDirectory {
            joined: rooms,
            invitations: vec![launch_invitation()],
            ..RoomDirectory::default()
        }),
        read_updates: vec![RoomReadUpdate {
            room_id: "!review:example.org".into(),
            state: RoomReadState::default(),
        }],
        ..RoomSyncBatch::default()
    }));
    waiting.take().expect("sync is waiting").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.find("activity-empty");
        window.find_by_label("Accept invitation to Launch");
        assert!(window.find_all_by_label("Open #review").is_empty());
        window.click("sidebar-nav-home", cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Studio draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn finder_shows_duplicate_channels_in_context_and_uses_dm_photos(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            Room::new("!product-general:example.org", "Algemeen", "", 0, vec![]),
            Room::new("!ops-general:example.org", "Algemeen", "", 0, vec![]),
            Room::new("!projects-general:example.org", "Algemeen", "", 0, vec![]),
            Room::new("!sales-general:example.org", "Algemeen", "", 0, vec![]),
            Room::new("!dm:example.org", "Sam Lee", "", 0, vec![])
                .with_kind(matrix_workspace_core::RoomKind::Direct)
                .with_direct_peer_avatar(MemberAvatar::from_mxc("mxc://example.org/new")),
        ])
    }) as FixtureRoomListFuture]);
    let space = |id: &str, name: &str, children: &[&str]| MatrixSpace {
        id: id.into(),
        name: name.into(),
        child_ids: children.iter().map(|id| (*id).into()).collect(),
    };
    adapter.spaces.borrow_mut().extend([
        space(
            "!product:example.org",
            "Product",
            &["!product-general:example.org", "!projects:example.org"],
        ),
        space(
            "!projects:example.org",
            "Projects",
            &["!projects-general:example.org", "!projects:example.org"],
        ),
        space(
            "!operations:example.org",
            "Operations",
            &["!ops-general:example.org", "!projects:example.org"],
        ),
        space(
            "!sales:example.org",
            "Sales",
            &["!sales-general:example.org", "!ops-general:example.org"],
        ),
    ]);
    adapter.history.borrow_mut().push_back((
        "!projects-general:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let avatars = Rc::new(FixtureMemberAvatars::new());
    let window = open_restored_workspace_with_services(cx, adapter.clone(), |services| {
        services.with_member_avatars(avatars.clone())
    });
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("top-bar-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for path in [
            "Product",
            "Product / Projects",
            "Operations",
            "Sales · !sales-general:example.org",
        ] {
            assert_eq!(
                window
                    .find_all_by_label(&format!("Open #Algemeen, Channel, {path}"))
                    .len(),
                1,
                "{path}"
            );
        }
        window
            .within("workspace-conversation-finder")
            .find("avatar-photo");
        window.input("algemeen operations projects", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #Algemeen, Channel, Operations / Projects");
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        adapter.requested_history.borrow()[0].0,
        "!projects-general:example.org"
    );
}

#[gpui_kit::test]
fn groups_spaces_and_reveals_nested_channels_without_losing_drafts(cx: &mut TestAppContext) {
    let adapter = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new("!oncall:example.org", "on-call", "", 0, Vec::new()),
            Room::new(
                "!operations-general:example.org",
                "general",
                "",
                0,
                Vec::new(),
            ),
            Room::new("!product-general:example.org", "general", "", 0, Vec::new()),
            Room::new("!ungrouped:example.org", "lounge", "", 0, Vec::new()),
            Room::new("!person:example.org", "Synthetic Person", "", 0, Vec::new())
                .with_kind(matrix_workspace_core::RoomKind::Direct),
        ])
    }) as FixtureRoomListFuture]);
    adapter.spaces.borrow_mut().extend([
        MatrixSpace {
            id: "!product:example.org".into(),
            name: "Product".into(),
            child_ids: vec![
                "!studio:example.org".into(),
                "!product-general:example.org".into(),
            ],
        },
        MatrixSpace {
            id: "!operations:example.org".into(),
            name: "Operations".into(),
            child_ids: vec![
                "!operations-general:example.org".into(),
                "!studio:example.org".into(),
                "!nested:example.org".into(),
            ],
        },
        MatrixSpace {
            id: "!nested:example.org".into(),
            name: "Nested".into(),
            child_ids: vec![
                "!operations:example.org".into(),
                "!oncall:example.org".into(),
            ],
        },
        MatrixSpace {
            id: "!empty:example.org".into(),
            name: "Empty".into(),
            child_ids: vec!["!not-joined:example.org".into()],
        },
    ]);
    for room_id in [
        "!studio:example.org",
        "!oncall:example.org",
        "!studio:example.org",
    ] {
        adapter
            .history
            .borrow_mut()
            .push_back((room_id, Box::pin(async { Ok(RoomHistoryPage::default()) })));
    }
    let window = open_restored_workspace(cx, adapter);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("workspace-space-picker").is_none());
        assert_eq!(window.find_all_by_label("Open #general").len(), 2);
        assert_eq!(window.find_all_by_label("Open #studio").len(), 2);
        assert_eq!(
            window.find_all_by_label("Collapse Space Operations").len(),
            1
        );
        assert_eq!(window.find_all_by_label("Collapse Space Nested").len(), 1);
        window.find("ungrouped-channel-heading");
        window.find_by_label("Open #lounge");
        window.find_by_label("Open Synthetic Person");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Keep the open draft", cx);
        let operations = window
            .find_by_label("Collapse Space Operations")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(operations, cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Expand Space Operations").focused(),
            Some(true)
        );
        assert!(window.find_all_by_label("Open #on-call").is_empty());
        assert_eq!(window.find_all_by_label("Open #studio").len(), 1);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep the open draft")
        );
        window.press("space", cx);
        window.render_frame(cx);
        window.find_by_label("Open #on-call");
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.find_all_by_label("Open #on-call").is_empty());
        window.click("workspace-conversation-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("on-call", cx);
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Open #on-call");
        assert_eq!(
            window.find_by_label("Message #on-call").focused(),
            Some(true)
        );
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.find_by_label("Collapse Space Nested");
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep the open draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn starts_a_group_from_direct_messages_and_preserves_input_on_a_validation_error(
    cx: &mut TestAppContext,
) {
    let adapter = room_requests([Box::pin(async { Ok(Vec::new()) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!group:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    let requests: [GroupCreationFuture; 2] = [
        Box::pin(async { Err(GroupCreationError::MissingPeers) }),
        Box::pin(async {
            Ok(
                Room::new("!group:example.org", "Alex, Sam", "", 0, Vec::new())
                    .with_kind(matrix_workspace_core::RoomKind::Group),
            )
        }),
    ];
    adapter.group_requests.borrow_mut().extend(requests);
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("rail-dms", cx);
        window.render_frame(cx);
        assert!(window.find("direct-messages-empty").visible());
        window
            .within("sidebar-destination-header")
            .click("new-direct-message", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Matrix user IDs").focused(),
            Some(true)
        );
        window.input("@alex:example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("create-group-error").label(),
            Some("Enter at least two different Matrix user IDs."),
        );
        assert_eq!(
            window.find_by_label("Matrix user IDs").value(),
            Some("@alex:example.org")
        );
        window.input(", @sam:example.org", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("group-participants").is_none());
        assert_eq!(
            window.find_by_label("Message Alex, Sam").focused(),
            Some(true)
        );
        assert_eq!(window.find_all_by_label("Open Alex, Sam").len(), 1);
    })
    .unwrap();
    assert_eq!(
        adapter.group_members.borrow().as_slice(),
        &[
            vec!["@alex:example.org"],
            vec!["@alex:example.org", "@sam:example.org"]
        ],
    );
}

#[gpui_kit::test]
fn cancels_and_retries_account_history_recovery_without_losing_the_draft(cx: &mut TestAppContext) {
    check_recovery_dialog(cx, false);
}

#[gpui_kit::test]
fn shows_partial_account_history_recovery_at_narrow_width(cx: &mut TestAppContext) {
    check_recovery_dialog(cx, true);
}

fn check_recovery_dialog(cx: &mut TestAppContext, partial: bool) {
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    rooms.history.borrow_mut().extend([
        (
            "!studio:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: Vec::new(),
                        has_unavailable_encrypted_events: true,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }) as RoomHistoryFuture,
        ),
        (
            "!studio:example.org",
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: vec![Message::new(
                            "$old",
                            "Maya",
                            "09:15",
                            "Restored synthetic message",
                        )],
                        has_unavailable_encrypted_events: false,
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }) as RoomHistoryFuture,
        ),
    ]);
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    let incorrect = "synthetic incorrect key";
    let valid = "synthetic valid key";
    let recovery = Rc::new(FixtureRecovery(RefCell::new(VecDeque::from([
        (
            incorrect,
            Box::pin(async { Err(HistoryRecoveryError::KeyMismatch) }) as HistoryRecoveryFuture,
        ),
        (
            valid,
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
        ),
        (
            valid,
            Box::pin(async { Err(HistoryRecoveryError::RequestFailed) }),
        ),
        (
            valid,
            Box::pin(async move {
                Ok(if partial {
                    HistoryRecoveryOutcome::Partial
                } else {
                    HistoryRecoveryOutcome::Finished
                })
            }),
        ),
    ]))));
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_encryption_recovery(recovery.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Keep this draft", cx);
        window.click("recover-encrypted-history", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Matrix recovery key").focused(),
            Some(true)
        );
    })
    .unwrap();
    if partial {
        cx.simulate_window_resize(window, size(px(620.), px(780.)));
    }
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("use-saved-history-backup-key").is_none());
        window.click("matrix-history-recovery-key", cx);
        window.input(incorrect, cx);
        assert_eq!(window.find_by_label("Matrix recovery key").value(), None);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("history-recovery-error").label(),
            Some("This key or passphrase could not unlock the active Matrix backup.")
        );
        window.click("matrix-history-recovery-key", cx);
        window.input(valid, cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("history-recovery-status").label(),
            Some("Retrieving keys for the joined conversations…")
        );
        window.click("cancel-history-recovery", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        cancelled.get(),
        "closing the dialog must drop the pending request"
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("matrix-history-recovery-key").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft")
        );
        window.click("recover-encrypted-history", cx);
        window.render_frame(cx);
        window.input(valid, cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("history-recovery-error").label(),
            Some("Could not download the keys. Check your connection and try again.")
        );
        window.click("matrix-history-recovery-key", cx);
        window.input(valid, cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("history-recovery-status").label(),
            Some(if partial {
                "Recovered some keys. Some conversations may still have encrypted messages."
            } else {
                "Recovered available keys for this account."
            })
        );
        window.click("cancel-history-recovery", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("matrix-history-recovery-key").is_none());
        assert!(window.try_find("recover-encrypted-history").is_none());
        assert!(window.try_find(("message-content", 0usize)).is_some());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft")
        );
    })
    .unwrap();
    assert!(recovery.0.borrow().is_empty());
}

struct FixtureRecovery(RefCell<VecDeque<(&'static str, HistoryRecoveryFuture)>>);

impl EncryptionRecovery for FixtureRecovery {
    fn recover_account_history(
        &self,
        account: AuthenticatedAccount,
        request: HistoryRecoveryRequest,
    ) -> HistoryRecoveryFuture {
        assert_eq!(account, authenticated_account());
        let (expected, result) = self
            .0
            .borrow_mut()
            .pop_front()
            .expect("scripted recovery attempt");
        assert_eq!(request.into_key().as_str(), expected);
        result
    }
}

type FixtureRoomListFuture = Pin<Box<dyn Future<Output = Result<Vec<Room>, RoomDirectoryError>>>>;

struct RoomRequests {
    rooms: RefCell<VecDeque<FixtureRoomListFuture>>,
    directory_source: Cell<MatrixDataSource>,
    history: RefCell<VecDeque<(&'static str, RoomHistoryFuture)>>,
    requested_history: RefCell<Vec<(String, RoomHistoryRequest)>>,
    participants: RefCell<VecDeque<(&'static str, RoomMentionTargetsFuture)>>,
    sends: RefCell<VecDeque<SendTextFuture>>,
    uploads: RefCell<VecDeque<SendAttachmentFuture>>,
    uploaded: RefCell<Vec<OutgoingAttachment>>,
    downloads: RefCell<VecDeque<DownloadAttachmentFuture>>,
    downloaded: RefCell<Vec<(String, String)>>,
    edits: RefCell<VecDeque<EditMessageFuture>>,
    edited: RefCell<Vec<OutgoingMessageEdit>>,
    deletions: RefCell<VecDeque<RedactMessageFuture>>,
    deleted: RefCell<Vec<OutgoingMessageRedaction>>,
    reactions: RefCell<VecDeque<ReactionFuture>>,
    reacted: RefCell<Vec<OutgoingReaction>>,
    sent: RefCell<Vec<OutgoingText>>,
    updates: RefCell<VecDeque<RoomSyncFuture>>,
    message_permalink_requests:
        RefCell<VecDeque<(&'static str, &'static str, MessagePermalinkFuture)>>,
    pin_requests: RefCell<VecDeque<(Vec<String>, ReferencedMessagesFuture)>>,
    context_requests: RefCell<VecDeque<(&'static str, MessageContextFuture)>>,
    thread_requests: RefCell<VecDeque<(&'static str, Option<&'static str>, MessageThreadFuture)>>,
    pin_changes: RefCell<VecDeque<(&'static str, bool, PinChangeFuture)>>,
    favorites: RefCell<VecDeque<(&'static str, bool, RoomFavoriteFuture)>>,
    read_receipts: RefCell<VecDeque<MarkRoomReadFuture>>,
    marked_read: RefCell<Vec<(String, String)>>,
    typing_notices: RefCell<Vec<(String, bool)>>,
    invitations: RefCell<Vec<RoomInvitation>>,
    spaces: RefCell<Vec<MatrixSpace>>,
    invitation_actions: RefCell<VecDeque<InvitationFuture>>,
    responded: RefCell<Vec<(String, InvitationResponse)>>,
    direct_chats: RefCell<VecDeque<DirectChatFuture>>,
    direct_peers: RefCell<Vec<String>>,
    channel_requests: RefCell<VecDeque<ChannelCreationFuture>>,
    channel_names: RefCell<Vec<String>>,
    channel_joins: RefCell<VecDeque<ChannelJoinFuture>>,
    joined_addresses: RefCell<Vec<String>>,
    group_requests: RefCell<VecDeque<GroupCreationFuture>>,
    group_members: RefCell<Vec<Vec<String>>>,
    expected_accounts: RefCell<Vec<AuthenticatedAccount>>,
}

impl RoomAccess for RoomRequests {
    fn message_permalink(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessagePermalinkFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        let (expected_room, expected_event, result) = self
            .message_permalink_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a message permalink request");
        assert_eq!(room_id, expected_room);
        assert_eq!(event_id, expected_event);
        result
    }

    fn set_message_pinned(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        pinned: bool,
    ) -> PinChangeFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        assert_eq!(room_id, "!studio:example.org");
        let (expected_id, expected_pinned, result) = self
            .pin_changes
            .borrow_mut()
            .pop_front()
            .expect("expected a pin change");
        assert_eq!(event_id, expected_id);
        assert_eq!(pinned, expected_pinned);
        result
    }

    fn load_message_references(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_ids: Vec<String>,
        _scope: MessageReferenceSource,
    ) -> ReferencedMessagesFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        assert_eq!(room_id, "!studio:example.org");
        let (expected_ids, result) = self
            .pin_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a pinned message request");
        assert_eq!(event_ids, expected_ids);
        result
    }

    fn load_message_context(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessageContextFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        assert_eq!(room_id, "!studio:example.org");
        let (expected_id, result) = self
            .context_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a message context request");
        assert_eq!(event_id, expected_id);
        result
    }

    fn load_message_thread(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        root_id: String,
        before: Option<String>,
    ) -> MessageThreadFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        assert_eq!(room_id, "!studio:example.org");
        let (expected_root, expected_before, result) = self
            .thread_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a thread request");
        assert_eq!(root_id, expected_root);
        assert_eq!(before.as_deref(), expected_before);
        result
    }

    fn set_room_favorite(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        favorite: bool,
    ) -> RoomFavoriteFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        let (expected_room, expected_favorite, result) = self
            .favorites
            .borrow_mut()
            .pop_front()
            .expect("expected favorite request");
        assert_eq!(room_id, expected_room);
        assert_eq!(favorite, expected_favorite);
        result
    }

    fn load_room_directory(&self, account: AuthenticatedAccount) -> RoomDirectoryFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        let rooms = self
            .rooms
            .borrow_mut()
            .pop_front()
            .expect("expected room request");
        let invitations = self.invitations.borrow().clone();
        let spaces = self.spaces.borrow().clone();
        let source = self.directory_source.get();
        Box::pin(async move {
            Ok(RoomDirectory {
                source,
                joined: rooms.await?,
                spaces,
                invitations,
            })
        })
    }

    fn load_room_history(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        request: RoomHistoryRequest,
    ) -> RoomHistoryFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.requested_history
            .borrow_mut()
            .push((room_id.clone(), request));
        match self.history.borrow_mut().pop_front() {
            Some((expected_room, result)) => {
                assert_eq!(room_id, expected_room);
                result
            }
            None => Box::pin(pending()),
        }
    }

    fn load_room_mention_targets(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomMentionTargetsFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        let (expected, result) = self
            .participants
            .borrow_mut()
            .pop_front()
            .expect("expected room participants request");
        assert_eq!(room_id, expected);
        result
    }

    fn send_text(&self, account: AuthenticatedAccount, request: OutgoingText) -> SendTextFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.sent.borrow_mut().push(request);
        self.sends
            .borrow_mut()
            .pop_front()
            .expect("expected text submission")
    }

    fn send_attachment(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingAttachment,
    ) -> SendAttachmentFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.uploaded.borrow_mut().push(request);
        self.uploads
            .borrow_mut()
            .pop_front()
            .expect("expected attachment")
    }

    fn download_attachment(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> DownloadAttachmentFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.downloaded.borrow_mut().push((room_id, event_id));
        self.downloads
            .borrow_mut()
            .pop_front()
            .expect("expected download")
    }

    fn edit_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageEdit,
    ) -> EditMessageFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.edited.borrow_mut().push(request);
        self.edits
            .borrow_mut()
            .pop_front()
            .expect("expected a message edit")
    }

    fn redact_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageRedaction,
    ) -> RedactMessageFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.deleted.borrow_mut().push(request);
        self.deletions
            .borrow_mut()
            .pop_front()
            .expect("expected a message deletion")
    }

    fn send_reaction(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingReaction,
    ) -> ReactionFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.reacted.borrow_mut().push(request);
        self.reactions
            .borrow_mut()
            .pop_front()
            .expect("expected a reaction")
    }

    fn sync_room_updates(&self, account: AuthenticatedAccount) -> RoomSyncFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.updates
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Box::pin(pending()))
    }

    fn mark_room_read(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MarkRoomReadFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.marked_read.borrow_mut().push((room_id, event_id));
        self.read_receipts
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async { Ok(()) }))
    }

    fn set_typing(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        typing: bool,
    ) -> TypingNoticeFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.typing_notices.borrow_mut().push((room_id, typing));
        Box::pin(async { Ok(()) })
    }

    fn respond_to_invitation(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        response: InvitationResponse,
    ) -> InvitationFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.responded.borrow_mut().push((room_id, response));
        self.invitation_actions
            .borrow_mut()
            .pop_front()
            .expect("expected an invitation response")
    }
    fn open_direct_chat(&self, account: AuthenticatedAccount, peer: String) -> DirectChatFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.direct_peers.borrow_mut().push(peer);
        self.direct_chats
            .borrow_mut()
            .pop_front()
            .expect("expected a direct chat")
    }

    fn create_channel(&self, account: AuthenticatedAccount, name: String) -> ChannelCreationFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.channel_names.borrow_mut().push(name);
        self.channel_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a channel creation")
    }

    fn join_channel(&self, account: AuthenticatedAccount, address: String) -> ChannelJoinFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.joined_addresses.borrow_mut().push(address);
        self.channel_joins
            .borrow_mut()
            .pop_front()
            .expect("expected a channel join")
    }

    fn create_group(
        &self,
        account: AuthenticatedAccount,
        peers: Vec<String>,
    ) -> GroupCreationFuture {
        assert!(self.expected_accounts.borrow().contains(&account));
        self.group_members.borrow_mut().push(peers);
        self.group_requests
            .borrow_mut()
            .pop_front()
            .expect("expected a group conversation")
    }
}

fn room_requests(requests: impl IntoIterator<Item = FixtureRoomListFuture>) -> Rc<RoomRequests> {
    Rc::new(RoomRequests {
        rooms: RefCell::new(requests.into_iter().collect()),
        directory_source: Cell::default(),
        history: RefCell::default(),
        requested_history: RefCell::default(),
        participants: RefCell::default(),
        sends: RefCell::default(),
        uploads: RefCell::default(),
        uploaded: RefCell::default(),
        downloads: RefCell::default(),
        downloaded: RefCell::default(),
        edits: RefCell::default(),
        edited: RefCell::default(),
        deletions: RefCell::default(),
        deleted: RefCell::default(),
        reactions: RefCell::default(),
        reacted: RefCell::default(),
        sent: RefCell::default(),
        updates: RefCell::default(),
        message_permalink_requests: RefCell::default(),
        pin_requests: RefCell::default(),
        context_requests: RefCell::default(),
        thread_requests: RefCell::default(),
        pin_changes: RefCell::default(),
        favorites: RefCell::default(),
        read_receipts: RefCell::default(),
        marked_read: RefCell::default(),
        typing_notices: RefCell::default(),
        invitations: RefCell::default(),
        spaces: RefCell::default(),
        invitation_actions: RefCell::default(),
        responded: RefCell::default(),
        direct_chats: RefCell::default(),
        direct_peers: RefCell::default(),
        channel_requests: RefCell::default(),
        channel_names: RefCell::default(),
        channel_joins: RefCell::default(),
        joined_addresses: RefCell::default(),
        group_requests: RefCell::default(),
        group_members: RefCell::default(),
        expected_accounts: RefCell::new(vec![authenticated_account()]),
    })
}

struct FixedDiscovery(Result<HomeserverDiscoveryResult, HomeserverDiscoveryError>);

impl HomeserverDiscovery for FixedDiscovery {
    fn discover(&self, _input: String) -> HomeserverDiscoveryFuture {
        let result = self.0.clone();
        Box::pin(async move { result })
    }
}

struct FixedAuthenticator {
    result: Result<AuthenticatedAccount, PasswordSignInError>,
    calls: Rc<Cell<usize>>,
}

struct FixedSessionRestorer(Result<Option<AuthenticatedAccount>, SessionRestoreError>);

struct FixedSessionSignOut(Result<matrix_workspace_core::SignOutOutcome, SignOutError>);

struct FixedLocalMatrixData {
    accounts: Vec<RetainedMatrixAccount>,
    result: Result<(), LocalMatrixDataError>,
    removals: Rc<RefCell<Vec<RetainedMatrixAccount>>>,
    cleared: Rc<RefCell<Vec<AuthenticatedAccount>>>,
}

impl SessionRestorer for FixedSessionRestorer {
    fn restore(&self) -> SessionRestoreFuture {
        let result = self.0.clone();
        Box::pin(async move { result })
    }
}

impl SessionSignOut for FixedSessionSignOut {
    fn sign_out(&self) -> SignOutFuture {
        let result = self.0;
        Box::pin(async move { result })
    }
}

impl LocalMatrixData for FixedLocalMatrixData {
    fn retained_accounts(&self) -> RetainedMatrixAccountsFuture {
        let accounts = self.accounts.clone();
        Box::pin(async move { Ok(accounts) })
    }

    fn remove(&self, account: RetainedMatrixAccount) -> LocalMatrixDataFuture {
        let removals = self.removals.clone();
        let result = self.result;
        Box::pin(async move {
            removals.borrow_mut().push(account);
            result
        })
    }

    fn clear_cached_messages(&self, account: AuthenticatedAccount) -> LocalMatrixDataFuture {
        let cleared = self.cleared.clone();
        let result = self.result;
        Box::pin(async move {
            cleared.borrow_mut().push(account);
            result
        })
    }
}

impl PasswordAuthenticator for FixedAuthenticator {
    fn authenticate(
        &self,
        _request: matrix_workspace_core::PasswordSignInRequest,
    ) -> PasswordSignInFuture {
        self.calls.set(self.calls.get() + 1);
        let result = self.result.clone();
        Box::pin(async move { result })
    }
}

struct PendingAuthenticator(Rc<Cell<bool>>);

impl PasswordAuthenticator for PendingAuthenticator {
    fn authenticate(
        &self,
        _request: matrix_workspace_core::PasswordSignInRequest,
    ) -> PasswordSignInFuture {
        let cancelled = DropSignal(self.0.clone());
        Box::pin(async move {
            let _cancelled = cancelled;
            pending().await
        })
    }
}

struct SupersedingDiscovery {
    calls: Cell<usize>,
    first_request_cancelled: Rc<Cell<bool>>,
}

impl HomeserverDiscovery for SupersedingDiscovery {
    fn discover(&self, _input: String) -> HomeserverDiscoveryFuture {
        let call = self.calls.get();
        self.calls.set(call + 1);
        if call == 0 {
            let cancelled = DropSignal(self.first_request_cancelled.clone());
            Box::pin(async move {
                let _cancelled = cancelled;
                pending().await
            })
        } else {
            Box::pin(async { Ok(discovery_result()) })
        }
    }
}

struct DropSignal(Rc<Cell<bool>>);

impl Drop for DropSignal {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

fn fixed_discovery(
    result: Result<HomeserverDiscoveryResult, HomeserverDiscoveryError>,
) -> Rc<dyn HomeserverDiscovery> {
    Rc::new(FixedDiscovery(result))
}

fn fixed_authenticator(
    result: Result<AuthenticatedAccount, PasswordSignInError>,
) -> Rc<dyn PasswordAuthenticator> {
    recording_authenticator(result).0
}

fn no_session_restorer() -> Rc<dyn SessionRestorer> {
    fixed_session_restorer(Ok(None))
}

fn no_session_sign_out() -> Rc<dyn SessionSignOut> {
    fixed_session_sign_out(Err(SignOutError::NoActiveSession))
}

fn account_session_services(
    password_authenticator: Rc<dyn PasswordAuthenticator>,
    session_restorer: Rc<dyn SessionRestorer>,
    session_sign_out: Rc<dyn SessionSignOut>,
    local_matrix_data: Rc<dyn LocalMatrixData>,
) -> AccountSessionServices {
    AccountSessionServices::new(
        password_authenticator,
        session_restorer,
        session_sign_out,
        local_matrix_data,
        None,
        None,
    )
}

fn no_local_matrix_data() -> Rc<dyn LocalMatrixData> {
    recording_local_matrix_data(Vec::new(), Ok(())).0
}

fn available_local_matrix_data(
    removal: Result<(), LocalMatrixDataError>,
) -> Rc<dyn LocalMatrixData> {
    recording_local_matrix_data(retained_fixture_accounts(), removal).0
}

fn retained_fixture_accounts() -> Vec<RetainedMatrixAccount> {
    ["first.test", "second.test"]
        .into_iter()
        .map(|homeserver| {
            RetainedMatrixAccount::new(
                homeserver.to_owned(),
                Some(AuthenticatedAccount::new(
                    "@former:example.org".into(),
                    format!("https://{homeserver}/"),
                )),
            )
        })
        .collect()
}

fn recording_local_matrix_data(
    accounts: Vec<RetainedMatrixAccount>,
    removal: Result<(), LocalMatrixDataError>,
) -> (
    Rc<dyn LocalMatrixData>,
    Rc<RefCell<Vec<RetainedMatrixAccount>>>,
) {
    let removals = Rc::new(RefCell::new(Vec::new()));
    (
        Rc::new(FixedLocalMatrixData {
            accounts,
            result: removal,
            removals: removals.clone(),
            cleared: Rc::default(),
        }),
        removals,
    )
}

fn fixed_session_sign_out(result: Result<SignOutOutcome, SignOutError>) -> Rc<dyn SessionSignOut> {
    Rc::new(FixedSessionSignOut(result))
}

fn fixed_session_restorer(
    result: Result<Option<AuthenticatedAccount>, SessionRestoreError>,
) -> Rc<dyn SessionRestorer> {
    Rc::new(FixedSessionRestorer(result))
}

fn recording_authenticator(
    result: Result<AuthenticatedAccount, PasswordSignInError>,
) -> (Rc<dyn PasswordAuthenticator>, Rc<Cell<usize>>) {
    let calls = Rc::new(Cell::new(0));
    (
        Rc::new(FixedAuthenticator {
            result,
            calls: calls.clone(),
        }),
        calls,
    )
}

fn authenticated_account() -> AuthenticatedAccount {
    AuthenticatedAccount::new(
        "@alice:example.org".into(),
        "https://matrix.example.org/".into(),
    )
}

fn discovery_result() -> HomeserverDiscoveryResult {
    HomeserverDiscoveryResult::new(
        "https://matrix.example.org/".into(),
        vec!["v1.11".into(), "v1.12".into()],
    )
    .with_sign_in_capabilities(SignInCapabilities::new(
        true,
        true,
        vec![SignInProvider::new("gitlab".into(), "GitLab".into())],
        false,
    ))
}

fn discovery_result_without_sign_in_methods() -> HomeserverDiscoveryResult {
    HomeserverDiscoveryResult::new(
        "https://matrix.example.org/".into(),
        vec!["v1.11".into(), "v1.12".into()],
    )
}

fn discovery_result_with_unsupported_sign_in() -> HomeserverDiscoveryResult {
    discovery_result_without_sign_in_methods().with_sign_in_capabilities(SignInCapabilities::new(
        false,
        false,
        Vec::new(),
        true,
    ))
}
