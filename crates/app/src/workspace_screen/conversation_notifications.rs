use std::rc::Rc;

use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, IntoElement, Role, Task, TestSupportExt as _,
    assets::IconName,
    component::{
        button::Button,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, RoomNotificationMode as Mode, RoomNotificationRules,
};

use super::WorkspaceScreen;
use crate::design::tokens::{color::Palette, space, typography};

#[derive(Clone, PartialEq, Eq)]
struct RuleTarget {
    account: AuthenticatedAccount,
    room_id: String,
}

#[derive(Clone, Copy)]
enum ReadState {
    Loading,
    Confirmed(Mode),
    Unavailable,
}

pub(super) struct ConversationNotifications {
    source: Rc<dyn RoomNotificationRules>,
    target: Option<RuleTarget>,
    state: ReadState,
    read: Option<Task<()>>,
    write: Option<Task<()>>,
    refresh_after_write: bool,
    save_failed: bool,
}

impl ConversationNotifications {
    pub(super) fn new(source: Rc<dyn RoomNotificationRules>) -> Self {
        Self {
            source,
            target: None,
            state: ReadState::Loading,
            read: None,
            write: None,
            refresh_after_write: false,
            save_failed: false,
        }
    }

    fn select(&mut self, target: Option<RuleTarget>, cx: &mut Context<Self>) -> bool {
        if self.target == target {
            return false;
        }
        self.target = target;
        self.read = None;
        self.state = ReadState::Loading;
        self.save_failed = false;
        self.refresh(cx);
        cx.notify();
        true
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.target.clone() else {
            return;
        };
        if self.write.is_some() {
            self.refresh_after_write = true;
            return;
        }
        let request = self
            .source
            .room_notification_mode(target.account.clone(), target.room_id.clone());
        self.read = Some(cx.spawn(async move |rule, cx| {
            let result = request.await;
            let _ = rule.update(cx, |rule, cx| {
                if rule.target.as_ref() == Some(&target) {
                    rule.state = result.map_or(ReadState::Unavailable, ReadState::Confirmed);
                    rule.read = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn save(&mut self, requested: Mode, cx: &mut Context<Self>) {
        let Some(target) = self.target.clone() else {
            return;
        };
        if self.read.is_some()
            || self.write.is_some()
            || !matches!(self.state, ReadState::Confirmed(previous) if previous != requested)
        {
            return;
        }
        self.save_failed = false;
        let request = self.source.set_room_notification_mode(
            target.account.clone(),
            target.room_id.clone(),
            requested,
        );
        // A Matrix rule update can take multiple HTTP calls. Let a started
        // write finish after changing conversations, but only publish the
        // result for its original account and room.
        self.write = Some(cx.spawn(async move |rule, cx| {
            let result = request.await;
            let _ = rule.update(cx, |rule, cx| {
                rule.write = None;
                if rule.target.as_ref() == Some(&target) {
                    rule.save_failed = result.is_err();
                    rule.state = result.map_or(ReadState::Unavailable, ReadState::Confirmed);
                }
                if std::mem::take(&mut rule.refresh_after_write) {
                    rule.refresh(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl WorkspaceScreen {
    pub(super) fn update_notification_scope(&self, refresh: bool, cx: &mut Context<Self>) {
        let Some(settings) = &self.conversation_notifications else {
            return;
        };
        let target = self.current_live_rooms(cx).and_then(|_| {
            Some(RuleTarget {
                account: self.active_account(cx)?.clone(),
                room_id: self.workspace.selected_room()?.id.clone(),
            })
        });
        settings.update(cx, |settings, cx| {
            if !settings.select(target, cx) && refresh {
                settings.refresh(cx);
            }
        });
    }
}

fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::AllMessages => "All messages",
        Mode::MentionsOnly => "Mentions only",
        Mode::Mute => "Mute",
    }
}

pub(super) fn notification_rule_control(
    settings: &Entity<ConversationNotifications>,
    narrow: bool,
    cx: &App,
) -> Option<AnyElement> {
    let rule = settings.read(cx);
    let target = rule.target.clone()?;
    let mode = match rule.state {
        ReadState::Confirmed(mode) => Some(mode),
        _ => None,
    };
    let busy = rule.read.is_some() || rule.write.is_some();
    let label = if rule.write.is_some() {
        "Saving…"
    } else if rule.read.is_some() {
        "Checking…"
    } else {
        mode.map_or(
            if rule.save_failed {
                "Not confirmed"
            } else {
                "Unavailable"
            },
            mode_label,
        )
    };
    let settings = settings.clone();
    let display = match (narrow, busy, mode) {
        (true, false, Some(Mode::AllMessages)) => "All",
        (true, false, Some(Mode::MentionsOnly)) => "Mentions",
        (_, false, Some(Mode::Mute)) => "Muted",
        _ => label,
    };
    Some(
        Button::new("conversation-notification-rule")
            .compact()
            .outline()
            .icon(IconName::Bell)
            .label(display)
            .accessibility_label(format!("Conversation notifications: {label}"))
            .tooltip(format!("Conversation notifications: {label}"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let mut menu = menu.accessibility_label("Conversation notifications");
                if let Some(selected) = mode {
                    for choice in [Mode::AllMessages, Mode::MentionsOnly, Mode::Mute] {
                        let settings = settings.clone();
                        let target = target.clone();
                        menu = menu.item(
                            PopupMenuItem::new(mode_label(choice))
                                .checked(selected == choice)
                                .disabled(busy)
                                .on_click(move |_, _, cx| {
                                    settings.update(cx, |rule, cx| {
                                        if rule.target.as_ref() == Some(&target) {
                                            rule.save(choice, cx);
                                        }
                                    });
                                }),
                        );
                    }
                    menu
                } else {
                    let retry = settings.clone();
                    let target = target.clone();
                    menu.item(
                        PopupMenuItem::new(if busy {
                            "Checking notification rule…"
                        } else {
                            "Check notification rule again"
                        })
                        .disabled(busy)
                        .on_click(move |_, _, cx| {
                            retry.update(cx, |rule, cx| {
                                if rule.target.as_ref() == Some(&target) {
                                    rule.refresh(cx);
                                }
                            })
                        }),
                    )
                }
            })
            .into_any_element(),
    )
}

pub(super) fn notification_rule_notice(
    settings: &Entity<ConversationNotifications>,
    palette: Palette,
    cx: &App,
) -> Option<AnyElement> {
    let rule = settings.read(cx);
    rule.target.as_ref()?;
    let message = if rule.save_failed {
        "Couldn’t confirm the change. A shown mode is the last one Summit read; sync will refresh it."
    } else if matches!(rule.state, ReadState::Unavailable) {
        "Couldn’t read this conversation’s notification rule."
    } else {
        return None;
    };
    Some(
        div()
            .id("conversation-notification-error")
            .test_support()
            .role(Role::Status)
            .aria_label(message)
            .px(px(space::LG))
            .py(px(space::XS))
            .text_size(px(typography::META))
            .text_color(rgb(palette.danger))
            .child(message)
            .into_any_element(),
    )
}
