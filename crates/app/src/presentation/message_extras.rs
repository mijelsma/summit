#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MessageExtras {
    pub reactions: Vec<String>,
    pub thread_summary: Option<String>,
}

impl MessageExtras {
    pub fn new(reactions: Vec<String>, thread_summary: Option<String>) -> Self {
        Self {
            reactions,
            thread_summary,
        }
    }

    pub fn has_accessories(&self) -> bool {
        !self.reactions.is_empty() || self.thread_summary.is_some()
    }
}
