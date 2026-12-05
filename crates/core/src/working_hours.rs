use crate::WorkingDays;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkingHours {
    start: u16,
    end: u16,
    days: WorkingDays,
}

impl WorkingHours {
    pub fn new(start: u16, end: u16) -> Option<Self> {
        (start < 1440 && end < 1440 && start != end).then_some(Self {
            start,
            end,
            days: WorkingDays::EveryDay,
        })
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    pub fn with_days(mut self, days: WorkingDays) -> Self {
        self.days = days;
        self
    }

    pub fn days(self) -> WorkingDays {
        self.days
    }

    /// Checks local wall-clock time, with Monday indexed as zero.
    pub fn includes(self, day_from_monday: u32, minute: u16) -> bool {
        if day_from_monday >= 7 || minute >= 1440 {
            return false;
        }
        let overnight = self.start > self.end;
        // An overnight interval belongs to the day on which it starts.
        let schedule_day = if overnight && minute < self.end {
            (day_from_monday + 6) % 7
        } else {
            day_from_monday
        };
        (self.days == WorkingDays::EveryDay || schedule_day < 5)
            && if overnight {
                minute >= self.start || minute < self.end
            } else {
                (self.start..self.end).contains(&minute)
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_only_the_requested_hours_across_midnight() {
        let overnight = WorkingHours::new(22 * 60, 6 * 60).unwrap();
        assert!(overnight.includes(0, 22 * 60));
        assert!(overnight.includes(0, 1));
        assert!(!overnight.includes(0, 6 * 60));
        assert!(!overnight.includes(0, 21 * 60));
        let daytime = WorkingHours::new(8 * 60, 17 * 60).unwrap();
        assert!(daytime.includes(0, 8 * 60));
        assert!(!daytime.includes(0, 17 * 60));
        assert!(WorkingHours::new(0, 0).is_none());
    }

    #[test]
    fn weekdays_are_local_and_an_overnight_shift_keeps_its_start_day() {
        let daytime = WorkingHours::new(9 * 60, 17 * 60)
            .unwrap()
            .with_days(WorkingDays::Weekdays);
        assert!(daytime.includes(4, 9 * 60));
        assert!(!daytime.includes(4, 17 * 60));
        assert!(!daytime.includes(5, 9 * 60));
        assert!(!daytime.includes(6, 9 * 60));

        let overnight = WorkingHours::new(22 * 60, 6 * 60)
            .unwrap()
            .with_days(WorkingDays::Weekdays);
        assert!(overnight.includes(4, 22 * 60));
        assert!(overnight.includes(5, 5 * 60));
        assert!(!overnight.includes(5, 6 * 60));
        assert!(!overnight.includes(6, 22 * 60));
        assert!(!overnight.includes(0, 5 * 60));
    }
}
