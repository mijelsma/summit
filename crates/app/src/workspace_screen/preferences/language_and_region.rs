use chrono::Local;
use gpui_kit::{Div, div, prelude::*, px};

use crate::design::components::preference_form::{check, description, section, unavailable_select};
use crate::design::tokens::{color::Palette, space};

pub(super) fn language_and_region(palette: Palette) -> Div {
    let time_zone = format!("Device time zone · UTC{}", Local::now().format("%:z"));
    div()
        .flex()
        .flex_col()
        .gap(px(space::XXL))
        .child(
            section("Language").child(
                unavailable_select("language-interface", "English", palette)
                    .w_full()
                    .max_w_full(),
            ),
        )
        .child(
            section("Time zone")
                .child(check(
                    "language-auto-time-zone",
                    "Set time zone automatically",
                    true,
                ))
                .child(
                    unavailable_select("language-time-zone", time_zone, palette)
                        .w_full()
                        .max_w_full(),
                )
                .child(description(
                    "Summit uses your local time zone for working hours and notification pauses.",
                    palette,
                )),
        )
        .child(section("Spellcheck").child(check(
            "language-spellcheck",
            "Check spelling as I type",
            false,
        )))
}
