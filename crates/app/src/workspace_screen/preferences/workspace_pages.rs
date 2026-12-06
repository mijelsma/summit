use gpui_kit::{
    AnyElement, App, Div, Entity, IntoElement,
    assets::IconName,
    component::{Disableable as _, Icon, Sizable as _, checkbox::Checkbox},
    div,
    prelude::*,
    px,
};

use matrix_workspace_core::HomeUnreadDot;

use super::preference_save_error;
use crate::local_preference_settings::LocalPreferenceSettings;

use crate::design::{
    components::{
        count_badge,
        preference_form::{
            check, checks, description, divider, heading, icon_checkbox, radio_choice,
            radio_choices, section, unavailable_checkbox,
        },
        unread_activity_dot,
    },
    tokens::{color::Palette, dimension, space},
};

pub(super) fn availability(working_hours: AnyElement, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Working hours")
                .child(description(
                    "Choose when Summit can send notifications on this device. Outside those hours, alerts are paused.",
                    palette,
                ))
                .child(heading("Allow notifications"))
                .child(working_hours),
        )
        .child(divider(palette))
        .child(
            section("Automatic statuses")
                .child(description(
                    "Let people know when you may be slower to respond. A status you set yourself takes priority.",
                    palette,
                ))
                .child(heading("Set status to"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::SM))
                        .children([
                            status_option("status-in-call", IconName::Video, "In a call", "when you join a voice or video call"),
                            status_option("status-in-focus", IconName::Moon, "In focus mode", "while Focus is on"),
                            status_option(
                                "status-outside-hours",
                                IconName::Clock,
                                "Outside working hours",
                                "based on your weekly schedule",
                            ),
                        ]),
                ),
        )
}

fn status_option(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    when: &'static str,
) -> Checkbox {
    unavailable_checkbox(id)
        .accessibility_label(format!("{label} {when}"))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(space::XS))
                .child(Icon::new(icon).small().flex_shrink_0())
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(space::XS))
                        .child(heading(label))
                        .child(when),
                ),
        )
}

pub(super) fn home(
    unread_dot: &Entity<LocalPreferenceSettings<HomeUnreadDot>>,
    palette: Palette,
    cx: &App,
) -> Div {
    let state = unread_dot.read(cx);
    let dot_editor = unread_dot.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(section("Channel organization").child(checks(&[(
            "home-channel-tips",
            "Show suggestions in new channels",
        )])))
        .child(divider(palette))
        .child(
            section("Show activity")
                .child(
                    icon_checkbox(
                        "home-unread-dot",
                        "Show a dot on Home for unread activity",
                        unread_home_icon(palette),
                    )
                    .disabled(state.is_busy())
                    .checked(state.preferences.0)
                    .on_change(move |checked, _, cx| {
                        dot_editor.update(cx, |settings, cx| {
                            settings.change(|value| *value = HomeUnreadDot(*checked), cx);
                        });
                    }),
                )
                .children(preference_save_error(
                    unread_dot,
                    "home-dot-save-failed",
                    "home-dot-save-retry",
                    "Could not save your Home unread activity preference.",
                    palette,
                    cx,
                )),
        )
        .child(divider(palette))
        .child(
            section("Always show in the sidebar").children(
                [
                    (
                        "home-unread-messages",
                        "Unread messages",
                        IconName::MessageSquareDot,
                    ),
                    ("home-calls", "Calls", IconName::Headphones),
                    ("home-threads", "Threads", IconName::MessageCircleMore),
                    ("home-drafts", "Drafts & sent", IconName::Send),
                    ("home-directory", "Directories", IconName::BookUser),
                ]
                .map(|(id, label, icon)| icon_checkbox(id, label, icon).disabled(true)),
            ),
        )
        .child(divider(palette))
        .child(
            section("Filter conversations by")
                .pb(px(space::SM))
                .gap(px(space::XS))
                .children([
                    radio_choice(
                        "home-filter-active",
                        "Active only",
                        true,
                        Some("Conversations with new messages in the last 30 days"),
                        palette,
                    ),
                    radio_choice(
                        "home-filter-unread",
                        "Unread messages",
                        false,
                        None,
                        palette,
                    ),
                    radio_choice("home-filter-mentions", "Mentions", false, None, palette),
                    radio_choice("home-filter-all", "All", false, None, palette),
                ]),
        )
        .child(divider(palette))
        .child(
            section("Sort conversations by")
                .pb(px(space::SM))
                .child(radio_choices(
                    &[
                        ("home-sort-name", "A–Z"),
                        ("home-sort-recent", "Most recent"),
                        (
                            "home-sort-mixed",
                            "Channels alphabetically and DMs by recent activity",
                        ),
                    ],
                    Some("home-sort-name"),
                    palette,
                )),
        )
        .child(divider(palette))
        .child(sidebar_organization(palette))
}

fn unread_home_icon(palette: Palette) -> impl IntoElement {
    div()
        .relative()
        .size(px(dimension::PREFERENCES_NAV_ICON))
        .flex()
        .items_end()
        .child(Icon::new(IconName::House).small())
        .child(unread_activity_dot("home-activity-dot", palette.text))
}

fn sidebar_organization(palette: Palette) -> Div {
    const MENTIONS: &str = "Move conversations with unread mentions";
    const ORDER: &str = "to the top of each section";

    section("Sidebar organization")
        .children(
            [
                ("home-dm-photos", "Show profile photos next to DMs", true),
                (
                    "home-private-channels",
                    "Separate private channels from public ones",
                    false,
                ),
                (
                    "home-separate-dms",
                    "Separate direct messages and apps from channels",
                    false,
                ),
            ]
            .map(|(id, label, checked)| check(id, label, checked)),
        )
        .child(
            unavailable_checkbox("home-mentions-first")
                .checked(true)
                .accessibility_label(format!("{MENTIONS} {ORDER}"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(space::XS))
                        .child(div().min_w_0().child(MENTIONS))
                        .child(count_badge(
                            1,
                            px(dimension::WORKSPACE_UNREAD_BADGE),
                            palette.danger_soft,
                            palette.danger,
                        ))
                        .child(ORDER),
                ),
        )
        .child(check(
            "home-external-conversations",
            "Group conversations that include external participants",
            true,
        ))
        .child(check("home-hide-muted", "Hide muted channels", true))
}
