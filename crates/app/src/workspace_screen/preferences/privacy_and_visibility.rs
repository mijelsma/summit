use gpui_kit::{Div, component::checkbox::Checkbox, div, prelude::*, px};

use crate::design::components::preference_form::{description, divider, section};
use crate::design::tokens::{color::Palette, space};

pub(super) fn privacy_and_visibility(notification_preview: Checkbox, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(section("Notification previews").child(notification_preview))
        .child(divider(palette))
        .child(
            section("Read receipts").child(description(
                "Summit saves your read position with your homeserver. Other people in the room don’t receive a read receipt from Summit.",
                palette,
            )),
        )
        .child(divider(palette))
        .child(
            section("Typing indicators").child(description(
                "People in the room can see when you’re typing. Your draft text stays in Summit until you send it.",
                palette,
            )),
        )
}
