use gpui_kit::{
    Div, FontWeight, SharedString,
    component::{Disableable as _, Sizable as _, button::Button, checkbox::Checkbox, radio::Radio},
    div,
    prelude::*,
    px, rgb,
};

use crate::design::tokens::{color::Palette, space, typography};

pub(super) fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(heading(title))
}

pub(super) fn heading(title: &'static str) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(title)
}

pub(super) fn hint(message: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .text_size(px(typography::META))
        .text_color(rgb(palette.text_muted))
        .child(message.into())
}

pub(super) fn divider(palette: Palette) -> Div {
    div().border_t_1().border_color(rgb(palette.border))
}

pub(super) fn checks(choices: &[(&'static str, &'static str)]) -> Div {
    div().flex().flex_col().gap(px(space::SM)).children(
        choices
            .iter()
            .copied()
            .map(|(id, label)| Checkbox::new(id).small().label(label).disabled(true)),
    )
}

pub(super) fn radios(choices: &[(&'static str, &'static str)]) -> Div {
    div().flex().flex_col().gap(px(space::SM)).children(
        choices
            .iter()
            .copied()
            .map(|(id, label)| Radio::new(id).small().label(label).disabled(true)),
    )
}

pub(super) fn unavailable_select(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .outline()
        .compact()
        .self_start()
        .label(label)
        .dropdown_caret(true)
        .disabled(true)
}
