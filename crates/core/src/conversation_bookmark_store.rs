use std::{future::Future, pin::Pin};

use crate::AuthenticatedAccount;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BookmarkStorageError;

pub type BookmarkStorageFuture<T> = Pin<Box<dyn Future<Output = Result<T, BookmarkStorageError>>>>;

pub trait ConversationBookmarkStore {
    fn load_bookmarks(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> BookmarkStorageFuture<Vec<String>>;

    fn set_bookmark(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        bookmarked: bool,
    ) -> BookmarkStorageFuture<()>;
}
