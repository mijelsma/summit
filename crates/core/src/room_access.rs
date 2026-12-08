use std::{collections::BTreeMap, future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, ChannelCreationError, ChannelJoinError, ConversationSearchError,
    ConversationSearchPage, DirectChatError, DownloadAttachmentError, EditMessageError,
    GroupCreationError, InvitationError, InvitationResponse, MarkRoomReadError, Message,
    MessageContextPage, MessageEdit, MessagePermalinkError, MessageReaction, MessageReferenceError,
    MessageReferenceSource, MessageThreadPage, OutgoingAttachment, OutgoingMessageEdit,
    OutgoingMessageRedaction, OutgoingReaction, OutgoingText, PinChangeError, ReactionError,
    RedactMessageError, Room, RoomDirectory, RoomDirectoryError, RoomFavoriteError,
    RoomHistoryError, RoomHistoryPage, RoomHistoryRequest, RoomMentionTargets,
    RoomMentionTargetsError, RoomSyncBatch, RoomSyncError, SendAttachmentError, SendTextError,
    TypingNoticeError,
};

pub type RoomDirectoryFuture =
    Pin<Box<dyn Future<Output = Result<RoomDirectory, RoomDirectoryError>>>>;
pub type ConversationSearchFuture =
    Pin<Box<dyn Future<Output = Result<ConversationSearchPage, ConversationSearchError>>>>;
pub type MessagePermalinkFuture =
    Pin<Box<dyn Future<Output = Result<String, MessagePermalinkError>>>>;
pub type PinChangeFuture = Pin<Box<dyn Future<Output = Result<(), PinChangeError>>>>;
pub type ReferencedMessages = BTreeMap<String, Result<Message, MessageReferenceError>>;
pub type ReferencedMessagesFuture =
    Pin<Box<dyn Future<Output = Result<ReferencedMessages, MessageReferenceError>>>>;
pub type MessageContextFuture =
    Pin<Box<dyn Future<Output = Result<MessageContextPage, MessageReferenceError>>>>;
pub type MessageThreadFuture =
    Pin<Box<dyn Future<Output = Result<MessageThreadPage, MessageReferenceError>>>>;
pub type RoomFavoriteFuture = Pin<Box<dyn Future<Output = Result<(), RoomFavoriteError>>>>;
pub type RoomHistoryFuture =
    Pin<Box<dyn Future<Output = Result<RoomHistoryPage, RoomHistoryError>>>>;
pub type RoomMentionTargetsFuture =
    Pin<Box<dyn Future<Output = Result<RoomMentionTargets, RoomMentionTargetsError>>>>;

pub type SendTextFuture = Pin<Box<dyn Future<Output = Result<Message, SendTextError>>>>;
pub type SendAttachmentFuture = Pin<Box<dyn Future<Output = Result<Message, SendAttachmentError>>>>;
pub type DownloadAttachmentFuture =
    Pin<Box<dyn Future<Output = Result<Vec<u8>, DownloadAttachmentError>>>>;
pub type EditMessageFuture = Pin<Box<dyn Future<Output = Result<MessageEdit, EditMessageError>>>>;
pub type ReactionFuture = Pin<Box<dyn Future<Output = Result<MessageReaction, ReactionError>>>>;
pub type RedactMessageFuture = Pin<Box<dyn Future<Output = Result<(), RedactMessageError>>>>;
pub type RoomSyncFuture = Pin<Box<dyn Future<Output = Result<RoomSyncBatch, RoomSyncError>>>>;
pub type MarkRoomReadFuture = Pin<Box<dyn Future<Output = Result<(), MarkRoomReadError>>>>;
pub type TypingNoticeFuture = Pin<Box<dyn Future<Output = Result<(), TypingNoticeError>>>>;
pub type InvitationFuture = Pin<Box<dyn Future<Output = Result<Option<Room>, InvitationError>>>>;
pub type DirectChatFuture = Pin<Box<dyn Future<Output = Result<Room, DirectChatError>>>>;
pub type ChannelCreationFuture = Pin<Box<dyn Future<Output = Result<Room, ChannelCreationError>>>>;

pub type ChannelJoinFuture = Pin<Box<dyn Future<Output = Result<Room, ChannelJoinError>>>>;

pub type GroupCreationFuture = Pin<Box<dyn Future<Output = Result<Room, GroupCreationError>>>>;

/// Provides conversation operations under the active account.
pub trait RoomAccess {
    fn load_room_directory(&self, account: AuthenticatedAccount) -> RoomDirectoryFuture;

    fn set_room_favorite(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        favorite: bool,
    ) -> RoomFavoriteFuture;

    fn load_room_history(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        request: RoomHistoryRequest,
    ) -> RoomHistoryFuture;

    /// Search history independent of the currently displayed timeline.
    fn search_conversation(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        query: String,
        next: Option<String>,
    ) -> ConversationSearchFuture;

    fn message_permalink(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessagePermalinkFuture;

    fn set_message_pinned(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        pinned: bool,
    ) -> PinChangeFuture;

    fn load_message_references(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_ids: Vec<String>,
        scope: MessageReferenceSource,
    ) -> ReferencedMessagesFuture;

    fn load_message_context(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MessageContextFuture;

    fn load_message_thread(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        root_id: String,
        before: Option<String>,
    ) -> MessageThreadFuture;

    fn load_room_mention_targets(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomMentionTargetsFuture;

    fn send_text(&self, account: AuthenticatedAccount, request: OutgoingText) -> SendTextFuture;

    fn send_attachment(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingAttachment,
    ) -> SendAttachmentFuture;

    fn download_attachment(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> DownloadAttachmentFuture;

    fn edit_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageEdit,
    ) -> EditMessageFuture;

    fn redact_message(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingMessageRedaction,
    ) -> RedactMessageFuture;

    fn send_reaction(
        &self,
        account: AuthenticatedAccount,
        request: OutgoingReaction,
    ) -> ReactionFuture;

    fn sync_room_updates(&self, account: AuthenticatedAccount) -> RoomSyncFuture;

    fn mark_room_read(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
    ) -> MarkRoomReadFuture;

    fn set_typing(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        typing: bool,
    ) -> TypingNoticeFuture;

    fn respond_to_invitation(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        response: InvitationResponse,
    ) -> InvitationFuture;

    fn open_direct_chat(&self, account: AuthenticatedAccount, peer: String) -> DirectChatFuture;

    fn create_channel(&self, account: AuthenticatedAccount, name: String) -> ChannelCreationFuture;

    fn join_channel(&self, account: AuthenticatedAccount, address: String) -> ChannelJoinFuture;

    fn create_group(
        &self,
        account: AuthenticatedAccount,
        peers: Vec<String>,
    ) -> GroupCreationFuture;
}
