use gpui_kit::{
    AnyElement, Div,
    assets::IconName,
    component::{Icon, Sizable as _, checkbox::Checkbox},
    div,
    prelude::*,
    px,
};

use crate::design::components::preference_form::{
    check, checks, description, divider, heading, hint, radio_choices, radios, section,
    unavailable_checkbox,
};
use crate::design::tokens::{color::Palette, space};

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
                )
                .child(hint("Automatic status updates are currently unavailable.", palette)),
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

pub(super) fn navigation(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Tabs in the navigation rail")
                .child(hint(
                    "Tab visibility and order are fixed in this version of Summit.",
                    palette,
                ))
                .child(check("nav-home", "Home", true))
                .child(check("nav-dms", "DMs", true))
                .child(check("nav-activity", "Activity", true))
                .child(checks(&[
                    ("nav-files", "Files"),
                    ("nav-tools", "Apps and tools"),
                ])),
        )
        .child(divider(palette))
        .child(section("Navigation tab appearance").child(radio_choices(
            &[
                ("nav-icons-text", "Icons & text"),
                ("nav-icons-only", "Icons only"),
            ],
            Some("nav-icons-text"),
        )))
}

pub(super) fn home(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Channel organization")
                .child(checks(&[(
                    "home-channel-tips",
                    "Show suggestions in new channels",
                )]))
                .child(hint(
                    "Your channel list follows your Matrix Spaces.",
                    palette,
                )),
        )
        .child(divider(palette))
        .child(section("Show activity").child(checks(&[(
            "home-unread-dot",
            "Show a dot on Home for unread activity",
        )])))
        .child(divider(palette))
        .child(section("Always show in the sidebar").child(checks(&[
            ("home-unread-messages", "Unread messages"),
            ("home-calls", "Calls"),
            ("home-threads", "Threads"),
            ("home-drafts", "Drafts & sent"),
            ("home-directory", "Directories"),
        ])))
        .child(divider(palette))
        .child(section("Filter conversations by").child(radios(&[
            ("home-filter-active", "Active in the last 30 days"),
            ("home-filter-unread", "Unread messages"),
            ("home-filter-mentions", "Mentions"),
            ("home-filter-all", "All conversations"),
        ])))
        .child(divider(palette))
        .child(section("Sort conversations by").child(radios(&[
            ("home-sort-name", "A–Z"),
            ("home-sort-recent", "Most recent"),
            (
                "home-sort-mixed",
                "Channels alphabetically and DMs by recent activity",
            ),
        ])))
        .child(divider(palette))
        .child(section("Sidebar organization").child(checks(&[
            ("home-dm-photos", "Show profile photos next to DMs"),
            (
                "home-private-channels",
                "Separate private channels from public ones",
            ),
            (
                "home-separate-dms",
                "Separate direct messages and apps from channels",
            ),
            (
                "home-mentions-first",
                "Move conversations with unread mentions to the top",
            ),
            (
                "home-external-conversations",
                "Group conversations that include external participants",
            ),
            ("home-hide-muted", "Hide muted channels"),
        ])))
}
