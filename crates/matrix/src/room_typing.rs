use std::collections::BTreeSet;

use matrix_sdk::{
    Client, Room,
    ruma::{events::AnySyncEphemeralRoomEvent, serde::Raw},
};
use matrix_workspace_core::{RoomTypingUpdate, TypingNoticeError, member_label};

use crate::{message_authors::cached_member_display_name, room_directory::joined_room};

pub(crate) async fn project_room_typing(
    room: &Room,
    ephemeral: &[Raw<AnySyncEphemeralRoomEvent>],
) -> Option<RoomTypingUpdate> {
    let update = ephemeral.iter().rev().find_map(|event| {
        let AnySyncEphemeralRoomEvent::Typing(typing) = event.deserialize().ok()? else {
            return None;
        };
        Some(typing)
    })?;
    let participants: BTreeSet<_> = update
        .content
        .user_ids
        .iter()
        .filter(|user| user.as_str() != room.own_user_id().as_str())
        .collect();
    let mut labels = Vec::new();
    if participants.len() <= 2 {
        for participant in &participants {
            let id = participant.as_str();
            let name = cached_member_display_name(room, id).await;
            labels.push(member_label(id, name.as_deref()));
        }
    }
    Some(RoomTypingUpdate {
        room_id: room.room_id().to_string(),
        participant_count: participants.len(),
        participant_labels: labels,
    })
}

pub(crate) async fn set_typing(
    client: Client,
    room_id: &str,
    typing: bool,
) -> Result<(), TypingNoticeError> {
    let room = joined_room(&client, room_id).ok_or(TypingNoticeError::RoomUnavailable)?;
    room.typing_notice(typing)
        .await
        .map_err(|_| TypingNoticeError::RequestFailed)
}
