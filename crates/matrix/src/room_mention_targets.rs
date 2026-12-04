use matrix_sdk::{Client, Room, RoomMemberships};
use matrix_workspace_core::{RoomMentionTargets, RoomMentionTargetsError, RoomParticipant};

use crate::room_directory::joined_room;

pub(crate) async fn load_room_mention_targets(
    client: Client,
    room_id: &str,
) -> Result<RoomMentionTargets, RoomMentionTargetsError> {
    let room = joined_room(&client, room_id).ok_or(RoomMentionTargetsError::RoomUnavailable)?;
    let members = room
        .members(RoomMemberships::JOIN)
        .await
        .map_err(|_| RoomMentionTargetsError::RequestFailed)?;
    let mut participants: Vec<_> = members
        .into_iter()
        .filter(|member| member.user_id() != room.own_user_id())
        .map(|member| RoomParticipant::new(member.user_id().to_string(), member.display_name()))
        .collect();
    participants
        .sort_unstable_by(|a, b| a.label().cmp(b.label()).then(a.user_id().cmp(b.user_id())));
    Ok(RoomMentionTargets {
        members: participants,
        can_mention_room: can_mention_room(&room).await,
    })
}

pub(crate) async fn can_mention_room(room: &Room) -> bool {
    // Missing or unreadable room policy cannot authorize a room-wide alert.
    room.power_levels()
        .await
        .is_ok_and(|levels| levels.user_can_trigger_room_notification(room.own_user_id()))
}
