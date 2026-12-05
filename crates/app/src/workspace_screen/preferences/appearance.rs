use gpui_kit::{AnyElement, Div, div, prelude::*, px, rgb};

use super::form::{divider, hint, section, unavailable_select};
use crate::design::tokens::{
    color::{Palette, THEME_SWATCHES},
    dimension, radius, space,
};

pub(super) fn appearance(mode: AnyElement, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(section("Font").child(unavailable_select("appearance-font", "Summit default")))
        .child(divider(palette))
        .child(
            section("Color mode")
                .child(hint(
                    "Choose Light, Dark or follow this device’s appearance.",
                    palette,
                ))
                .child(mode),
        )
        .child(divider(palette))
        .child(
            section("Summit themes")
                .child(hint(
                    "Theme presets and custom colors are unavailable in this version.",
                    palette,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(space::SM))
                        .children(THEME_SWATCHES.map(|(label, color)| {
                            div()
                                .flex()
                                .flex_grow(1.)
                                .flex_basis(px(dimension::THEME_PRESET_WIDTH))
                                .items_center()
                                .gap(px(space::SM))
                                .border_1()
                                .border_color(rgb(palette.border))
                                .rounded(px(radius::SM))
                                .p(px(space::SM))
                                .text_color(rgb(palette.text_muted))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .size(px(dimension::THEME_SWATCH))
                                        .rounded_full()
                                        .bg(rgb(color)),
                                )
                                .child(label)
                        })),
                ),
        )
        .child(section("Custom theme").child(unavailable_select(
            "appearance-custom-theme",
            "Customize colors",
        )))
}
