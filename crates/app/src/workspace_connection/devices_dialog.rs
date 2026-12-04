mod rename_pane;
mod revocation_pane;
mod verification_pane;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyDownEvent, Pixels,
    Render, Role, ScrollHandle, Subscription, Task, TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        scroll::ScrollableElement as _,
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountDevice, AccountDevices, AuthenticatedAccount, DeviceRequestError, DeviceVerification,
    DeviceVerificationAttempt, DeviceVerifier, IncomingDeviceVerification,
};

use super::WorkspaceConnection;
use crate::design::tokens::{color, space, typography};
use rename_pane::RenamePane;
use revocation_pane::RevocationPane;
use verification_pane::VerificationPane;

enum DeviceList {
    Loading,
    Loaded(Vec<AccountDevice>),
    Failed(DeviceRequestError),
}

enum DevicePane {
    List,
    Rename(RenamePane),
    Verify(Entity<VerificationPane>),
    Revoke(Box<RevocationPane>),
}

struct DevicesDialog {
    account: AuthenticatedAccount,
    service: Rc<dyn AccountDevices>,
    verifier: Option<Rc<dyn DeviceVerifier>>,
    pane: DevicePane,
    state: DeviceList,
    request: Option<Task<()>>,
    account_updates: Option<Subscription>,
    list_focus: FocusHandle,
    rename_focus: FocusHandle,
    done_focus: FocusHandle,
    scroll: ScrollHandle,
}

impl WorkspaceConnection {
    pub(super) fn open_devices(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_devices_dialog(None, window, cx);
    }

    pub(super) fn open_incoming_verification(
        &self,
        request: IncomingDeviceVerification,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_devices_dialog(Some(request), window, cx);
    }

    fn open_devices_dialog(
        &self,
        incoming: Option<IncomingDeviceVerification>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(account), Some(service)) =
            (self.managed_account().cloned(), self.devices.clone())
        else {
            return;
        };
        let connection = cx.entity();
        let verifier = self.device_verifier.clone();
        let form =
            cx.new(|cx| DevicesDialog::new(account, service, verifier, &connection, window, cx));
        form.update(cx, |form, cx| {
            if let Some(incoming) = incoming {
                form.verify(incoming.device, Some(incoming.attempt), window, cx);
            } else {
                form.load(window, cx);
            }
        });
        window.open_dialog(cx, move |dialog, window, cx| {
            let closing = form.clone();
            let cancelling = form.clone();
            let title = match form.read(cx).pane {
                DevicePane::List => "Devices",
                DevicePane::Rename(_) => "Rename this device",
                DevicePane::Verify(_) => "Verify device",
                DevicePane::Revoke(_) => "Sign out another device",
            };
            dialog
                .title(title)
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, window, cx| {
                    cancelling.update(cx, |form, cx| form.cancel(window, cx))
                })
                .on_close(move |_, _, cx| closing.update(cx, |form, cx| form.clear(cx)))
                .child(form.clone())
        });
    }
}

impl DevicesDialog {
    fn new(
        account: AuthenticatedAccount,
        service: Rc<dyn AccountDevices>,
        verifier: Option<Rc<dyn DeviceVerifier>>,
        connection: &Entity<WorkspaceConnection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let account_updates = cx.observe_in(connection, window, |form, connection, window, cx| {
            if form.account_updates.is_some()
                && connection.read(cx).managed_account() != Some(&form.account)
            {
                form.clear(cx);
                window.close_dialog(cx);
            }
        });
        Self {
            account,
            service,
            verifier,
            pane: DevicePane::List,
            state: DeviceList::Loading,
            request: None,
            account_updates: Some(account_updates),
            list_focus: cx.focus_handle().tab_stop(true),
            rename_focus: cx.focus_handle().tab_stop(true),
            done_focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match &self.pane {
            DevicePane::List => true,
            DevicePane::Verify(pane) => !pane.read(cx).starting(),
            DevicePane::Rename(_) => {
                self.finish_rename(window, cx);
                false
            }
            DevicePane::Revoke(_) => {
                self.finish_revocation(window, cx);
                false
            }
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.request = None;
        // Detach before closing because the dialog can notify the connection.
        self.account_updates = None;
        self.cancel_verification(cx);
    }

    fn cancel_verification(&mut self, cx: &mut Context<Self>) {
        if let DevicePane::Verify(pane) = std::mem::replace(&mut self.pane, DevicePane::List) {
            pane.update(cx, |pane, cx| pane.cancel(cx));
        }
    }

    fn finish_verification(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_verification(cx);
        self.load(window, cx);
        self.done_focus.focus(window, cx);
    }

    fn verify(
        &mut self,
        device: AccountDevice,
        incoming: Option<DeviceVerificationAttempt>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(verifier) = self.verifier.clone() else {
            return;
        };
        let start = if let Some(attempt) = incoming {
            verifier.accept_verification(attempt)
        } else {
            verifier.start_verification(self.account.clone(), device.identifier().to_owned())
        };
        let workspace = cx.weak_entity();
        let pane = cx.new(|cx| VerificationPane::new(workspace, verifier, device, start, cx));
        let back_focus = pane.read(cx).back_focus();
        window.defer(cx, move |window, cx| back_focus.focus(window, cx));
        self.pane = DevicePane::Verify(pane);
        cx.notify();
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_some() {
            return;
        }
        self.state = DeviceList::Loading;
        self.scroll = ScrollHandle::new();
        let result = self.service.list_devices(self.account.clone());
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update(cx, |form, cx| {
                form.request = None;
                form.state = match result {
                    Ok(devices) => DeviceList::Loaded(devices),
                    Err(error) => DeviceList::Failed(error),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn render_list(
        &self,
        max_height: Pixels,
        palette: color::Palette,
        cx: &Context<Self>,
    ) -> AnyElement {
        let label = match &self.state {
            DeviceList::Loading => "Loading devices…",
            DeviceList::Loaded(devices) if !devices.is_empty() => {
                let can_revoke = devices.iter().any(AccountDevice::is_current);
                return div()
                    .id("matrix-device-list")
                    .test_support()
                    .role(Role::List)
                    .aria_label("Matrix device list")
                    .track_focus(&self.list_focus)
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .max_h(max_height)
                    .pr(px(space::SM))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .focus_visible(|list| list.border_color(rgb(palette.border_strong)))
                    .on_key_down(cx.listener(|form, event: &KeyDownEvent, window, cx| {
                        if !form.list_focus.is_focused(window) {
                            return;
                        }
                        let mut offset = form.scroll.offset();
                        let height = form.scroll.bounds().size.height;
                        let max_offset = form.scroll.max_offset().y;
                        offset.y = match event.keystroke.key.as_str() {
                            "home" => px(0.),
                            "end" => -max_offset,
                            "pageup" => (offset.y + height).min(px(0.)),
                            "pagedown" => (offset.y - height).max(-max_offset),
                            _ => return,
                        };
                        form.scroll.set_offset(offset);
                        window.prevent_default();
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .children(devices.iter().enumerate().map(|(index, device)| {
                        let action = if device.is_current() {
                            let target = device.clone();
                            Some(
                                Button::new("rename-current-device")
                                    .compact()
                                    .label("Rename")
                                    .accessibility_label("Rename this device")
                                    .track_focus(&self.rename_focus)
                                    .on_click(cx.listener(move |form, _, window, cx| {
                                        form.start_rename(&target, window, cx);
                                    })),
                            )
                        } else if device.verification() == DeviceVerification::Unverified
                            && self.verifier.is_some()
                        {
                            let target = device.clone();
                            Some(
                                Button::new(("verify-device", index))
                                    .compact()
                                    .label("Verify")
                                    .accessibility_label(format!(
                                        "Verify device {}",
                                        device.display_identifier()
                                    ))
                                    .on_click(cx.listener(move |form, _, window, cx| {
                                        form.verify(target.clone(), None, window, cx)
                                    })),
                            )
                        } else {
                            None
                        };
                        let revocation = (can_revoke && !device.is_current())
                            .then(|| self.revocation_menu(index, device, cx));
                        device_row(index, device, palette, action, revocation)
                    }))
                    .vertical_scrollbar(&self.scroll)
                    .into_any_element();
            }
            DeviceList::Loaded(_) => "Your homeserver returned no devices.",
            DeviceList::Failed(DeviceRequestError::AccountUnavailable) => {
                "This account is unavailable. Sign in again to see your devices."
            }
            DeviceList::Failed(DeviceRequestError::PermissionDenied) => {
                "Your homeserver did not allow access to the device list."
            }
            DeviceList::Failed(
                DeviceRequestError::RequestFailed | DeviceRequestError::DeviceUnavailable,
            ) => "Couldn’t load your devices. Check your connection and try again.",
        };
        div()
            .id("matrix-device-list-status")
            .test_support()
            .role(Role::Status)
            .aria_label(label)
            .text_color(rgb(if matches!(self.state, DeviceList::Failed(_)) {
                palette.danger
            } else {
                palette.text_muted
            }))
            .child(label)
            .into_any_element()
    }
}

impl Render for DevicesDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        div()
            .id("matrix-devices-dialog")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                div()
                    .truncate()
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.text_muted))
                    .child(self.account.user_id().to_owned()),
            )
            .child(match &self.pane {
                DevicePane::Verify(view) => view.clone().into_any_element(),
                DevicePane::Rename(pane) => {
                    self.render_rename(pane, palette, cx).into_any_element()
                }
                DevicePane::Revoke(pane) => {
                    self.render_revocation(pane, palette, cx).into_any_element()
                }
                DevicePane::List => div()
                    .flex()
                    .flex_col()
                    .gap(px(space::MD))
                    .child(self.render_list(window.viewport_size().height * 0.55, palette, cx))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(space::SM))
                            .child(
                                Button::new("refresh-matrix-devices")
                                    .label(if matches!(self.state, DeviceList::Failed(_)) {
                                        "Retry"
                                    } else {
                                        "Refresh"
                                    })
                                    .disabled(matches!(self.state, DeviceList::Loading))
                                    .on_click(cx.listener(|form, _, window, cx| {
                                        form.load(window, cx);
                                        form.done_focus.focus(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("close-matrix-devices")
                                    .primary()
                                    .label("Done")
                                    .track_focus(&self.done_focus)
                                    .on_click(cx.listener(|form, _, window, cx| {
                                        form.clear(cx);
                                        window.close_dialog(cx);
                                    })),
                            ),
                    )
                    .into_any_element(),
            })
    }
}

fn device_row(
    index: usize,
    device: &AccountDevice,
    palette: color::Palette,
    action: Option<Button>,
    revocation: Option<AnyElement>,
) -> impl IntoElement {
    let verification = match device.verification() {
        DeviceVerification::Verified => "Verified",
        DeviceVerification::Unverified => "Unverified",
        DeviceVerification::Unavailable => "Verification unavailable",
    };
    let verification_color = if device.verification() == DeviceVerification::Verified {
        palette.success
    } else {
        palette.text_muted
    };
    let name = device.name().unwrap_or("Unnamed device");
    let identifier = device.display_identifier();
    let current = if device.is_current() {
        ", this device"
    } else {
        ""
    };
    let last_active = device
        .last_active()
        .map(|time| format!("Last active {time}"));
    div()
        .id(("matrix-device", index))
        .test_support()
        .role(Role::ListItem)
        .aria_label(format!(
            "{name}, {identifier}{current}, {verification}{}",
            last_active
                .as_ref()
                .map_or_else(String::new, |time| format!(", {time}"))
        ))
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .px(px(space::MD))
        .py(px(space::SM))
        .when(index > 0, |row| {
            row.border_t_1().border_color(rgb(palette.border))
        })
        .child(
            div()
                .flex()
                .justify_between()
                .gap(px(space::SM))
                .child(
                    div()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(space::XS))
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name.to_owned()),
                        )
                        .children(device.is_current().then(|| {
                            div()
                                .text_size(px(typography::META))
                                .text_color(rgb(palette.text_muted))
                                .child("This device")
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap(px(space::XS))
                        .children(action)
                        .children(revocation),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .gap(px(space::SM))
                .text_size(px(typography::META))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .text_color(rgb(palette.text_muted))
                        .child(identifier),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_color(rgb(verification_color))
                        .child(verification),
                ),
        )
        .children(last_active.map(|last_active| {
            div()
                .text_size(px(typography::META))
                .text_color(rgb(palette.text_muted))
                .child(last_active)
        }))
}
