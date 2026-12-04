use std::rc::Rc;

use gpui_kit::{
    App, ElementId, IntoElement, SharedString, Window,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px,
};

use crate::design::tokens::{dimension, space, typography};

const EMOJI: &[(&str, &str)] = &[
    ("👍", "Thumbs up"),
    ("❤️", "Heart"),
    ("🎉", "Celebrate"),
    ("😂", "Laugh"),
    ("🚀", "Rocket"),
    ("👋", "Wave"),
    ("😊", "Smile"),
    ("🙏", "Folded hands"),
    ("💡", "Light bulb"),
];

pub(crate) const QUICK_REACTIONS: &[(&str, &str)] =
    &[("✅", "Check mark"), ("👀", "Eyes"), ("🙌", "Raised hands")];

pub(crate) fn emoji_trigger() -> Button {
    emoji_button("composer-emoji", "Insert emoji")
}

pub(crate) fn emoji_button(id: impl Into<ElementId>, label: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .compact()
        .child(div().text_size(px(typography::TITLE)).child("☺"))
        .accessibility_label(label)
        .tooltip(label)
}

pub(crate) fn emoji_choices(
    id_prefix: &'static str,
    choose: impl Fn(&'static str, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let choose = Rc::new(choose);
    div()
        .flex()
        .flex_wrap()
        .gap(px(space::SM))
        .w(px(4. * dimension::EMOJI_CHOICE + 3. * space::SM))
        .max_w_full()
        .children(EMOJI.iter().chain(QUICK_REACTIONS).map(|&(emoji, label)| {
            let choose = choose.clone();
            Button::new(SharedString::from(format!("{id_prefix}-{label}")))
                .outline()
                .size(px(dimension::EMOJI_CHOICE))
                .label(emoji)
                .accessibility_label(label)
                .tooltip(label)
                .on_click(move |_, window, cx| choose(emoji, window, cx))
        }))
}
