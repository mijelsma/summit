use gpui_kit::{
    Div, ElementId, Entity, FontWeight, IntoElement, Pixels, SharedString, TestSupportExt as _,
    assets::IconName,
    base::Radio,
    component::{
        Disableable as _, Icon, Sizable as _,
        button::Button,
        checkbox::Checkbox,
        input::{Input, InputState},
    },
    div,
    prelude::*,
    px, relative, rgb,
};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) fn labelled_input(label: &'static str, input: &Entity<InputState>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .child(label)
        .child(Input::new(input).aria_label(label).w_full())
}

pub(crate) fn parse_duration_minutes(value: &str) -> Result<u32, &'static str> {
    const MAX_CUSTOM_MINUTES: u32 = 7 * 24 * 60;
    value
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|minutes| (1..=MAX_CUSTOM_MINUTES).contains(minutes))
        .ok_or("Enter a duration between 1 and 10,080 minutes.")
}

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

pub(crate) fn icon_checkbox(
    id: impl Into<ElementId>,
    label: &'static str,
    icon: impl IntoElement,
) -> Checkbox {
    Checkbox::new(id).small().accessibility_label(label).child(
        div()
            .flex()
            .min_w_0()
            .items_start()
            .gap(px(space::XS))
            .child(
                div()
                    .id("preference-option-icon")
                    .test_support()
                    .size(px(dimension::PREFERENCES_NAV_ICON))
                    .text_size(px(dimension::PREFERENCES_NAV_ICON))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon),
            )
            .child(div().min_w_0().child(label)),
    )
}

pub(crate) fn checks(choices: &[(&'static str, &'static str)]) -> Div {
    div().flex().flex_col().gap(px(space::SM)).children(
        choices
            .iter()
            .copied()
            .map(|(id, label)| check(id, label, false)),
    )
}

pub(crate) fn radio_choices(
    choices: &[(&'static str, &'static str)],
    current: Option<&str>,
    palette: Palette,
) -> Div {
    div().flex().flex_col().gap(px(space::XS)).children(
        choices
            .iter()
            .copied()
            .map(|(id, label)| radio_choice(id, label, current == Some(id), None, palette)),
    )
}

pub(crate) fn radio_choice(
    id: &'static str,
    label: &'static str,
    checked: bool,
    detail: Option<&'static str>,
    palette: Palette,
) -> Radio {
    Radio::new(id)
        .accessibility_label(label)
        .checked(checked)
        .disabled(true)
        .flex()
        .items_start()
        .gap(px(space::MD))
        .text_size(px(typography::BODY))
        .text_color(rgb(palette.text_muted))
        .child(
            div()
                .flex()
                .items_center()
                .h(px(typography::BODY * 1.4))
                .flex_shrink_0()
                .child(radio_indicator(checked, palette)),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .line_height(relative(1.4))
                .child(label)
                .children(detail.map(|detail| hint(detail, palette))),
        )
}

pub(crate) fn radio_indicator(checked: bool, palette: Palette) -> impl IntoElement {
    let border = if checked {
        palette.accent
    } else {
        palette.control_border
    };
    div()
        .id("radio-indicator")
        .test_support()
        .flex()
        .items_center()
        .justify_center()
        .size(px(dimension::PREFERENCES_RADIO_SIZE))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .border_color(rgb(border))
        .children(checked.then(|| {
            div()
                .id("radio-dot")
                .test_support()
                .size(px(dimension::PREFERENCES_RADIO_DOT))
                .rounded_full()
                .bg(rgb(palette.accent))
        }))
}

fn field_button(id: impl Into<ElementId>, palette: Palette) -> Button {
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
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    palette: Palette,
) -> Button {
    let label = label.into();
    field_button(id, palette)
        .w_full()
        .max_w(select_width(icon))
        .h(px(dimension::PREFERENCES_FIELD_HEIGHT))
        .dropdown_caret(true)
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
                .children(icon.map(|icon| {
                    Icon::new(icon)
                        .size(px(dimension::PREFERENCES_SELECT_ICON))
                        .flex_shrink_0()
                }))
                .child(div().min_w_0().truncate().child(label)),
        )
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
