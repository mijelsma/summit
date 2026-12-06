use gpui_kit::{
    Div, Entity, Role, TestSupportExt as _,
    component::{Disableable as _, button::Button},
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertPreferences, NotificationSoundEvent,
};

use super::{AlertSelector, AlertSetting, WorkspaceConnection};
use crate::design::{
    components::preference_form::{heading, hint},
    tokens::{color::Palette, space},
};
use crate::workspace_connection::message_alerts::sound_preview::SoundPreview;

pub(super) fn sound_fields(
    preferences: Option<MessageAlertPreferences>,
    editor: Option<(&Entity<WorkspaceConnection>, &AuthenticatedAccount)>,
    preview: Option<&SoundPreview>,
    palette: Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .children(NotificationSoundEvent::ALL.map(|event| {
            let (id, label, play_id) = match event {
                NotificationSoundEvent::NewMessage => (
                    "notify-sound-message",
                    "Sound for new messages",
                    "preview-notification-sound",
                ),
                NotificationSoundEvent::MessageSent => (
                    "notify-sound-send",
                    "Sound when sending a message",
                    "preview-send-sound",
                ),
                NotificationSoundEvent::OpenConversation => (
                    "notify-sound-active-room",
                    "Sound in the open conversation",
                    "preview-open-conversation-sound",
                ),
                NotificationSoundEvent::IncomingCall => {
                    ("notify-sound-call", "Sound for calls", "preview-call-sound")
                }
            };
            let select = AlertSelector {
                id,
                title: label,
                placeholder: "Choose a sound",
                icon: None,
                setting: AlertSetting::Sound(event),
            }
            .render(preferences, editor, palette);
            let audition = editor.and_then(|(connection, account)| {
                let sound = preferences?.effective_sound(event).audition(event)?;
                let connection = connection.clone();
                let account = account.clone();
                Some(
                    Button::new(play_id)
                        .outline()
                        .compact()
                        .label("Play sound")
                        .accessibility_label(format!("Play {}", sound.name()))
                        .tooltip(label)
                        .disabled(matches!(preview, Some(SoundPreview::Starting { .. })))
                        .on_click(move |_, _, cx| {
                            connection.update(cx, |connection, cx| {
                                connection.preview_message_alert_sound(&account, event, sound, cx);
                            });
                        }),
                )
            });
            div()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(heading(label))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(space::SM))
                        .child(select)
                        .children(audition),
                )
                .children(
                    matches!(preview, Some(SoundPreview::Failed(failed)) if *failed == event).then(
                        || {
                            const MESSAGE: &str = "Couldn’t play the sound.";
                            hint(MESSAGE, palette)
                                .id("notification-sound-preview-error")
                                .test_support()
                                .role(Role::Status)
                                .aria_label(MESSAGE)
                        },
                    ),
                )
        }))
}
