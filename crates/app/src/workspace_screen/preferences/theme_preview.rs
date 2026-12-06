use gpui_kit::{
    AppContext as _, Context, Entity, FontWeight, IntoElement, Render, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _,
        color_picker::{ColorPickerState, ColorSelect},
        tab::{Tab, TabBar},
    },
    div, linear_color_stop, linear_gradient,
    prelude::*,
    px, rgb,
};

use crate::design::{
    components::preference_form::{heading, hint, icon_checkbox, section, unavailable_button},
    tokens::{
        breakpoint,
        color::{self, Palette, THEME_SWATCHES},
        dimension, radius, space, typography,
    },
};

const COLOR_FIELDS: [(&str, u32); 4] = [
    ("System navigation", 0x6a3771),
    ("Selected items", color::LIGHT.nav_active),
    ("Presence indicator", 0x399a75),
    ("Notifications", 0xdebae9),
];

#[derive(Default)]
pub(super) struct ThemePreview {
    custom_selected: bool,
    colors: Option<[Entity<ColorPickerState>; COLOR_FIELDS.len()]>,
}

impl Render for ThemePreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let compact = window.viewport_size().width < px(breakpoint::THEME_GRID);
        div()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                TabBar::new("appearance-theme-tabs")
                    .small()
                    .underline()
                    .selected_index(usize::from(self.custom_selected))
                    .child(Tab::new().label("Summit themes"))
                    .child(Tab::new().label("Custom theme"))
                    .on_click(cx.listener(|preview, index: &usize, window, cx| {
                        preview.custom_selected = *index == 1;
                        if preview.custom_selected && preview.colors.is_none() {
                            preview.colors = Some(COLOR_FIELDS.map(|(_, color)| {
                                cx.new(|cx| {
                                    let mut picker =
                                        ColorPickerState::new(window, cx).default_value(rgb(color));
                                    picker.set_active_tab(1, cx);
                                    picker
                                })
                            }));
                        }
                        cx.notify();
                    })),
            )
            .child(match (&self.colors, self.custom_selected) {
                (Some(colors), true) => custom_theme(colors, compact, palette).into_any_element(),
                _ => preset_themes(compact, palette).into_any_element(),
            })
    }
}

fn preset_themes(compact: bool, palette: Palette) -> impl IntoElement {
    div()
        .id("appearance-theme-presets")
        .test_support()
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .children(
            THEME_SWATCHES
                .into_iter()
                .enumerate()
                .map(|(group, (title, swatches))| {
                    section(title).child(
                        div()
                            .grid()
                            .grid_cols(if compact { 2 } else { 3 })
                            .gap(px(space::SM))
                            .children(swatches.iter().enumerate().map(
                                |(index, (name, [start, end]))| {
                                    let current = group == 0 && index == 0;
                                    div()
                                        .id(format!("theme-swatch-{group}-{index}"))
                                        .test_support()
                                        .min_w_0()
                                        .min_h(px(dimension::THEME_PRESET_HEIGHT))
                                        .flex()
                                        .items_center()
                                        .gap(px(space::MD))
                                        .p(px(space::SM))
                                        .border_1()
                                        .rounded(px(radius::SM))
                                        .border_color(rgb(if current {
                                            palette.accent
                                        } else {
                                            palette.control_border
                                        }))
                                        .bg(rgb(if current {
                                            palette.surface_subtle
                                        } else {
                                            palette.surface
                                        }))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .size(px(dimension::THEME_SWATCH))
                                                .rounded_full()
                                                .bg(linear_gradient(
                                                    135.,
                                                    linear_color_stop(rgb(*start), 0.),
                                                    linear_color_stop(rgb(*end), 1.),
                                                )),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .text_size(px(typography::META))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(*name),
                                        )
                                },
                            )),
                    )
                }),
        )
}

fn custom_theme(
    colors: &[Entity<ColorPickerState>; COLOR_FIELDS.len()],
    compact: bool,
    palette: Palette,
) -> impl IntoElement {
    div()
        .id("appearance-theme-custom")
        .test_support()
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .child(
            section("Theme colors")
                .child(hint("Color changes apply only to this preview.", palette))
                .child(
                    div().flex().flex_wrap().gap(px(space::SM)).children(
                        [
                            ("theme-share", "Share", IconName::Share2),
                            ("theme-import", "Import", IconName::Upload),
                            ("theme-surprise", "Surprise me", IconName::Sparkles),
                        ]
                        .map(|(id, label, icon)| unavailable_button(id, label, palette).icon(icon)),
                    ),
                ),
        )
        .child(
            div()
                .grid()
                .grid_cols(if compact { 1 } else { 2 })
                .gap(px(space::MD))
                .children(COLOR_FIELDS.iter().zip(colors).enumerate().map(
                    |(index, ((label, _), color))| {
                        div()
                            .id(("theme-color", index))
                            .test_support()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .gap(px(space::XS))
                            .child(heading(label))
                            .child(ColorSelect::new(color).accessibility_label(*label))
                    },
                )),
        )
        .children(
            [
                (
                    "theme-gradient",
                    "Window gradient",
                    IconName::Blend,
                    "Blend navigation and selected colors across the workspace.",
                ),
                (
                    "theme-dark-sidebar",
                    "Darker sidebars",
                    IconName::PanelLeft,
                    "Use a deeper shade for the conversation sidebar.",
                ),
            ]
            .map(|(id, label, icon, detail)| {
                icon_checkbox(id, label, icon)
                    .checked(true)
                    .disabled(true)
                    .child(hint(detail, palette))
            }),
        )
}
