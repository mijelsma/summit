use gpui_kit::{
    AnyElement, Div,
    component::{Disableable as _, button::Button},
    div,
    prelude::*,
    px,
};

use super::form::{checks, divider, hint, section, unavailable_select};
use crate::design::tokens::{color::Palette, space};

pub(super) fn notifications(
    device_alerts: AnyElement,
    conversation_rule: Option<Div>,
    palette: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(section("Messaging defaults").child(hint(
            "Manage banners on this device. Conversation rules sync with your Matrix account. Grayed-out choices are unavailable.",
            palette,
        )))
        .child(
            section("How to notify you")
                .child(device_alerts)
                .child(checks(&[("notify-mobile", "Mobile notifications")])),
        )
        .child(
            section("What to notify you about")
                .child(unavailable_select(
                    "notify-default",
                    "Default notification rule",
                ))
                .children(conversation_rule),
        )
        .child(section("Also notify you about").child(checks(&[
            ("notify-threads", "Thread replies"),
            (
                "notify-vips",
                "Messages from priority contacts during a pause",
            ),
            ("notify-calls", "New calls"),
            (
                "notify-mobile-overrides",
                "Use different rules for mobile devices",
            ),
        ])))
        .child(section("What to show in Activity").child(checks(&[
            ("activity-dms", "DMs and group DMs"),
            ("activity-channels", "Channels set to all new messages"),
            ("activity-reminders", "Reminders"),
        ])))
        .child(
            section("Channel keywords")
                .child(hint(
                    "Summit does not edit account-wide Matrix keywords here yet.",
                    palette,
                ))
                .child(
                    Button::new("notify-keywords")
                        .outline()
                        .label("Edit keywords")
                        .disabled(true)
                        .self_start(),
                ),
        )
        .child(divider(palette))
        .child(section("Reminders").child(unavailable_select(
            "notify-reminder-time",
            "Default reminder time",
        )))
        .child(
            section("When you’re inactive on desktop")
                .child(unavailable_select(
                    "notify-mobile-timing",
                    "Send notifications to mobile devices",
                ))
                .child(checks(&[(
                    "notify-mobile-summary",
                    "Send a mobile summary after two weeks of inactivity",
                )]))
                .child(
                    Button::new("notify-email")
                        .outline()
                        .label("Email notifications")
                        .disabled(true)
                        .self_start(),
                ),
        )
        .child(divider(palette))
        .child(
            section("Sounds & appearance")
                .child(hint(
                    "Displayed alerts currently keep the message text private.",
                    palette,
                ))
                .child(
                    Button::new("notify-test-banner")
                        .outline()
                        .label("Show an example")
                        .disabled(true)
                        .self_start(),
                )
                .child(checks(&[
                    (
                        "notify-include-preview",
                        "Include a message preview in notifications",
                    ),
                    ("notify-mute-messages", "Mute all message sounds"),
                ]))
                .child(unavailable_select(
                    "notify-sound-message",
                    "Sound for new messages",
                ))
                .child(unavailable_select(
                    "notify-sound-send",
                    "Sound when sending a message",
                ))
                .child(unavailable_select(
                    "notify-sound-active-room",
                    "Sound for messages in the open conversation",
                ))
                .child(checks(&[("notify-mute-calls", "Mute call sounds")]))
                .child(unavailable_select("notify-sound-call", "Sound for calls"))
                .child(checks(&[
                    ("notify-app-badge", "Show an app badge for new activity"),
                    (
                        "notify-app-bounce",
                        "Bounce the app icon when receiving a notification",
                    ),
                    ("notify-app-bounce-once", "Bounce only once"),
                ])),
        )
}
