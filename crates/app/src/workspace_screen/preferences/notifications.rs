use gpui_kit::{Div, div, prelude::*, px};

use crate::design::{
    components::preference_form::{
        checks, description, divider, heading, hint, inactive_field, section, unavailable_select,
    },
    tokens::{color::Palette, space},
};
use crate::workspace_connection::MessageAlertControls;

pub(super) fn notifications(
    alerts: MessageAlertControls,
    conversation_rule: Option<Div>,
    palette: Palette,
) -> Div {
    div()
            .flex()
            .flex_col()
            .gap(px(space::XL))
            .child(
                section("Messaging defaults")
                    .child(description(
                        "Choose which messages should catch your attention. You can set specific rules for individual conversations.",
                        palette,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::SM))
                            .pt(px(space::SM))
                            .child(heading("How to notify you"))
                            .child(description("Show a banner on this device when a message arrives.", palette))
                            .child(alerts.delivery),
                    ),
            )
            .child(section("What to notify you about").child(alerts.scope))
            .child(section("Also notify you about").child(checks(&[
                ("notify-threads", "Thread replies"),
                ("notify-vips", "Messages from priority contacts during a pause"),
                ("notify-calls", "New calls"),
                ("notify-mobile-overrides", "Mobile notification rules"),
            ])))
            .child(
                section("What to show in Activity")
                    .child(description("Review conversations and keep track of unread activity.", palette))
                    .child(checks(&[
                        ("activity-dms", "DMs and group DMs"),
                        ("activity-channels", "Channels set to all new messages"),
                        ("activity-reminders", "To-do reminders"),
                    ])),
            )
            .child(
                section("Channel keywords")
                    .child(description(
                        "Use keywords to follow topics that matter to you.",
                        palette,
                    ))
                    .child(inactive_field("Add keywords", palette).min_h(px(space::XXL * 3.)))
                    .child(hint("Separate keywords with commas.", palette)),
            )
            .children(conversation_rule)
            .child(divider(palette))
            .child(
                section("Reminders")
                    .child(heading("Default time for reminder notifications"))
                    .child(unavailable_select(
                        "notify-reminder-time",
                        "Choose a time",
                        palette,
                    )),
            )
            .child(divider(palette))
            .child(
                section("Sounds & appearance")
                    .children(alerts.warning)
                    .child(alerts.example)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::SM))
                            .child(alerts.show_preview)
                            .child(alerts.mute_sounds),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(space::XS))
                            .child(heading("Sound for new messages"))
                            .child(alerts.sound),
                    )
                    .child(
                        div().flex().flex_col().gap(px(space::MD)).children(
                            [
                                ("notify-sound-send", "Sound when sending a message"),
                                ("notify-sound-active-room", "Sound in the open conversation"),
                                ("notify-sound-call", "Sound for calls"),
                            ]
                            .map(|(id, label)| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(space::XS))
                                    .child(label)
                                    .child(unavailable_select(id, "None", palette))
                            }),
                        ),
                    )
                    .children(alerts.dock),
            )
}
