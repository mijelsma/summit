use gpui_kit::{AnyElement, Div, div, prelude::*, px};

use super::form::{checks, divider, hint, radios, section};
use crate::design::tokens::{color::Palette, space};

pub(super) fn availability(working_hours: AnyElement, palette: Palette) -> Div {
    div().flex().flex_col().gap(px(space::XL))
        .child(section("Working hours")
            .child(hint("Choose the hours when this device can deliver Summit notifications.", palette))
            .child(working_hours))
        .child(divider(palette))
        .child(section("Automatic statuses")
            .child(hint("Automatic statuses are unavailable. Your Matrix status is controlled from your profile where supported.", palette))
            .child(checks(&[
                ("status-in-call", "In a call"),
                ("status-in-focus", "In focus mode while you’re focusing"),
                ("status-outside-hours", "Outside working hours"),
            ])))
        .child(divider(palette))
        .child(section("Additional options")
            .child(checks(&[("calendar-focus", "Turn on Focus when your calendar has a focus block")]))
            .child(hint("Summit has no connected calendar.", palette)))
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
                .child(checks(&[
                    ("nav-home", "Home"),
                    ("nav-dms", "DMs"),
                    ("nav-activity", "Activity"),
                    ("nav-files", "Files"),
                    ("nav-tools", "Apps and tools"),
                ])),
        )
        .child(divider(palette))
        .child(section("Navigation tab appearance").child(radios(&[
            ("nav-icons-text", "Icons & text"),
            ("nav-icons-only", "Icons only"),
        ])))
}

pub(super) fn home(palette: Palette) -> Div {
    div().flex().flex_col().gap(px(space::XL))
        .child(hint("These layout controls are unavailable. Home currently follows your Matrix Spaces and joined conversations.", palette))
        .child(section("Channel organization")
            .child(checks(&[("home-channel-tips", "Show suggestions in new channels")])))
        .child(divider(palette))
        .child(section("Show activity")
            .child(checks(&[("home-unread-dot", "Show a dot on Home for unread activity")])))
        .child(divider(palette))
        .child(section("Always show in the sidebar")
            .child(checks(&[
                ("home-unread-messages", "Unread messages"),
                ("home-calls", "Calls"),
                ("home-threads", "Threads"),
                ("home-drafts", "Drafts & sent"),
                ("home-directory", "Directories"),
            ])))
        .child(divider(palette))
        .child(section("Filter conversations by")
            .child(radios(&[
                ("home-filter-active", "Active in the last 30 days"),
                ("home-filter-unread", "Unread messages"),
                ("home-filter-mentions", "Mentions"),
                ("home-filter-all", "All conversations"),
            ])))
        .child(divider(palette))
        .child(section("Sort conversations by")
            .child(radios(&[
                ("home-sort-name", "A–Z"),
                ("home-sort-recent", "Most recent"),
                ("home-sort-mixed", "Channels alphabetically and DMs by recent activity"),
            ])))
        .child(divider(palette))
        .child(section("Sidebar organization")
            .child(checks(&[
                ("home-dm-photos", "Show profile photos next to DMs"),
                ("home-private-channels", "Separate private channels from public ones"),
                ("home-separate-dms", "Separate direct messages and apps from channels"),
                ("home-mentions-first", "Move conversations with unread mentions to the top"),
                ("home-external-conversations", "Group conversations that include external participants"),
                ("home-hide-muted", "Hide muted channels"),
            ])))
}
