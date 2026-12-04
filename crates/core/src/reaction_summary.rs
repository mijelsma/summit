#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReactionSummary {
    pub key: String,
    pub selected: bool,
    pub reactors: Vec<String>,
}

impl ReactionSummary {
    pub fn count(&self) -> usize {
        self.reactors.len()
    }
}
