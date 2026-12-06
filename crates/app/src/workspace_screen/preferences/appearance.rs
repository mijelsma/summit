use gpui_kit::{AnyElement, Div, div, prelude::*, px};

use crate::design::components::preference_form::{
    check, description, divider, section, unavailable_select,
};
use crate::design::tokens::{color::Palette, space};

pub(super) fn appearance(mode: AnyElement, themes: AnyElement, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(section("Font").child(unavailable_select(
            "appearance-font",
            "Summit default",
            palette,
        )))
        .child(divider(palette))
        .child(
            section("Color mode")
                .gap(px(space::MD))
                .child(description(
                    "Choose a light or dark appearance for Summit, or follow your device’s settings.",
                    palette,
                ))
                .child(mode)
                .child(check(
                    "appearance-dark-in-focus",
                    "Always use dark mode while Focus is on",
                    true,
                )),
        )
        .child(divider(palette))
        .child(themes)
}
