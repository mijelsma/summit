use std::{collections::BTreeMap, time::Duration};

#[cfg(not(target_family = "wasm"))]
use futures_util::FutureExt as _;
use matrix_sdk::{
    Client, Error, RoomDisplayName, RoomMemberships, RoomState,
    config::{RequestConfig, SyncSettings},
    ruma::api::client::{
        filter::{FilterDefinition, RoomEventFilter},
        membership::get_member_events,
        sync::sync_events::v3::Filter,
    },
    ruma::{
        OwnedRoomId,
        events::{StateEvent, room::member::MembershipState},
    },
    timeout::timeout,
};
use matrix_workspace_core::{
    MatrixDataSource, Room, RoomDirectory, RoomDirectoryError, RoomInvitation, RoomKind,
};

use crate::{
    matrix_data_source::{
        CACHE_FALLBACK_DEADLINE, homeserver_unavailable, local_store_unavailable,
    },
    message_authors::{cached_member, member_avatar},
    room_favorites::project_favorite,
    room_pins::{can_manage_pins, project_pin_ids},
    session_refresh::session_was_rejected,
    space_directory::project_spaces,
};

pub(crate) fn joined_room(client: &Client, room_id: &str) -> Option<matrix_sdk::Room> {
    let room_id = matrix_sdk::ruma::RoomId::parse(room_id).ok()?;
    client
        .get_room(&room_id)
        .filter(|room| room.state() == RoomState::Joined && !room.is_space())
}

pub(crate) async fn load_room_directory(
    client: Client,
) -> Result<RoomDirectory, RoomDirectoryError> {
    let mut filter = FilterDefinition::default();
    // Keep room state available to the SDK and load message history on demand.
    filter.room.timeline = RoomEventFilter::ignore_all();
    let sync = client.sync_once(
        SyncSettings::new()
            .timeout(Duration::ZERO)
            .filter(Filter::FilterDefinition(filter)),
    );
    // Keep the SDK and HTTP transport’s nested future types out of the
    // native adapter task’s Send check.
    #[cfg(not(target_family = "wasm"))]
    let sync = sync.boxed();
    let result = timeout(sync, CACHE_FALLBACK_DEADLINE).await;
    let source = match result {
        Ok(Ok(_)) => MatrixDataSource::Homeserver,
        Ok(Err(Error::Http(error))) if session_was_rejected(&error) => {
            return Err(RoomDirectoryError::SessionExpired);
        }
        Ok(Err(error)) if !homeserver_unavailable(&error) => {
            return Err(if local_store_unavailable(&error) {
                RoomDirectoryError::StorageUnavailable
            } else {
                RoomDirectoryError::Unavailable
            });
        }
        Ok(Err(_)) | Err(_) => MatrixDataSource::DeviceCache,
    };
    Ok(project_directory(&client, source).await)
}

pub(crate) async fn project_directory(client: &Client, source: MatrixDataSource) -> RoomDirectory {
    let mut directory = RoomDirectory {
        source,
        ..RoomDirectory::default()
    };
    let joined = client
        .joined_rooms()
        .into_iter()
        .map(|room| (room.room_id().to_owned(), room))
        .collect();
    directory.spaces = project_spaces(&joined).await;
    for room in joined.values().filter(|room| !room.is_space()) {
        directory
            .joined
            .push(project_joined_room(room, None, source).await);
    }
    directory.joined.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.id.cmp(&right.id))
    });
    for room in client
        .invited_rooms()
        .into_iter()
        .filter(|room| !room.is_space())
    {
        directory.invitations.push(RoomInvitation {
            room_id: room.room_id().to_string(),
            name: room_name(&room, None).await,
            inviter: if source == MatrixDataSource::Homeserver {
                room.invite_details()
                    .await
                    .ok()
                    .map(|details| details.inviter_id.to_string())
            } else {
                None
            },
        });
    }
    directory.invitations.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.room_id.cmp(&right.room_id))
    });
    directory
}

pub(crate) fn visible_memberships(client: &Client) -> BTreeMap<OwnedRoomId, RoomState> {
    client
        .rooms()
        .into_iter()
        .filter_map(|room| {
            let state = room.state();
            (state == RoomState::Joined || (state == RoomState::Invited && !room.is_space()))
                .then(|| (room.room_id().to_owned(), state))
        })
        .collect()
}

pub(crate) async fn project_joined_room(
    room: &matrix_sdk::Room,
    hint: Option<(RoomKind, &str)>,
    source: MatrixDataSource,
) -> Room {
    let targets = room.direct_targets();
    let peers = if hint.is_none() && !targets.is_empty() {
        direct_peer_names(room, source).await
    } else {
        Vec::new()
    };
    let (kind, fallback) = if let Some((kind, name)) = hint {
        (kind, Some(name))
    } else if targets.is_empty() {
        (RoomKind::Channel, None)
    } else if is_group(room, targets.len(), peers.len()) {
        (RoomKind::Group, None)
    } else {
        (
            RoomKind::Direct,
            targets.iter().next().map(|peer| peer.as_str()),
        )
    };
    let name = if kind == RoomKind::Group
        && room.name().is_none()
        && room.canonical_alias().is_none()
        && let [first, second, remaining @ ..] = peers.as_slice()
    {
        if remaining.is_empty() {
            format!("{first}, {second}")
        } else {
            format!("{first}, {second} and {} more", remaining.len())
        }
    } else {
        room_name(room, fallback).await
    };
    // The m.direct target (or the explicit, validated peer for a newly opened
    // DM) identifies whose member avatar to use. Never infer it from the room
    // name or fall back to another member when the local SDK state is incomplete.
    let avatar = match (kind, fallback) {
        (RoomKind::Direct, Some(peer)) if peer != room.own_user_id().as_str() => {
            cached_member(room, peer)
                .await
                .filter(|member| member.membership() == &MembershipState::Join)
                .as_ref()
                .and_then(member_avatar)
        }
        _ => None,
    };
    let mut projected = Room::new(
        room.room_id().to_string(),
        name,
        room.topic().unwrap_or_default(),
        0,
        Vec::new(),
    )
    .with_kind(kind)
    .with_pinned_event_ids(project_pin_ids(room))
    .with_pin_management(can_manage_pins(room).await)
    .with_canonical_alias(room.canonical_alias().map(|alias| alias.to_string()))
    .with_direct_peer_avatar(avatar);
    if kind == RoomKind::Channel
        && let Ok(Some(tags)) = room.tags().await
    {
        projected.favorite = project_favorite(&tags);
    }
    projected.read_state = crate::room_read::project_room_read_state(room).await;
    projected
}

pub(crate) async fn direct_peer_names(
    room: &matrix_sdk::Room,
    source: MatrixDataSource,
) -> Vec<String> {
    let own_user = room.own_user_id();
    let local: BTreeMap<_, _> = room
        .members_no_sync(RoomMemberships::ACTIVE)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|member| member.user_id() != own_user)
        .map(|member| (member.user_id().to_owned(), member.name().to_owned()))
        .collect();
    if source == MatrixDataSource::DeviceCache
        || local.len() >= 2
        || room.active_members_count() == 2
    {
        return local.into_values().collect();
    }

    // Stripped invitations and sync summaries can contain only the inviter.
    // Consult the roster for ambiguous direct rooms so they open as the right
    // kind even when the SDK already considers the local members synchronized.
    let response = room
        .client()
        .send(get_member_events::v3::Request::new(
            room.room_id().to_owned(),
        ))
        .with_request_config(RequestConfig::short_retry())
        .await;
    let Ok(response) = response else {
        return local.into_values().collect();
    };
    response
        .chunk
        .into_iter()
        .filter_map(|event| {
            let StateEvent::Original(member) = event.deserialize().ok()? else {
                return None;
            };
            let id = member.state_key;
            (id != own_user
                && matches!(
                    member.content.membership,
                    MembershipState::Join | MembershipState::Invite
                ))
            .then(|| {
                let name = member
                    .content
                    .displayname
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| id.localpart().to_owned());
                (id, name)
            })
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

pub(crate) fn is_group(room: &matrix_sdk::Room, targets: usize, peer_count: usize) -> bool {
    targets > 1 || peer_count > 1 || room.active_members_count() > 2
}

pub(crate) async fn room_name(room: &matrix_sdk::Room, fallback: Option<&str>) -> String {
    match (room.display_name().await, fallback) {
        (Ok(RoomDisplayName::Empty), Some(name)) => name.to_owned(),
        (Ok(name), _) => name.to_string(),
        (Err(_), Some(name)) => name.to_owned(),
        (Err(_), None) => room.room_id().to_string(),
    }
}
