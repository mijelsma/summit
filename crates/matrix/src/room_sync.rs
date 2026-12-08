use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use matrix_sdk::{
    Client, Error,
    config::SyncSettings,
    deserialized_responses::RawAnySyncOrStrippedTimelineEvent,
    ruma::{MilliSecondsSinceUnixEpoch, events::AnyRoomAccountDataEvent, push::Action, serde::Raw},
    sync::State,
};
use matrix_workspace_core::{
    IncomingMessageAlert, MatrixDataSource, MessageAlertKind, RoomReadUpdate, RoomSyncBatch,
    RoomSyncError, RoomTimeline, RoomTimelineUpdate,
};

use crate::{
    call_alerts::incoming_call_alerts,
    matrix_data_source::local_store_unavailable,
    message_authors::apply_timeline_authors,
    public_read_receipts::sync_receipts,
    room_directory::{project_directory, visible_memberships},
    room_favorites::project_favorite,
    room_history::{project_timeline, redaction_rules},
    room_pins::project_pin_ids,
    room_read::project_room_read_state,
    room_typing::project_room_typing,
    session_refresh::session_was_rejected,
};

pub(crate) async fn sync_room_updates(client: Client) -> Result<RoomSyncBatch, RoomSyncError> {
    let before = visible_memberships(&client);
    // Reuse the SDK's since token, including the initial room-state sync.
    // The full response also advances device lists and key exchanges.
    let mut update = client
        .sync_once(SyncSettings::new().timeout(Duration::from_secs(25)))
        .await
        .map_err(|error| match error {
            Error::Http(error) if session_was_rejected(&error) => RoomSyncError::SessionExpired,
            error if local_store_unavailable(&error) => RoomSyncError::StorageUnavailable,
            _ => RoomSyncError::Unavailable,
        })?;
    let direct_rooms_changed = update.account_data.iter().any(|event| {
        event.get_field::<String>("type").ok().flatten().as_deref() == Some("m.direct")
    });
    let notification_rules_changed = update.account_data.iter().any(|event| {
        event.get_field::<String>("type").ok().flatten().as_deref() == Some("m.push_rules")
    });
    // Creating or joining inserts a room into the SDK before its room state
    // arrives. Refresh the projection when that state catches up.
    let room_metadata_changed = update.rooms.joined.iter().any(|(room_id, room)| {
        let direct = client
            .get_room(room_id)
            .is_some_and(|room| !room.direct_targets().is_empty());
        match &room.state {
            State::Before(events) => {
                events
                    .iter()
                    .any(|event| updates_room_metadata(event, direct))
                    || room
                        .timeline
                        .events
                        .iter()
                        .any(|event| updates_room_metadata(event.raw(), direct))
            }
            State::After(events) => events
                .iter()
                .any(|event| updates_room_metadata(event, direct)),
        }
    });
    let directory = if !direct_rooms_changed
        && !room_metadata_changed
        && before == visible_memberships(&client)
    {
        None
    } else {
        Some(project_directory(&client, MatrixDataSource::Homeserver).await)
    };
    let mut pin_updates = BTreeMap::new();
    let mut favorite_updates = BTreeMap::new();
    let mut timelines = Vec::new();
    let mut history_gaps = Vec::new();
    let mut read_updates = Vec::new();
    let mut typing_updates = Vec::new();
    let mut message_alerts = Vec::new();
    let mut call_alerts = Vec::new();
    for (room_id, joined) in update.rooms.joined {
        let Some(room) = client.get_room(&room_id) else {
            continue;
        };
        let pin_state_changed = match &joined.state {
            State::Before(events) => {
                events.iter().any(is_pinned_state)
                    || joined
                        .timeline
                        .events
                        .iter()
                        .any(|event| is_pinned_state(event.raw()))
            }
            State::After(events) => events.iter().any(is_pinned_state),
        };
        if pin_state_changed && !room.is_space() {
            // Project the SDK’s resolved state, not the contents of an older
            // pin state event that may have appeared earlier in the response.
            pin_updates.insert(room_id.to_string(), project_pin_ids(&room));
        }
        if !room.is_space() && room.direct_targets().is_empty() {
            for event in &joined.account_data {
                if let Ok(AnyRoomAccountDataEvent::Tag(event)) = event.deserialize() {
                    favorite_updates
                        .insert(room_id.to_string(), project_favorite(&event.content.tags));
                }
            }
        }
        if !room.is_space() {
            if joined.timeline.limited {
                history_gaps.push(room_id.to_string());
            }
            read_updates.push(RoomReadUpdate {
                room_id: room_id.to_string(),
                state: project_room_read_state(&room).await,
            });
            typing_updates.extend(project_room_typing(&room, &joined.ephemeral).await);
        }
        let mut candidates = HashMap::new();
        if !room.is_space()
            && let Some(decisions) = update.notifications.remove(&room_id)
        {
            let is_direct = !room.direct_targets().is_empty();
            candidates.extend(decisions.into_iter().filter_map(|decision| {
                let kind = alert_kind(&decision.actions, is_direct)?;
                let RawAnySyncOrStrippedTimelineEvent::Sync(event) = decision.event else {
                    return None;
                };
                let event_id = event.get_field::<String>("event_id").ok().flatten()?;
                Some((event_id, kind))
            }));
        }
        if !room.is_space() {
            call_alerts.extend(incoming_call_alerts(
                room_id.as_str(),
                room.own_user_id(),
                &joined.timeline.events,
                &candidates,
                MilliSecondsSinceUnixEpoch::now(),
            ));
        }
        let mut timeline = project_timeline(joined.timeline.events, &redaction_rules(&room));
        timeline.public_receipts = sync_receipts(&room, &joined.ephemeral).await;
        if !candidates.is_empty() {
            message_alerts.extend(project_message_alerts(
                room_id.as_str(),
                room.own_user_id().as_str(),
                &timeline,
                candidates,
            ));
        }
        if !timeline.messages.is_empty()
            || !timeline.edits.is_empty()
            || !timeline.reactions.is_empty()
            || !timeline.public_receipts.is_empty()
            || !timeline.redactions.is_empty()
            || timeline.has_unavailable_encrypted_events
        {
            apply_timeline_authors(&room, &mut timeline).await;
            timelines.push(RoomTimelineUpdate {
                room_id: room_id.into(),
                timeline,
            });
        }
    }
    Ok(RoomSyncBatch {
        directory,
        pin_updates,
        favorite_updates,
        timelines,
        history_gaps,
        read_updates,
        typing_updates,
        message_alerts,
        call_alerts,
        notification_rules_changed,
    })
}

fn project_message_alerts<'a>(
    room_id: &'a str,
    own_user_id: &'a str,
    timeline: &'a RoomTimeline,
    mut candidates: HashMap<String, MessageAlertKind>,
) -> impl Iterator<Item = IncomingMessageAlert> + 'a {
    // Match push decisions to displayable rows, including decrypted messages.
    // Unavailable keys, edits and redactions never create a visible excerpt.
    timeline
        .messages
        .iter()
        .filter(move |message| {
            message.sender != own_user_id && !timeline.redactions.contains(&message.id)
        })
        .filter_map(move |message| {
            Some(IncomingMessageAlert {
                room_id: room_id.to_owned(),
                event_id: message.id.clone(),
                kind: candidates.remove(&message.id)?,
            })
        })
}

fn alert_kind(actions: &[Action], is_direct: bool) -> Option<MessageAlertKind> {
    actions.iter().any(Action::should_notify).then(|| {
        if is_direct || actions.iter().any(Action::is_highlight) {
            MessageAlertKind::MentionOrDirectMessage
        } else {
            MessageAlertKind::ChannelMessage
        }
    })
}

fn is_pinned_state<T>(event: &Raw<T>) -> bool {
    event.get_field::<String>("type").ok().flatten().as_deref() == Some("m.room.pinned_events")
        && event
            .get_field::<String>("state_key")
            .ok()
            .flatten()
            .as_deref()
            == Some("")
}

fn updates_room_metadata<T>(event: &Raw<T>, direct: bool) -> bool {
    let kind = event.get_field::<String>("type").ok().flatten();
    matches!(
        kind.as_deref(),
        Some(
            "m.room.create"
                | "m.room.name"
                | "m.room.canonical_alias"
                | "m.room.topic"
                | "m.room.power_levels"
                | "m.room.redaction"
                | "m.space.child"
        )
    ) || (direct && kind.as_deref() == Some("m.room.member"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use matrix_sdk::{
        deserialized_responses::{
            AlgorithmInfo, DecryptedRoomEvent, EncryptionInfo, TimelineEvent, VerificationState,
        },
        ruma::{owned_user_id, push::Tweak},
    };
    use serde_json::json;

    use super::*;

    #[test]
    fn decrypted_sync_messages_can_supply_their_own_preview() {
        let room_id = "!room:example.test";
        let decrypted = TimelineEvent::from_decrypted(
            DecryptedRoomEvent {
                event: Raw::from_json_string(json!({
                    "type": "m.room.message",
                    "room_id": room_id,
                    "event_id": "$decrypted",
                    "sender": "@sender:example.test",
                    "origin_server_ts": 1720000000000_u64,
                    "content": { "msgtype": "m.text", "body": "Synthetic encrypted-room message" }
                }).to_string()).unwrap(),
                encryption_info: Arc::new(EncryptionInfo {
                    sender: owned_user_id!("@sender:example.test"),
                    sender_device: None,
                    forwarder: None,
                    algorithm_info: AlgorithmInfo::MegolmV1AesSha2 {
                        curve25519_key: "synthetic".into(),
                        sender_claimed_keys: Default::default(),
                        session_id: None,
                    },
                    verification_state: VerificationState::Verified,
                }),
                unsigned_encryption_info: None,
            },
            None,
        );
        let timeline = project_timeline(
            [decrypted],
            &matrix_sdk::ruma::room_version_rules::RedactionRules::V11,
        );
        let alerts = project_message_alerts(
            room_id,
            "@self:example.test",
            &timeline,
            HashMap::from([
                ("$decrypted".into(), MessageAlertKind::ChannelMessage),
                ("$missing".into(), MessageAlertKind::ChannelMessage),
            ]),
        )
        .collect::<Vec<_>>();
        assert_eq!(alerts.len(), 1);
        assert_eq!(
            alerts[0]
                .preview_from(&[RoomTimelineUpdate {
                    room_id: room_id.into(),
                    timeline
                }])
                .as_deref(),
            Some("Synthetic encrypted-room message"),
        );
    }

    #[test]
    fn only_notifying_matrix_decisions_can_become_device_alerts() {
        let highlight = Action::SetTweak(Tweak::Highlight(true.into()));
        assert_eq!(alert_kind(std::slice::from_ref(&highlight), true), None);
        assert_eq!(
            alert_kind(&[Action::Notify], false),
            Some(MessageAlertKind::ChannelMessage)
        );
        assert_eq!(
            alert_kind(&[Action::Notify], true),
            Some(MessageAlertKind::MentionOrDirectMessage)
        );
        assert_eq!(
            alert_kind(&[Action::Notify, highlight], false),
            Some(MessageAlertKind::MentionOrDirectMessage)
        );
    }
}
