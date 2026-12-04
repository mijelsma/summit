/// A confirmed removal request with a stable Matrix transaction across retries.
#[derive(Clone)]
pub struct OutgoingMessageRedaction {
    pub room_id: String,
    pub target_id: String,
    transaction_id: String,
}

impl OutgoingMessageRedaction {
    pub fn new(room_id: String, target_id: String) -> Self {
        Self {
            room_id,
            target_id,
            transaction_id: uuid::Uuid::new_v4().simple().to_string(),
        }
    }

    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }
}
