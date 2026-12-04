use std::collections::HashMap;

use gpui_kit::{
    AnyElement, Context, IntoElement, Role, Task, TestSupportExt as _,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{InvitationError, InvitationResponse, RoomInvitation};

use super::WorkspaceScreen;
use crate::design::tokens::{color::Palette, radius, space, typography};

#[derive(Default)]
pub(super) struct RoomInvitations {
    pub(super) entries: Vec<RoomInvitation>,
    actions: HashMap<String, InvitationAction>,
}

enum InvitationAction {
    Pending { _task: Task<()> },
    Failed(InvitationError),
}

impl RoomInvitations {
    pub(super) fn reconcile(&mut self, entries: Vec<RoomInvitation>) {
        self.actions
            .retain(|id, _| entries.iter().any(|entry| &entry.room_id == id));
        self.entries = entries;
    }
}

impl WorkspaceScreen {
    pub(super) fn invitation_rows(&self, palette: Palette, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(live) = self.current_live_rooms(cx) else {
            return Vec::new();
        };
        let screen = cx.entity();
        live.invitations
            .entries
            .iter()
            .map(|invitation| {
                let action = live.invitations.actions.get(&invitation.room_id);
                let pending = matches!(action, Some(InvitationAction::Pending { .. }));
                let error = match action {
                    Some(InvitationAction::Failed(InvitationError::Unavailable)) => {
                        Some("This invitation is no longer available.")
                    }
                    Some(InvitationAction::Failed(InvitationError::PermissionDenied)) => {
                        Some("The homeserver declined this request.")
                    }
                    Some(InvitationAction::Failed(InvitationError::RequestFailed)) => {
                        Some("Could not respond. Try again.")
                    }
                    _ => None,
                };
                let button = |response, label, id: &'static str| {
                    let screen = screen.clone();
                    let room_id = invitation.room_id.clone();
                    Button::new((id.into(), invitation.room_id.clone()))
                        .compact()
                        .accessibility_label(format!("{label} invitation to {}", invitation.name))
                        .label(label)
                        .disabled(pending)
                        .on_click(move |_, _, cx| {
                            screen.update(cx, |screen, cx| {
                                screen.respond_to_invitation(room_id.clone(), response, cx);
                            });
                        })
                };
                div()
                    .mx(px(space::SM))
                    .p(px(space::SM))
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .rounded(px(radius::SM))
                    .bg(rgb(palette.nav_hover))
                    .child(div().truncate().child(invitation.name.clone()))
                    .children(invitation.inviter.as_ref().map(|inviter| {
                        div()
                            .truncate()
                            .text_size(px(typography::SECTION))
                            .text_color(rgb(palette.nav_muted))
                            .child(format!("Invited by {inviter}"))
                    }))
                    .children(error.map(|error| {
                        div()
                            .id((
                                "invitation-response-error".into(),
                                invitation.room_id.clone(),
                            ))
                            .test_support()
                            .role(Role::Status)
                            .aria_label(error)
                            .text_size(px(typography::SECTION))
                            .text_color(rgb(palette.nav_text))
                            .child(error)
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(space::XS))
                            .child(
                                button(InvitationResponse::Accept, "Accept", "accept-invitation")
                                    .primary(),
                            )
                            .child(button(
                                InvitationResponse::Decline,
                                "Decline",
                                "decline-invitation",
                            )),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn respond_to_invitation(
        &mut self,
        room_id: String,
        response: InvitationResponse,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if matches!(
            live.invitations.actions.get(&room_id),
            Some(InvitationAction::Pending { .. })
        ) || !live
            .invitations
            .entries
            .iter()
            .any(|entry| entry.room_id == room_id)
        {
            return;
        }
        let operation =
            live.source
                .respond_to_invitation(account.clone(), room_id.clone(), response);
        let responding_room = room_id.clone();
        let task = cx.spawn(async move |screen, cx| {
            let result = operation.await;
            let _ = screen.update(cx, |screen, cx| {
                if screen.active_account(cx) != Some(&account) {
                    return;
                }
                let Some(live) = &mut screen.live_rooms else {
                    return;
                };
                match result {
                    Ok(room) => {
                        live.invitations.actions.remove(&responding_room);
                        live.invitations
                            .entries
                            .retain(|invite| invite.room_id != responding_room);
                        if let Some(room) = room {
                            screen.workspace.upsert_room(room);
                        }
                    }
                    Err(error) => {
                        live.invitations
                            .actions
                            .insert(responding_room, InvitationAction::Failed(error));
                    }
                }
                cx.notify();
            });
        });
        live.invitations
            .actions
            .insert(room_id, InvitationAction::Pending { _task: task });
        cx.notify();
    }
}
