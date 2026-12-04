#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageAlertPermission {
    Requestable,
    Granted,
    Blocked,
    RequiresInstalledApp,
    Unavailable,
}
