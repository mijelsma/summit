use gpui_kit::{
    Div, FontWeight, Pixels, SharedString,
    assets::IconName,
    component::{
        Disableable as _, Icon, Sizable as _, button::Button, checkbox::Checkbox, radio::Radio,
    },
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

fn field_button(id: &'static str, palette: Palette) -> Button {
    Button::new(id)
        .outline()
        .compact()
        .self_start()
        .border_color(rgb(palette.border))
}

pub(crate) fn unavailable_button(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    field_button(id, palette)
        .label(label)
        .text_color(rgb(palette.text_muted))
        .disabled(true)
}

pub(crate) fn unavailable_select(
    id: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Button {
    select_button(id, label, None, palette)
        .text_color(rgb(palette.text_muted))
        .disabled(true)
}

pub(crate) fn select_button(
    id: &'static str,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    palette: Palette,
) -> Button {
    let label = label.into();
    let button = field_button(id, palette)
        .w_full()
        .max_w(select_width(icon))
        .h(px(dimension::PREFERENCES_FIELD_HEIGHT))
        .dropdown_caret(true);
    if let Some(icon) = icon {
        button
            .rounded(px(radius::MD))
            .px(px(space::MD))
            .pr(px(space::LG))
            .bg(rgb(palette.surface))
            .border_color(rgb(palette.control_border))
            .accessibility_label(label.clone())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(space::MD))
                    .text_size(px(typography::BODY))
                    .child(
                        Icon::new(icon)
                            .size(px(dimension::PREFERENCES_SELECT_ICON))
                            .flex_shrink_0(),
                    )
                    .child(div().min_w_0().truncate().child(label)),
            )
    } else {
        button.label(label)
    }
}

pub(crate) fn select_width(icon: Option<IconName>) -> Pixels {
    px(if icon.is_some() {
        dimension::PREFERENCES_ICON_SELECT_WIDTH
    } else {
        dimension::PREFERENCES_SELECT_WIDTH
    })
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
