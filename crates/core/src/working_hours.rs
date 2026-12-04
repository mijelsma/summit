#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkingHours {
    start: u16,
    end: u16,
}

impl WorkingHours {
    pub fn new(start: u16, end: u16) -> Option<Self> {
        (start < 1440 && end < 1440 && start != end).then_some(Self { start, end })
    }

    pub fn start(self) -> u16 {
        self.start
    }

    pub fn end(self) -> u16 {
        self.end
    }

    pub fn includes(self, minute: u16) -> bool {
        if self.start < self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_only_the_requested_hours_across_midnight() {
        let overnight = WorkingHours::new(22 * 60, 6 * 60).unwrap();
        assert!(overnight.includes(22 * 60));
        assert!(overnight.includes(1));
        assert!(!overnight.includes(6 * 60));
        assert!(!overnight.includes(21 * 60));
        let daytime = WorkingHours::new(8 * 60, 17 * 60).unwrap();
        assert!(daytime.includes(8 * 60));
        assert!(!daytime.includes(17 * 60));
        assert!(WorkingHours::new(0, 0).is_none());
    }
}
