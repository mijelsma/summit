#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessagePermalinkError {
    SessionChanged,
    Unavailable,
}
