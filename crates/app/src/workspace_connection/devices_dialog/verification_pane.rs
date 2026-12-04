use std::{rc::Rc, time::Duration};

use gpui_kit::{
    Context, FocusHandle, FontWeight, IntoElement, Render, Role, Task, TestSupportExt as _,
    WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountDevice, DeviceVerificationAttempt, DeviceVerificationDecision as Decision,
    DeviceVerificationError as Error, DeviceVerificationProgress as Progress, DeviceVerifier,
    StartDeviceVerificationFuture, VerificationEmoji,
};

use super::DevicesDialog;
use crate::design::tokens::{color, space, typography};

const VERIFICATION_TIMEOUT: Duration = Duration::from_secs(5 * 60);

enum VerificationState {
    Starting,
    Active(Progress),
    Failed(Error),
}

pub(super) struct VerificationPane {
    workspace: WeakEntity<DevicesDialog>,
    service: Rc<dyn DeviceVerifier>,
    target: AccountDevice,
    state: VerificationState,
    attempt: Option<DeviceVerificationAttempt>,
    command: Option<Task<()>>,
    progress: Option<Task<()>>,
    timeout: Option<Task<()>>,
    back_focus: FocusHandle,
}

impl VerificationPane {
    pub(super) fn new(
        workspace: WeakEntity<DevicesDialog>,
        service: Rc<dyn DeviceVerifier>,
        target: AccountDevice,
        start: StartDeviceVerificationFuture,
        cx: &mut Context<Self>,
    ) -> Self {
        let command = cx.spawn(async move |pane, cx| {
            let result = start.await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                pane.command = None;
                match result {
                    Ok(attempt) => {
                        pane.attempt = Some(attempt);
                        pane.state = VerificationState::Active(Progress::WaitingForDevice);
                        pane.watch(None, cx);
                        pane.start_deadline(cx);
                    }
                    Err(error) => pane.state = VerificationState::Failed(error),
                }
                cx.notify();
            });
        });
        Self {
            workspace,
            service,
            target,
            state: VerificationState::Starting,
            attempt: None,
            command: Some(command),
            progress: None,
            timeout: None,
            back_focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub(super) fn back_focus(&self) -> FocusHandle {
        self.back_focus.clone()
    }

    pub(super) fn starting(&self) -> bool {
        matches!(self.state, VerificationState::Starting)
    }

    pub(super) fn cancel(&mut self, cx: &mut Context<Self>) {
        self.command = None;
        self.progress = None;
        self.timeout = None;
        if let Some(attempt) = self.attempt.take() {
            let cancel = self.service.decide_verification(attempt, Decision::Cancel);
            cx.spawn(async move |_, _| {
                let _ = cancel.await;
            })
            .detach();
        }
    }

    fn start_deadline(&mut self, cx: &mut Context<Self>) {
        let timeout = cx.background_executor().timer(VERIFICATION_TIMEOUT);
        self.timeout = Some(cx.spawn(async move |pane, cx| {
            timeout.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.cancel(cx);
                pane.state = VerificationState::Active(Progress::Expired);
                cx.notify();
            });
        }));
    }

    fn watch(&mut self, previous: Option<Progress>, cx: &mut Context<Self>) {
        let Some(attempt) = self.attempt.clone() else {
            return;
        };
        let result = self.service.verification_progress(attempt, previous);
        self.progress = Some(cx.spawn(async move |pane, cx| {
            let result = result.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.progress = None;
                match result {
                    Ok(progress) if progress.is_terminal() => {
                        pane.attempt = None;
                        pane.timeout = None;
                        pane.state = VerificationState::Active(progress);
                    }
                    Ok(progress) => {
                        pane.state = VerificationState::Active(progress.clone());
                        pane.watch(Some(progress), cx);
                    }
                    Err(error) => {
                        pane.cancel(cx);
                        pane.state = VerificationState::Failed(error);
                    }
                }
                cx.notify();
            });
        }));
    }

    fn confirm(&mut self, decision: Decision, window: &mut Window, cx: &mut Context<Self>) {
        if self.command.is_some()
            || !matches!(
                self.state,
                VerificationState::Active(Progress::CompareEmoji(_))
            )
        {
            return;
        }
        let Some(attempt) = self.attempt.clone() else {
            return;
        };
        let result = self.service.decide_verification(attempt, decision);
        self.command = Some(cx.spawn(async move |pane, cx| {
            let result = result.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.command = None;
                if let Err(error) = result
                    && pane.attempt.is_some()
                {
                    pane.cancel(cx);
                    pane.state = VerificationState::Failed(error);
                }
                cx.notify();
            });
        }));
        self.back_focus.focus(window, cx);
        cx.notify();
    }
}

impl Render for VerificationPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let status = match &self.state {
            VerificationState::Starting => "Starting verification…",
            VerificationState::Active(Progress::WaitingForDevice) => {
                "Continue verification on the other device."
            }
            VerificationState::Active(Progress::CompareEmoji(_)) => {
                "Check that all seven emoji appear in the same order on both devices."
            }
            VerificationState::Active(Progress::WaitingForConfirmation) => {
                "Waiting for confirmation on the other device…"
            }
            VerificationState::Active(Progress::Completed) => "Device verification completed.",
            VerificationState::Active(Progress::Cancelled) => "Verification was cancelled.",
            VerificationState::Active(Progress::Expired) => {
                "Verification expired. Start a new request to try again."
            }
            VerificationState::Failed(Error::AccountUnavailable) => {
                "The Matrix account or session changed."
            }
            VerificationState::Failed(Error::DeviceUnavailable) => {
                "This device is no longer available for verification."
            }
            VerificationState::Failed(Error::VerificationUnavailable) => {
                "This verification is no longer available. Start a new request."
            }
            VerificationState::Failed(Error::UnsupportedMethod) => {
                "The other device didn’t agree to emoji verification."
            }
            VerificationState::Failed(Error::RequestFailed) => {
                "Couldn’t complete verification. Check your connection and start a new request."
            }
        };
        let emoji = match &self.state {
            VerificationState::Active(Progress::CompareEmoji(emoji)) => Some(emoji.as_ref()),
            _ => None,
        };
        div()
            .id("verify-matrix-device")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(self.target.name().unwrap_or("Unnamed device").to_owned()))
            .child(div().truncate().text_size(px(typography::META)).text_color(rgb(palette.text_muted)).child(self.target.display_identifier()))
            .child(div().id("matrix-device-verification-status").test_support().role(Role::Status).aria_label(status).child(status))
            .children(emoji.map(|emoji| emoji_grid(emoji, palette)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(Button::new("back-from-device-verification")
                        .track_focus(&self.back_focus)
                        .label(if matches!(&self.state, VerificationState::Active(progress) if progress.is_terminal()) || matches!(self.state, VerificationState::Failed(_)) { "Back to devices" } else { "Cancel" })
                        .disabled(self.starting())
                        .on_click(cx.listener(|pane, _, window, cx| {
                            let workspace = pane.workspace.clone();
                            // The parent unmounts this pane after its click handler returns.
                            window.defer(cx, move |window, cx| {
                                let _ = workspace.update(cx, |dialog, cx| dialog.finish_verification(window, cx));
                            });
                        })),
                    )
                    .children(emoji.map(|_| Button::new("matrix-device-emoji-mismatch")
                        .label("They differ")
                        .disabled(self.command.is_some())
                        .on_click(cx.listener(|pane, _, window, cx| pane.confirm(Decision::Mismatch, window, cx)))),
                    )
                    .children(emoji.map(|_| Button::new("matrix-device-emoji-match")
                        .primary()
                        .label("They match")
                        .disabled(self.command.is_some())
                        .on_click(cx.listener(|pane, _, window, cx| pane.confirm(Decision::Match, window, cx)))),
                    ),
            )
    }
}

fn emoji_grid(emoji: &[VerificationEmoji; 7], palette: color::Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .children(emoji.chunks(4).enumerate().map(|(row, emoji)| {
            div()
                .flex()
                .gap(px(space::XS))
                .children(emoji.iter().enumerate().map(|(index, emoji)| {
                    let position = row * 4 + index + 1;
                    div()
                        .id(("matrix-verification-emoji", position))
                        .test_support()
                        .aria_label(format!("Emoji {position}: {}", emoji.description))
                        .w_1_4()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .py(px(space::SM))
                        .child(div().text_size(px(space::XXL)).child(emoji.symbol))
                        .child(
                            div()
                                .text_size(px(typography::SECTION))
                                .text_color(rgb(palette.text_muted))
                                .child(emoji.description),
                        )
                }))
        }))
}
