use gpui_kit::{
    AnyElement, FontWeight, IntoElement, TestSupportExt as _, div, prelude::*, px, rgb,
};

#[cfg(target_os = "macos")]
use std::cell::Cell;

#[cfg(target_os = "macos")]
use gpui_kit::{
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, canvas, component::WindowExt as _,
};

use crate::design::tokens::{color::Palette, dimension, space, typography};

pub(crate) fn workspace_top_bar(
    search: Option<AnyElement>,
    focus_control: Option<AnyElement>,
    active: bool,
    palette: Palette,
) -> impl IntoElement {
    let contents = div()
        .w_full()
        .min_w_0()
        .px(px(space::MD))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .child(search.map_or_else(
            || {
                div()
                    .text_size(px(typography::META))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Summit")
                    .into_any_element()
            },
            |search| {
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(dimension::WORKSPACE_SEARCH_MAX_WIDTH))
                    .child(search)
                    .into_any_element()
            },
        ))
        .children(focus_control);
    let foreground = rgb(if active {
        palette.nav_text
    } else {
        palette.nav_muted
    });
    let background = rgb(palette.nav_rail);
    let surface = div().id("workspace-top-bar").test_support().flex_shrink_0();

    #[cfg(target_os = "macos")]
    let surface = surface
        .relative()
        .child(
            gpui_kit::component::TitleBar::new()
                .h(px(dimension::WORKSPACE_TOP_BAR))
                .bg(background)
                .text_color(foreground)
                .border_color(background)
                .child(contents),
        )
        .child(modal_title_bar_drag());

    // Other desktop platforms retain their system chrome. This is app
    // navigation on those platforms and in the browser, not a second title bar.
    #[cfg(not(target_os = "macos"))]
    let surface = surface
        .h(px(dimension::WORKSPACE_TOP_BAR))
        .flex()
        .items_center()
        .bg(background)
        .text_color(foreground)
        .child(contents);

    surface
}

#[cfg(target_os = "macos")]
fn modal_title_bar_drag() -> impl IntoElement {
    canvas(
        |_, window, cx| window.use_keyed_state("modal-title-bar-drag", cx, |_, _| Cell::new(false)),
        |bounds, armed, window, _| {
            let press = armed.clone();
            let release = armed.clone();
            // The modal traps the backdrop press, including the toolkit's title bar.
            // Recover only the upper chrome so a dialog clamped near the top can
            // still receive presses in its header and close control.
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase.capture() {
                    press.read(cx).set(false);
                } else if event.button == MouseButton::Left
                    && bounds.contains(&event.position)
                    && event.position.y < bounds.top() + px(dimension::MODAL_CHROME_DRAG_HEIGHT)
                    && !window.is_fullscreen()
                    && window.has_active_dialog(cx)
                {
                    press.read(cx).set(true);
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.capture() {
                    release.read(cx).set(false);
                }
            });
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase.capture()
                    && armed.read(cx).replace(false)
                    && event.pressed_button == Some(MouseButton::Left)
                    && window.has_active_dialog(cx)
                {
                    window.prevent_default();
                    cx.stop_propagation();
                    window.start_window_move();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
