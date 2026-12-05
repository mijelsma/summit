use chrono::Local;
use gpui_kit::{Div, div, prelude::*, px};

use crate::design::components::preference_form::{
    check, description, hint, section, unavailable_select,
};
use crate::design::tokens::{color::Palette, space};

pub(super) fn language_and_region(palette: Palette) -> Div {
    let time_zone = format!("Device time zone · UTC{}", Local::now().format("%:z"));
    div()
        .flex()
        .flex_col()
        .gap(px(space::XXL))
        .child(
            section("Language")
                .child(unavailable_select("language-interface", "English", palette).max_w_full())
                .child(description("Summit’s interface language.", palette)),
        )
        .child(
            section("Time zone")
                .child(check(
                    "language-auto-time-zone",
                    "Set time zone automatically",
                    true,
                ))
                .child(unavailable_select("language-time-zone", time_zone, palette).max_w_full())
                .child(description(
                    "Working hours use your device’s local time.",
                    palette,
                )),
        )
        .child(
            section("Spellcheck")
                .child(check(
                    "language-spellcheck",
                    "Check spelling as I type",
                    false,
                ))
                .child(hint(
                    "Spellcheck controls are unavailable in Summit.",
                    palette,
                )),
        )
}
