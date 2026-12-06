use matrix_workspace_core::PendingNotificationPause;

pub(crate) const MAX_RECORD_BYTES: u64 = 64;

pub(crate) fn encode(pause: &PendingNotificationPause) -> String {
    format!("{} {}", pause.requested_at(), pause.deadline())
}

pub(crate) fn decode(id: &str, value: &str) -> Option<PendingNotificationPause> {
    if value.len() as u64 > MAX_RECORD_BYTES {
        return None;
    }
    let (requested_at, deadline) = value.split_once(' ')?;
    PendingNotificationPause::new(
        id.to_owned(),
        requested_at.parse().ok()?,
        deadline.parse().ok()?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrix_workspace_core::MessageAlertChange;

    #[test]
    fn pending_record_round_trips_and_rejects_invalid_keys_and_times() {
        let change = MessageAlertChange::PauseUntil {
            requested_at: 100,
            deadline: 200,
        };
        let pause = PendingNotificationPause::from_change(change).unwrap();
        assert_ne!(
            pause.id(),
            PendingNotificationPause::from_change(change).unwrap().id()
        );
        assert_eq!(decode(pause.id(), &encode(&pause)), Some(pause.clone()));
        assert!(decode("../opt-in", "100 200").is_none());
        assert!(decode(pause.id(), "200 100").is_none());
    }
}
