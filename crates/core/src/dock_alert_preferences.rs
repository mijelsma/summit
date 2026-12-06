use crate::DockBounce;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DockAlertPreferences {
    pub badge: bool,
    pub bounce: bool,
    pub bounce_once: bool,
}

impl Default for DockAlertPreferences {
    fn default() -> Self {
        Self {
            badge: true,
            bounce: false,
            bounce_once: true,
        }
    }
}

impl DockAlertPreferences {
    pub fn bounce_mode(self) -> Option<DockBounce> {
        self.bounce.then_some(if self.bounce_once {
            DockBounce::Once
        } else {
            DockBounce::UntilActive
        })
    }
}
