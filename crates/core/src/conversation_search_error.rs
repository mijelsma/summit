#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConversationSearchError {
    RoomUnavailable,
    EncryptedSearchUnavailable,
    RequestFailed,
}
