use crate::display_label::{
    MEMBER_LABEL_LIMIT, bounded_label, is_visible_label_character, user_local_name,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageReaction {
    pub event_id: String,
    pub target_id: String,
    pub sender: String,
    pub key: String,
    display_name: Option<String>,
}

impl MessageReaction {
    pub fn new(event_id: String, target_id: String, sender: String, key: String) -> Option<Self> {
        is_reaction_key(&key).then_some(Self {
            event_id,
            target_id,
            sender,
            key,
            display_name: None,
        })
    }

    pub fn set_display_name(&mut self, display_name: Option<&str>) {
        self.display_name = display_name.and_then(|name| bounded_label(name, MEMBER_LABEL_LIMIT));
    }

    pub fn reactor_label(&self) -> &str {
        self.display_name
            .as_deref()
            .unwrap_or_else(|| user_local_name(&self.sender))
    }
}

pub(crate) fn is_reaction_key(key: &str) -> bool {
    !key.is_empty()
        && key.chars().count() <= 16
        && !key
            .chars()
            .any(|character| character.is_whitespace() || !is_visible_label_character(character))
}
