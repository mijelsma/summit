#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectMessageItem {
    pub initial: String,
    pub name: String,
    pub online: bool,
}

impl DirectMessageItem {
    pub fn new(initial: impl Into<String>, name: impl Into<String>, online: bool) -> Self {
        Self {
            initial: initial.into(),
            name: name.into(),
            online,
        }
    }
}
