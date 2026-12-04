use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Role,
    Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, ChannelCreationError, ChannelJoinError, DirectChatError,
    GroupCreationError, Room, RoomAccess,
};

use super::WorkspaceScreen;
use crate::design::tokens::{color, space, typography};

#[derive(Clone, Copy)]
enum ConversationOperation {
    DirectMessage,
    CreateGroup,
    CreateChannel,
    JoinChannel,
}

struct DialogCopy {
    title: &'static str,
    description: Option<&'static str>,
    input: &'static str,
    label: &'static str,
    placeholder: &'static str,
    required: &'static str,
    error: &'static str,
    cancel: &'static str,
    submit: &'static str,
    action: &'static str,
    pending: &'static str,
}

const SESSION_CHANGED: &str = "The active Matrix account changed.";

impl ConversationOperation {
    fn copy(self) -> DialogCopy {
        match self {
            Self::DirectMessage => DialogCopy {
                title: "New direct message",
                description: None,
                input: "direct-message-user-id",
                label: "Matrix user ID",
                placeholder: "@person:example.org",
                required: "Enter a full Matrix user ID.",
                error: "open-direct-chat-error",
                cancel: "cancel-direct-chat",
                submit: "open-direct-chat",
                action: "Open conversation",
                pending: "Opening…",
            },
            Self::CreateGroup => DialogCopy {
                title: "New group conversation",
                description: Some("Enter at least two Matrix user IDs separated by commas."),
                input: "group-participants",
                label: "Matrix user IDs",
                placeholder: "@alex:example.org, @sam:example.org",
                required: "Enter at least two different Matrix user IDs.",
                error: "create-group-error",
                cancel: "cancel-create-group",
                submit: "create-group",
                action: "Start group",
                pending: "Creating…",
            },
            Self::CreateChannel => DialogCopy {
                title: "Create channel",
                description: Some("Only invited members can join this encrypted channel."),
                input: "channel-name",
                label: "Channel name",
                placeholder: "e.g. project planning",
                required: "Enter a channel name.",
                error: "create-channel-error",
                cancel: "cancel-create-channel",
                submit: "create-channel",
                action: "Create channel",
                pending: "Creating…",
            },
            Self::JoinChannel => DialogCopy {
                title: "Join channel",
                description: None,
                input: "channel-address",
                label: "Matrix room alias or room ID",
                placeholder: "#project:example.org",
                required: "Enter a Matrix room alias or room ID.",
                error: "join-channel-error",
                cancel: "cancel-join-channel",
                submit: "join-channel",
                action: "Join channel",
                pending: "Joining…",
            },
        }
    }

    async fn request(
        self,
        source: Rc<dyn RoomAccess>,
        account: AuthenticatedAccount,
        input: String,
    ) -> Result<Room, &'static str> {
        match self {
            Self::DirectMessage => source
                .open_direct_chat(account, input)
                .await
                .map_err(|error| match error {
                    DirectChatError::InvalidUserId => self.copy().required,
                    DirectChatError::OwnAccount => "Enter another person's Matrix user ID.",
                    DirectChatError::SessionChanged => SESSION_CHANGED,
                    DirectChatError::PermissionDenied => "The homeserver denied the invitation.",
                    DirectChatError::RequestFailed => "Could not open the conversation. Try again.",
                }),
            Self::CreateGroup => {
                let peers = input
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|peer| !peer.is_empty())
                    .map(str::to_owned)
                    .collect();
                source
                    .create_group(account, peers)
                    .await
                    .map_err(|error| match error {
                        GroupCreationError::MissingPeers => self.copy().required,
                        GroupCreationError::InvalidUserId => {
                            "Enter full Matrix user IDs, such as @person:example.org."
                        }
                        GroupCreationError::OwnAccount => {
                            "Enter other Matrix users. Your account is already included."
                        }
                        GroupCreationError::SessionChanged => SESSION_CHANGED,
                        GroupCreationError::PermissionDenied => {
                            "The homeserver denied the group invitation."
                        }
                        GroupCreationError::RequestFailed => {
                            "Could not create the group. Check your conversations before retrying."
                        }
                    })
            }
            Self::CreateChannel => source
                .create_channel(account, input)
                .await
                .map_err(|error| match error {
                    ChannelCreationError::MissingName => self.copy().required,
                    ChannelCreationError::SessionChanged => SESSION_CHANGED,
                    ChannelCreationError::PermissionDenied => {
                        "The homeserver denied channel creation."
                    }
                    ChannelCreationError::RequestFailed => {
                        "Could not create the channel. Check the channel list before retrying."
                    }
                }),
            Self::JoinChannel => {
                source
                    .join_channel(account, input)
                    .await
                    .map_err(|error| match error {
                        ChannelJoinError::InvalidAddress => self.copy().required,
                        ChannelJoinError::SessionChanged => SESSION_CHANGED,
                        ChannelJoinError::PermissionDenied => {
                            "The homeserver denied access. Ask a room member for an invitation."
                        }
                        ChannelJoinError::NotFound => "Room not found. Check the Matrix address.",
                        ChannelJoinError::Space => "This address belongs to a Matrix Space.",
                        ChannelJoinError::RequestFailed => "Could not open the channel. Try again.",
                    })
            }
        }
    }
}

struct ConversationDialog {
    operation: ConversationOperation,
    account: AuthenticatedAccount,
    source: Rc<dyn RoomAccess>,
    workspace: WeakEntity<WorkspaceScreen>,
    input: Entity<InputState>,
    _submit: Subscription,
    request: Option<Task<()>>,
    error: Option<&'static str>,
}

impl WorkspaceScreen {
    pub(super) fn conversation_actions(
        &self,
        style: ButtonCustomVariant,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        let Some(live) = self.current_live_rooms(cx) else {
            return (None, None);
        };
        let actions_menu = |id, label, operations: [ConversationOperation; 2]| {
            let screen = cx.weak_entity();
            Button::new(id)
                .compact()
                .custom(style)
                .icon(IconName::Plus)
                .disabled(!live.is_loaded())
                .accessibility_label(label)
                .tooltip(label)
                .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                    for operation in operations {
                        menu = menu.item(conversation_operation_item(operation, screen.clone()));
                    }
                    menu.accessibility_label(label)
                })
                .into_any_element()
        };
        (
            Some(actions_menu(
                "new-channel",
                "Channel actions",
                [
                    ConversationOperation::CreateChannel,
                    ConversationOperation::JoinChannel,
                ],
            )),
            Some(actions_menu(
                "new-direct-message",
                "Direct message actions",
                [
                    ConversationOperation::DirectMessage,
                    ConversationOperation::CreateGroup,
                ],
            )),
        )
    }

    pub(super) fn can_create_conversation(&self, cx: &App) -> bool {
        self.current_live_rooms(cx)
            .is_some_and(|live| live.is_loaded())
    }

    pub(super) fn open_new_direct_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_conversation_dialog(ConversationOperation::DirectMessage, window, cx);
    }

    pub(super) fn rail_create_menu(
        &self,
        style: ButtonCustomVariant,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if !self.can_start_new_message(cx) {
            return None;
        }
        let can_create_room = self.can_create_conversation(cx);
        let screen = cx.weak_entity();
        Some(
            Button::new("workspace-create-menu")
                .compact()
                .custom(style)
                .size(px(crate::design::tokens::dimension::RAIL_DESTINATION_MARK))
                .rounded_full()
                .icon(IconName::Plus)
                .accessibility_label("Create")
                .tooltip("Create")
                .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                    let compose = screen.clone();
                    let mut menu = menu.accessibility_label("Create").item(
                        PopupMenuItem::new("New message")
                            .icon(IconName::SquarePen)
                            .on_click(move |_, window, cx| {
                                let compose = compose.clone();
                                window.defer(cx, move |window, cx| {
                                    let _ = compose.update(cx, |screen, cx| {
                                        screen.start_new_message(window, cx)
                                    });
                                });
                            }),
                    );
                    if can_create_room {
                        menu = menu.separator();
                        for operation in [
                            ConversationOperation::CreateChannel,
                            ConversationOperation::JoinChannel,
                            ConversationOperation::DirectMessage,
                            ConversationOperation::CreateGroup,
                        ] {
                            menu =
                                menu.item(conversation_operation_item(operation, screen.clone()));
                        }
                    }
                    menu
                })
                .into_any_element(),
        )
    }

    fn open_conversation_dialog(
        &self,
        operation: ConversationOperation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(live) = self.current_live_rooms(cx).filter(|live| live.is_loaded()) else {
            return;
        };
        let source = live.source.clone();
        let workspace = cx.weak_entity();
        let form =
            cx.new(|cx| ConversationDialog::new(operation, account, source, workspace, window, cx));
        let initial_focus = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if initial_focus.replace(false) {
                form.read(cx)
                    .input
                    .read(cx)
                    .focus_handle(cx)
                    .focus(window, cx);
            }
            let cancel = form.clone();
            dialog
                .title(operation.copy().title)
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| cancel.update(cx, |form, _| form.request = None))
                .child(form.clone())
        });
    }
}

fn conversation_operation_item(
    operation: ConversationOperation,
    screen: WeakEntity<WorkspaceScreen>,
) -> PopupMenuItem {
    PopupMenuItem::new(operation.copy().title).on_click(move |_, window, cx| {
        let screen = screen.clone();
        // Dismiss the menu before the dialog takes focus.
        window.defer(cx, move |window, cx| {
            let _ = screen.update(cx, |screen, cx| {
                screen.open_conversation_dialog(operation, window, cx);
            });
        });
    })
}

impl ConversationDialog {
    fn new(
        operation: ConversationOperation,
        account: AuthenticatedAccount,
        source: Rc<dyn RoomAccess>,
        workspace: WeakEntity<WorkspaceScreen>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(operation.copy().placeholder));
        let submit = cx.subscribe_in(&input, window, |form, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                form.submit(window, cx);
            }
        });
        Self {
            operation,
            account,
            source,
            workspace,
            input,
            _submit: submit,
            request: None,
            error: None,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_some() {
            return;
        }
        let input = self.input.read(cx).value().trim().to_owned();
        if input.is_empty() {
            self.error = Some(self.operation.copy().required);
            cx.notify();
            return;
        }
        self.error = None;
        let (operation, source, account) =
            (self.operation, self.source.clone(), self.account.clone());
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = operation.request(source, account, input).await;
            let _ = form.update_in(cx, |form, window, cx| {
                if form.request.take().is_none() {
                    return;
                }
                match result {
                    Ok(room) => {
                        if let Some(focus) = form.open_conversation(room, window, cx) {
                            window.close_dialog(cx);
                            window.defer(cx, move |window, cx| focus.focus(window, cx));
                        } else {
                            form.error = Some(SESSION_CHANGED);
                        }
                    }
                    Err(error) => form.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn open_conversation(
        &self,
        room: Room,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        self.workspace
            .update(cx, |workspace, cx| {
                if workspace.active_account(cx) != Some(&self.account) {
                    return None;
                }
                let room_id = room.id.clone();
                workspace.workspace.upsert_room(room);
                workspace.select_room(room_id, window, cx);
                Some(workspace.composer.read(cx).focus_handle(cx))
            })
            .ok()
            .flatten()
    }
}

impl Render for ConversationDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let copy = self.operation.copy();
        div()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .children(copy.description.map(|description| {
                div()
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.text_muted))
                    .child(description)
            }))
            .child(
                Input::new(&self.input)
                    .id(copy.input)
                    .aria_label(copy.label)
                    .w_full(),
            )
            .children(self.error.map(|error| {
                div()
                    .id(copy.error)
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
                        Button::new(copy.cancel)
                            .label("Cancel")
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.request = None;
                                window.close_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new(copy.submit)
                            .primary()
                            .label(if self.request.is_some() {
                                copy.pending
                            } else {
                                copy.action
                            })
                            .disabled(self.request.is_some())
                            .on_click(cx.listener(|form, _, window, cx| form.submit(window, cx))),
                    ),
            )
    }
}
