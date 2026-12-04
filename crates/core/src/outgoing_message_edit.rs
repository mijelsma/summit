use crate::OutgoingText;

/// A replacement submission keeps its transaction while the user retries it.
#[derive(Clone)]
pub struct OutgoingMessageEdit {
    target_id: String,
    text: OutgoingText,
}

impl OutgoingMessageEdit {
    pub fn new(room_id: String, target_id: String, body: String) -> Option<Self> {
        Some(Self {
            target_id,
            text: OutgoingText::new(room_id, body)?,
        })
    }

    pub fn target_id(&self) -> &str {
        &self.target_id
    }

    pub fn text(&self) -> &OutgoingText {
        &self.text
    }
}
