use gpui_kit::{Div, component::kbd::Kbd, div, prelude::*, px};

use crate::design::components::preference_form::{
    check, checks, divider, heading, hint, inactive_field, radio_choices, section,
    unavailable_button,
};
use crate::design::tokens::{color::Palette, space};

pub(super) fn advanced(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Input options")
                .child(check(
                    "input-smart-punctuation",
                    "Use smart quotes and symbols",
                    false,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(space::SM))
                        .child(hint("Examples", palette))
                        .child(Kbd::label("\" → “ ”"))
                        .child(Kbd::label("-- → —"))
                        .child(Kbd::label("... → …")),
                )
                .child(checks(&[
                    (
                        "input-code-enter",
                        "Keep Enter from sending while typing a code block",
                    ),
                    ("input-markup", "Compose messages as markup"),
                    ("input-shorten-links", "Shorten pasted external links"),
                ])),
        )
        .child(
            section("When writing a message, press Enter to")
                .child(radio_choices(
                    &[
                        ("input-enter-send", "Send the message"),
                        ("input-enter-newline", "Start a new line"),
                    ],
                    Some("input-enter-send"),
                    palette,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(space::SM))
                        .child(hint("New line", palette))
                        .child(Kbd::label("Shift"))
                        .child(Kbd::label("Enter")),
                ),
        )
        .child(divider(palette))
        .child(
            section("Search options")
                .child(heading("Exclude channels from search results"))
                .child(inactive_field("Type a channel name…", palette))
                .child(heading("Default sort order"))
                .child(radio_choices(
                    &[
                        ("search-sort-relevance", "Most relevant"),
                        ("search-sort-last-used", "Last used"),
                    ],
                    None,
                    palette,
                )),
        )
        .child(divider(palette))
        .child(
            section("Download location")
                .child(check(
                    "download-ask",
                    "Choose a location for each download",
                    !cfg!(target_family = "wasm"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(space::SM))
                        .child(inactive_field("Default location", palette).flex_1())
                        .child(unavailable_button("download-change", "Change…", palette)),
                )
                .child(hint(
                    if cfg!(target_family = "wasm") {
                        "Downloads follow your browser’s settings."
                    } else {
                        "Choose where to save each attachment in the system Save dialog."
                    },
                    palette,
                )),
        )
        .child(divider(palette))
        .child(section("Confirmations and warnings").child(checks(&[
            ("confirm-away", "Ask about my away status when I sign in"),
            (
                "confirm-links",
                "Warn before opening potentially unsafe links",
            ),
            (
                "confirm-external-sharing",
                "Warn before sharing files outside my homeserver",
            ),
        ])))
        .child(divider(palette))
        .child(section("Other options").child(checks(&[(
            "advanced-disable-hardware",
            "Disable hardware acceleration",
        )])))
}
