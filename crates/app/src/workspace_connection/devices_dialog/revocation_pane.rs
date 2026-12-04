use gpui_kit::{
    Anchor, AnyElement, Context, Entity, FocusHandle, Focusable, IntoElement, Role, Subscription,
    TestSupportExt as _, Window,
    component::{
        Disableable as _, IconName,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountDevice, DeviceRequestError, DeviceRevocation, DeviceRevocationAuthorization,
    DeviceRevocationChallenge, DeviceRevocationError, DeviceRevocationFuture,
    DeviceRevocationProgress,
};

use super::{DeviceList, DevicePane, DevicesDialog};
use crate::{
    design::tokens::{color, space, typography},
    open_external_url::open_external_url,
};

pub(super) struct RevocationPane {
    target: AccountDevice,
    request: DeviceRevocation,
    challenge: Option<DeviceRevocationChallenge>,
    browser_opened: bool,
    password: Entity<InputState>,
    error: Option<&'static str>,
    cancel_focus: FocusHandle,
    _submit_password: Subscription,
}

impl DevicesDialog {
    pub(super) fn revocation_menu(
        &self,
        index: usize,
        device: &AccountDevice,
        cx: &Context<Self>,
    ) -> AnyElement {
        let dialog = cx.weak_entity();
        let target = device.clone();
        Button::new(("device-actions", index))
            .compact()
            .ghost()
            .icon(IconName::Ellipsis)
            .accessibility_label(format!(
                "Actions for device {}",
                device.display_identifier()
            ))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let dialog = dialog.clone();
                let target = target.clone();
                menu.accessibility_label("Device actions").item(
                    PopupMenuItem::new("Sign out this device").on_click(move |_, window, cx| {
                        let _ = dialog.update(cx, |form, cx| {
                            form.confirm_revocation(target.clone(), window, cx);
                        });
                    }),
                )
            })
            .into_any_element()
    }

    pub(super) fn confirm_revocation(
        &mut self,
        target: AccountDevice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let DeviceList::Loaded(devices) = &self.state else {
            return;
        };
        let Some(current) = devices.iter().find(|device| device.is_current()) else {
            return;
        };
        let Some(request) = DeviceRevocation::new(
            self.account.clone(),
            current.identifier().to_owned(),
            target.identifier().to_owned(),
        ) else {
            return;
        };
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let submit = cx.subscribe_in(&password, window, |form, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                form.submit_revocation_password(window, cx);
            }
        });
        let cancel_focus = cx.focus_handle().tab_stop(true);
        cancel_focus.focus(window, cx);
        self.pane = DevicePane::Revoke(Box::new(RevocationPane {
            target,
            request,
            challenge: None,
            browser_opened: false,
            password,
            error: None,
            cancel_focus,
            _submit_password: submit,
        }));
        cx.notify();
    }

    pub(super) fn finish_revocation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_none() {
            self.pane = DevicePane::List;
            self.done_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn begin_revocation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let DevicePane::Revoke(pane) = &self.pane else {
            return;
        };
        if self.request.is_none() && pane.challenge.is_none() {
            let result = self.service.begin_device_revocation(pane.request.clone());
            self.run_revocation(result, false, window, cx);
        }
    }

    fn submit_revocation_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let DevicePane::Revoke(pane) = &self.pane else {
            return;
        };
        if self.request.is_some() {
            return;
        }
        let authorization =
            DeviceRevocationAuthorization::password(pane.password.read(cx).value().to_string());
        if matches!(&authorization, DeviceRevocationAuthorization::Password(password) if password.is_empty())
        {
            return;
        }
        pane.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.continue_revocation(authorization, window, cx);
    }

    fn continue_revocation(
        &mut self,
        authorization: DeviceRevocationAuthorization,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let DevicePane::Revoke(pane) = &self.pane
            && let Some(challenge) = &pane.challenge
            && self.request.is_none()
        {
            let result = self
                .service
                .continue_device_revocation(challenge, authorization);
            self.run_revocation(result, true, window, cx);
        }
    }

    fn run_revocation(
        &mut self,
        result: DeviceRevocationFuture,
        continuing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let DevicePane::Revoke(pane) = &mut self.pane else {
            return;
        };
        pane.error = None;
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.request = None;
                let DevicePane::Revoke(pane) = &mut form.pane else {
                    return;
                };
                match result {
                    Ok(DeviceRevocationProgress::Removed) => {
                        if let DeviceList::Loaded(devices) = &mut form.state {
                            devices.retain(|device| device.identifier() != pane.target.identifier());
                        }
                        form.finish_revocation(window, cx);
                    }
                    Ok(DeviceRevocationProgress::Reauthenticate(challenge)) => {
                        pane.browser_opened &= pane.challenge.as_ref().and_then(DeviceRevocationChallenge::browser_url) == challenge.browser_url();
                        if challenge.browser_url().is_none() && challenge.password_supported() {
                            pane.password.read(cx).focus_handle(cx).focus(window, cx);
                        } else {
                            pane.cancel_focus.focus(window, cx);
                        }
                        pane.challenge = Some(challenge);
                        pane.error = continuing.then_some("Verification is still required. Try again.");
                    }
                    Err(error) => {
                        pane.error = Some(match error {
                            DeviceRevocationError::RestartAuthentication => {
                                pane.challenge = None;
                                pane.browser_opened = false;
                                "Verification expired. Start again."
                            }
                            DeviceRevocationError::UnsupportedAuthentication =>
                                "Your homeserver requires a verification method this app doesn’t support.",
                            DeviceRevocationError::Request(DeviceRequestError::AccountUnavailable) =>
                                "Sign in again to manage this account’s devices.",
                            DeviceRevocationError::Request(DeviceRequestError::DeviceUnavailable) =>
                                "This action is no longer available. Return to Devices and refresh.",
                            DeviceRevocationError::Request(DeviceRequestError::PermissionDenied) =>
                                "Your homeserver didn’t allow this change.",
                            DeviceRevocationError::Request(DeviceRequestError::RequestFailed) =>
                                "Couldn’t sign out this device. Check your connection and try again.",
                        });
                        pane.cancel_focus.focus(window, cx);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn render_revocation(
        &self,
        pane: &RevocationPane,
        palette: color::Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let busy = self.request.is_some();
        let has_browser = pane
            .challenge
            .as_ref()
            .is_some_and(|challenge| challenge.browser_url().is_some());
        let has_password = pane
            .challenge
            .as_ref()
            .is_some_and(DeviceRevocationChallenge::password_supported);
        div()
            .id("device-revocation-pane")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                div()
                    .truncate()
                    .child(pane.target.name().unwrap_or("Unnamed device").to_owned()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.text_muted))
                    .child(pane.target.display_identifier()),
            )
            .child(if pane.challenge.is_some() {
                "Your homeserver needs to verify it’s you."
            } else {
                "This device will lose access to your Matrix account."
            })
            .children(has_browser.then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child(
                        div()
                            .text_size(px(typography::META))
                            .child("Complete verification in your browser, then continue here."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(space::SM))
                            .child(
                                Button::new("open-device-reauthentication")
                                    .label("Verify in browser")
                                    .disabled(busy)
                                    .on_click(cx.listener(|form, _, _, cx| {
                                        if let DevicePane::Revoke(pane) = &mut form.pane
                                            && let Some(url) = pane
                                                .challenge
                                                .as_ref()
                                                .and_then(DeviceRevocationChallenge::browser_url)
                                        {
                                            open_external_url(url, cx);
                                            pane.browser_opened = true;
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                Button::new("continue-device-reauthentication")
                                    .label("Continue")
                                    .primary()
                                    .disabled(busy || !pane.browser_opened)
                                    .on_click(cx.listener(|form, _, window, cx| {
                                        form.continue_revocation(
                                            DeviceRevocationAuthorization::Browser,
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
            }))
            .children(has_password.then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child("Matrix password")
                    .child(
                        Input::new(&pane.password)
                            .id("device-reauthentication-password")
                            .aria_label("Matrix password")
                            .disabled(busy)
                            .w_full(),
                    )
                    .child(
                        div().flex().justify_end().child(
                            Button::new("submit-device-reauthentication-password")
                                .label("Verify password")
                                .primary()
                                .disabled(busy)
                                .on_click(cx.listener(|form, _, window, cx| {
                                    form.submit_revocation_password(window, cx)
                                })),
                        ),
                    )
            }))
            .children(busy.then(|| {
                div()
                    .id("device-revocation-pending")
                    .role(Role::Status)
                    .child("Checking with your homeserver…")
            }))
            .children(pane.error.map(|error| {
                div()
                    .id("device-revocation-error")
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
                        Button::new("cancel-device-revocation")
                            .label("Cancel")
                            .disabled(busy)
                            .track_focus(&pane.cancel_focus)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.finish_revocation(window, cx)
                            })),
                    )
                    .children(pane.challenge.is_none().then(|| {
                        Button::new("confirm-device-revocation")
                            .label("Sign out device")
                            .danger()
                            .disabled(busy)
                            .on_click(
                                cx.listener(|form, _, window, cx| {
                                    form.begin_revocation(window, cx)
                                }),
                            )
                    })),
            )
    }
}
