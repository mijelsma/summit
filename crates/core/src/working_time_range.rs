const MINUTES_PER_DAY: u16 = 24 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkingTimeRange {
    start: u16,
    end: u16,
}

impl WorkingTimeRange {
    pub fn new(start: u16, end: u16) -> Option<Self> {
        (start < MINUTES_PER_DAY && end < MINUTES_PER_DAY && start != end)
            .then_some(Self { start, end })
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    pub fn is_overnight(self) -> bool {
        self.start > self.end
    }

    pub(crate) fn includes_start_day(self, minute: u16) -> bool {
        (self.start..if self.is_overnight() {
            MINUTES_PER_DAY
        } else {
            self.end
        })
            .contains(&minute)
    }

    pub(crate) fn includes_following_day(self, minute: u16) -> bool {
        self.is_overnight() && minute < self.end
    }
}
