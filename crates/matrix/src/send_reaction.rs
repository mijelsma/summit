use matrix_sdk::{
    Client,
    ruma::{
        EventId,
        events::{reaction::ReactionEventContent, relation::Annotation},
    },
};
use matrix_workspace_core::{MessageReaction, OutgoingReaction, ReactionError};

use crate::{message_authors::cached_member_display_name, room_directory::joined_room};

pub(crate) async fn send_reaction(
    client: Client,
    request: OutgoingReaction,
) -> Result<MessageReaction, ReactionError> {
    let room = joined_room(&client, request.room_id()).ok_or(ReactionError::RoomUnavailable)?;
    let target =
        EventId::parse(request.target_id()).map_err(|_| ReactionError::MessageUnavailable)?;
    let content = ReactionEventContent::new(Annotation::new(target, request.key().to_owned()));
    let result = room
        .send(content)
        .with_transaction_id(request.transaction_id().into())
        .await
        .map_err(|error| {
            if error
                .as_client_api_error()
                .is_some_and(|response| response.status_code.as_u16() == 403)
            {
                ReactionError::PermissionDenied
            } else {
                ReactionError::RequestFailed
            }
        })?;
    let mut reaction = MessageReaction::new(
        result.response.event_id.to_string(),
        request.target_id().to_owned(),
        room.own_user_id().to_string(),
        request.key().to_owned(),
    )
    .ok_or(ReactionError::RequestFailed)?;
    let name = cached_member_display_name(&room, &reaction.sender).await;
    reaction.set_display_name(name.as_deref());
    Ok(reaction)
}
