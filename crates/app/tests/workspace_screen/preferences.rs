use gpui_kit::KeyBinding;
use matrix_workspace_client::OpenPreferences;

use super::*;

#[gpui_kit::test]
fn preferences_keep_the_modal_backdrop_when_appearance_changes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.run_until_parked();
    let backdrop = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("workspace-preferences", cx);
            window.render_frame(cx);
            window.click("preferences-category-appearance", cx);
            let backdrop = cx.theme().overlay;
            assert!((0.51..=0.53).contains(&backdrop.a));
            backdrop
        })
        .unwrap();

    for (button, dark) in [("appearance-dark", true), ("appearance-light", false)] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(button, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(cx.theme().is_dark(), dark);
            assert_eq!(cx.theme().overlay, backdrop);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn keyboard_appearance_choice_is_restored_in_a_new_window(cx: &mut TestAppContext) {
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-,"
    } else {
        "ctrl-,"
    };
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys([KeyBinding::new(shortcut, OpenPreferences, None)]);
    });
    let store = Rc::new(TestAppearanceStore::default());
    let window = open_test_workspace(cx, 620., demo_presentation(), store.clone());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #general")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("A draft survives settings", cx);
        window.press(shortcut, cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-availability").focused(),
            Some(true)
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find("preferences-back").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-availability").focused(),
            Some(true)
        );
        for _ in 0..4 {
            window.press("tab", cx);
        }
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("tab", cx);
        assert_eq!(window.find("appearance-system").focused(), Some(true));
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(window.find("appearance-dark").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("preferences-content").is_none());
        assert_eq!(
            window.find_by_label("Message #general").value(),
            Some("A draft survives settings")
        );
        assert_eq!(
            window.find_by_label("Message #general").focused(),
            Some(true)
        );
    })
    .expect("the appearance menu should be operable by keyboard");
    cx.run_until_parked();

    assert_eq!(store.preference.get(), AppearancePreference::Dark);
    cx.update_window(window, |_, window, _| window.remove_window())
        .expect("close the first workspace before testing restart");
    let reopened = open_test_workspace(cx, 1180., demo_presentation(), store);
    cx.run_until_parked();
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-appearance", cx);
        window.render_frame(cx);
        assert_eq!(window.find("appearance-dark").checked(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-preferences").focused(), Some(true));
    })
    .expect("a new workspace should restore the saved mode");
}

#[gpui_kit::test]
fn preferences_keep_the_section_and_keyboard_focus_across_resize(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        for _ in 0..4 {
            window.press("tab", cx);
        }
        window.press("enter", cx);
        window.render_frame(cx);
        for _ in 0..8 {
            window.press("tab", cx);
        }
        assert_eq!(window.find("appearance-system").focused(), Some(true));
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("appearance-system").focused(), Some(true));
        window.press("shift-tab", cx);
        assert_eq!(window.find("preferences-back").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-appearance").focused(),
            Some(true)
        );
        for _ in 0..3 {
            window.press("shift-tab", cx);
        }
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(window.find("preferences-back").focused(), Some(true));
        assert!(window.try_find("workspace-appearance").is_none());
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("preferences-back").is_none());
        assert!(window.try_find("workspace-appearance").is_none());
        assert_eq!(
            window.find("preferences-category-notifications").focused(),
            Some(true)
        );
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("preferences-back").focused(), Some(true));
        let back = window.find("preferences-back").bounds();
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-1100.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.find("notify-sound-message").visible());
        assert_eq!(window.find("preferences-back").bounds(), back);
    })
    .unwrap();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("preferences-content").is_none());
        assert_eq!(window.find("open-channel-navigation").focused(), Some(true));
    })
    .unwrap();

    cx.update_window(window, |_, window, cx| {
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-availability").focused(),
            Some(true)
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("workspace-preferences").focused(), Some(true));
        window.click("workspace-preferences", cx);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("close", cx);
        window.render_frame(cx);
        assert!(window.try_find("preferences-content").is_none());
        assert_eq!(window.find("open-channel-navigation").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn preferences_keep_navigation_visible_while_the_page_scrolls(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        for (id, label) in [
            (
                "status-in-call",
                "In a call when you join a voice or video call",
            ),
            ("status-in-focus", "In focus mode while Focus is on"),
            (
                "status-outside-hours",
                "Outside working hours based on your weekly schedule",
            ),
        ] {
            let option = window.find(id);
            assert_eq!(option.label(), Some(label));
            assert_eq!(option.disabled(), Some(true));
            assert_eq!(option.checked(), Some(false));
        }
        assert!(window.try_find("calendar-focus").is_none());
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-category-home").selected(),
            Some(true)
        );
        let nav = window.find("preferences-navigation").bounds();
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(window.find("preferences-navigation").bounds(), nav);
        assert!(window.find("home-hide-muted").visible());
        assert_eq!(window.find("home-hide-muted").disabled(), Some(true));
        window.click("preferences-category-language-and-region", cx);
        window.render_frame(cx);
        assert!(window.try_find("home-hide-muted").is_none());
        assert!(window.try_find("preferences-page").is_some());
        assert_eq!(
            window
                .find("preferences-category-language-and-region")
                .selected(),
            Some(true)
        );
        window.click("preferences-category-home", cx);
        window.render_frame(cx);
        assert!(window.find("home-channel-tips").visible());
    })
    .unwrap();
}

#[gpui_kit::test]
fn remaining_preferences_expose_the_available_categories_and_capabilities(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
    });
    let app = open_test_workspace(
        cx,
        1180.,
        demo_presentation(),
        Rc::new(TestAppearanceStore::default()),
    );
    cx.run_until_parked();
    cx.update_window(app, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        assert!(window.try_find("preferences-category-salesforce").is_none());
        assert!(
            window
                .try_find("preferences-category-connected-accounts")
                .is_none()
        );
        for (page, setting) in [
            (
                "preferences-category-language-and-region",
                "language-interface",
            ),
            ("preferences-category-accessibility", "zoom-100"),
            ("preferences-category-mark-as-read", "read-latest"),
            ("preferences-category-audio-and-video", "av-camera"),
            ("preferences-category-advanced", "input-enter-send"),
        ] {
            window.click(page, cx);
            window.render_frame(cx);
            assert_eq!(window.find(page).selected(), Some(true));
            assert_eq!(window.find(setting).disabled(), Some(true));
        }
        assert_eq!(window.find("input-enter-send").checked(), Some(true));
        window.click("preferences-category-accessibility", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("accessibility-reduce-motion").checked(),
            Some(true)
        );
        window.click("preferences-category-privacy-and-visibility", cx);
        window.render_frame(cx);
        assert!(window.try_find("zoom-100").is_none());
        assert_eq!(
            window
                .find("preferences-category-privacy-and-visibility")
                .selected(),
            Some(true),
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn keeps_the_selected_mode_when_saving_fails_and_allows_retry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let store = Rc::new(TestAppearanceStore {
        fail_load: true,
        fail_next_save: Cell::new(true),
        ..Default::default()
    });
    let window = open_test_workspace(cx, 620., demo_presentation(), store.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-appearance", cx);
        window.render_frame(cx);
        assert_eq!(window.find("appearance-system").checked(), Some(true));
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(window.find("appearance-dark").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.preference.get(), AppearancePreference::System);

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        window.find("appearance-save-failed");
        assert_eq!(window.find("appearance-dark").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.preference.get(), AppearancePreference::Dark);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("appearance-dark").checked(), Some(true));
    })
    .unwrap();
}

fn select_preference_option(
    trigger: impl Into<gpui_kit::ElementId>,
    choice: &str,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    window.click(trigger, cx);
    window.render_frame(cx);
    if matches!(choice, "Custom hours…" | "Off") {
        window.scroll(
            "popup-menu",
            ScrollDelta::Pixels(point(px(0.), px(1400.))),
            cx,
        );
        window.render_frame(cx);
    }
    let mut menu = window.within("popup-menu");
    let item = menu.find_by_label(choice).path().last().unwrap().clone();
    menu.click(item, cx);
}

#[gpui_kit::test]
fn availability_saves_weekdays_and_times_inline_and_retries_a_failed_save(cx: &mut TestAppContext) {
    use matrix_workspace_core::{WorkingDays, WorkingHours, WorkingTimeRange};

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    let working_hours = || {
        backend
            .read_preferences(&authenticated_account())
            .unwrap()
            .working_hours
    };
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        let days = window.find("working-hours-days");
        let start = window.find("working-hours-start");
        let end = window.find("working-hours-end");
        assert_eq!(days.label(), Some("Notification days: Any time"));
        assert_eq!(start.disabled(), Some(true));
        assert_eq!(end.disabled(), Some(true));
        assert!(days.bounds().right() <= start.bounds().left());
        assert!(start.bounds().right() <= end.bounds().left());
        select_preference_option("working-hours-days", "Weekdays", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let weekdays = WorkingHours::Repeating {
        range: WorkingTimeRange::new(9 * 60, 17 * 60).unwrap(),
        days: WorkingDays::Weekdays,
    };
    assert_eq!(working_hours(), Some(weekdays));

    backend.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("notification-schedule").is_none());
        assert_eq!(
            window.find("working-hours-days").label(),
            Some("Notification days: Weekdays")
        );
        assert_eq!(
            window.find("working-hours-end").label(),
            Some("End time: 5:00 PM")
        );
        select_preference_option("working-hours-start", "9:30 AM", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(working_hours(), Some(weekdays));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("working-hours-error");
        window.click("working-hours-retry", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        working_hours(),
        Some(WorkingHours::Repeating {
            range: WorkingTimeRange::new(570, 17 * 60).unwrap(),
            days: WorkingDays::Weekdays,
        })
    );

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("working-hours-start").label(),
            Some("Start time: 9:30 AM")
        );
        select_preference_option("working-hours-days", "Any time", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(working_hours(), None);
}

#[gpui_kit::test]
fn availability_edits_custom_hours_per_day_and_preserves_days_off(cx: &mut TestAppContext) {
    use matrix_workspace_core::{WorkingDays, WorkingHours, WorkingTimeRange};

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let account = authenticated_account();
    let range = WorkingTimeRange::new(540, 1020);
    backend.preferences.borrow_mut().insert(
        account.clone(),
        MessageAlertPreferences {
            enabled: true,
            working_hours: Some(WorkingHours::Repeating {
                range: range.unwrap(),
                days: WorkingDays::Weekdays,
            }),
            ..Default::default()
        },
    );
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    let working_hours = || backend.preferences.borrow()[&account].working_hours;
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        select_preference_option("working-hours-days", "Custom", window, cx);
    })
    .unwrap();
    cx.run_until_parked();

    let mut week = [range, range, range, range, range, None, None];
    assert_eq!(working_hours(), Some(WorkingHours::Custom(week)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("working-hours-days").label(),
            Some("Notification days: Custom")
        );
        assert_eq!(
            window.find(("working-hours-start", 0usize)).label(),
            Some("Monday Start time: 9:00 AM")
        );
        assert_eq!(
            window.find(("working-hours-end", 6usize)).disabled(),
            Some(true)
        );
        assert_eq!(
            window.find(("working-hours-start", 5usize)).label(),
            Some("Saturday Start time: Off")
        );
        select_preference_option(("working-hours-start", 2usize), "9:30 AM", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    week[2] = WorkingTimeRange::new(570, 1020);
    assert_eq!(working_hours(), Some(WorkingHours::Custom(week)));

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        select_preference_option(("working-hours-end", 2usize), "Custom hours…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("notification-schedule");
        window.press("tab", cx);
        window.press("cmd-a", cx);
        window.input("17:25", cx);
        window.click("save-notification-schedule", cx);
    })
    .unwrap();
    cx.run_until_parked();
    week[2] = WorkingTimeRange::new(570, 1045);
    assert_eq!(working_hours(), Some(WorkingHours::Custom(week)));

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        select_preference_option(("working-hours-start", 2usize), "Off", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    week[2] = None;
    assert_eq!(working_hours(), Some(WorkingHours::Custom(week)));
}

#[gpui_kit::test]
fn notification_preferences_toggle_delivery_and_send_examples_with_the_saved_choices(
    cx: &mut TestAppContext,
) {
    use matrix_workspace_core::{MessageAlertScope, MessageAlertSound};

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    let account = authenticated_account();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-notifications", cx);
        window.render_frame(cx);
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(false));
        assert!(window.try_find("notify-mobile-timing").is_none());
        assert_eq!(
            window.find("notify-default").label(),
            Some("What to notify you about: Everything")
        );
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.preferences.borrow()[&account].enabled);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("toggle-message-alerts").checked(), Some(true));
        select_preference_option("notify-default", "Mentions and direct messages", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&account].scope,
        MessageAlertScope::MentionsAndDirectMessages
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notify-default").label(),
            Some("What to notify you about: Mentions and direct messages")
        );
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-900.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(window.find("notify-message-preview").checked(), Some(false));
        assert_eq!(window.find("notify-mute-sounds").checked(), Some(false));
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(
            backend.last_delivery.borrow().as_ref(),
            Some(&("Summit test notification", None, MessageAlertSound::Silent))
        );
        assert!(window.try_find("notification-example").is_none());
        select_preference_option("notify-sound-message", "System default", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&account].sound,
        MessageAlertSound::SystemDefault
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("notify-message-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("notify-mute-sounds", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("notify-message-preview").checked(), Some(true));
        assert_eq!(window.find("notify-mute-sounds").checked(), Some(true));
        assert_eq!(
            window.find("notify-sound-message").label(),
            Some("Sound for new messages: System default")
        );
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 2);
        assert_eq!(
            backend.last_delivery.borrow().as_ref(),
            Some(&(
                "Summit test notification",
                Some("Your notification previews look like this.".into()),
                MessageAlertSound::Silent
            ))
        );
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(900.))),
            cx,
        );
        window.render_frame(cx);
        window.click("toggle-message-alerts", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let saved = backend.preferences.borrow()[&account];
    assert!(!saved.enabled);
    assert_eq!(saved.sound, MessageAlertSound::SystemDefault);
    assert_eq!(saved.scope, MessageAlertScope::MentionsAndDirectMessages);
    assert!(saved.show_preview && saved.mute_sounds);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-900.))),
            cx,
        );
        window.render_frame(cx);
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 3);
        backend.permission.set(MessageAlertPermission::Blocked);
        window.render_frame(cx);
        assert_eq!(window.find("notify-test-banner").disabled(), Some(true));
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 3);
        assert_eq!(backend.requests.get(), 1);
    })
    .unwrap();
}
