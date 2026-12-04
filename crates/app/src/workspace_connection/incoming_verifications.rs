use std::collections::VecDeque;

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, Role, Task, TestSupportExt as _, Window,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, DeviceVerificationDecision, DeviceVerificationNotice,
    IncomingDeviceVerification,
};

use super::WorkspaceConnection;
use crate::design::tokens::{color, space, typography};

const MAX_PENDING_VERIFICATIONS: usize = 8;

pub(super) struct IncomingVerifications {
    account: AuthenticatedAccount,
    pending: VecDeque<PendingVerification>,
    _listener: Task<()>,
}

struct PendingVerification {
    request: IncomingDeviceVerification,
    _expiration: Task<()>,
}

impl WorkspaceConnection {
    pub(super) fn track_verification_account(&mut self, cx: &mut Context<Self>) {
        let account = self.managed_account().cloned();
        if self
            .incoming_verifications
            .as_ref()
            .map(|inbox| &inbox.account)
            == account.as_ref()
        {
            return;
        }
        self.incoming_verifications = None;
        let (Some(account), Some(verifier)) = (account, self.device_verifier.clone()) else {
            return;
        };
        let listener_account = account.clone();
        let listener = cx.spawn(async move |connection, cx| {
            while let Ok(notice) = verifier
                .wait_for_verification_notice(listener_account.clone())
                .await
            {
                let result = connection.update(cx, |connection, cx| {
                    if connection.managed_account() != Some(&listener_account) {
                        return false;
                    }
                    connection.receive_verification_notice(notice, cx);
                    cx.notify();
                    true
                });
                if !matches!(result, Ok(true)) {
                    break;
                }
            }
        });
        self.incoming_verifications = Some(IncomingVerifications {
            account,
            pending: VecDeque::new(),
            _listener: listener,
        });
    }

    fn receive_verification_notice(
        &mut self,
        notice: DeviceVerificationNotice,
        cx: &mut Context<Self>,
    ) {
        let Some(inbox) = &mut self.incoming_verifications else {
            return;
        };
        match notice {
            DeviceVerificationNotice::Requested(request)
                if request.attempt.account == inbox.account =>
            {
                if inbox
                    .pending
                    .iter()
                    .any(|pending| pending.request.attempt.flow_id == request.attempt.flow_id)
                {
                    return;
                }
                let timer = cx.background_executor().timer(request.remaining);
                let scope = request.attempt.account.clone();
                let flow_id = request.attempt.flow_id.clone();
                let expiration = cx.spawn(async move |connection, cx| {
                    timer.await;
                    let _ = connection.update(cx, |connection, cx| {
                        if let Some(inbox) = &mut connection.incoming_verifications
                            && inbox.account == scope
                        {
                            inbox.remove(&flow_id);
                            cx.notify();
                        }
                    });
                });
                if inbox.pending.len() == MAX_PENDING_VERIFICATIONS {
                    inbox.pending.pop_front();
                }
                inbox.pending.push_back(PendingVerification {
                    request: *request,
                    _expiration: expiration,
                });
            }
            DeviceVerificationNotice::Finished(flow_id) => inbox.remove(&flow_id),
            _ => {}
        }
    }

    pub(super) fn verification_notice(
        &self,
        palette: color::Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let inbox = self.incoming_verifications.as_ref()?;
        if self.managed_account() != Some(&inbox.account) {
            return None;
        }
        let request = &inbox.pending.front()?.request;
        let peer = request
            .device
            .name()
            .map(str::to_owned)
            .unwrap_or_else(|| request.device.display_identifier());
        let accept = request.attempt.flow_id.clone();
        let decline = accept.clone();
        Some(
            div()
                .id("incoming-matrix-verification")
                .test_support()
                .role(Role::Status)
                .aria_label(format!("Device verification requested by {peer}"))
                .border_b_1()
                .border_color(rgb(palette.border))
                .px(px(space::LG))
                .py(px(space::SM))
                .flex()
                .flex_wrap()
                .justify_between()
                .items_center()
                .gap(px(space::SM))
                .child(
                    div()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Device verification requested"),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(typography::META))
                                .text_color(rgb(palette.text_muted))
                                .child(peer),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(space::SM))
                        .child(
                            Button::new("decline-matrix-device-verification")
                                .compact()
                                .label("Decline")
                                .on_click(cx.listener(move |connection, _, window, cx| {
                                    connection
                                        .resolve_incoming_verification(&decline, false, window, cx)
                                })),
                        )
                        .child(
                            Button::new("accept-matrix-device-verification")
                                .compact()
                                .primary()
                                .label("Verify device")
                                .on_click(cx.listener(move |connection, _, window, cx| {
                                    connection
                                        .resolve_incoming_verification(&accept, true, window, cx)
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    fn resolve_incoming_verification(
        &mut self,
        flow_id: &str,
        accept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.managed_account().cloned() else {
            return;
        };
        let (Some(inbox), Some(verifier)) = (
            &mut self.incoming_verifications,
            self.device_verifier.clone(),
        ) else {
            return;
        };
        let Some(request) = inbox
            .take(flow_id)
            .filter(|request| request.attempt.account == account)
        else {
            return;
        };
        if accept {
            self.open_incoming_verification(request, window, cx);
        } else {
            let cancel =
                verifier.decide_verification(request.attempt, DeviceVerificationDecision::Cancel);
            cx.spawn(async move |_, _| {
                let _ = cancel.await;
            })
            .detach();
        }
        cx.notify();
    }
}

impl IncomingVerifications {
    fn remove(&mut self, flow_id: &str) {
        self.pending
            .retain(|pending| pending.request.attempt.flow_id != flow_id);
    }

    fn take(&mut self, flow_id: &str) -> Option<IncomingDeviceVerification> {
        let index = self
            .pending
            .iter()
            .position(|pending| pending.request.attempt.flow_id == flow_id)?;
        self.pending.remove(index).map(|pending| pending.request)
    }
}
