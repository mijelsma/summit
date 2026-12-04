#[derive(Debug, Eq, PartialEq)]
pub enum MentionTarget {
    User(String),
    Room(String),
}

impl MentionTarget {
    pub fn identifier(&self) -> &str {
        match self {
            Self::User(id) | Self::Room(id) => id,
        }
    }
}
