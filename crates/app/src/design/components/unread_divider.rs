use gpui_kit::{IntoElement, TestSupportExt as _, div, prelude::*, px, rgb};

use crate::design::tokens::{color::Palette, dimension, space, typography};

pub(crate) fn unread_divider(narrow: bool, palette: Palette) -> impl IntoElement {
    div()
        .id("timeline-unread-divider")
        .test_support()
        .aria_label("New messages")
        .h(px(dimension::UNREAD_DIVIDER))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(space::SM))
        .px(px(if narrow { space::LG } else { space::XXL }))
        .text_size(px(typography::SECTION))
        .text_color(rgb(palette.accent))
        .child(div().h(px(1.)).flex_1().bg(rgb(palette.accent)))
        .child("New messages")
}
