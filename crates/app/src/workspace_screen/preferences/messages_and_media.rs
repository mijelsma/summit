use gpui_kit::{AnyElement, Div, FontWeight, div, prelude::*, px, rgb};

use crate::design::components::preference_form::{
    checks, divider, heading, hint, radio_choices, section, unavailable_button,
};
use crate::design::{
    components::{AvatarStyle, avatar},
    tokens::{color::Palette, dimension, radius, space, typography},
};

fn example(name: &'static str, message: &'static str, palette: Palette) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(space::MD))
        .p(px(space::MD))
        .rounded(px(radius::SM))
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface_subtle))
        .child(avatar(name, None, AvatarStyle::Author(name), palette))
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap(px(space::SM))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                        .child(
                            div()
                                .text_size(px(typography::META))
                                .text_color(rgb(palette.text_muted))
                                .child("4:26 PM"),
                        ),
                )
                .child(message),
        )
}

pub(super) fn messages_and_media(gifs: Option<AnyElement>, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Message layout")
                .child(radio_choices(
                    &[
                        ("media-density-comfortable", "Comfortable"),
                        ("media-density-compact", "Compact"),
                    ],
                    None,
                    palette,
                ))
                .child(example(
                    "Maya Chen",
                    "The design notes are ready to review.",
                    palette,
                )),
        )
        .child(divider(palette))
        .child(
            section("Names")
                .child(radio_choices(
                    &[
                        ("media-names-full", "Full & display names"),
                        ("media-names-display", "Display names"),
                    ],
                    None,
                    palette,
                ))
                .child(example(
                    "Jordan",
                    "I’ll take a look this afternoon.",
                    palette,
                ))
                .child(hint(
                    "Matrix display names come from your profile or the current room.",
                    palette,
                )),
        )
        .child(divider(palette))
        .child(section("Additional options").child(checks(&[
            ("media-typing", "Show who is typing"),
            ("media-24-hour", "Use a 24-hour clock"),
            (
                "media-color-swatches",
                "Show color swatches next to hexadecimal values",
            ),
        ])))
        .child(divider(palette))
        .child(
            section("Emoji")
                .child(heading("Default skin tone"))
                .child(
                    div().flex().flex_wrap().gap(px(space::SM)).children(
                        [
                            ("skin-tone-default", "✋", "Default"),
                            ("skin-tone-light", "✋🏻", "Light"),
                            ("skin-tone-medium-light", "✋🏼", "Medium light"),
                            ("skin-tone-medium", "✋🏽", "Medium"),
                            ("skin-tone-medium-dark", "✋🏾", "Medium dark"),
                            ("skin-tone-dark", "✋🏿", "Dark"),
                        ]
                        .map(|(id, emoji, label)| {
                            unavailable_button(id, emoji, palette)
                                .size(px(dimension::EMOJI_CHOICE))
                                .accessibility_label(format!("{label} emoji skin tone"))
                        }),
                    ),
                )
                .child(checks(&[
                    ("media-emoji-text", "Display emoji as plain text"),
                    ("media-large-emoji", "Enlarge emoji-only messages"),
                    (
                        "media-emoticon-conversion",
                        "Convert typed emoticons to emoji",
                    ),
                    (
                        "media-quick-reactions",
                        "Show one-click reactions on messages",
                    ),
                ]))
                .child(radio_choices(
                    &[
                        (
                            "media-quick-reactions-frequent",
                            "Use my most frequent emoji",
                        ),
                        ("media-quick-reactions-custom", "Choose my own reactions"),
                    ],
                    None,
                    palette,
                )),
        )
        .child(divider(palette))
        .child(section("Inline media and links").child(checks(&[
            (
                "media-show-matrix",
                "Preview images and files uploaded to Matrix",
            ),
            (
                "media-show-external",
                "Preview images and files from linked websites",
            ),
            (
                "media-show-large-external",
                "Include external files larger than 20 MB",
            ),
            (
                "media-show-link-previews",
                "Show text previews of linked websites",
            ),
        ])))
        .children(gifs.map(|gifs| {
            div()
                .flex()
                .flex_col()
                .gap(px(space::XL))
                .child(divider(palette))
                .child(gifs)
        }))
        .child(divider(palette))
        .child(section("Email forwarding").child(hint(
            "Email forwarding requires a bridge configured by your server operator.",
            palette,
        )))
}
