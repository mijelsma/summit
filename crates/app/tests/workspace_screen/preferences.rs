use gpui_kit::KeyBinding;
use matrix_workspace_client::OpenPreferences;
use matrix_workspace_core::{
    HomeUnreadDot, LocalPreferenceFuture, LocalPreferenceStore, NavigationPreferences,
    TypingIndicatorVisibility,
};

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
        assert_eq!(window.find("appearance-light").focused(), Some(true));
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
fn theme_previews_switch_tabs_and_fit_narrow_preferences(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let store = Rc::new(TestAppearanceStore::default());
    let window = open_test_workspace(cx, 1180., demo_presentation(), store.clone());
    cx.run_until_parked();
    let before_hue = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click("workspace-preferences", cx);
            window.render_frame(cx);
            window.click("preferences-category-appearance", cx);
            window.render_frame(cx);
            let first = window.find("theme-swatch-0-0").bounds();
            let third = window.find("theme-swatch-0-2").bounds();
            assert_eq!(first.top(), third.top());
            assert!(first.right() < third.left());
            let custom = window
                .find_by_label("Custom theme")
                .path()
                .last()
                .unwrap()
                .clone();
            window.click(custom, cx);
            window.render_frame(cx);
            assert!(window.try_find("appearance-theme-presets").is_none());
            let navigation = window.find(("theme-color", 0usize)).bounds();
            let selection = window.find(("theme-color", 1usize)).bounds();
            assert_eq!(navigation.top(), selection.top());
            assert!(navigation.right() < selection.left());
            assert_eq!(window.find("theme-share").disabled(), Some(true));
            window
                .within(("theme-color", 0usize))
                .click("theme-color-trigger", cx);
            window.render_frame(cx);
            assert!(window.find("theme-color-simple").visible());
            let initial_hex = window
                .find_by_label("Hex color")
                .value()
                .unwrap()
                .to_owned();
            window.click_at("theme-color-plane", point(px(90.), px(36.)), cx);
            window.render_frame(cx);
            let picked_hex = window
                .find_by_label("Hex color")
                .value()
                .unwrap()
                .to_owned();
            assert_ne!(picked_hex, initial_hex);
            let start = window.find("theme-color-cursor").bounds().center();
            let plane = window.find("theme-color-plane").bounds();
            window.drag(
                start,
                point(plane.left() + px(56.), plane.top() + px(72.)),
                cx,
            );
            window.render_frame(cx);
            assert_ne!(
                window.find_by_label("Hex color").value(),
                Some(picked_hex.as_str())
            );
            let before_hue = window
                .find_by_label("Hex color")
                .value()
                .unwrap()
                .to_owned();
            let hue = window.find_by_label("Hue").path().last().unwrap().clone();
            window.within("theme-color-simple").click(hue, cx);
            before_hue
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_ne!(
            window.find_by_label("Hex color").value(),
            Some(before_hue.as_str())
        );
        let hex = window
            .find_by_label("Hex color")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("theme-color-simple").click(hex, cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("#3275D1", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("theme-color-simple").is_none());
        window
            .within(("theme-color", 0usize))
            .click("theme-color-trigger", cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Hex color").value(), Some("#3275D1"));
        window.click("theme-color-more", cx);
        window.render_frame(cx);
        assert!(window.find_by_label("Palette").visible());
        assert!(window.find_by_label("HSLA").visible());
        assert!(window.try_find("theme-color-simple").is_none());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.press("escape", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("HSLA").is_none());
        assert!(window.find("appearance-theme-custom").visible());
        assert!(
            window
                .within(("theme-color", 0usize))
                .find("theme-color-trigger")
                .visible()
        );
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(360.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let navigation = window.find(("theme-color", 0usize)).bounds();
        let selection = window.find(("theme-color", 1usize)).bounds();
        assert_eq!(navigation.left(), selection.left());
        assert!(navigation.bottom() < selection.top());
        assert!(selection.right() <= px(360.));
        let presets = window
            .find_by_label("Summit themes")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(presets, cx);
        window.render_frame(cx);
        let second = window.find("theme-swatch-0-1").bounds();
        let third = window.find("theme-swatch-0-2").bounds();
        assert!(second.bottom() < third.top());
        assert!(second.right() <= px(360.));
    })
    .unwrap();
    assert_eq!(store.preference.get(), AppearancePreference::System);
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
        assert_eq!(window.find("appearance-light").focused(), Some(true));
        let light = window.find("appearance-light").bounds();
        let dark = window.find("appearance-dark").bounds();
        let system = window.find("appearance-system").bounds();
        assert_eq!(light.top(), system.top());
        assert_eq!(light.size.height, px(40.));
        assert!((light.size.width - dark.size.width).abs() <= px(1.));
        assert!((light.size.width - system.size.width).abs() <= px(1.));
        assert!(light.right() < dark.left() && dark.right() < system.left());
        let focus_option = window.find("appearance-dark-in-focus");
        assert_eq!(focus_option.disabled(), Some(true));
        assert_eq!(focus_option.checked(), Some(true));
        assert!(focus_option.bounds().top() >= system.bottom());
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("appearance-light").focused(), Some(true));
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
        for (id, label) in [
            ("home-unread-dot", "Show a dot on Home for unread activity"),
            ("home-unread-messages", "Unread messages"),
            ("home-calls", "Calls"),
            ("home-threads", "Threads"),
            ("home-drafts", "Drafts & sent"),
            ("home-directory", "Directories"),
        ] {
            let option = window.find(id);
            assert_eq!(option.label(), Some(label));
            assert_eq!(option.disabled().unwrap_or(false), id != "home-unread-dot");
            let icon = window.within(id).find("preference-option-icon");
            assert!(icon.visible());
            assert!(icon.bounds().size.width > px(0.));
        }
        let home_icon = window
            .within("home-unread-dot")
            .find("preference-option-icon")
            .bounds();
        let activity_dot = window.find("home-activity-dot").bounds();
        assert_eq!(activity_dot.top(), home_icon.top());
        assert_eq!(activity_dot.right(), home_icon.right());
        let nav = window.find("preferences-navigation").bounds();
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(window.find("preferences-navigation").bounds(), nav);
        assert!(window.find("home-hide-muted").visible());
        for (id, checked) in [
            ("home-filter-active", true),
            ("home-filter-all", false),
            ("home-sort-name", true),
            ("home-sort-recent", false),
            ("home-dm-photos", true),
            ("home-private-channels", false),
            ("home-separate-dms", false),
            ("home-mentions-first", true),
            ("home-external-conversations", true),
            ("home-hide-muted", true),
        ] {
            let option = window.find(id);
            assert_eq!(option.checked(), Some(checked));
            assert_eq!(option.disabled(), Some(true));
        }
        let sort_name = window.within("home-sort-name");
        let ring = sort_name.find("radio-indicator").bounds();
        let dot = sort_name.find("radio-dot").bounds();
        assert_eq!(ring.center(), dot.center());
        assert!(dot.size.width < ring.size.width);
        let sort_recent = window.within("home-sort-recent");
        assert_eq!(sort_recent.find("radio-indicator").bounds().size, ring.size);
        assert!(sort_recent.try_find("radio-dot").is_none());
        assert_eq!(
            window.find("home-mentions-first").label(),
            Some("Move conversations with unread mentions to the top of each section"),
        );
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
fn media_preferences_show_examples_and_indent_the_large_file_option(cx: &mut TestAppContext) {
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
        window.click("preferences-category-messages-and-media", cx);
        window.render_frame(cx);
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        window.render_frame(cx);
        let default_tone = window.find("skin-tone-default");
        assert_eq!(default_tone.label(), Some("Default emoji skin tone"));
        assert_eq!(default_tone.checked(), Some(true));
        assert_eq!(default_tone.disabled(), Some(true));
        assert!(window.find("media-skin-tone-help").visible());
        assert!(window.find("media-reaction-example").visible());
        for (id, checked) in [
            ("media-emoji-text", false),
            ("media-large-emoji", true),
            ("media-emoticon-conversion", true),
            ("media-quick-reactions", false),
            ("media-show-matrix", true),
            ("media-show-external", true),
            ("media-show-large-external", false),
            ("media-show-link-previews", true),
        ] {
            let option = window.find(id);
            assert_eq!(option.checked(), Some(checked));
            assert_eq!(option.disabled(), Some(true));
        }
        let external = window.find("media-show-external").bounds();
        let large_files = window.find("media-show-large-external").bounds();
        assert!(external.bottom() < large_files.top());
        assert!(external.left() < large_files.left());
        assert!(window.try_find("media-quick-reactions-custom").is_none());
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(360.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let light = window.find("skin-tone-light").bounds();
        let dark = window.find("skin-tone-dark").bounds();
        assert_eq!(light.size, dark.size);
        assert!(dark.right() <= px(360.));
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
        assert_eq!(window.find("notify-message-preview").disabled(), Some(true));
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
fn notification_sound_categories_save_independently_and_can_play(cx: &mut TestAppContext) {
    use matrix_workspace_core::{
        CallRingtone, MessageAlertSound, NotificationSoundEvent, SummitSound,
    };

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
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-1400.))),
            cx,
        );
        window.render_frame(cx);
        for (id, label) in [
            ("notify-sound-message", "Sound for new messages: Summit"),
            ("notify-sound-send", "Sound when sending a message: Silent"),
            (
                "notify-sound-active-room",
                "Sound in the open conversation: Pebble",
            ),
            ("notify-sound-call", "Sound for calls: System default"),
        ] {
            assert_eq!(window.find(id).label(), Some(label));
        }
        assert_eq!(
            window.find("preview-call-sound").label(),
            Some("Play Switchboard")
        );
        window.click("preview-call-sound", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.previewed_sound.get(),
        Some(SummitSound::Ringtone(CallRingtone::Switchboard))
    );

    for (select, play, event, sound) in [
        (
            "notify-sound-send",
            "preview-send-sound",
            NotificationSoundEvent::MessageSent,
            SummitSound::Signature,
        ),
        (
            "notify-sound-active-room",
            "preview-open-conversation-sound",
            NotificationSoundEvent::OpenConversation,
            SummitSound::Echo,
        ),
        (
            "notify-sound-call",
            "preview-call-sound",
            NotificationSoundEvent::IncomingCall,
            SummitSound::Ringtone(CallRingtone::Summit),
        ),
    ] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            select_preference_option(select, sound.name(), window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        let preferences = backend.preferences.borrow()[&account];
        assert_eq!(
            preferences.sound_for(event),
            MessageAlertSound::Custom(sound)
        );
        assert_eq!(preferences.sound, MessageAlertSound::default());
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(play, cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(backend.previewed_sound.get(), Some(sound));
    }
    assert_eq!(backend.delivered.get(), 0);
}

#[gpui_kit::test]
fn notification_preferences_toggle_delivery_and_send_examples_with_the_saved_choices(
    cx: &mut TestAppContext,
) {
    use matrix_workspace_core::{MessageAlertScope, MessageAlertSound, SummitSound};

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
        assert_eq!(
            window.find("notify-sound-message").label(),
            Some("Sound for new messages: Summit")
        );
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(
            backend.last_delivery.borrow().as_ref(),
            Some(&(
                "New Matrix message",
                None,
                MessageAlertSound::Custom(SummitSound::Beacon)
            ))
        );
        assert!(window.try_find("notification-example").is_none());
        select_preference_option("notify-sound-message", "Drift", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend.preferences.borrow()[&account].sound,
        MessageAlertSound::Custom(SummitSound::Drift)
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notify-test-banner-status").label(),
            Some("Example sent with message text hidden.")
        );
        assert_eq!(
            window.find("preview-notification-sound").label(),
            Some("Play Drift")
        );
        backend.reject_next_sound.set(true);
        window.click("preview-notification-sound", cx);
        assert_eq!(backend.previewed_sound.get(), Some(SummitSound::Drift));
        assert_eq!(backend.delivered.get(), 1);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("notification-sound-preview-error").visible());
        window.click("preview-notification-sound", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .try_find("notification-sound-preview-error")
                .is_none()
        );
        window.click("preferences-category-privacy-and-visibility", cx);
        window.render_frame(cx);
        assert_eq!(window.find("notify-message-preview").checked(), Some(false));
        window.click("notify-message-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(backend.preferences.borrow()[&account].show_preview);
        window.click("preferences-category-notifications", cx);
        window.render_frame(cx);
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-900.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(window.find("notify-message-preview").checked(), Some(true));
        window.click("notify-mute-sounds", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("notify-message-preview").checked(), Some(true));
        assert_eq!(window.find("notify-mute-sounds").checked(), Some(true));
        assert!(window.try_find("preview-notification-sound").is_none());
        assert_eq!(
            window.find("notify-sound-message").label(),
            Some("Sound for new messages: Drift")
        );
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 2);
        assert_eq!(
            backend.last_delivery.borrow().as_ref(),
            Some(&(
                "New Matrix message",
                Some("The updated plan is ready. Could you take a look before tomorrow?".into()),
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
    assert_eq!(saved.sound, MessageAlertSound::Custom(SummitSound::Drift));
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
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notify-test-banner-status").label(),
            Some("Example sent with message text.")
        );
        backend.reject_next_example.set(true);
        window.click("notify-test-banner", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("notify-test-banner-status").label(),
            Some(
                "Couldn’t send the example. Check your device or browser’s notification settings."
            )
        );
        backend.permission.set(MessageAlertPermission::Blocked);
        window.render_frame(cx);
        assert_eq!(window.find("notify-test-banner").disabled(), Some(true));
        window.click("notify-test-banner", cx);
        assert_eq!(backend.delivered.get(), 3);
        assert_eq!(backend.requests.get(), 1);
    })
    .unwrap();
}

#[gpui_kit::test]
fn dock_preferences_follow_unread_activity_and_keep_the_subordinate_choice(
    cx: &mut TestAppContext,
) {
    use matrix_workspace_core::{IncomingMessageAlert, MessageAlertKind};

    let backend = Rc::new(FixtureMessageAlerts {
        dock: Some(FixtureNotificationDock::default()),
        ..FixtureMessageAlerts::new(MessageAlertPermission::Granted)
    });
    let account = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    backend.preferences.borrow_mut().insert(
        account.clone(),
        MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        },
    );
    let rooms = room_requests([
        Box::pin(async {
            Ok(vec![
                joined_channel(),
                Room::new("!background:example.org", "background", "", 0, Vec::new()),
            ])
        }) as FixtureRoomListFuture,
        Box::pin(async { Ok(Vec::new()) }),
    ]);
    rooms.expected_accounts.borrow_mut().push(second.clone());
    let released = Rc::new(Cell::new(0));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    for (index, unread_count) in [0, 1, 2, 2].into_iter().enumerate() {
        let released = released.clone();
        let waiting = waiting.clone();
        rooms
            .updates
            .borrow_mut()
            .push_back(Box::pin(poll_fn(move |cx| {
                if released.get() <= index {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    read_updates: vec![RoomReadUpdate {
                        room_id: joined_channel().id,
                        state: RoomReadState {
                            unread_count,
                            ..Default::default()
                        },
                    }],
                    message_alerts: if unread_count == 0 {
                        Vec::new()
                    } else {
                        vec![IncomingMessageAlert {
                            room_id: "!background:example.org".into(),
                            event_id: format!("$incoming-{index}"),
                            kind: MessageAlertKind::ChannelMessage,
                        }]
                    },
                    ..Default::default()
                }))
            })));
    }
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services
            .with_message_alerts(backend.clone())
            .with_account_directory(Rc::new(FixtureAccountDirectory {
                accounts: vec![account.clone(), second.clone()],
                fail_next: Cell::new(false),
            }))
    });
    let dock = backend.dock.as_ref().unwrap();
    let release = |cx: &mut TestAppContext| {
        released.set(released.get() + 1);
        waiting.take().unwrap().wake();
        cx.run_until_parked();
    };
    cx.run_until_parked();
    assert!(dock.badge.get());
    release(cx);
    assert!(!dock.badge.get());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-notifications", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-1800.))),
            cx,
        );
        window.render_frame(cx);
        let bounce = window.find("notify-dock-bounce");
        let once = window.find("notify-dock-bounce-once");
        assert_eq!(window.find("notify-dock-badge").checked(), Some(true));
        assert_eq!(bounce.checked(), Some(false));
        assert_eq!(once.checked(), Some(true));
        assert_eq!(once.disabled(), Some(true));
        assert!(once.bounds().left() > bounce.bounds().left());
        assert!(once.bounds().bottom() <= px(760.));
        window.click("notify-dock-bounce", cx);
    })
    .unwrap();
    cx.run_until_parked();
    release(cx);
    assert!(dock.badge.get());
    assert_eq!(dock.attention.get(), Some(DockBounce::Once));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            !window
                .find("notify-dock-bounce-once")
                .disabled()
                .unwrap_or(false)
        );
        window.click("notify-dock-bounce-once", cx);
    })
    .unwrap();
    cx.run_until_parked();
    release(cx);
    assert_eq!(dock.attention.get(), Some(DockBounce::UntilActive));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("notify-dock-badge", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!dock.badge.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("notify-dock-bounce", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dock.attention.get().is_none());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let once = window.find("notify-dock-bounce-once");
        assert_eq!(once.checked(), Some(false));
        assert_eq!(once.disabled(), Some(true));
    })
    .unwrap();
    let saved = backend.preferences.borrow()[&account].dock;
    assert!(!saved.badge && !saved.bounce && !saved.bounce_once);
    for id in ["notify-dock-badge", "notify-dock-bounce"] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    release(cx);
    assert!(dock.badge.get());
    assert_eq!(dock.attention.get(), Some(DockBounce::UntilActive));
    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("close", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!dock.badge.get());
    assert!(dock.attention.get().is_none());
    assert!(!backend.preferences.borrow().contains_key(&second));
}

#[derive(Default)]
struct FixtureLocalPreference<T> {
    current: Cell<T>,
    fail_next_save: Cell<bool>,
}

impl<T: std::marker::Copy + 'static> LocalPreferenceStore<T> for FixtureLocalPreference<T> {
    fn load_local(&self) -> LocalPreferenceFuture<T> {
        let current = self.current.get();
        Box::pin(async move { current })
    }

    fn save_local(&self, preference: T) -> LocalPreferenceFuture<bool> {
        let saved = !self.fail_next_save.replace(false);
        if saved {
            self.current.set(preference);
        }
        Box::pin(async move { saved })
    }
}

#[gpui_kit::test]
fn typing_indicator_preference_hides_live_activity_and_restores_after_retry(
    cx: &mut TestAppContext,
) {
    let store = Rc::new(FixtureLocalPreference::<TypingIndicatorVisibility>::default());
    let open = |cx: &mut TestAppContext| {
        let adapter =
            room_requests(
                [Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture],
            );
        let release = Rc::new(Cell::new(false));
        let waiter = Rc::new(Cell::new(None::<Waker>));
        adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
            let release = release.clone();
            let waiter = waiter.clone();
            move |cx| {
                if !release.get() {
                    waiter.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    typing_updates: vec![RoomTypingUpdate {
                        room_id: "!studio:example.org".into(),
                        participant_count: 1,
                        participant_labels: vec!["Bob Chen".into()],
                    }],
                    ..RoomSyncBatch::default()
                }))
            }
        })));
        let window = open_restored_workspace_with_screen(
            cx,
            adapter,
            |services| services,
            |screen, _, cx| screen.with_typing_indicator_preferences(store.clone(), cx),
        );
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.click(("room", 0usize), cx);
        })
        .unwrap();
        cx.run_until_parked();
        release.set(true);
        waiter.take().expect("waiting for typing update").wake();
        cx.run_until_parked();
        window
    };

    let open_preferences = |window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-messages-and-media", cx);
        window.render_frame(cx);
    };

    let window = open(cx);
    store.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("composer-typing-status").label(),
            Some("Bob Chen is typing…")
        );
        open_preferences(window, cx);
        assert_eq!(window.find("media-typing").checked(), Some(true));
        for _ in 0..35 {
            if window.find("media-typing").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("media-typing").focused(), Some(true));
        window.press("space", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("media-typing").checked(), Some(false));
        window.find("typing-preference-save-failed");
        assert!(window.try_find("composer-typing-status").is_none());
        window.click("typing-preference-retry", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.current.get(), TypingIndicatorVisibility::Hide);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("typing-preference-save-failed").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("composer-typing-status").is_none());
    })
    .unwrap();

    let window = open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-typing-status").is_none());
        open_preferences(window, cx);
        assert_eq!(window.find("media-typing").checked(), Some(false));
        window.click("media-typing", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.current.get(), TypingIndicatorVisibility::Show);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("composer-typing-status").label(),
            Some("Bob Chen is typing…")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn home_unread_dot_follows_preferences_read_state_and_focus_mode(cx: &mut TestAppContext) {
    let store = Rc::new(FixtureLocalPreference::<HomeUnreadDot>::default());
    let unread_room = || Room::new("!studio:example.org", "studio", "", 3, Vec::new());
    let source = || {
        let room = unread_room();
        room_requests([Box::pin(async move { Ok(vec![room]) }) as FixtureRoomListFuture])
    };
    let rooms = source();
    let release = Rc::new(Cell::new(false));
    let waiter = Rc::new(Cell::new(None::<Waker>));
    rooms.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let release = release.clone();
        let waiter = waiter.clone();
        move |cx| {
            if !release.get() {
                waiter.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                read_updates: vec![RoomReadUpdate {
                    room_id: "!studio:example.org".into(),
                    state: RoomReadState::default(),
                }],
                ..RoomSyncBatch::default()
            }))
        }
    })));
    let open = |cx: &mut TestAppContext, rooms: Rc<RoomRequests>| {
        let window = open_restored_workspace_with_screen(
            cx,
            rooms,
            |services| services,
            |screen, _, cx| screen.with_home_unread_dot_preferences(store.clone(), cx),
        );
        cx.run_until_parked();
        window
    };

    let window = open(cx, rooms);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("home-navigation-activity-dot").is_none());
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-home", cx);
        window.render_frame(cx);
        assert_eq!(window.find("home-unread-dot").checked(), Some(false));
        window.click("home-unread-dot", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(store.current.get(), HomeUnreadDot(true));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        window
            .within("rail-home")
            .find("home-navigation-activity-dot");
        assert_eq!(
            window.find("rail-home").label(),
            Some("Home, current view, unread activity")
        );
        window.click("workspace-focus-mode", cx);
        window.render_frame(cx);
        assert!(window.try_find("home-navigation-activity-dot").is_none());
        window.click("workspace-focus-mode", cx);
        window.render_frame(cx);
        window
            .within("rail-home")
            .find("home-navigation-activity-dot");
    })
    .unwrap();

    cx.simulate_window_resize(window, size(px(620.), px(680.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window
            .within("sidebar-nav-home")
            .find("home-navigation-activity-dot");
    })
    .unwrap();
    release.set(true);
    waiter.take().expect("waiting for read update").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("home-navigation-activity-dot").is_none());
    })
    .unwrap();

    let window = open(cx, source());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within("rail-home")
            .find("home-navigation-activity-dot");
    })
    .unwrap();
}

#[gpui_kit::test]
fn notification_scope_menu_matches_the_field_and_fits_compact_preferences(cx: &mut TestAppContext) {
    use matrix_workspace_core::MessageAlertScope;

    let backend = Rc::new(FixtureMessageAlerts::new(MessageAlertPermission::Granted));
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_message_alerts(backend.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-notifications", cx);
        window.render_frame(cx);
        let field = window.find("notify-default").bounds();
        assert_eq!(field.size.width, px(300.));
        assert_eq!(field.size.height, px(36.));
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(360.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let field = window.find("notify-default").bounds();
        assert!(field.size.width < px(300.));
        window.click("notify-default", cx);
        window.render_frame(cx);
        let menu = window.find("popup-menu").bounds();
        assert!(
            (menu.size.width - field.size.width).abs() <= px(2.),
            "field {field:?}, menu {menu:?}"
        );
        assert!(menu.left() >= px(0.) && menu.right() <= px(360.));
        let current = window.within("popup-menu").find_by_label("Everything");
        assert_eq!(current.checked(), Some(true));
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        backend
            .read_preferences(&authenticated_account())
            .unwrap()
            .scope,
        MessageAlertScope::MentionsAndDirectMessages
    );
}

#[gpui_kit::test]
fn navigation_preferences_reorder_hide_and_restore_the_workspace_tabs(cx: &mut TestAppContext) {
    use matrix_workspace_core::SidebarDestination::{Activity, DirectMessages, Home};

    let store = Rc::new(FixtureLocalPreference::<NavigationPreferences>::default());
    let open = |cx: &mut TestAppContext| {
        open_restored_workspace_with_screen(
            cx,
            room_requests(
                [Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture],
            ),
            |services| services,
            |screen, _, cx| screen.with_navigation_preferences(store.clone(), cx),
        )
    };
    let window = open(cx);
    cx.simulate_window_resize(window, size(px(980.), px(760.)));
    cx.run_until_parked();
    let labelled_height = cx
        .update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let height = window.find("rail-dms").bounds().size.height;
            window.click("rail-dms", cx);
            window.render_frame(cx);
            window.click("workspace-preferences", cx);
            window.render_frame(cx);
            window.click("preferences-category-navigation", cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("navigation-visible-home").disabled(),
                Some(true)
            );
            assert_eq!(
                window.find("navigation-visible-activity").disabled(),
                Some(true)
            );
            assert_eq!(window.find("nav-files").disabled(), Some(true));
            let labeled_choice = window.find("nav-icons-text");
            let compact_choice = window.find("nav-icons-only");
            assert_eq!(labeled_choice.label(), Some("Icons & text"));
            assert_eq!(labeled_choice.checked(), Some(true));
            assert_eq!(compact_choice.checked(), Some(false));
            assert_eq!(labeled_choice.bounds().top(), compact_choice.bounds().top());
            assert!(labeled_choice.bounds().right() <= compact_choice.bounds().left());
            let labeled_preview = window.find("nav-icons-text-preview").bounds();
            let compact_preview = window.find("nav-icons-only-preview").bounds();
            assert_eq!(labeled_preview.top(), compact_preview.top());
            assert_eq!(labeled_preview.size, compact_preview.size);
            for (choice, preview) in [
                (labeled_choice.bounds(), labeled_preview),
                (compact_choice.bounds(), compact_preview),
            ] {
                assert!(preview.left() > choice.left());
                assert!(preview.right() < choice.right());
                assert_eq!(
                    preview.left() - choice.left(),
                    choice.right() - preview.right()
                );
            }
            let from = window.find("navigation-drag-activity").bounds().center();
            let to = window.find("navigation-tab-home").bounds().center();
            window.drag(from, to, cx);
            height
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        store.current.get().order(),
        [Activity, Home, DirectMessages]
    );

    store.fail_next_save.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("navigation-up-dms", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        store.current.get().order(),
        [Activity, Home, DirectMessages]
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("navigation-save-failed");
        window.click("navigation-retry", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        store.current.get().order(),
        [Activity, DirectMessages, Home]
    );

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("navigation-visible-dms", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("nav-icons-only-preview", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("nav-icons-only").checked(), Some(true));
        assert_eq!(window.find("nav-icons-text").checked(), Some(false));
        assert!(window.within("nav-icons-only").find("radio-dot").visible());
        assert!(
            window
                .within("nav-icons-text")
                .try_find("radio-dot")
                .is_none()
        );
        window.click("close", cx);
        window.render_frame(cx);
        assert!(window.try_find("rail-dms").is_none());
        let home = window.find("rail-home");
        let activity = window.find("rail-activity");
        assert_eq!(home.label(), Some("Home, current view"));
        assert!(home.bounds().size.height < labelled_height);
        assert!(activity.bounds().top() < home.bounds().top());
    })
    .unwrap();

    let reopened = open(cx);
    cx.run_until_parked();
    cx.simulate_window_resize(reopened, size(px(620.), px(760.)));
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        assert!(window.try_find("sidebar-nav-dms").is_none());
        let activity = window.find("sidebar-nav-activity");
        let home = window.find("sidebar-nav-home");
        assert!(activity.bounds().left() < home.bounds().left());
        assert_eq!(activity.label(), Some("Activity"));
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-navigation", cx);
        window.render_frame(cx);
        let last = window.find("navigation-down-home").bounds();
        assert!(last.right() <= px(620.));
        assert_eq!(window.find("nav-icons-only").checked(), Some(true));
    })
    .unwrap();
    cx.simulate_window_resize(reopened, size(px(360.), px(760.)));
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        let labeled_choice = window.find("nav-icons-text").bounds();
        let compact_choice = window.find("nav-icons-only").bounds();
        assert!(labeled_choice.bottom() <= compact_choice.top());
        assert!(compact_choice.right() <= px(360.));
        let compact_preview = window.find("nav-icons-only-preview").bounds();
        assert!(compact_preview.right() < compact_choice.right());
        window.scroll(
            "preferences-page-scroll",
            ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        window.render_frame(cx);
        window.click("nav-icons-only-preview", cx);
        window.press("left", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!store.current.get().icons_only);
}

#[gpui_kit::test]
fn call_device_checks_use_saved_input_and_release_on_preferences_close(cx: &mut TestAppContext) {
    use matrix_workspace_core::{
        CallDevice, CallDeviceBackend, CallDeviceCheck, CallDeviceError, CallDeviceFuture,
        CallDeviceInventory, CallDeviceKind, CallDevicePreferences, CallDeviceSample,
    };

    #[derive(Default)]
    struct DeviceBackend {
        opened: RefCell<Vec<(CallDeviceKind, Option<String>)>>,
        live: Rc<Cell<bool>>,
        deny_camera: Cell<bool>,
    }
    struct DeviceCheck {
        live: Rc<Cell<bool>>,
        kind: CallDeviceKind,
    }
    impl Drop for DeviceCheck {
        fn drop(&mut self) {
            self.live.set(false);
        }
    }
    impl CallDeviceCheck for DeviceCheck {
        fn sample(&mut self) -> Result<Option<CallDeviceSample>, CallDeviceError> {
            Ok(Some(if self.kind == CallDeviceKind::Camera {
                CallDeviceSample::Camera {
                    width: 16,
                    height: 9,
                    rgba: [90, 40, 125, 255].repeat(16 * 9),
                }
            } else {
                CallDeviceSample::Microphone(0.5)
            }))
        }
    }
    impl CallDeviceBackend for DeviceBackend {
        fn devices(&self) -> CallDeviceFuture<CallDeviceInventory> {
            Box::pin(async {
                Ok(CallDeviceInventory {
                    devices: vec![
                        CallDevice {
                            kind: CallDeviceKind::Microphone,
                            id: "usb-mic".into(),
                            label: "USB microphone".into(),
                        },
                        CallDevice {
                            kind: CallDeviceKind::Camera,
                            id: "usb-camera".into(),
                            label: "USB camera".into(),
                        },
                    ],
                    can_select_speaker: false,
                    can_preview_camera: true,
                })
            })
        }

        fn check(
            &self,
            kind: CallDeviceKind,
            id: Option<String>,
        ) -> CallDeviceFuture<Box<dyn CallDeviceCheck>> {
            self.opened.borrow_mut().push((kind, id));
            let denied = kind == CallDeviceKind::Camera && self.deny_camera.replace(false);
            let live = self.live.clone();
            Box::pin(async move {
                if denied {
                    return Err(CallDeviceError::PermissionDenied);
                }
                live.set(true);
                Ok(Box::new(DeviceCheck { live, kind }) as Box<dyn CallDeviceCheck>)
            })
        }
    }

    struct DeviceDefaults;
    impl LocalPreferenceStore<CallDevicePreferences> for DeviceDefaults {
        fn load_local(&self) -> LocalPreferenceFuture<CallDevicePreferences> {
            Box::pin(async {
                let mut defaults = CallDevicePreferences::default();
                defaults.select(CallDeviceKind::Microphone, Some("usb-mic".into()));
                defaults.select(CallDeviceKind::Camera, Some("usb-camera".into()));
                defaults
            })
        }

        fn save_local(&self, _: CallDevicePreferences) -> LocalPreferenceFuture<bool> {
            Box::pin(async { true })
        }
    }

    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
    });
    let backend = Rc::new(DeviceBackend::default());
    let (window, _) = cx.update(|cx| {
        gpui_kit::open_window(window_options(1180., 780.), cx, |window, cx| {
            cx.new(|cx| {
                WorkspaceScreen::preview(Rc::new(TestAppearanceStore::default()), window, cx)
                    .with_call_devices(backend.clone(), Rc::new(DeviceDefaults), cx)
            })
        })
        .unwrap()
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-audio-and-video", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.opened.borrow().is_empty());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("av-speaker").is_none());
        assert!(window.try_find("av-camera-frame").is_none());
        window.click("av-microphone-check", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        &*backend.opened.borrow(),
        &[(CallDeviceKind::Microphone, Some("usb-mic".into()))]
    );
    assert!(backend.live.get());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Microphone input level, 50 percent");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.live.get());

    backend.deny_camera.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        window.click("preferences-category-audio-and-video", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("av-camera-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.live.get());

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Allow access in your device or browser settings and try again.");
        assert!(window.try_find("av-camera-frame").is_none());
        window.click("av-camera-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(backend.live.get());
    assert_eq!(
        backend.opened.borrow().last(),
        Some(&(CallDeviceKind::Camera, Some("usb-camera".into())))
    );

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find_by_label("Live camera preview").visible());
        window.click("av-camera-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.live.get());

    cx.simulate_window_resize(window, size(px(460.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("av-camera-frame").is_none());
        window.click("av-camera-preview", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let frame = window.find("av-camera-frame");
        assert!(frame.visible());
        assert!(frame.bounds().right() <= px(460.));
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!backend.live.get());
}
