use gpui_kit::{Div, Pixels, div, prelude::*, px, rgb};

use crate::design::tokens::{space, typography};

pub(crate) fn count_badge(count: u32, size: Pixels, fill: u32, text: u32) -> Div {
    div()
        .min_w(size)
        .h(size)
        .flex_shrink_0()
        .px(px(space::XS))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(fill))
        .text_color(rgb(text))
        .text_size(px(typography::SECTION))
        .child(count.to_string())
}
