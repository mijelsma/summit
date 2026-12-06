use gpui_kit::{Div, FontWeight, component::kbd::Kbd, div, prelude::*, px};

use crate::design::components::preference_form::{
    check, checks, description, divider, hint, radio_choices, section,
};
use crate::design::tokens::{color::Palette, space, typography};

const ZOOM_LEVELS: [(&str, &str); 9] = [
    ("zoom-70", "70%"),
    ("zoom-80", "80%"),
    ("zoom-90", "90%"),
    ("zoom-100", "100% · default"),
    ("zoom-110", "110%"),
    ("zoom-125", "125%"),
    ("zoom-150", "150%"),
    ("zoom-175", "175%"),
    ("zoom-200", "200%"),
];

pub(super) fn accessibility(reduce_motion: bool, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            div()
                .text_size(px(typography::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Display"),
        )
        .child(
            section("Zoom")
                .child(radio_choices(&ZOOM_LEVELS, Some("zoom-100"), palette))
                .child(hint(
                    "Summit uses your device or browser’s display scaling.",
                    palette,
                )),
        )
        .child(divider(palette))
        .child(section("Image descriptions").child(checks(&[(
            "accessibility-alt-reminder",
            "Remind me to add an image description when uploading",
        )])))
        .child(divider(palette))
        .child(
            section("Other display options")
                .child(check(
                    "accessibility-reduce-motion",
                    "Reduce motion",
                    reduce_motion,
                ))
                .child(hint("Follows your system or browser preference.", palette)),
        )
        .child(divider(palette))
        .child(
            section("Keyboard")
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(space::SM))
                        .child("Open Preferences")
                        .child(Kbd::label(if cfg!(target_os = "macos") {
                            "⌘ ,"
                        } else {
                            "Ctrl ,"
                        })),
                )
                .child(description(
                    "Use Tab and Shift+Tab to move between controls, and Enter or Space to activate a focused control.",
                    palette,
                )),
        )
}
