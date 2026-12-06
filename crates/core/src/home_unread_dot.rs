#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HomeUnreadDot(pub bool);

impl HomeUnreadDot {
    pub fn from_storage(value: Option<&str>) -> Self {
        Self(value == Some("show"))
    }

    pub fn storage_value(self) -> &'static str {
        if self.0 { "show" } else { "hide" }
    }
}
