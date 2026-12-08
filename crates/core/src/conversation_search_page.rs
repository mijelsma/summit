use crate::Message;

/// One page of matches, newest first, from the room's search provider.
#[derive(Clone, Debug, Default)]
pub struct ConversationSearchPage {
    pub messages: Vec<Message>,
    pub next: Option<String>,
}
