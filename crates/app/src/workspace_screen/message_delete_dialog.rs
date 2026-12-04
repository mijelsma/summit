use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Context, FocusHandle, IntoElement, Render, Role, Subscription, Task, TestSupportExt as _,
    WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    OutgoingMessageRedaction, RedactMessageError, RoomAccess, RoomTimeline,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::design::tokens::{color, space, typography};

struct MessageDeleteDialog {
    target: MessageActionTarget,
    request: OutgoingMessageRedaction,
    source: Rc<dyn RoomAccess>,
    workspace: WeakEntity<WorkspaceScreen>,
    workspace_updates: Option<Subscription>,
    cancel_focus: FocusHandle,
    pending: Option<Task<()>>,
    error: Option<RedactMessageError>,
}

impl WorkspaceScreen {
    pub(super) fn open_message_deletion(
        &self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let Some((target, _)) = self.owned_message(&id, cx) else {
            return;
        };
        let source = live.source.clone();
        let workspace = cx.entity();
        let form = cx.new(|cx: &mut Context<MessageDeleteDialog>| {
            let workspace_updates =
                cx.observe_in(&workspace, window, |form, screen, window, cx| {
                    if !form.target.is_current(screen.read(cx), cx)
                        && form.workspace_updates.is_some()
                    {
                        form.clear();
                        window.close_dialog(cx);
                    }
                });
            MessageDeleteDialog {
                request: OutgoingMessageRedaction::new(
                    target.room_id.clone(),
                    target.message_id.clone(),
                ),
                target,
                source,
                workspace: workspace.downgrade(),
                workspace_updates: Some(workspace_updates),
                cancel_focus: cx.focus_handle(),
                pending: None,
                error: None,
            }
        });
        let initial_focus = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                form.read(cx).cancel_focus.clone().focus(window, cx);
            }
            let closing = form.clone();
            let cancelling = form.clone();
            dialog
                .title("Delete message?")
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| cancelling.read(cx).pending.is_none())
                .on_close(move |_, _, cx| closing.update(cx, |form, _| form.clear()))
                .child(form.clone())
        });
    }
}

impl MessageDeleteDialog {
    fn clear(&mut self) {
        self.pending = None;
        self.workspace_updates = None;
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        self.error = None;
        let result = self
            .source
            .redact_message(self.target.account.clone(), self.request.clone());
        self.pending = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update_in(cx, |form, window, cx| {
                if form.pending.take().is_none() {
                    return;
                }
                match result {
                    Ok(()) => {
                        let _ = form.workspace.update(cx, |screen, cx| {
                            if form.target.is_current(screen, cx)
                                && let Some(live) = &mut screen.live_rooms
                            {
                                live.history.record_update(
                                    &form.target.room_id,
                                    true,
                                    RoomTimeline {
                                        redactions: vec![form.target.message_id.clone()],
                                        ..RoomTimeline::default()
                                    },
                                );
                                cx.notify();
                            }
                        });
                        form.clear();
                        window.close_dialog(cx);
                    }
                    Err(error) => {
                        form.error = Some(error);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }
}

impl Render for MessageDeleteDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let deleting = self.pending.is_some();
        let error = self.error.map(|error| match error {
            RedactMessageError::RoomUnavailable => "This conversation is unavailable.",
            RedactMessageError::MessageUnavailable => "This message is unavailable.",
            RedactMessageError::PermissionDenied => "The homeserver declined this deletion.",
            RedactMessageError::RequestFailed => "Couldn’t delete the message. Try again.",
        });
        div()
            .id("delete-message-dialog")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(div().text_size(px(typography::BODY)).child(
                "This removes the message from the conversation for everyone. You can’t undo this.",
            ))
            .children(error.map(|error| {
                div()
                    .id("delete-message-error")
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
                        Button::new("cancel-message-deletion")
                            .track_focus(&self.cancel_focus)
                            .label("Cancel")
                            .disabled(deleting)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.clear();
                                window.close_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("confirm-message-deletion")
                            .danger()
                            .disabled(deleting)
                            .label(if deleting {
                                "Deleting…"
                            } else {
                                "Delete message"
                            })
                            .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                    ),
            )
    }
}
