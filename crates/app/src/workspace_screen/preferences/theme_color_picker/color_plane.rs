use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    App, AppContext as _, Bounds, Empty, Entity, EntityId, Hsla, IntoElement, MouseButton, Pixels,
    Point, Role, TestSupportExt as _, Window, black, canvas,
    component::color_picker::ColorPickerState, div, hsla, linear_color_stop, linear_gradient,
    prelude::*, px, relative, transparent_black, white,
};

use crate::design::tokens::dimension;

struct ColorPlaneDrag(EntityId);

pub(super) fn color_plane(
    state: &Entity<ColorPickerState>,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let (saturation, value) = saturation_value(color);
    let id = state.entity_id();
    let focus = window
        .use_keyed_state(("theme-color-plane", id), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let mouse_bounds = bounds.clone();
    let mouse_state = state.clone();
    let drag_state = state.clone();
    let key_state = state.clone();

    let cursor = px(14.);
    div()
        .id("theme-color-plane")
        .test_support()
        .relative()
        .size(px(dimension::THEME_COLOR_PLANE_SIZE))
        .cursor_crosshair()
        .role(Role::Group)
        .aria_label("Saturation and brightness")
        .aria_description("Use the arrow keys to adjust the color")
        .track_focus(&focus.tab_stop(true))
        .focus_visible(|style| style.border_2().border_color(white()))
        .bg(linear_gradient(
            90.,
            linear_color_stop(white(), 0.),
            linear_color_stop(hsla(color.h, 1., 0.5, 1.), 1.),
        ))
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.,
            linear_color_stop(transparent_black(), 0.),
            linear_color_stop(black(), 1.),
        )))
        .child(
            div()
                .id("theme-color-cursor")
                .test_support()
                .absolute()
                .left(relative(saturation))
                .top(relative(1. - value))
                .ml(-cursor / 2.)
                .mt(-cursor / 2.)
                .size(cursor)
                .rounded_full()
                .border_1()
                .border_color(black())
                .child(
                    div()
                        .size_full()
                        .rounded_full()
                        .border_2()
                        .border_color(white()),
                ),
        )
        .child(
            canvas(move |layout, _, _| bounds.set(layout), |_, _, _, _| {})
                .absolute()
                .inset_0()
                .size_full(),
        )
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            set_from_pointer(&mouse_state, mouse_bounds.get(), event.position, window, cx);
        })
        .on_drag(ColorPlaneDrag(id), |_, _, _, cx| cx.new(|_| Empty))
        .on_drag_move::<ColorPlaneDrag>(move |event, window, cx| {
            if event.drag(cx).0 == id {
                set_from_pointer(&drag_state, event.bounds, event.event.position, window, cx);
            }
        })
        .on_key_down(move |event, window, cx| {
            const STEP: f32 = 0.01;
            let (ds, dv) = match event.keystroke.key.as_str() {
                "left" => (-STEP, 0.),
                "right" => (STEP, 0.),
                "down" => (0., -STEP),
                "up" => (0., STEP),
                _ => return,
            };
            key_state.update(cx, |state, cx| {
                let color = state.displayed_color().unwrap_or_default();
                let (s, v) = saturation_value(color);
                state.update_color(with_saturation_value(color, s + ds, v + dv), window, cx);
            });
            cx.stop_propagation();
        })
}

fn set_from_pointer(
    state: &Entity<ColorPickerState>,
    bounds: Bounds<Pixels>,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
        return;
    }
    let saturation = (position.x - bounds.left()) / bounds.size.width;
    let value = 1. - (position.y - bounds.top()) / bounds.size.height;
    state.update(cx, |state, cx| {
        let color = state.displayed_color().unwrap_or_default();
        state.update_color(with_saturation_value(color, saturation, value), window, cx);
    });
}

// The square displays HSV saturation and value; the shared picker stores HSLA.
fn saturation_value(color: Hsla) -> (f32, f32) {
    let value = color.l + color.s * color.l.min(1. - color.l);
    let saturation = if value == 0. {
        0.
    } else {
        2. * (1. - color.l / value)
    };
    (saturation.clamp(0., 1.), value)
}

fn with_saturation_value(color: Hsla, saturation: f32, value: f32) -> Hsla {
    let value = value.clamp(0., 1.);
    let lightness = value * (1. - saturation.clamp(0., 1.) / 2.);
    let range = lightness.min(1. - lightness);
    let saturation = if range == 0. {
        0.
    } else {
        (value - lightness) / range
    };
    hsla(color.h, saturation.clamp(0., 1.), lightness, color.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_between_the_plane_and_hsla_and_clamps_outside_drags() {
        let original = hsla(0.8, 0.6, 0.25, 0.7);
        let (saturation, value) = saturation_value(original);
        let converted = with_saturation_value(original, saturation, value);
        assert!((converted.s - original.s).abs() < 0.0001);
        assert!((converted.l - original.l).abs() < 0.0001);
        assert_eq!(converted.h, original.h);
        assert_eq!(converted.a, original.a);
        assert_eq!(with_saturation_value(original, -1., 2.).l, 1.);
        assert_eq!(with_saturation_value(original, 2., -1.).l, 0.);
    }
}
