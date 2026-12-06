use std::{collections::HashMap, time::Duration};

use matrix_sdk::{
    deserialized_responses::TimelineEvent,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedEventId, OwnedUserId, UserId,
        events::rtc::{
            decline::RtcDeclineEventContent,
            notification::{NotificationType, RtcNotificationEventContent},
        },
    },
};
use matrix_workspace_core::{IncomingCallAlert, MessageAlertKind};

const MAX_RING_AGE: Duration = Duration::from_secs(120);

/// Uses Matrix push decisions to identify current, targeted invitations.
/// Declines from another device can arrive without a push decision.
pub(crate) fn incoming_call_alerts(
    room_id: &str,
    own_user: &UserId,
    events: &[TimelineEvent],
    candidates: &HashMap<String, MessageAlertKind>,
    now: MilliSecondsSinceUnixEpoch,
) -> Vec<IncomingCallAlert> {
    let declined = events
        .iter()
        .filter_map(|event| decline_target(event, own_user))
        .collect::<std::collections::HashSet<_>>();
    let rings = events.iter().filter_map(|event| {
        let id = event.event_id()?;
        let kind = *candidates.get(id.as_str())?;
        if declined.contains(id) {
            return None;
        }
        let expiry = ring_expiry(event, own_user, kind, now)?;
        Some(IncomingCallAlert::Ring {
            room_id: room_id.to_owned(),
            event_id: id.to_string(),
            expires_at_millis: expiry.get().into(),
        })
    });
    let cancellations = declined.iter().map(|event_id| IncomingCallAlert::End {
        event_id: event_id.to_string(),
    });
    cancellations.chain(rings).collect()
}

fn decline_target(event: &TimelineEvent, own_user: &UserId) -> Option<OwnedEventId> {
    let raw = event.raw();
    if !matches!(
        raw.get_field::<String>("type").ok().flatten().as_deref(),
        Some("m.rtc.decline" | "org.matrix.msc4310.rtc.decline")
    ) || raw
        .get_field::<OwnedUserId>("sender")
        .ok()
        .flatten()?
        .as_str()
        != own_user.as_str()
    {
        return None;
    }
    let content = raw
        .get_field::<RtcDeclineEventContent>("content")
        .ok()
        .flatten()?;
    Some(content.relates_to.event_id)
}

fn ring_expiry(
    event: &TimelineEvent,
    own_user: &UserId,
    kind: MessageAlertKind,
    now: MilliSecondsSinceUnixEpoch,
) -> Option<MilliSecondsSinceUnixEpoch> {
    let raw = event.raw();
    if !matches!(
        raw.get_field::<String>("type").ok().flatten().as_deref(),
        Some("m.rtc.notification" | "org.matrix.msc4075.rtc.notification")
    ) || raw
        .get_field::<OwnedUserId>("sender")
        .ok()
        .flatten()?
        .as_str()
        == own_user.as_str()
    {
        return None;
    }
    let mut content = raw
        .get_field::<RtcNotificationEventContent>("content")
        .ok()
        .flatten()?;
    content.lifetime = content.lifetime.min(MAX_RING_AGE);
    let expiry = content.expiration_ts(event.timestamp?, None);
    (matches!(content.notification_type, NotificationType::Ring)
        && expiry > now
        && content.mentions.is_some_and(|mentions| {
            mentions.user_ids.contains(own_user)
                || (mentions.room && kind == MessageAlertKind::MentionOrDirectMessage)
        }))
    .then_some(expiry)
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{serde::Raw, user_id};
    use serde_json::json;

    use super::*;

    const TIMESTAMP_MS: u64 = 1_800_000_000_000;

    fn timestamp() -> MilliSecondsSinceUnixEpoch {
        MilliSecondsSinceUnixEpoch(TIMESTAMP_MS.try_into().unwrap())
    }

    fn timeline(value: serde_json::Value) -> TimelineEvent {
        TimelineEvent::from_plaintext_with_max_timestamp(
            Raw::from_json_string(value.to_string()).unwrap(),
            timestamp(),
        )
    }

    #[test]
    fn rings_only_for_a_current_targeted_call_with_a_push_decision() {
        let own_user = user_id!("@local:example.test");
        let timestamp = timestamp();
        let event = |mentions: &str, typ: &str, lifetime: u32| {
            timeline(json!({
                "event_id": "$ring",
                "type": "m.rtc.notification",
                "sender": "@remote:example.test",
                "origin_server_ts": timestamp,
                "content": {
                    "sender_ts": timestamp,
                    "lifetime": lifetime,
                    "notification_type": typ,
                    "m.mentions": { "user_ids": [mentions] }
                }
            }))
        };
        let candidates =
            HashMap::from([("$ring".into(), MessageAlertKind::MentionOrDirectMessage)]);
        let incoming = event(own_user.as_str(), "ring", 60_000);
        assert_eq!(incoming.event_id().unwrap().as_str(), "$ring");
        assert_eq!(incoming.timestamp, Some(timestamp));
        let content = incoming
            .raw()
            .get_field::<RtcNotificationEventContent>("content")
            .unwrap()
            .unwrap();
        assert!(matches!(content.notification_type, NotificationType::Ring));
        assert!(content.expiration_ts(timestamp, None) > timestamp);
        assert!(content.mentions.unwrap().user_ids.contains(own_user));
        let room = "!room:example.test";
        assert_eq!(
            incoming_call_alerts(
                room,
                own_user,
                std::slice::from_ref(&incoming),
                &candidates,
                timestamp
            ),
            vec![IncomingCallAlert::Ring {
                room_id: room.into(),
                event_id: "$ring".into(),
                expires_at_millis: TIMESTAMP_MS + 60_000,
            }]
        );
        assert!(
            incoming_call_alerts(
                room,
                own_user,
                std::slice::from_ref(&incoming),
                &HashMap::new(),
                timestamp
            )
            .is_empty()
        );
        for excluded in [
            event("@elsewhere:example.test", "ring", 60_000),
            event(own_user.as_str(), "notification", 60_000),
            event(own_user.as_str(), "ring", 0),
        ] {
            assert!(
                incoming_call_alerts(room, own_user, &[excluded], &candidates, timestamp)
                    .is_empty()
            );
        }
        let decline = timeline(json!({
            "event_id": "$decline",
            "type": "org.matrix.msc4310.rtc.decline",
            "sender": own_user,
            "origin_server_ts": timestamp,
            "content": { "m.relates_to": { "rel_type": "m.reference", "event_id": "$ring" } }
        }));
        let ended = vec![IncomingCallAlert::End {
            event_id: "$ring".into(),
        }];
        assert_eq!(
            incoming_call_alerts(
                room,
                own_user,
                std::slice::from_ref(&decline),
                &HashMap::new(),
                timestamp
            ),
            ended
        );
        assert_eq!(
            incoming_call_alerts(room, own_user, &[incoming, decline], &candidates, timestamp),
            ended
        );
    }
}
