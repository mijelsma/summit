use crate::DockBounce;

/// The platform Dock indicator and attention request for this application.
/// Calls carry only the unread flag or bounce mode, never message or room data.
pub trait NotificationDock {
    fn set_unread_badge(&self, visible: bool);
    fn bounce(&self, mode: DockBounce);
    fn stop_bounce(&self);
}
