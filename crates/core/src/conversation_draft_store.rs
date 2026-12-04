use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, ConversationDraft, DraftStorageError};

pub type LoadDraftFuture =
    Pin<Box<dyn Future<Output = Result<Option<ConversationDraft>, DraftStorageError>>>>;
pub type SaveDraftFuture = Pin<Box<dyn Future<Output = Result<(), DraftStorageError>>>>;

pub trait ConversationDraftStore {
    fn load_draft(&self, account: AuthenticatedAccount, room_id: String) -> LoadDraftFuture;

    fn save_draft(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        draft: ConversationDraft,
    ) -> SaveDraftFuture;
}
