use gpui_kit::{
    Anchor, AnyElement, App, Context, IntoElement, Pixels, SharedString, Window,
    assets::IconName,
    component::{
        Disableable as _, Selectable as _,
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{AttachmentInfo, AuthenticatedAccount, Message};

use super::WorkspaceScreen;
use crate::design::{
    components::{MessageActionBar, QUICK_REACTIONS, emoji_button},
    tokens::{color::Palette, dimension, typography},
};

#[derive(Clone)]
pub(super) struct MessageActionTarget {
    pub(super) account: AuthenticatedAccount,
    pub(super) room_id: String,
    pub(super) message_id: String,
}

impl MessageActionTarget {
    pub(super) fn is_current(&self, screen: &WorkspaceScreen, cx: &App) -> bool {
        screen.is_selected_conversation(&self.account, &self.room_id, cx)
    }

    pub(super) fn current_attachment<'a>(
        &self,
        screen: &'a WorkspaceScreen,
        cx: &'a App,
    ) -> Option<&'a AttachmentInfo> {
        if !self.is_current(screen, cx) {
            return None;
        }
        screen
            .current_live_rooms(cx)?
            .history
            .message(&self.message_id)?
            .attachment()
    }
}

#[derive(Clone, Copy)]
enum MessageAction {
    Edit,
    Delete,
}

impl WorkspaceScreen {
    pub(super) fn message_action_target(
        &self,
        message: &Message,
        cx: &App,
    ) -> Option<MessageActionTarget> {
        if message.is_redacted() {
            return None;
        }
        Some(MessageActionTarget {
            account: self.active_account(cx)?.clone(),
            room_id: self.workspace.selected_room()?.id.clone(),
            message_id: message.id.clone(),
        })
    }

    pub(super) fn owned_message<'a>(
        &'a self,
        id: &str,
        cx: &'a App,
    ) -> Option<(MessageActionTarget, &'a Message)> {
        let message = self.current_live_rooms(cx)?.history.message(id)?;
        let target = self.message_action_target(message, cx)?;
        (message.sender == target.account.user_id()).then_some((target, message))
    }

    pub(super) fn message_actions(
        &self,
        message: &Message,
        narrow: bool,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<MessageActionBar> {
        let target = self.message_action_target(message, cx);
        if message.is_redacted() || (target.is_none() && self.connection.is_some()) {
            return None;
        }
        let size = px(if narrow {
            dimension::MESSAGE_ACTION
        } else {
            dimension::MESSAGE_ACTION_COMPACT
        });
        let pending = self.reaction_pending(cx);
        let timeline = self
            .current_live_rooms(cx)
            .and_then(|live| live.history.timeline());
        let mut buttons = Vec::new();
        if !narrow {
            for &(emoji, label) in QUICK_REACTIONS {
                let selected = target
                    .as_ref()
                    .and_then(|target| {
                        timeline.map(|timeline| {
                            timeline.has_reaction_from(&message.id, emoji, target.account.user_id())
                        })
                    })
                    .unwrap_or(false);
                let target = target.clone();
                let name = format!("{} {label}", if selected { "Remove" } else { "React with" });
                buttons.push(
                    action_button(
                        SharedString::from(format!("quick-reaction-{}-{emoji}", message.id)),
                        size,
                    )
                    .child(div().text_size(px(typography::BODY)).child(emoji))
                    .selected(selected)
                    .toggled(selected)
                    .disabled(pending || target.is_none())
                    .accessibility_label(name.clone())
                    .tooltip(name)
                    .on_click(cx.listener(move |screen, _, window, cx| {
                        if let Some(target) = &target {
                            screen.change_reaction(target.clone(), emoji, window, cx);
                        }
                    }))
                    .into_any_element(),
                );
            }
        }
        buttons.push(match &target {
            Some(target) => self.reaction_picker(target.clone(), size, pending, cx),
            None => emoji_button("demo-message-react", "React with emoji")
                .w(size)
                .h(size)
                .disabled(true)
                .into_any_element(),
        });
        let reply_target = target.clone();
        buttons.push(
            action_button(
                SharedString::from(format!("message-reply-{}", message.id)),
                size,
            )
            .icon(IconName::Reply)
            .accessibility_label("Reply to message")
            .tooltip("Reply to message")
            .disabled(target.is_none())
            .on_click(cx.listener(move |screen, _, window, cx| {
                if let Some(target) = &reply_target
                    && target.is_current(screen, cx)
                {
                    screen.start_message_reply(target.message_id.clone(), window, cx);
                }
            }))
            .into_any_element(),
        );
        if let Some(target) = target {
            let owned = target.account.user_id() == message.sender;
            let copyable = message.id.starts_with('$');
            if owned || copyable {
                buttons.push(self.message_menu(target, message, owned, size, cx));
            }
        }
        let focus = window
            .use_keyed_state(
                SharedString::from(format!("message-actions-focus:{}", message.id)),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone();
        Some(MessageActionBar {
            focus,
            palette,
            buttons,
        })
    }

    fn message_menu(
        &self,
        target: MessageActionTarget,
        message: &Message,
        owned: bool,
        size: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let editable = message.attachment().is_none();
        let current_pin = self
            .workspace
            .selected_room()
            .filter(|room| room.can_manage_pins() && message.id.starts_with('$'))
            .map(|room| room.pinned_event_ids().contains(&message.id));
        let bookmark = self.bookmark_state(&target.message_id);
        let bookmark_pending = self.bookmarks.pending();
        let pin_pending = self.pin_change_pending();
        let thread_root = message.thread_root().unwrap_or(&message.id).to_owned();
        let screen = cx.weak_entity();
        let label = "Message actions";
        action_button(
            SharedString::from(format!("message-actions-{}", target.message_id)),
            size,
        )
        .icon(IconName::Ellipsis)
        .accessibility_label(label)
        .tooltip(label)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
            for (label, action) in [
                ("Edit message", MessageAction::Edit),
                ("Delete message", MessageAction::Delete),
            ] {
                if !owned || (matches!(action, MessageAction::Edit) && !editable) {
                    continue;
                }
                let target = target.clone();
                let screen = screen.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                    let target = target.clone();
                    let screen = screen.clone();
                    // Finish dismissing the menu before the dialog takes focus.
                    window.defer(cx, move |window, cx| {
                        let _ = screen.update(cx, |screen, cx| {
                            if !target.is_current(screen, cx) {
                                return;
                            }
                            match action {
                                MessageAction::Edit => {
                                    screen.open_message_edit(target.message_id, window, cx)
                                }
                                MessageAction::Delete => {
                                    screen.open_message_deletion(target.message_id, window, cx)
                                }
                            }
                        });
                    });
                }));
            }
            if let Some(bookmarked) = bookmark {
                let target = target.clone();
                let screen = screen.clone();
                let label = if bookmarked {
                    "Remove bookmark"
                } else {
                    "Bookmark message"
                };
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .disabled(bookmark_pending)
                        .on_click(move |_, _, cx| {
                            let _ = screen.update(cx, |screen, cx| {
                                screen.set_message_bookmarked(target.clone(), !bookmarked, cx)
                            });
                        }),
                );
            }
            if target.message_id.starts_with('$') {
                let target = target.clone();
                let screen = screen.clone();
                menu = menu.item(PopupMenuItem::new("Copy message link").on_click(
                    move |_, _, cx| {
                        let _ = screen.update(cx, |screen, cx| {
                            screen.copy_message_link(target.clone(), cx)
                        });
                    },
                ));
            }
            if let Some(pinned) = current_pin {
                let target = target.clone();
                let screen = screen.clone();
                let label = if pinned {
                    "Unpin message"
                } else {
                    "Pin message"
                };
                menu = menu.item(PopupMenuItem::new(label).disabled(pin_pending).on_click(
                    move |_, _, cx| {
                        let _ = screen.update(cx, |screen, cx| {
                            screen.set_message_pinned(target.clone(), !pinned, cx)
                        });
                    },
                ));
            }
            if target.message_id.starts_with('$') {
                let mut thread = target.clone();
                thread.message_id = thread_root.clone();
                let thread_screen = screen.clone();
                menu = menu.item(PopupMenuItem::new("View thread").on_click(
                    move |_, window, cx| {
                        let thread = thread.clone();
                        let screen = thread_screen.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = screen.update(cx, |screen, cx| {
                                screen.open_message_thread(thread, window, cx);
                            });
                        });
                    },
                ));
            }
            menu.accessibility_label(label)
        })
        .into_any_element()
    }
}

fn action_button(id: SharedString, size: Pixels) -> Button {
    Button::new(id).ghost().compact().w(size).h(size).px(px(0.))
}
