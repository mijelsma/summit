use gpui_kit::{
    FocusHandle, TestSupportExt as _,
    assets::IconName,
    base::Button,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb, transparent_black,
};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) fn preference_navigation_row(
    id: &'static str,
    label: &'static str,
    icon: IconName,
    selected: bool,
    focus: &FocusHandle,
    palette: Palette,
) -> Button {
    Button::new(id)
        .track_focus(focus)
        .accessibility_label(label)
        .selected(selected)
        .aria_selected(selected)
        .h(px(dimension::PREFERENCES_NAV_ROW))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_start()
        .gap(px(space::SM))
        .px(px(space::SM))
        .rounded(px(radius::SM))
        .cursor_pointer()
        .border_2()
        .border_color(transparent_black())
        .when(selected, |row| row.bg(rgb(palette.accent)))
        .when(!selected, |row| {
            row.hover(|style| style.bg(rgb(palette.surface_hover)))
        })
        .focus_visible(|style| style.border_color(rgb(palette.focus)))
        .text_size(px(typography::BODY))
        .text_color(rgb(if selected {
            palette.surface
        } else {
            palette.text
        }))
        .child(
            div()
                .id("category-icon")
                .test_support()
                .size(px(dimension::PREFERENCES_NAV_ICON))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(icon).small()),
        )
        .child(
            div()
                .id("category-label")
                .test_support()
                .truncate()
                .child(label),
        )
}
