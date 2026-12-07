use crate::Message;

/// A bounded window around a message, in conversation order.
pub struct MessageContextPage {
    pub messages: Vec<Message>,
    pub missing_keys: bool,
}
