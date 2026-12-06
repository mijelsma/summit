use gpui_kit::{Div, div, prelude::*, px};

use crate::design::components::preference_form::{
    checks, description, divider, radio_choices, section,
};
use crate::design::tokens::{color::Palette, space};

pub(super) fn mark_as_read(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XXL))
        .child(description(
            "Summit marks a conversation as read when you reach its latest message in the active window.",
            palette,
        ))
        .child(section("When I open a conversation").child(radio_choices(&[
            ("read-resume", "Resume where I left off and mark the conversation as read"),
            ("read-latest", "Go to the latest message and mark the conversation as read"),
            ("read-keep-unread", "Go to the latest message and keep unseen messages unread"),
        ], None, palette)))
        .child(section("When I mark everything as read").child(checks(&[(
            "read-confirm-all",
            "Ask for confirmation",
        )])))
        .child(divider(palette))
        .child(section("Mark a conversation manually").child(description(
            "Use Mark as read in the conversation’s unread banner to clear it without scrolling.",
            palette,
        )))
}
