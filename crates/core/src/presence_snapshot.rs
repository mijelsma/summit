use crate::{PresenceAvailability, display_label::bounded_label, presence_update::STATUS_LIMIT};

#[derive(Debug, Eq, PartialEq)]
pub struct PresenceSnapshot {
    availability: PresenceAvailability,
    status: Option<String>,
}

impl PresenceSnapshot {
    pub fn new(availability: PresenceAvailability, status: Option<&str>) -> Self {
        Self {
            availability,
            status: status.and_then(|status| bounded_label(status, STATUS_LIMIT)),
        }
    }

    pub fn availability(&self) -> PresenceAvailability {
        self.availability
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_the_remote_status_for_display() {
        let away = PresenceAvailability::Away;
        assert_eq!(
            PresenceSnapshot::new(away, Some(" \u{202e}\n  ")).status(),
            None
        );
        let long = format!("\u{202e}{}", "🌻".repeat(90));
        let presence = PresenceSnapshot::new(away, Some(&long));
        assert_eq!(presence.availability(), away);
        assert_eq!(presence.status(), Some("🌻".repeat(80).as_str()));
    }
}
