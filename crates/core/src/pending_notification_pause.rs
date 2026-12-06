use crate::{MessageAlertChange, MessageAlertPreferences};

/// A local pause request that may have been interrupted before confirmation.
/// The identifier distinguishes even identical requests made by separate windows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNotificationPause {
    id: String,
    requested_at: i64,
    deadline: i64,
}

impl PendingNotificationPause {
    pub fn from_change(change: MessageAlertChange) -> Option<Self> {
        let MessageAlertChange::PauseUntil {
            requested_at,
            deadline,
        } = change
        else {
            return None;
        };
        Self::new(
            uuid::Uuid::new_v4().simple().to_string(),
            requested_at,
            deadline,
        )
    }

    pub fn new(id: String, requested_at: i64, deadline: i64) -> Option<Self> {
        (id.len() == 32
            && id
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            && requested_at < deadline)
            .then_some(Self {
                id,
                requested_at,
                deadline,
            })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn requested_at(&self) -> i64 {
        self.requested_at
    }

    pub fn deadline(&self) -> i64 {
        self.deadline
    }

    pub fn change(&self) -> MessageAlertChange {
        MessageAlertChange::PauseUntil {
            requested_at: self.requested_at,
            deadline: self.deadline,
        }
    }

    pub fn is_confirmed(&self, preferences: MessageAlertPreferences) -> bool {
        preferences.paused_until == Some(self.deadline)
    }
}
