use crate::{Message, MessageReferenceError};

pub struct MessageThreadPage {
    /// The root is requested with the first page so later pages can reuse it.
    pub root: Option<Result<Message, MessageReferenceError>>,
    pub replies: Vec<Message>,
    pub older: Option<String>,
    pub missing_keys: bool,
}
