use gpui_kit::{
    Div, Entity,
    component::{Disableable as _, Sizable as _, checkbox::Checkbox},
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertChange, MessageAlertPreferences};

use crate::{design::tokens::space, workspace_connection::WorkspaceConnection};

type Editor<'a> = Option<(&'a Entity<WorkspaceConnection>, &'a AuthenticatedAccount)>;

pub(super) struct AlertCheckbox {
    id: &'static str,
    label: &'static str,
    checked: fn(MessageAlertPreferences) -> bool,
    change: fn(bool) -> MessageAlertChange,
}

pub(super) const SHOW_PREVIEW: AlertCheckbox = AlertCheckbox {
    id: "notify-message-preview",
    label: "Include a message preview for unencrypted chats",
    checked: |preferences| preferences.show_preview,
    change: MessageAlertChange::ShowPreview,
};

pub(super) const MUTE_SOUNDS: AlertCheckbox = AlertCheckbox {
    id: "notify-mute-sounds",
    label: "Mute all messaging sounds",
    checked: |preferences| preferences.mute_sounds,
    change: MessageAlertChange::MuteSounds,
};

const DOCK_BADGE: AlertCheckbox = AlertCheckbox {
    id: "notify-dock-badge",
    label: "Show a badge on the Dock icon for unread activity",
    checked: |preferences| preferences.dock.badge,
    change: MessageAlertChange::DockBadge,
};

const DOCK_BOUNCE: AlertCheckbox = AlertCheckbox {
    id: "notify-dock-bounce",
    label: "Bounce the Dock icon when receiving a notification",
    checked: |preferences| preferences.dock.bounce,
    change: MessageAlertChange::DockBounce,
};

const DOCK_BOUNCE_ONCE: AlertCheckbox = AlertCheckbox {
    id: "notify-dock-bounce-once",
    label: "Only bounce it once",
    checked: |preferences| preferences.dock.bounce_once,
    change: MessageAlertChange::DockBounceOnce,
};

impl AlertCheckbox {
    pub(super) fn render(
        &self,
        preferences: Option<MessageAlertPreferences>,
        editor: Editor<'_>,
    ) -> Checkbox {
        let checkbox = Checkbox::new(self.id)
            .small()
            .label(self.label)
            .checked((self.checked)(preferences.unwrap_or_default()));
        let Some((connection, account)) = editor else {
            return checkbox.disabled(true);
        };
        let connection = connection.clone();
        let account = account.clone();
        let change = self.change;
        checkbox.on_change(move |checked, _, cx| {
            connection.update(cx, |connection, cx| {
                connection.change_message_alerts(&account, change(*checked), cx);
            });
        })
    }
}

pub(super) fn dock_checkboxes(
    preferences: Option<MessageAlertPreferences>,
    editor: Editor<'_>,
) -> Div {
    let once_editor =
        editor.filter(|_| preferences.is_some_and(|preferences| preferences.dock.bounce));
    div()
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .child(DOCK_BADGE.render(preferences, editor))
        .child(DOCK_BOUNCE.render(preferences, editor))
        .child(
            div()
                .pl(px(space::XL))
                .child(DOCK_BOUNCE_ONCE.render(preferences, once_editor)),
        )
}
