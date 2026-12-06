use std::time::Duration;

use chrono::Local;
use gpui_kit::{AnyElement, App, Context, Entity, IntoElement, Task, component::button::Button};
use matrix_workspace_core::{
    AuthenticatedAccount, IncomingCallAlert, MessageAlert, MessageAlertSound, RingtonePlayback,
};

use super::WorkspaceConnection;
use crate::{
    WorkspaceStatus,
    design::{components::status_banner, tokens::color::Palette},
    focus_mode::FocusMode,
};

pub(super) struct CallRinging {
    event_id: String,
    _playback: RingtonePlayback,
    _expiry: Task<()>,
}

impl WorkspaceConnection {
    /// Returns whether this invite requested an audible alert. An already
    /// ringing call owns the audio channel until it expires or is silenced.
    pub(crate) fn apply_call_alert(
        &mut self,
        account: &AuthenticatedAccount,
        alert: IncomingCallAlert,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.managed_account() != Some(account) {
            return false;
        }
        let IncomingCallAlert::Ring {
            event_id,
            expires_at_millis,
            ..
        } = alert
        else {
            if let IncomingCallAlert::End { event_id } = alert {
                self.silence_call(&event_id, cx);
            }
            return false;
        };
        if FocusMode::is_active(cx) {
            return false;
        }
        let Some(alerts) = self.message_alerts.as_mut() else {
            return false;
        };
        let now = Local::now();
        let remaining = expires_at_millis
            .saturating_sub(u64::try_from(now.timestamp_millis()).unwrap_or_default())
            .min(120_000);
        if remaining == 0 || alerts.call_ringing.is_some() {
            return false;
        }
        let Some(sound) = alerts.incoming_call_sound(account, now) else {
            return false;
        };
        let Some(tone) = sound.call_ringtone() else {
            alerts.backend.show(MessageAlert::CallInvitation { sound });
            return true;
        };
        let Some(playback) = alerts.backend.start_ringtone(tone) else {
            alerts.backend.show(MessageAlert::CallInvitation {
                sound: MessageAlertSound::SystemDefault,
            });
            return true;
        };
        alerts.backend.show(MessageAlert::CallInvitation {
            sound: MessageAlertSound::Silent,
        });
        let expiry = cx
            .background_executor()
            .timer(Duration::from_millis(remaining));
        let expires_event = event_id.clone();
        let task = cx.spawn(async move |connection, cx| {
            expiry.await;
            let _ = connection.update(cx, |connection, cx| {
                connection.silence_call(&expires_event, cx);
            });
        });
        alerts.call_ringing = Some(CallRinging {
            event_id,
            _playback: playback,
            _expiry: task,
        });
        cx.notify();
        true
    }

    pub(crate) fn ringing_call_id(&self) -> Option<&str> {
        self.active_message_alerts()?
            .call_ringing
            .as_ref()
            .map(|ringing| ringing.event_id.as_str())
    }

    pub(crate) fn silence_call(&mut self, event_id: &str, cx: &mut Context<Self>) {
        if self.ringing_call_id() == Some(event_id)
            && let Some(alerts) = &mut self.message_alerts
        {
            alerts.call_ringing = None;
            cx.notify();
        }
    }

    pub(crate) fn ringing_notice(
        connection: &Entity<Self>,
        palette: Palette,
        cx: &App,
    ) -> Option<AnyElement> {
        let event_id = connection.read(cx).ringing_call_id()?.to_owned();
        let connection = connection.clone();
        let action = Button::new("silence-incoming-call")
            .compact()
            .outline()
            .label("Silence")
            .accessibility_label("Silence incoming call")
            .on_click(move |_, _, cx| {
                connection.update(cx, |connection, cx| connection.silence_call(&event_id, cx));
            });
        Some(
            status_banner(
                WorkspaceStatus::IncomingCall,
                palette,
                Some(action.into_any_element()),
            )
            .into_any_element(),
        )
    }
}
