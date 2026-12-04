use std::sync::Arc;

use crate::AttachmentInfo;

/// The SDK buffers uploads, including a separate encryption buffer for private rooms.
pub const ATTACHMENT_BUFFER_LIMIT: usize = 32 * 1024 * 1024;

/// One confirmed file submission. Retries reuse both its bytes and Matrix transaction ID.
#[derive(Clone)]
pub struct OutgoingAttachment {
    room_id: String,
    info: AttachmentInfo,
    bytes: Arc<Vec<u8>>,
    transaction_id: String,
}

impl OutgoingAttachment {
    pub fn new(room_id: String, name: &str, bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() > ATTACHMENT_BUFFER_LIMIT {
            return None;
        }
        Some(Self {
            room_id,
            info: AttachmentInfo::new(name, Some(bytes.len() as u64)),
            bytes: Arc::new(bytes),
            transaction_id: uuid::Uuid::new_v4().simple().to_string(),
        })
    }

    pub fn room_id(&self) -> &str {
        &self.room_id
    }

    pub fn info(&self) -> &AttachmentInfo {
        &self.info
    }

    pub fn transaction_id(&self) -> &str {
        &self.transaction_id
    }

    pub fn bytes(&self) -> &[u8] {
        self.bytes.as_slice()
    }
}
