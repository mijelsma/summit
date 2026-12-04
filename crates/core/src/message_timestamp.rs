use std::time::Duration;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MessageTimestamp {
    full: String,
    compact: Option<String>,
    calendar: Option<CalendarTime>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CalendarTime {
    unix_millis: u64,
    date_label: String,
}

impl MessageTimestamp {
    pub fn new(full: String, compact: String) -> Self {
        Self {
            full,
            compact: Some(compact),
            calendar: None,
        }
    }

    pub fn with_calendar_time(mut self, unix_millis: u64, date_label: String) -> Self {
        self.calendar = Some(CalendarTime {
            unix_millis,
            date_label,
        });
        self
    }

    pub fn date_label(&self) -> Option<&str> {
        self.calendar
            .as_ref()
            .map(|calendar| calendar.date_label.as_str())
    }

    pub fn elapsed_since(&self, earlier: &Self) -> Option<Duration> {
        let newer = self.calendar.as_ref()?.unix_millis;
        let earlier = earlier.calendar.as_ref()?.unix_millis;
        newer.checked_sub(earlier).map(Duration::from_millis)
    }

    pub fn full(&self) -> &str {
        &self.full
    }

    pub fn compact(&self) -> &str {
        self.compact.as_deref().unwrap_or(&self.full)
    }
}

impl From<String> for MessageTimestamp {
    fn from(full: String) -> Self {
        Self {
            full,
            compact: None,
            calendar: None,
        }
    }
}

impl From<&str> for MessageTimestamp {
    fn from(full: &str) -> Self {
        Self::from(full.to_owned())
    }
}
