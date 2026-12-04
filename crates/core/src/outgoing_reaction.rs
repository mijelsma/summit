use crate::message_reaction::is_reaction_key;

#[derive(Clone)]
pub struct OutgoingReaction {
    room_id: String,
    target_id: String,
    key: String,
    transaction_id: String,
}

impl OutgoingReaction {
    pub fn new(room_id: String, target_id: String, key: String) -> Option<Self> {
        if !is_reaction_key(&key) {
            return None;
        }
        Some(Self {
            room_id,
            target_id,
            key,
            transaction_id: uuid::Uuid::new_v4().simple().to_string(),
        })
    }

    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }

    pub fn room_id(&self) -> &str {
        &self.room_id
    }
    pub fn target_id(&self) -> &str {
        &self.target_id
    }
    pub fn key(&self) -> &str {
        &self.key
    }
}
