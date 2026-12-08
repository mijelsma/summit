use std::{future::Future, pin::Pin};

use matrix_sdk::{Client, SendOutsideWasm};
use matrix_workspace_core::{
    AuthenticatedAccount, ChannelCreationError, ChannelCreationFuture, ChannelJoinError,
    ChannelJoinFuture, ConversationSearchError, ConversationSearchFuture, DirectChatError,
    DirectChatFuture, DownloadAttachmentError, DownloadAttachmentFuture, EditMessageError,
    EditMessageFuture, GroupCreationError, GroupCreationFuture, InvitationError, InvitationFuture,
    InvitationResponse, MarkRoomReadError, MarkRoomReadFuture, MessageContextFuture,
    MessagePermalinkError, MessagePermalinkFuture, MessageReferenceError, MessageReferenceSource,
    MessageThreadFuture, OutgoingAttachment, OutgoingMessageEdit, OutgoingMessageRedaction,
    OutgoingReaction, OutgoingText, PinChangeError, PinChangeFuture, ReactionError, ReactionFuture,
    RedactMessageError, RedactMessageFuture, ReferencedMessagesFuture, RoomAccess,
    RoomDirectoryError, RoomDirectoryFuture, RoomFavoriteError, RoomFavoriteFuture,
    RoomHistoryError, RoomHistoryFuture, RoomHistoryRequest, RoomMentionTargetsError,
    RoomMentionTargetsFuture, RoomSyncError, RoomSyncFuture, SendAttachmentError,
    SendAttachmentFuture, SendTextError, SendTextFuture, TypingNoticeError, TypingNoticeFuture,
};

#[cfg(not(target_family = "wasm"))]
use super::select_active_client;
use super::{MatrixAccountSession, active_client};
use crate::{
    conversation_search::search_conversation, create_channel::create_channel,
    create_group::create_group, direct_chat::open_direct_chat,
    download_attachment::download_attachment, edit_message::edit_message,
    join_channel::join_channel, message_context::load_message_context,
    message_permalink::message_permalink, message_references::load_message_references,
    message_thread::load_message_thread, redact_message::redact_message,
    room_directory::load_room_directory, room_favorites::set_room_favorite,
    room_history::load_room_history, room_invitations::respond_to_invitation,
    room_mention_targets::load_room_mention_targets, room_pins::set_message_pinned,
    room_read::mark_room_read, room_sync::sync_room_updates, room_typing::set_typing,
    sdk_operation::run_sdk_operation, send_attachment::send_attachment,
    send_reaction::send_reaction, send_text::send_text,
};

impl RoomAccess for MatrixAccountSession {
    fn load_room_directory(&self, account: AuthenticatedAccount) -> RoomDirectoryFuture {
        self.run_room_operation(
            account,
            RoomDirectoryError::SessionChanged,
            RoomDirectoryError::Unavailable,
            |client, _| load_room_directory(client),
        )
    }

    fn set_room_favorite(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        favorite: bool,
    ) -> RoomFavoriteFuture {
        self.run_room_operation(
            account,
            RoomFavoriteError::RoomUnavailable,
            RoomFavoriteError::RequestFailed,
            move |client, _| async move { set_room_favorite(client, &room_id, favorite).await },
        )
    }

    fn load_room_history(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        request: RoomHistoryRequest,
    ) -> RoomHistoryFuture {
        self.run_room_operation(
            account,
            RoomHistoryError::RoomUnavailable,
            RoomHistoryError::RequestFailed,
            move |client, _| load_room_history(client, room_id, request),
        )
    }

    fn search_conversation(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        query: String,
        next: Option<String>,
    ) -> ConversationSearchFuture {
        self.run_room_operation(
            account,
            ConversationSearchError::RoomUnavailable,
            ConversationSearchError::RequestFailed,
            move |client, _| search_conversation(client, room_id, query, next),
        )
    }

    fn message_permalink(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessagePermalinkFuture {
        self.run_room_operation(
            account,
            MessagePermalinkError::SessionChanged,
            MessagePermalinkError::Unavailable,
            move |client, _| message_permalink(client, room_id, event_id),
        )
    }

    fn set_message_pinned(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        pinned: bool,
    ) -> PinChangeFuture {
        let session = self.clone();
        run_sdk_operation(
            async move {
                // Serialize read-modify-write pairs and resolve the account after waiting.
                let _guard = session.pin_writes.lock().await;
                let client = active_client(&session.authenticated_client, &account)
                    .ok_or(PinChangeError::Unavailable)?;
                set_message_pinned(client, &room_id, &event_id, pinned).await
            },
            PinChangeError::RequestFailed,
        )
    }

    fn load_message_references(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_ids: Vec<String>,
        scope: MessageReferenceSource,
    ) -> ReferencedMessagesFuture {
        self.run_room_operation(
            account,
            MessageReferenceError::Unavailable,
            MessageReferenceError::RequestFailed,
            move |client, _| async move {
                load_message_references(client, &room_id, event_ids, scope).await
            },
        )
    }

    fn load_room_mention_targets(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomMentionTargetsFuture {
        self.run_room_operation(
            account,
            RoomMentionTargetsError::RoomUnavailable,
            RoomMentionTargetsError::RequestFailed,
            move |client, _| async move { load_room_mention_targets(client, &room_id).await },
        )
    }

    fn load_message_context(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessageContextFuture {
        self.run_room_operation(
            account,
            MessageReferenceError::Unavailable,
            MessageReferenceError::RequestFailed,
            move |client, _| async move { load_message_context(client, &room_id, &event_id).await },
        )
    }

    fn load_message_thread(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        root_id: String,
        before: Option<String>,
    ) -> MessageThreadFuture {
        self.run_room_operation(
            account,
            MessageReferenceError::Unavailable,
            MessageReferenceError::RequestFailed,
            move |client, _| async move {
                load_message_thread(client, &room_id, &root_id, before).await
            },
        )
    }

    fn send_text(&self, account: AuthenticatedAccount, request: OutgoingText) -> SendTextFuture {
        self.run_room_operation(
            account,
            SendTextError::RoomUnavailable,
            SendTextError::RequestFailed,
            move |client, account| async move { send_text(client, &account, request).await },
        )
    }

    fn send_attachment(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingAttachment,
    ) -> SendAttachmentFuture {
        self.run_room_operation(
            account,
            SendAttachmentError::RoomUnavailable,
            SendAttachmentError::RequestFailed,
            move |client, account| async move { send_attachment(client, &account, request).await },
        )
    }

    fn download_attachment(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> DownloadAttachmentFuture {
        self.run_room_operation(
            account,
            DownloadAttachmentError::Unavailable,
            DownloadAttachmentError::RequestFailed,
            move |client, _| async move { download_attachment(client, &room_id, &event_id).await },
        )
    }

    fn edit_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageEdit,
    ) -> EditMessageFuture {
        self.run_room_operation(
            account,
            EditMessageError::RoomUnavailable,
            EditMessageError::RequestFailed,
            move |client, _| edit_message(client, request),
        )
    }

    fn redact_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageRedaction,
    ) -> RedactMessageFuture {
        self.run_room_operation(
            account,
            RedactMessageError::RoomUnavailable,
            RedactMessageError::RequestFailed,
            move |client, _| redact_message(client, request),
        )
    }

    fn send_reaction(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingReaction,
    ) -> ReactionFuture {
        self.run_room_operation(
            account,
            ReactionError::RoomUnavailable,
            ReactionError::RequestFailed,
            move |client, _| send_reaction(client, request),
        )
    }

    fn sync_room_updates(&self, account: AuthenticatedAccount) -> RoomSyncFuture {
        #[cfg(not(target_family = "wasm"))]
        let active = self.authenticated_client.clone();
        self.run_room_operation(
            account,
            RoomSyncError::SessionChanged,
            RoomSyncError::Unavailable,
            move |client, _account| async move {
                let batch = sync_room_updates(client.clone()).await?;
                #[cfg(not(target_family = "wasm"))]
                select_active_client(&active, &_account, |active| {
                    if let Ok(mut index) = active.history_index.try_lock() {
                        index.start(active.client());
                    }
                });
                Ok(batch)
            },
        )
    }

    fn mark_room_read(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MarkRoomReadFuture {
        self.run_room_operation(
            account,
            MarkRoomReadError::RoomUnavailable,
            MarkRoomReadError::RequestFailed,
            move |client, _| async move { mark_room_read(client, &room_id, &event_id).await },
        )
    }

    fn set_typing(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        typing: bool,
    ) -> TypingNoticeFuture {
        self.run_room_operation(
            account,
            TypingNoticeError::RoomUnavailable,
            TypingNoticeError::RequestFailed,
            move |client, _| async move { set_typing(client, &room_id, typing).await },
        )
    }

    fn respond_to_invitation(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        response: InvitationResponse,
    ) -> InvitationFuture {
        self.run_room_operation(
            account,
            InvitationError::Unavailable,
            InvitationError::RequestFailed,
            move |client, _| respond_to_invitation(client, room_id, response),
        )
    }

    fn open_direct_chat(&self, account: AuthenticatedAccount, peer: String) -> DirectChatFuture {
        self.run_room_operation(
            account,
            DirectChatError::SessionChanged,
            DirectChatError::RequestFailed,
            move |client, _| open_direct_chat(client, peer),
        )
    }

    fn create_channel(&self, account: AuthenticatedAccount, name: String) -> ChannelCreationFuture {
        self.run_room_operation(
            account,
            ChannelCreationError::SessionChanged,
            ChannelCreationError::RequestFailed,
            move |client, _| create_channel(client, name),
        )
    }

    fn join_channel(&self, account: AuthenticatedAccount, address: String) -> ChannelJoinFuture {
        self.run_room_operation(
            account,
            ChannelJoinError::SessionChanged,
            ChannelJoinError::RequestFailed,
            move |client, _| join_channel(client, address),
        )
    }

    fn create_group(
        &self,
        account: AuthenticatedAccount,
        peers: Vec<String>,
    ) -> GroupCreationFuture {
        self.run_room_operation(
            account,
            GroupCreationError::SessionChanged,
            GroupCreationError::RequestFailed,
            move |client, _| create_group(client, peers),
        )
    }
}

impl MatrixAccountSession {
    fn run_room_operation<T, E, F>(
        &self,
        account: AuthenticatedAccount,
        inactive: E,
        interrupted: E,
        operation: impl FnOnce(Client, AuthenticatedAccount) -> F + SendOutsideWasm + 'static,
    ) -> Pin<Box<dyn Future<Output = Result<T, E>>>>
    where
        T: SendOutsideWasm + 'static,
        E: SendOutsideWasm + 'static,
        F: Future<Output = Result<T, E>> + SendOutsideWasm + 'static,
    {
        let authenticated_client = self.authenticated_client.clone();
        let scoped_operation = async move {
            // Resolve the account inside the SDK task so a queued request cannot use an old client.
            let client = active_client(&authenticated_client, &account).ok_or(inactive)?;
            operation(client, account).await
        };
        run_sdk_operation(scoped_operation, interrupted)
    }
}
