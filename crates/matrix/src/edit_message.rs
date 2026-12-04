use matrix_sdk::{
    Client,
    room::edit::{EditError, EditedContent},
    ruma::EventId,
};
use matrix_workspace_core::{EditMessageError, MessageEdit, OutgoingMessageEdit};

use crate::{
    room_directory::joined_room, room_history::project_message_edit,
    send_text::outgoing_message_content,
};

pub(crate) async fn edit_message(
    client: Client,
    request: OutgoingMessageEdit,
) -> Result<MessageEdit, EditMessageError> {
    let text = request.text();
    let room = joined_room(&client, text.room_id()).ok_or(EditMessageError::RoomUnavailable)?;
    let target =
        EventId::parse(request.target_id()).map_err(|_| EditMessageError::MessageUnavailable)?;
    let (content, _) = outgoing_message_content(&room, text.body()).await;
    let edit = room
        .make_edit_event(&target, EditedContent::RoomMessage(content))
        .await
        .map_err(|error| match error {
            EditError::NotAuthor => EditMessageError::NotAuthor,
            EditError::Fetch(_) => EditMessageError::RequestFailed,
            _ => EditMessageError::MessageUnavailable,
        })?;
    let sent = room
        .send(edit)
        .with_transaction_id(text.transaction_id().into())
        .await
        .map_err(|_| EditMessageError::RequestFailed)?;
    // Use the acknowledged event's server time so sync and history agree on
    // which edit wins even if this device's clock is ahead of the homeserver.
    let confirmed_id = sent.response.event_id;
    let event = room
        .load_or_fetch_event(&confirmed_id, None)
        .await
        .map_err(|_| EditMessageError::RequestFailed)?;
    let edit = project_message_edit(&event).filter(|edit| {
        edit.event_id == confirmed_id.as_str()
            && edit.target_id == request.target_id()
            && edit.sender == room.own_user_id().as_str()
    });
    edit.ok_or(EditMessageError::RequestFailed)
}
