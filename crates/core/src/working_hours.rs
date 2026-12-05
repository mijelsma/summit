use crate::{WorkingDays, WorkingTimeRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkingHours {
    Repeating {
        range: WorkingTimeRange,
        days: WorkingDays,
    },
    /// One range per day, in Monday through Sunday order.
    Custom([Option<WorkingTimeRange>; 7]),
}

impl WorkingHours {
    pub fn new(start: u16, end: u16) -> Option<Self> {
        Some(Self::Repeating {
            range: WorkingTimeRange::new(start, end)?,
            days: WorkingDays::EveryDay,
        })
    }

    pub fn range_on(self, day_from_monday: usize) -> Option<WorkingTimeRange> {
        match self {
            Self::Repeating { range, days } => {
                let scheduled_days = match days {
                    WorkingDays::EveryDay => 7,
                    WorkingDays::Weekdays => 5,
                };
                (day_from_monday < scheduled_days).then_some(range)
            }
            Self::Custom(week) => week.get(day_from_monday).copied().flatten(),
        }
    }

    /// Checks local wall-clock time, with Monday indexed as zero.
    pub fn includes(self, day_from_monday: u32, minute: u16) -> bool {
        if day_from_monday >= 7 {
            return false;
        }
        let day = day_from_monday as usize;
        // An overnight interval belongs to the day on which it starts, even
        // when the next day has its own interval or has been set to off.
        self.range_on(day)
            .is_some_and(|range| range.includes_start_day(minute))
            || self
                .range_on((day + 6) % 7)
                .is_some_and(|range| range.includes_following_day(minute))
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
        let daytime = WorkingHours::Repeating {
            range: WorkingTimeRange::new(9 * 60, 17 * 60).unwrap(),
            days: WorkingDays::Weekdays,
        };
        assert!(daytime.includes(4, 9 * 60));
        assert!(!daytime.includes(4, 17 * 60));
        assert!(!daytime.includes(5, 9 * 60));
        assert!(!daytime.includes(6, 9 * 60));

        let overnight = WorkingHours::Repeating {
            range: WorkingTimeRange::new(22 * 60, 6 * 60).unwrap(),
            days: WorkingDays::Weekdays,
        };
        assert!(overnight.includes(4, 22 * 60));
        assert!(overnight.includes(5, 5 * 60));
        assert!(!overnight.includes(5, 6 * 60));
        assert!(!overnight.includes(6, 22 * 60));
        assert!(!overnight.includes(0, 5 * 60));
    }

    #[test]
    fn custom_hours_apply_independent_ranges_and_keep_overnight_spillover() {
        let hours = WorkingHours::Custom([
            WorkingTimeRange::new(9 * 60, 17 * 60),
            None,
            WorkingTimeRange::new(22 * 60, 6 * 60),
            None,
            WorkingTimeRange::new(8 * 60, 12 * 60),
            None,
            WorkingTimeRange::new(23 * 60, 2 * 60),
        ]);

        assert!(hours.includes(0, 60));
        assert!(!hours.includes(0, 120));
        assert!(hours.includes(0, 9 * 60));
        assert!(!hours.includes(1, 9 * 60));
        assert!(hours.includes(2, 22 * 60));
        assert!(hours.includes(3, 5 * 60));
        assert!(!hours.includes(3, 6 * 60));
        assert!(hours.includes(4, 8 * 60));
        assert!(!hours.includes(4, 12 * 60));
        assert!(!hours.includes(0, 1440));
        assert!(!hours.includes(7, 60));
    }
}
