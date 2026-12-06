use crate::{PresenceAvailability, PresenceError, display_label::is_visible_label_character};

pub(crate) const STATUS_LIMIT: usize = 80;

#[derive(Debug, Eq, PartialEq)]
pub struct PresenceUpdate {
    availability: Option<PresenceAvailability>,
    status: Option<String>,
}

impl PresenceUpdate {
    /// A blank status clears the stored message. An omitted status preserves it.
    pub fn parse(
        availability: Option<PresenceAvailability>,
        status: Option<&str>,
    ) -> Result<Self, PresenceError> {
        let status = if let Some(value) = status {
            if !value.chars().all(is_visible_label_character) {
                return Err(PresenceError::InvalidStatus);
            }
            let value = value.trim();
            if value.chars().count() > STATUS_LIMIT {
                return Err(PresenceError::StatusTooLong);
            }
            Some(value.to_owned())
        } else {
            None
        };
        Ok(Self {
            availability,
            status,
        })
    }

    pub fn into_parts(self) -> (Option<PresenceAvailability>, Option<String>) {
        (self.availability, self.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_clear_from_preserve_and_validates_new_status_text() {
        assert_eq!(
            PresenceUpdate::parse(None, Some("  "))
                .unwrap()
                .into_parts(),
            (None, Some(String::new()))
        );
        assert_eq!(
            PresenceUpdate::parse(Some(PresenceAvailability::Away), None)
                .unwrap()
                .into_parts(),
            (Some(PresenceAvailability::Away), None)
        );
        assert_eq!(
            PresenceUpdate::parse(None, Some("a\u{202e}b")),
            Err(PresenceError::InvalidStatus)
        );
        assert!(PresenceUpdate::parse(None, Some(&"🌿".repeat(80))).is_ok());
        assert_eq!(
            PresenceUpdate::parse(None, Some(&"🌿".repeat(81))),
            Err(PresenceError::StatusTooLong)
        );
    }
}
