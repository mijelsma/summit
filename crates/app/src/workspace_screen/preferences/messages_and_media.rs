use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, TestSupportExt as _,
    assets::IconName,
    component::{Disableable as _, Icon, Selectable as _, Sizable as _, checkbox::Checkbox},
    div,
    prelude::*,
    px, rgb,
};

use matrix_workspace_core::TypingIndicatorVisibility;

use super::preference_save_error;
use crate::local_preference_settings::LocalPreferenceSettings;

use crate::design::components::preference_form::{
    check, description, divider, hint, radio_choices, section, unavailable_button,
};
use crate::design::{
    components::{AvatarStyle, MessageActionBar, avatar},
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

pub(super) fn messages_and_media(
    gifs: Option<AnyElement>,
    typing_indicator: &Entity<LocalPreferenceSettings<TypingIndicatorVisibility>>,
    palette: Palette,
    cx: &App,
) -> Div {
    let typing_state = typing_indicator.read(cx);
    let typing_editor = typing_indicator.clone();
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
                    Some("media-density-comfortable"),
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
                    Some("media-names-display"),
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
        .child(
            section("Message details")
                .child(
                    Checkbox::new("media-typing")
                        .small()
                        .label("Show who is typing")
                        .disabled(typing_state.is_busy())
                        .checked(typing_state.preferences == TypingIndicatorVisibility::Show)
                        .on_change(move |checked, _, cx| {
                            let preference = if *checked {
                                TypingIndicatorVisibility::Show
                            } else {
                                TypingIndicatorVisibility::Hide
                            };
                            typing_editor.update(cx, |settings, cx| {
                                settings.change(|value| *value = preference, cx);
                            });
                        }),
                )
                .children(preference_save_error(
                    typing_indicator,
                    "typing-preference-save-failed",
                    "typing-preference-retry",
                    "Could not save your typing-indicator preference.",
                    palette,
                    cx,
                ))
                .child(check("media-24-hour", "Use a 24-hour clock", true))
                .child(check(
                    "media-color-swatches",
                    "Show color swatches next to hexadecimal values",
                    false,
                )),
        )
        .child(divider(palette))
        .child(emoji_preferences(palette))
        .child(divider(palette))
        .child(inline_media())
        .children(gifs.map(|gifs| {
            div()
                .flex()
                .flex_col()
                .gap(px(space::XL))
                .child(divider(palette))
                .child(gifs)
        }))
}

fn emoji_preferences(palette: Palette) -> Div {
    section("Emoji")
        .gap(px(space::MD))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child("Default skin tone")
                .child(
                    div()
                        .id("media-skin-tone-help")
                        .test_support()
                        .child(hint(
                            "Choose a default skin tone for emoji that support it in messages and reactions.",
                            palette,
                        )),
                ),
        )
        .child(
            div().flex().flex_wrap().gap(px(space::MD)).children(
                [
                    ("skin-tone-default", "✋", "Default"),
                    ("skin-tone-light", "✋🏻", "Light"),
                    ("skin-tone-medium-light", "✋🏼", "Medium light"),
                    ("skin-tone-medium", "✋🏽", "Medium"),
                    ("skin-tone-medium-dark", "✋🏾", "Medium dark"),
                    ("skin-tone-dark", "✋🏿", "Dark"),
                ]
                .into_iter()
                .enumerate()
                .map(|(index, (id, emoji, label))| {
                    let selected = index == 0;
                    unavailable_button(id, emoji, palette)
                        .size(px(dimension::EMOJI_CHOICE))
                        .rounded(px(radius::SM))
                        .bg(rgb(palette.surface))
                        .border_color(rgb(if selected { palette.accent } else { palette.control_border }))
                        .text_size(px(typography::EMOJI_PREVIEW))
                        .selected(selected)
                        .toggled(selected)
                        .accessibility_label(format!("{label} emoji skin tone"))
                }),
            ),
        )
        .child(
            div()
                .pt(px(space::SM))
                .flex()
                .flex_col()
                .gap(px(space::SM))
                .child(check("media-emoji-text", "Display emoji as plain text", false))
                .child(check("media-large-emoji", "Show large emoji", true).child(description(
                    "Enlarge emoji in messages that contain only emoji.",
                    palette,
                )))
                .child(check(
                    "media-emoticon-conversion",
                    "Convert typed emoticons to emoji, like :D → 😄",
                    true,
                ))
                .child(check(
                    "media-quick-reactions",
                    "Show one-click reactions on messages",
                    false,
                )),
        )
        .child(reaction_example(palette))
}

fn reaction_example(palette: Palette) -> impl IntoElement {
    div()
        .id("media-reaction-example")
        .test_support()
        .flex()
        .flex_col()
        .gap(px(space::LG))
        .pt(px(space::MD))
        .child(hint("Example", palette))
        .child(
            div()
                .relative()
                .child(example(
                    "Alex Morgan",
                    "I reviewed the draft and left a few notes.",
                    palette,
                ))
                .child(
                    MessageActionBar::surface(palette)
                        .absolute()
                        .top(px(-space::LG))
                        .right(px(space::SM))
                        .gap(px(space::MD))
                        .p(px(space::SM))
                        .text_color(rgb(palette.text_muted))
                        .children(
                            [
                                IconName::FaceSlightlySmilingPlus,
                                IconName::Reply,
                                IconName::Share2,
                                IconName::Bookmark,
                                IconName::Ellipsis,
                            ]
                            .map(|icon| Icon::new(icon).small()),
                        ),
                ),
        )
}

fn inline_media() -> Div {
    section("Inline media and links")
        .child(check(
            "media-show-matrix",
            "Show images and files uploaded to Matrix",
            true,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(check(
                    "media-show-external",
                    "Show images and files from linked websites",
                    true,
                ))
                .child(
                    check(
                        "media-show-large-external",
                        "Even if they’re larger than 20 MB",
                        false,
                    )
                    .ml(px(space::XXL)),
                ),
        )
        .child(check(
            "media-show-link-previews",
            "Show text previews of linked websites",
            true,
        ))
}
