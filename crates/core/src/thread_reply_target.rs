/// The immutable Matrix relation for a text submission to a thread.
#[derive(Clone, Debug)]
pub struct ThreadReplyTarget {
    pub root_id: String,
    pub latest_id: String,
}
