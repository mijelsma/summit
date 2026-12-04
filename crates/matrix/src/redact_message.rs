use matrix_sdk::{
    Client,
    ruma::{EventId, OwnedUserId},
};
use matrix_workspace_core::{OutgoingMessageRedaction, RedactMessageError};

use crate::room_directory::joined_room;

pub(crate) async fn redact_message(
    client: Client,
    request: OutgoingMessageRedaction,
) -> Result<(), RedactMessageError> {
    let room = joined_room(&client, &request.room_id).ok_or(RedactMessageError::RoomUnavailable)?;
    let target =
        EventId::parse(&request.target_id).map_err(|_| RedactMessageError::MessageUnavailable)?;
    let event = room
        .load_or_fetch_event(&target, None)
        .await
        .map_err(|_| RedactMessageError::RequestFailed)?;
    let sender = event
        .raw()
        .get_field::<OwnedUserId>("sender")
        .map_err(|_| RedactMessageError::MessageUnavailable)?;
    if sender.as_deref() != Some(room.own_user_id()) {
        return Err(RedactMessageError::PermissionDenied);
    }
    room.redact(&target, None, Some(request.transaction_id().into()))
        .await
        .map_err(|error| {
            if error
                .as_client_api_error()
                .is_some_and(|response| response.status_code.as_u16() == 403)
            {
                RedactMessageError::PermissionDenied
            } else {
                RedactMessageError::RequestFailed
            }
        })?;
    Ok(())
}
