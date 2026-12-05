use gpui_kit::{
    Div, FontWeight, SharedString,
    component::{Disableable as _, Sizable as _, button::Button, checkbox::Checkbox, radio::Radio},
    div,
    prelude::*,
    px, relative, rgb,
};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(heading(title))
}

pub(crate) fn heading(title: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(title)
}

pub(crate) fn hint(message: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(px(typography::META))
        .text_color(rgb(palette.text_muted))
        .child(message.into())
}

pub(crate) fn description(message: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(px(typography::BODY))
        .line_height(relative(1.45))
        .text_color(rgb(palette.text_muted))
        .child(message.into())
}

pub(crate) fn divider(palette: Palette) -> Div {
    div().border_t_1().border_color(rgb(palette.border))
}

pub(crate) fn unavailable_checkbox(id: &'static str) -> Checkbox {
    Checkbox::new(id).small().disabled(true)
}

pub(crate) fn check(id: &'static str, label: &'static str, checked: bool) -> Checkbox {
    unavailable_checkbox(id).label(label).checked(checked)
}

pub(crate) fn checks(choices: &[(&'static str, &'static str)]) -> Div {
    div().flex().flex_col().gap(px(space::SM)).children(
        choices
            .iter()
            .copied()
            .map(|(id, label)| check(id, label, false)),
    )
}

pub(crate) fn radios(choices: &[(&'static str, &'static str)]) -> Div {
    radio_choices(choices, None)
}

pub(crate) fn radio_choices(
    choices: &[(&'static str, &'static str)],
    current: Option<&str>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .children(choices.iter().copied().map(|(id, label)| {
            Radio::new(id)
                .small()
                .label(label)
                .checked(current == Some(id))
                .disabled(true)
        }))
}

fn field_button(id: &'static str, label: impl Into<SharedString>, palette: Palette) -> Button {
    Button::new(id)
        .outline()
        .compact()
        .self_start()
        .label(label)
        .border_color(rgb(palette.border))
}

pub(crate) fn unavailable_button(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    field_button(id, label, palette)
        .text_color(rgb(palette.text_muted))
        .disabled(true)
}

pub(crate) fn unavailable_select(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    select_button(id, label, palette)
        .text_color(rgb(palette.text_muted))
        .disabled(true)
}

pub(crate) fn select_button(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    field_button(id, label, palette)
        .w_full()
        .max_w(px(dimension::PREFERENCES_SELECT_WIDTH))
        .h(px(dimension::PREFERENCES_FIELD_HEIGHT))
        .dropdown_caret(true)
}

pub(crate) fn inactive_field(label: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .min_h(px(dimension::PREFERENCES_FIELD_HEIGHT))
        .px(px(space::MD))
        .py(px(space::SM))
        .rounded(px(radius::SM))
        .border_1()
        .border_color(rgb(palette.border))
        .text_color(rgb(palette.text_muted))
        .child(label.into())
}
