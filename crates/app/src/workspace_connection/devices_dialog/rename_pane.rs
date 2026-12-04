use gpui_kit::{
    Context, Entity, Focusable, IntoElement, Role, Subscription, TestSupportExt as _, Window,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AccountDevice, DeviceName, DeviceRequestError};

use super::{DeviceList, DevicePane, DevicesDialog};
use crate::design::tokens::{color, space, typography};

pub(super) struct RenamePane {
    device: AccountDevice,
    input: Entity<InputState>,
    error: Option<&'static str>,
    _input_updates: Subscription,
}

impl DevicesDialog {
    pub(super) fn start_rename(
        &mut self,
        device: &AccountDevice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(device.name().unwrap_or_default(), window, cx);
            input
        });
        let input_updates =
            cx.subscribe_in(&input, window, |form, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => form.save_name(window, cx),
                InputEvent::Change => {
                    if let DevicePane::Rename(pane) = &mut form.pane {
                        pane.error = None;
                        cx.notify();
                    }
                }
                _ => {}
            });
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.pane = DevicePane::Rename(RenamePane {
            device: device.clone(),
            input,
            error: None,
            _input_updates: input_updates,
        });
        cx.notify();
    }

    pub(super) fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_none() {
            self.pane = DevicePane::List;
            self.rename_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn save_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let DevicePane::Rename(pane) = &mut self.pane else {
            return;
        };
        let value = pane.input.read(cx).value();
        if self.request.is_some() || value.trim() == pane.device.name().unwrap_or_default() {
            return;
        }
        let Some(name) = DeviceName::parse(&value) else {
            pane.error = Some("Enter a name of 1–80 characters on a single line.");
            cx.notify();
            return;
        };
        pane.error = None;
        let device_id = pane.device.identifier().to_owned();
        let result = self.service.rename_current_device(
            self.account.clone(),
            device_id.clone(),
            name.clone(),
        );
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.request = None;
                let DevicePane::Rename(pane) = &mut form.pane else {
                    return;
                };
                if let Err(error) = result {
                    pane.error = Some(match error {
                        DeviceRequestError::AccountUnavailable => {
                            "Sign in again to rename this device."
                        }
                        DeviceRequestError::DeviceUnavailable => {
                            "This device is no longer available."
                        }
                        DeviceRequestError::PermissionDenied => {
                            "Your homeserver didn’t allow this change."
                        }
                        DeviceRequestError::RequestFailed => {
                            "Couldn’t save the name. You can try again."
                        }
                    });
                    pane.input.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                } else {
                    if let DeviceList::Loaded(devices) = &mut form.state
                        && let Some(device) =
                            devices.iter_mut().find(|row| row.identifier() == device_id)
                    {
                        device.rename(name);
                    }
                    form.finish_rename(window, cx);
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn render_rename(
        &self,
        pane: &RenamePane,
        palette: color::Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let saving = self.request.is_some();
        let unchanged =
            pane.input.read(cx).value().trim() == pane.device.name().unwrap_or_default();
        div()
            .id("rename-device-pane")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child("Device name")
                    .child(
                        Input::new(&pane.input)
                            .id("matrix-device-name")
                            .aria_label("Device name")
                            .disabled(saving)
                            .w_full(),
                    ),
            )
            .children(pane.error.map(|error| {
                div()
                    .id("rename-device-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(error)
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.danger))
                    .child(error)
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        Button::new("cancel-device-rename")
                            .label("Cancel")
                            .disabled(saving)
                            .on_click(
                                cx.listener(|form, _, window, cx| form.finish_rename(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("save-device-name")
                            .primary()
                            .label(if saving { "Saving…" } else { "Save name" })
                            .disabled(saving || unchanged)
                            .on_click(
                                cx.listener(|form, _, window, cx| form.save_name(window, cx)),
                            ),
                    ),
            )
    }
}
