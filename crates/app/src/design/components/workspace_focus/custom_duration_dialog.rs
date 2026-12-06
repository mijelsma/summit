use gpui_kit::{
    App, Context, Entity, Focusable as _, IntoElement, Render, Role, Subscription,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::InputState,
    },
    div,
    prelude::*,
    px, rgb,
};

use crate::{
    design::{
        components::preference_form::{labelled_input, parse_duration_minutes},
        tokens::{color, space},
    },
    focus_mode::{FocusDuration, FocusMode},
};

const SESSION_ENDED: &str = "Focus ended. Start a new session to set its duration.";

pub(super) fn open_custom_duration(window: &mut Window, cx: &mut App) {
    let Some(duration) = FocusMode::duration(cx) else {
        return;
    };
    if window.has_active_dialog(cx) {
        return;
    }
    let input = cx.new(|cx| {
        let input = InputState::new(window, cx).placeholder("90");
        if let FocusDuration::Custom(minutes) = duration {
            input.default_value(minutes.to_string())
        } else {
            input
        }
    });
    let focus = input.read(cx).focus_handle(cx);
    let form = cx.new(|cx| {
        let session = cx.observe_global::<FocusMode>(|form: &mut CustomDurationDialog, cx| {
            if !FocusMode::is_active(cx) {
                form.ended = true;
                form.error = Some(SESSION_ENDED);
                cx.notify();
            }
        });
        CustomDurationDialog {
            input,
            error: None,
            ended: false,
            _session: session,
        }
    });
    window.open_dialog(cx, move |dialog, window, _| {
        let confirm = form.clone();
        let submit = form.clone();
        dialog
            .title("Set Focus duration")
            .overlay_closable(false)
            .max_w(window.viewport_size().width - px(space::XL))
            .on_ok(move |_, _, cx| confirm.update(cx, |form, cx| form.submit(cx)))
            .child(form.clone())
            .footer(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        Button::new("cancel-focus-duration")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("save-focus-duration")
                            .label("Set duration")
                            .primary()
                            .on_click(move |_, window, cx| {
                                if submit.update(cx, |form, cx| form.submit(cx)) {
                                    window.close_dialog(cx);
                                }
                            }),
                    ),
            )
    });
    focus.focus(window, cx);
}

struct CustomDurationDialog {
    input: Entity<InputState>,
    error: Option<&'static str>,
    ended: bool,
    _session: Subscription,
}

impl CustomDurationDialog {
    fn submit(&mut self, cx: &mut Context<Self>) -> bool {
        let minutes = if self.ended || !FocusMode::is_active(cx) {
            Err(SESSION_ENDED)
        } else {
            parse_duration_minutes(&self.input.read(cx).value())
        };
        match minutes {
            Ok(minutes) => {
                FocusMode::set_duration(FocusDuration::Custom(minutes), cx);
                true
            }
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                false
            }
        }
    }
}

impl Render for CustomDurationDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        div()
            .id("focus-custom-duration")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(labelled_input("Duration in minutes", &self.input))
            .children(self.error.map(|error| {
                div()
                    .id("focus-custom-duration-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(error)
                    .text_color(rgb(palette.danger))
                    .child(error)
            }))
    }
}
