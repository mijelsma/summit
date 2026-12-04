use crate::member_label;

/// A joined participant shown in a conversation's mention chooser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomParticipant {
    user_id: String,
    label: String,
}

impl RoomParticipant {
    pub fn new(user_id: String, display_name: Option<&str>) -> Self {
        let label = member_label(&user_id, display_name);
        Self { user_id, label }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn label(&self) -> &str {
        &self.label
    }
}
