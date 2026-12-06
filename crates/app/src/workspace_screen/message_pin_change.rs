use gpui_kit::{
    AnyElement, App, Context, IntoElement, Task,
    assets::IconName,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::PinChangeError;

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    WorkspaceStatus,
    design::{
        components::status_banner,
        tokens::{color::Palette, space},
    },
};

#[derive(Default)]
pub(super) enum MessagePinChange {
    #[default]
    Idle,
    Saving {
        _task: Task<()>,
    },
    Failed {
        target: MessageActionTarget,
        pinned: bool,
        error: PinChangeError,
    },
}

impl WorkspaceScreen {
    pub(super) fn pin_change_pending(&self) -> bool {
        matches!(self.message_pin_change, MessagePinChange::Saving { .. })
    }

    pub(super) fn message_pin_state(&self, target: &MessageActionTarget, cx: &App) -> Option<bool> {
        if !target.is_current(self, cx) || !target.message_id.starts_with('$') {
            return None;
        }
        let room = self
            .workspace
            .selected_room()
            .filter(|room| room.can_manage_pins())?;
        let pinned = room.pinned_event_ids().contains(&target.message_id);
        let in_history = self
            .current_live_rooms(cx)?
            .history
            .message(&target.message_id)
            .is_some_and(|message| !message.is_redacted());
        (pinned || in_history).then_some(pinned)
    }

    pub(super) fn set_message_pinned(
        &mut self,
        target: MessageActionTarget,
        pinned: bool,
        cx: &mut Context<Self>,
    ) {
        if self.pin_change_pending() || self.message_pin_state(&target, cx) != Some(!pinned) {
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let request = live.source.set_message_pinned(
            target.account.clone(),
            target.room_id.clone(),
            target.message_id.clone(),
            pinned,
        );
        self.message_pin_change = MessagePinChange::Saving {
            _task: cx.spawn(async move |screen, cx| {
                let result = request.await;
                let _ = screen.update(cx, |screen, cx| {
                    if target.is_current(screen, cx) {
                        // The room pin list only advances from Matrix sync.
                        screen.message_pin_change = match result {
                            Ok(()) => MessagePinChange::Idle,
                            Err(error) => MessagePinChange::Failed {
                                target,
                                pinned,
                                error,
                            },
                        };
                        cx.notify();
                    }
                });
            }),
        };
        cx.notify();
    }

    pub(super) fn unpin_message_button(
        &self,
        target: MessageActionTarget,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(format!("unpin-message:{}", target.message_id))
            .ghost()
            .compact()
            .label("Unpin")
            .accessibility_label("Unpin message")
            .disabled(self.pin_change_pending())
            .on_click(cx.listener(move |screen, _, _, cx| {
                screen.set_message_pinned(target.clone(), false, cx)
            }))
    }

    pub(super) fn message_pin_notice(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let (status, action) = match &self.message_pin_change {
            MessagePinChange::Idle => return None,
            MessagePinChange::Saving { .. } => (WorkspaceStatus::SavingMessagePin, None),
            MessagePinChange::Failed {
                target,
                pinned,
                error,
            } => {
                let status = if *error == PinChangeError::PermissionDenied {
                    WorkspaceStatus::MessagePinDenied
                } else {
                    WorkspaceStatus::MessagePinFailed
                };
                let retry = (*error == PinChangeError::RequestFailed
                    && self.message_pin_state(target, cx) == Some(!pinned))
                .then(|| {
                    let target = target.clone();
                    let pinned = *pinned;
                    Button::new("retry-message-pin")
                        .compact()
                        .label("Retry")
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.set_message_pinned(target.clone(), pinned, cx)
                        }))
                });
                let dismiss = Button::new("dismiss-message-pin-notice")
                    .ghost()
                    .compact()
                    .icon(IconName::X)
                    .accessibility_label("Dismiss pin status")
                    .on_click(cx.listener(|screen, _, _, cx| {
                        screen.message_pin_change = MessagePinChange::Idle;
                        cx.notify();
                    }));
                (
                    status,
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::XS))
                            .children(retry)
                            .child(dismiss)
                            .into_any_element(),
                    ),
                )
            }
        };
        Some(status_banner(status, palette, action).into_any_element())
    }
}
