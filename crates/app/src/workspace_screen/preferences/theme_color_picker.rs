mod color_plane;

use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, Render, StyleRefinement,
    Subscription, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Colorize as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        color_picker::{ColorPickerState, ColorSelect},
        input::Input,
        popover::Popover,
        slider::Slider,
    },
    div, hsla, linear_color_stop, linear_gradient,
    prelude::*,
    px, rgb, transparent_black,
};

use crate::design::{
    components::preference_form::{divider, heading},
    tokens::{color, dimension, radius, space},
};

pub(super) struct ThemeColorPicker {
    label: &'static str,
    color: Entity<ColorPickerState>,
    advanced: bool,
    _color_changes: Subscription,
}

impl ThemeColorPicker {
    pub(super) fn new(
        label: &'static str,
        initial: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let color = cx.new(|cx| ColorPickerState::new(window, cx).default_value(rgb(initial)));
        let color_changes = cx.observe(&color, |picker, color, cx| {
            if !color.read(cx).is_open() {
                picker.advanced = false;
            }
            cx.notify();
        });
        Self {
            label,
            color,
            advanced: false,
            _color_changes: color_changes,
        }
    }
}

impl Render for ThemeColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.advanced {
            return ColorSelect::new(&self.color)
                .accessibility_label(self.label)
                .into_any_element();
        }

        let palette = color::for_dark_mode(cx.theme().is_dark());
        let open = self.color.read(cx).is_open();
        if open {
            self.color
                .update(cx, |color, cx| color.sync_pending_value(window, cx));
        }
        let state = self.color.read(cx);
        let committed = state.value().unwrap_or_default();
        let displayed = state.displayed_color().unwrap_or(committed);
        let focus = state.focus_handle(cx);
        let hex_input = state.hex_input().clone();
        let hue = state.sliders().hue().clone();

        Popover::new("theme-color-picker")
            .w(px(dimension::THEME_COLOR_POPOVER_WIDTH)
                .min(window.viewport_size().width - px(space::XL)))
            .open(open)
            .on_open_change(cx.listener(|picker, open: &bool, window, cx| {
                picker.color.update(cx, |color, cx| {
                    if !open {
                        color.clear_preview(window, cx);
                    }
                    color.set_open(*open, cx);
                });
            }))
            .trigger_style(StyleRefinement::default().w_full())
            .trigger(
                Button::new("theme-color-trigger")
                    .accessibility_label(self.label)
                    .aria_expanded(open)
                    .track_focus(&focus)
                    .outline()
                    .w_full()
                    .px(px(space::SM))
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::SM))
                            .child(
                                div()
                                    .size(px(dimension::PREFERENCES_NAV_ICON))
                                    .rounded_full()
                                    .bg(committed),
                            )
                            .child(committed.to_hex()),
                    )
                    .child(IconName::SquarePen),
            )
            .children(open.then(|| {
                div()
                    .id("theme-color-simple")
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(heading("Pick a color"))
                            .child(
                                Button::new("theme-color-more")
                                    .ghost()
                                    .small()
                                    .label("More options")
                                    .on_click(cx.listener(|picker, _, _, cx| {
                                        // Both presentations edit the same color state.
                                        // Closing the detailed picker restores the simple one.
                                        picker.advanced = true;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(divider(palette))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::LG))
                            .child(
                                div()
                                    .w(px(dimension::THEME_COLOR_PLANE_SIZE))
                                    .flex_shrink_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(space::XS))
                                    .child(color_plane::color_plane(
                                        &self.color,
                                        displayed,
                                        window,
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .relative()
                                            .flex()
                                            .items_center()
                                            .h(px(space::LG))
                                            .child(hue_track())
                                            .child(
                                                Slider::new(&hue)
                                                    .accessibility_label("Hue")
                                                    .flex_1()
                                                    .bg(transparent_black()),
                                            ),
                                    ),
                            )
                            .child(
                                Input::new(&hex_input)
                                    .id("theme-color-hex")
                                    .aria_label("Hex color")
                                    .flex_1()
                                    .min_w_0(),
                            ),
                    )
            }))
            .into_any_element()
    }
}

fn hue_track() -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .flex()
        .h(px(dimension::THEME_HUE_TRACK_HEIGHT))
        .overflow_hidden()
        .rounded(px(radius::SM))
        .children((0..6).map(|step| {
            div().flex_1().h_full().bg(linear_gradient(
                90.,
                linear_color_stop(hsla(step as f32 / 6., 1., 0.5, 1.), 0.),
                linear_color_stop(hsla(((step + 1) % 6) as f32 / 6., 1., 0.5, 1.), 1.),
            ))
        }))
}
