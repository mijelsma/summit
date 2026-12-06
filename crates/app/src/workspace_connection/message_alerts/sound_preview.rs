use gpui_kit::{Context, Task};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertPreferences, MessageAlertSound, SummitSound,
};

use super::WorkspaceConnection;

pub(super) enum SoundPreview {
    Starting { _task: Task<()> },
    Failed,
}

pub(super) fn previewable_sound(preferences: MessageAlertPreferences) -> Option<SummitSound> {
    match preferences.effective_sound() {
        MessageAlertSound::Custom(sound) => Some(sound),
        _ => None,
    }
}

impl WorkspaceConnection {
    pub(super) fn preview_message_alert_sound(
        &mut self,
        account: &AuthenticatedAccount,
        sound: SummitSound,
        cx: &mut Context<Self>,
    ) {
        if self.managed_account() != Some(account) {
            return;
        }
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(account)
                && alerts.operation.is_none()
                && alerts.failed_change().is_none()
                && !matches!(alerts.sound_preview, Some(SoundPreview::Starting { .. }))
                && alerts.current_preferences().and_then(previewable_sound) == Some(sound)
        }) else {
            return;
        };
        let playback = alerts.backend.play_sound_preview(sound);
        let account = account.clone();
        let task = cx.spawn(async move |connection, cx| {
            let started = playback.await;
            let _ = connection.update(cx, |connection, cx| {
                let Some(alerts) = connection.message_alerts.as_mut().filter(|alerts| {
                    alerts.account.as_ref() == Some(&account)
                        && matches!(alerts.sound_preview, Some(SoundPreview::Starting { .. }))
                }) else {
                    return;
                };
                alerts.sound_preview = (!started).then_some(SoundPreview::Failed);
                cx.notify();
            });
        });
        alerts.sound_preview = Some(SoundPreview::Starting { _task: task });
        cx.notify();
    }
}
