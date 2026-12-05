use std::{collections::HashMap, time::Duration};

use matrix_sdk::{
    Client, EncryptionState, Error,
    config::SyncSettings,
    deserialized_responses::{RawAnySyncOrStrippedTimelineEvent, TimelineEventKind},
    ruma::{push::Action, serde::Raw},
    sync::State,
};
use matrix_workspace_core::{
    IncomingMessageAlert, MatrixDataSource, MessageAlertKind, RoomReadUpdate, RoomSyncBatch,
    RoomSyncError, RoomTimelineUpdate,
};

use crate::{
    matrix_data_source::local_store_unavailable,
    message_authors::apply_timeline_authors,
    public_read_receipts::sync_receipts,
    room_directory::{project_directory, visible_memberships},
    room_history::{project_timeline, redaction_rules},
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
    let mut timelines = Vec::new();
    let mut read_updates = Vec::new();
    let mut typing_updates = Vec::new();
    let mut message_alerts = Vec::new();
    for (room_id, joined) in update.rooms.joined {
        let Some(room) = client.get_room(&room_id) else {
            continue;
        };
        if !room.is_space() {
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
                Some((event_id, (kind, None)))
            }));
        }
        let can_preview_room = !candidates.is_empty()
            && matches!(room.encryption_state(), EncryptionState::NotEncrypted);
        let events = joined.timeline.events.into_iter().inspect(|event| {
            // Notification decisions identify eligible events. Only the actual
            // sync timeline tells us whether an event arrived as plaintext.
            if can_preview_room
                && let Some((_, can_preview)) = event
                    .event_id()
                    .and_then(|id| candidates.get_mut(id.as_str()))
            {
                // Conflicting copies of an event must not widen its visibility.
                *can_preview =
                    Some(can_preview.unwrap_or(true) && is_plaintext_message(&event.kind));
            }
        });
        let mut timeline = project_timeline(events, &redaction_rules(&room));
        timeline.public_receipts = sync_receipts(&room, &joined.ephemeral).await;
        if !candidates.is_empty() {
            // Only alert for messages we can show. Matching the projected row
            // also excludes state events, edits, and encrypted events we cannot decrypt.
            message_alerts.extend(
                timeline
                    .messages
                    .iter()
                    .filter(|message| {
                        message.sender != room.own_user_id().as_str()
                            && !timeline.redactions.contains(&message.id)
                    })
                    .filter_map(|message| {
                        let (kind, can_preview) = candidates.remove(&message.id)?;
                        Some(IncomingMessageAlert {
                            room_id: room_id.to_string(),
                            event_id: message.id.clone(),
                            kind,
                            can_preview: can_preview == Some(true),
                        })
                    }),
            );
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
        timelines,
        read_updates,
        typing_updates,
        message_alerts,
        notification_rules_changed,
    })
}

fn is_plaintext_message(kind: &TimelineEventKind) -> bool {
    matches!(kind, TimelineEventKind::PlainText { event }
        if event.get_field::<String>("type").ok().flatten().as_deref() == Some("m.room.message"))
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

fn updates_room_metadata<T>(event: &Raw<T>, direct: bool) -> bool {
    let kind = event.get_field::<String>("type").ok().flatten();
    matches!(
        kind.as_deref(),
        Some(
            "m.room.create"
                | "m.room.name"
                | "m.room.canonical_alias"
                | "m.room.topic"
                | "m.room.redaction"
                | "m.space.child"
        )
    ) || (direct && kind.as_deref() == Some("m.room.member"))
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::push::Tweak;

    use super::*;

    #[test]
    fn no_excerpt_is_allowed_for_opaque_or_non_message_events() {
        use matrix_sdk::ruma::serde::Raw;
        use serde_json::json;

        let event_kind = |event_type: &str| TimelineEventKind::PlainText {
            event: Raw::from_json_string(json!({"type": event_type}).to_string()).unwrap(),
        };
        assert!(is_plaintext_message(&event_kind("m.room.message")));
        assert!(!is_plaintext_message(&event_kind("m.room.encrypted")));
        assert!(!is_plaintext_message(&event_kind("m.reaction")));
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
