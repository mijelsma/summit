use gpui_kit::{
    AnyElement, Context, IntoElement, Task, Window,
    assets::IconName,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{
    ATTACHMENT_BUFFER_LIMIT, AuthenticatedAccount, Message, OutgoingAttachment, SendAttachmentError,
};

use super::WorkspaceScreen;
use crate::{
    design::{
        components::attachment_card,
        tokens::{color::Palette, space},
    },
    local_file_picker::{PickerError, pick_local_file},
};

#[derive(Default)]
pub(super) enum AttachmentDelivery {
    #[default]
    Idle,
    Picking {
        _task: Task<()>,
    },
    SelectionFailed(PickerError),
    Staged(OutgoingAttachment, Option<SendAttachmentError>),
    Sending {
        request: OutgoingAttachment,
        _task: Task<()>,
    },
}

impl AttachmentDelivery {
    pub(super) fn can_choose(&self) -> bool {
        matches!(self, Self::Idle | Self::SelectionFailed(_))
    }

    fn stage(room_id: String, name: &str, bytes: Vec<u8>) -> Self {
        OutgoingAttachment::new(room_id, name, bytes)
            .map_or(Self::SelectionFailed(PickerError::TooLarge), |file| {
                Self::Staged(file, None)
            })
    }

    pub(super) fn button_label(&self) -> Option<&'static str> {
        match self {
            Self::Staged(_, Some(SendAttachmentError::RequestFailed)) => Some("Retry file"),
            Self::Staged(..) => Some("Send file"),
            Self::Sending { .. } => Some("Sending file…"),
            _ => None,
        }
    }

    pub(super) fn blocks_text(&self) -> bool {
        matches!(self, Self::Picking { .. } | Self::Sending { .. })
    }

    pub(super) fn can_send(&self) -> bool {
        matches!(
            self,
            Self::Staged(_, None | Some(SendAttachmentError::RequestFailed))
        )
    }

    pub(super) fn error(&self) -> Option<&'static str> {
        match self {
            Self::SelectionFailed(PickerError::Unreadable) => {
                Some("This file could not be opened.")
            }
            Self::SelectionFailed(PickerError::TooLarge) => Some("Choose a file up to 32 MiB."),
            Self::Staged(_, Some(error)) => Some(match error {
                SendAttachmentError::RoomUnavailable => "This conversation is unavailable.",
                SendAttachmentError::PermissionDenied => "The homeserver denied this attachment.",
                SendAttachmentError::TooLarge => "This file exceeds the homeserver upload limit.",
                SendAttachmentError::RequestFailed => {
                    "The file could not be sent. You can try again."
                }
            }),
            _ => None,
        }
    }
}

impl WorkspaceScreen {
    pub(super) fn attachment_control(
        &self,
        state: &AttachmentDelivery,
        palette: Palette,
        cx: &Context<Self>,
    ) -> (AnyElement, Option<AnyElement>) {
        let (file, sending) = match state {
            AttachmentDelivery::Staged(request, _) => (Some(request.info()), false),
            AttachmentDelivery::Sending { request, .. } => (Some(request.info()), true),
            _ => (None, false),
        };
        let control = Button::new("composer-attach")
            .ghost()
            .compact()
            .icon(IconName::Plus)
            .tooltip("Attach a file")
            .accessibility_label("Attach a file")
            .disabled(!state.can_choose())
            .on_click(cx.listener(|screen, _, window, cx| screen.choose_attachment(window, cx)));
        let pending = file.map(|file| {
            div()
                .flex()
                .items_center()
                .gap(px(space::SM))
                .px(px(space::SM))
                .pb(px(space::SM))
                .child(attachment_card(file, palette))
                .child(
                    Button::new("composer-remove-attachment")
                        .ghost()
                        .compact()
                        .icon(IconName::X)
                        .accessibility_label("Remove attachment")
                        .disabled(sending)
                        .on_click(cx.listener(|screen, _, window, cx| {
                            screen.retain_timeline_bottom(cx);
                            if let Some(live) = &mut screen.live_rooms
                                && matches!(live.attachments, AttachmentDelivery::Staged(..))
                            {
                                live.attachments = AttachmentDelivery::Idle;
                                screen.focus_composer(window, cx);
                            }
                        })),
                )
                .into_any_element()
        });
        (control.into_any_element(), pending)
    }

    fn choose_attachment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_live_rooms(cx).is_none() {
            return;
        }
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if !live.attachments.can_choose() {
            return;
        }
        let room_id = room.id.clone();
        let selection = pick_local_file("Attach a file", ATTACHMENT_BUFFER_LIMIT, cx);
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = selection.await;
            let _ = screen.update_in(cx, |screen, _, cx| {
                if !screen.is_selected_conversation(&account, &room_id, cx) {
                    return;
                }
                if matches!(result, Ok(Some(_)) | Err(_)) {
                    screen.retain_timeline_bottom(cx);
                }
                if let Some(live) = &mut screen.live_rooms {
                    live.attachments = match result {
                        Ok(Some(file)) => {
                            AttachmentDelivery::stage(room_id, &file.name, file.bytes)
                        }
                        Ok(None) => AttachmentDelivery::Idle,
                        Err(error) => AttachmentDelivery::SelectionFailed(error),
                    };
                    cx.notify();
                }
            });
        });
        live.attachments = AttachmentDelivery::Picking { _task: task };
        cx.notify();
    }

    pub(super) fn stage_composer_attachment(
        &mut self,
        account: &AuthenticatedAccount,
        room_id: &str,
        file_name: &str,
        bytes: Vec<u8>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_selected_conversation(account, room_id, cx)
            || !self
                .current_live_rooms(cx)
                .is_some_and(|live| live.attachments.can_choose())
        {
            return false;
        }
        self.retain_timeline_bottom(cx);
        if let Some(live) = &mut self.live_rooms {
            live.attachments = AttachmentDelivery::stage(room_id.to_owned(), file_name, bytes);
        }
        cx.notify();
        true
    }

    pub(super) fn submit_attachment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.current_live_rooms(cx).is_none() {
            return;
        }
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if !live.attachments.can_send() || live.delivery.is_sending() {
            return;
        }
        let AttachmentDelivery::Staged(request, _) = &live.attachments else {
            return;
        };
        if request.room_id() != room.id {
            return;
        }
        let request = request.clone();
        let pending = request.clone();
        let source = live.source.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = source
                .send_attachment(account.clone(), request.clone())
                .await;
            let _ = screen.update_in(cx, |screen, _, cx| {
                screen.finish_attachment(&account, request, result, cx);
            });
        });
        live.attachments = AttachmentDelivery::Sending {
            request: pending,
            _task: task,
        };
        cx.notify();
    }

    fn finish_attachment(
        &mut self,
        account: &AuthenticatedAccount,
        request: OutgoingAttachment,
        result: Result<Message, SendAttachmentError>,
        cx: &mut Context<Self>,
    ) {
        if !self.is_selected_conversation(account, request.room_id(), cx) {
            return;
        }
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        match result {
            Ok(message) => {
                live.attachments = AttachmentDelivery::Idle;
                if let Some(last) = live.history.record_sent(request.room_id(), true, message) {
                    self.scroll_to_message(last);
                }
                self.play_message_sent_sound(account, cx);
            }
            Err(error) => {
                live.attachments = AttachmentDelivery::Staged(request, Some(error));
            }
        }
        cx.notify();
    }
}
