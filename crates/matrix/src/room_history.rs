use std::{collections::HashSet, time::Duration};

use matrix_sdk::{
    Client, Room,
    deserialized_responses::TimelineEvent,
    room::MessagesOptions,
    ruma::{
        EventId, MilliSecondsSinceUnixEpoch,
        events::{
            AnySyncMessageLikeEvent, AnySyncTimelineEvent,
            room::message::{
                MessageFormat, MessageType, OriginalSyncRoomMessageEvent, Relation,
                TextMessageEventContent, sanitize::remove_plain_reply_fallback,
            },
        },
        room_version_rules::RedactionRules,
    },
    timeout::timeout,
};
use matrix_workspace_core::{
    FormattedMessageBody, MatrixDataSource, Message, MessageEdit, MessageReaction,
    MessageTimestamp, RoomHistoryError, RoomHistoryPage, RoomHistoryRequest, RoomTimeline,
};

use crate::{
    attachment_metadata::read_attachment,
    cached_room_history::CachedRoomHistory,
    matrix_data_source::{CACHE_FALLBACK_DEADLINE, homeserver_unavailable},
    matrix_timestamp::{utc_datetime, utc_minute_label},
    message_authors::apply_timeline_authors,
    public_read_receipts::history_receipts,
    room_directory::joined_room,
};

const HISTORY_PAGE_SIZE: u16 = 30;
const CACHED_RESTORE_LIMIT: usize = 180;
const PAGINATION_DEADLINE: Duration = Duration::from_secs(12);

pub(crate) async fn load_room_history(
    client: Client,
    room_id: String,
    request: RoomHistoryRequest,
) -> Result<RoomHistoryPage, RoomHistoryError> {
    let room = joined_room(&client, &room_id).ok_or(RoomHistoryError::RoomUnavailable)?;
    let (source, events, has_earlier) = match request {
        RoomHistoryRequest::Before(position) => {
            let anchor = EventId::parse(&position).map_err(|_| RoomHistoryError::RequestFailed)?;
            let (source, older) = timeout(
                cached_or_paginated_history(&client, &room, &anchor),
                PAGINATION_DEADLINE,
            )
            .await
            .map_err(|_| RoomHistoryError::RequestFailed)??;
            (source, older.events, older.has_earlier)
        }
        RoomHistoryRequest::Recent | RoomHistoryRequest::Refresh => {
            recent_history(&client, &room, request).await?
        }
    };
    let previous = has_earlier
        .then(|| events.iter().find_map(TimelineEvent::event_id))
        .flatten()
        .map(ToString::to_string);
    let mut timeline = project_timeline(events, &redaction_rules(&room));
    apply_timeline_authors(&room, &mut timeline).await;
    timeline.public_receipts = history_receipts(&room, &timeline.messages).await;
    Ok(RoomHistoryPage {
        source,
        timeline,
        previous,
    })
}

async fn recent_history(
    client: &Client,
    room: &Room,
    request: RoomHistoryRequest,
) -> Result<(MatrixDataSource, Vec<TimelineEvent>, bool), RoomHistoryError> {
    let mut options = MessagesOptions::backward();
    options.limit = HISTORY_PAGE_SIZE.into();
    options.filter.types = Some(vec![
        "m.room.message".into(),
        "m.room.encrypted".into(),
        "m.room.redaction".into(),
        "m.reaction".into(),
    ]);
    let allows_cache = request == RoomHistoryRequest::Recent;
    let result = if allows_cache {
        timeout(room.messages(options), CACHE_FALLBACK_DEADLINE).await
    } else {
        Ok(room.messages(options).await)
    };
    let cached =
        async { CachedRoomHistory::read(client, room.room_id(), None, CACHED_RESTORE_LIMIT).await };
    match result {
        Ok(Ok(page)) => {
            let mut fresh = page.chunk;
            fresh.reverse();
            let has_earlier = page.end.is_some();
            if has_earlier
                && let Some(anchor) = fresh.first().and_then(TimelineEvent::event_id)
                && let Ok(history) = cached.await
                && let Some(overlap) = history
                    .events
                    .iter()
                    .position(|event| event.event_id() == Some(anchor))
            {
                // The first fresh event proves where this contiguous stored
                // range meets the server page. Prefer fresh versions of every
                // event in the overlap, including redactions.
                let mut events = history.events;
                events.truncate(overlap);
                events.append(&mut fresh);
                return Ok((MatrixDataSource::Homeserver, events, history.has_earlier));
            }
            Ok((MatrixDataSource::Homeserver, fresh, has_earlier))
        }
        Ok(Err(error)) if !allows_cache || !homeserver_unavailable(&error) => {
            Err(RoomHistoryError::RequestFailed)
        }
        Ok(Err(_)) | Err(_) => {
            let history = cached.await?;
            Ok((
                MatrixDataSource::DeviceCache,
                history.events,
                history.has_earlier,
            ))
        }
    }
}

async fn cached_or_paginated_history(
    client: &Client,
    room: &Room,
    anchor: &EventId,
) -> Result<(MatrixDataSource, CachedRoomHistory), RoomHistoryError> {
    let load = || {
        CachedRoomHistory::read(
            client,
            room.room_id(),
            Some(anchor),
            HISTORY_PAGE_SIZE.into(),
        )
    };
    let mut history = load().await?;
    if !history.events.is_empty() || !history.has_earlier {
        return Ok((MatrixDataSource::DeviceCache, history));
    }
    let cache = client
        .event_cache()
        .ok_or(RoomHistoryError::RequestFailed)?;
    let (cache, _keep_cache) = cache
        .room(room.room_id())
        .await
        .map_err(|_| RoomHistoryError::RequestFailed)?;
    let paginator = cache.pagination();
    // The SDK might have to read already displayed chunks on its way to the
    // gap. Its writes join adjacent events and apply redactions before we
    // project another page. The caller bounds this walk with a deadline.
    loop {
        let outcome = paginator
            .run_backwards_once(HISTORY_PAGE_SIZE)
            .await
            .map_err(|_| RoomHistoryError::RequestFailed)?;
        history = load().await?;
        if !history.events.is_empty() || !history.has_earlier {
            return Ok((MatrixDataSource::Homeserver, history));
        }
        if outcome.reached_start {
            // The original edge is no longer present in the SDK timeline.
            return Err(RoomHistoryError::RequestFailed);
        }
    }
}

pub(crate) fn redaction_rules(room: &Room) -> RedactionRules {
    room.version()
        .and_then(|version| version.rules())
        .map_or(RedactionRules::V11, |rules| rules.redaction)
}

pub(crate) fn project_timeline(
    events: impl IntoIterator<Item = TimelineEvent>,
    rules: &RedactionRules,
) -> RoomTimeline {
    let mut timeline = RoomTimeline::default();
    let mut seen = HashSet::new();
    for event in events {
        let Ok(AnySyncTimelineEvent::MessageLike(event_data)) = event.raw().deserialize() else {
            continue;
        };
        let message = match event_data {
            AnySyncMessageLikeEvent::RoomRedaction(redaction) => {
                timeline
                    .redactions
                    .extend(redaction.redacts(rules).map(ToString::to_string));
                continue;
            }
            AnySyncMessageLikeEvent::RoomEncrypted(encrypted) => {
                if encrypted.as_original().is_none() {
                    timeline.redactions.push(encrypted.event_id().to_string());
                } else {
                    timeline.has_unavailable_encrypted_events |= event.kind.is_utd();
                }
                continue;
            }
            AnySyncMessageLikeEvent::RoomMessage(message) => message,
            AnySyncMessageLikeEvent::Reaction(reaction) => {
                if let Some(reaction) = reaction.as_original() {
                    timeline.reactions.extend(MessageReaction::new(
                        reaction.event_id.to_string(),
                        reaction.content.relates_to.event_id.to_string(),
                        reaction.sender.to_string(),
                        reaction.content.relates_to.key.clone(),
                    ));
                } else {
                    timeline.redactions.push(reaction.event_id().to_string());
                }
                continue;
            }
            _ => continue,
        };
        let Some(message) = message.as_original() else {
            // The stripped event might have been a replacement rather than a
            // standalone row. Carry its ID without inventing a history row.
            timeline.redactions.push(message.event_id().to_string());
            continue;
        };
        if !seen.insert(message.event_id.clone()) {
            continue;
        }
        if matches!(message.content.relates_to, Some(Relation::Replacement(_))) {
            timeline.edits.extend(read_text_edit(message));
            continue;
        }
        let (reply_target, thread_root, has_reply_fallback) = match &message.content.relates_to {
            Some(Relation::Reply(reply)) => {
                (Some(reply.in_reply_to.event_id.to_string()), None, true)
            }
            Some(Relation::Thread(thread)) => {
                let fallback = thread.in_reply_to.as_ref();
                (
                    fallback
                        .filter(|_| !thread.is_falling_back)
                        .map(|reply| reply.event_id.to_string()),
                    Some(thread.event_id.to_string()),
                    fallback.is_some(),
                )
            }
            _ => (None, None, false),
        };
        let timestamp = event.timestamp.map(message_timestamp).unwrap_or_default();
        let msgtype = &message.content.msgtype;
        let row = |body: &str| {
            Message::new(
                message.event_id.to_string(),
                message.sender.to_string(),
                timestamp,
                body,
            )
            .replying_to(reply_target.clone())
            .in_thread(thread_root.clone())
        };
        if let Some((attachment, _)) = read_attachment(msgtype) {
            timeline
                .messages
                .push(row(attachment.name()).with_attachment(attachment));
            continue;
        }
        let MessageType::Text(text) = msgtype else {
            continue;
        };
        let body = if has_reply_fallback {
            remove_plain_reply_fallback(&text.body)
        } else {
            &text.body
        };
        timeline
            .messages
            .push(row(body).with_formatted_body(formatted_text(text)));
        timeline.edits.extend(
            message
                .unsigned
                .relations
                .replace
                .as_deref()
                .and_then(read_text_edit)
                .filter(|edit| {
                    edit.target_id == message.event_id.as_str()
                        && edit.sender == message.sender.as_str()
                }),
        );
    }
    timeline
}

pub(crate) fn project_message_edit(event: &TimelineEvent) -> Option<MessageEdit> {
    let AnySyncTimelineEvent::MessageLike(AnySyncMessageLikeEvent::RoomMessage(message)) =
        event.raw().deserialize().ok()?
    else {
        return None;
    };
    read_text_edit(message.as_original()?)
}

fn read_text_edit(message: &OriginalSyncRoomMessageEvent) -> Option<MessageEdit> {
    let Some(Relation::Replacement(edit)) = &message.content.relates_to else {
        return None;
    };
    let MessageType::Text(text) = &edit.new_content.msgtype else {
        return None;
    };
    Some(MessageEdit {
        event_id: message.event_id.to_string(),
        target_id: edit.event_id.to_string(),
        sender: message.sender.to_string(),
        origin_millis: u64::from(message.origin_server_ts.0),
        body: text.body.clone(),
        formatted: formatted_text(text),
    })
}

fn formatted_text(text: &TextMessageEventContent) -> Option<FormattedMessageBody> {
    text.formatted
        .as_ref()
        .filter(|formatted| formatted.format == MessageFormat::Html)
        .and_then(|formatted| FormattedMessageBody::from_html(&formatted.body))
}

pub(crate) fn message_timestamp(timestamp: MilliSecondsSinceUnixEpoch) -> MessageTimestamp {
    let millis = u64::from(timestamp.0);
    utc_datetime(millis)
        .map(|time| {
            MessageTimestamp::new(utc_minute_label(time), time.format("%H:%M").to_string())
                .with_calendar_time(millis, time.format("%A, %-d %B %Y").to_string())
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use matrix_sdk::ruma::serde::Raw;
    use serde_json::json;

    fn timeline_event(value: &serde_json::Value) -> TimelineEvent {
        TimelineEvent::from_plaintext(Raw::from_json_string(value.to_string()).unwrap())
    }

    #[test]
    fn projects_an_encrypted_attachment_as_plain_filename_and_size() {
        let event = timeline_event(&json!({
            "type": "m.room.message",
            "event_id": "$synthetic-file",
            "sender": "@alice:example.org",
            "origin_server_ts": 1720000000000_u64,
            "content": {
                "msgtype": "m.file",
                "body": "Some unrelated caption",
                "filename": "../Reports/<draft>\u{202e}.txt",
                "file": {
                    "url": "mxc://example.org/synthetic-ciphertext",
                    "key": {
                        "kty": "oct", "key_ops": ["encrypt", "decrypt"], "alg": "A256CTR",
                        "k": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "ext": true
                    },
                    "iv": "AAAAAAAAAAAAAAAAAAAAAA",
                    "hashes": { "sha256": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" },
                    "v": "v2"
                },
                "info": { "size": 28 }
            }
        }));
        assert!(
            event.raw().deserialize().is_ok(),
            "{:?}",
            event.raw().deserialize().err()
        );
        let timeline = project_timeline([event], &RedactionRules::V11);
        assert_eq!(timeline.messages.len(), 1);
        let message = &timeline.messages[0];
        let file = message.attachment().unwrap();
        assert_eq!(file.name(), ".._Reports_<draft>.txt");
        assert_eq!(file.size(), Some(28));
        assert_eq!(message.body(), file.name());
        assert!(message.formatted_body().is_none());
    }

    #[test]
    fn projects_standalone_and_bundled_text_revisions_without_rows_for_replacements() {
        let revision = json!({
            "type": "m.room.message", "event_id": "$edit", "origin_server_ts": 120,
            "sender": "@alice:example.org", "content": {
                "msgtype": "m.text", "body": "* Compatibility fallback",
                "m.new_content": {
                    "msgtype": "m.text", "body": "Revised text",
                    "format": "org.matrix.custom.html",
                    "formatted_body": "<strong>Revised text</strong><img src=\"https://example.org/image\">",
                },
                "m.relates_to": {"rel_type": "m.replace", "event_id": "$original"},
            },
        });
        let original = json!({
            "type": "m.room.message", "event_id": "$original", "origin_server_ts": 100,
            "sender": "@alice:example.org", "content": {"msgtype": "m.text", "body": "Original text"},
            "unsigned": {"m.relations": {"m.replace": revision.clone()}},
        });
        let mut other_content = revision.clone();
        other_content["event_id"] = json!("$incompatible");
        other_content["content"]["m.new_content"]["msgtype"] = json!("m.emote");
        let projected = project_timeline(
            [timeline_event(&original), timeline_event(&other_content)],
            &RedactionRules::V11,
        );
        assert_eq!(projected.messages.len(), 1);
        assert_eq!(projected.messages[0].body(), "Original text");
        assert_eq!(projected.edits.len(), 1);
        let edit = &projected.edits[0];
        assert_eq!(edit.target_id, "$original");
        assert_eq!(edit.body, "Revised text");
        assert_eq!(
            edit.formatted.as_ref().map(FormattedMessageBody::html),
            Some("<strong>Revised text</strong>")
        );
        let standalone = project_timeline([timeline_event(&revision)], &RedactionRules::V11);
        assert!(standalone.messages.is_empty());
        assert_eq!(standalone.edits, projected.edits);
    }

    #[test]
    fn projects_redaction_targets_across_room_versions_without_inventing_rows() {
        let legacy = json!({
            "type": "m.room.redaction", "event_id": "$redact1", "origin_server_ts": 320,
            "sender": "@alice:example.org", "redacts": "$legacy", "content": {},
        });
        let latest = json!({
            "type": "m.room.redaction", "event_id": "$redact2", "origin_server_ts": 321,
            "sender": "@alice:example.org", "content": {"redacts": "$latest"},
        });
        let redacted = json!({
            "type": "m.room.message", "event_id": "$stripped", "origin_server_ts": 300,
            "sender": "@alice:example.org", "content": {},
            "unsigned": {"redacted_because": latest.clone()},
        });
        let v1 = project_timeline([timeline_event(&legacy)], &RedactionRules::V1);
        assert_eq!(v1.redactions, ["$legacy"]);
        let v11 = project_timeline(
            [timeline_event(&redacted), timeline_event(&latest)],
            &RedactionRules::V11,
        );
        assert_eq!(v11.redactions, ["$stripped", "$latest"]);
        assert!(v11.edits.is_empty());
        assert!(v11.messages.is_empty());
    }

    #[test]
    fn projects_reply_references_without_duplicating_legacy_fallback_quotes() {
        let content = json!({
            "msgtype": "m.text",
            "body": "> <@alice:example.org> Earlier message\n\nSynthetic reply",
            "format": "org.matrix.custom.html",
            "formatted_body": "<mx-reply><blockquote>Earlier message</blockquote></mx-reply><strong>Synthetic reply</strong>",
            "m.relates_to": {"m.in_reply_to": {"event_id": "$original"}},
        });
        let reply = json!({
            "type": "m.room.message", "event_id": "$reply", "origin_server_ts": 500,
            "sender": "@bob:example.org", "content": content,
        });
        let projected = project_timeline([timeline_event(&reply)], &RedactionRules::V11);
        let message = &projected.messages[0];
        assert_eq!(message.reply_to(), Some("$original"));
        assert_eq!(message.body(), "Synthetic reply");
        assert_eq!(
            message.formatted_body().map(FormattedMessageBody::html),
            Some("<strong>Synthetic reply</strong>")
        );
        let mut ordinary = reply;
        ordinary["content"]
            .as_object_mut()
            .unwrap()
            .remove("m.relates_to");
        let projected = project_timeline([timeline_event(&ordinary)], &RedactionRules::V11);
        assert!(
            projected.messages[0]
                .body()
                .starts_with("> <@alice:example.org>")
        );
    }

    #[test]
    fn projects_matrix_annotations_with_a_bounded_visible_key() {
        let reaction = json!({
            "type": "m.reaction", "event_id": "$reaction", "origin_server_ts": 500,
            "sender": "@bob:example.org", "content": {
                "m.relates_to": {"event_id": "$message", "rel_type": "m.annotation", "key": "👍"},
            },
        });
        let mut unsupported = reaction.clone();
        unsupported["event_id"] = json!("$unsupported");
        unsupported["content"]["m.relates_to"]["key"] = json!("👍\u{202e}");
        let projected = project_timeline(
            [timeline_event(&reaction), timeline_event(&unsupported)],
            &RedactionRules::V11,
        );
        assert!(projected.messages.is_empty());
        assert_eq!(projected.reactions.len(), 1);
        assert_eq!(projected.reactions[0].target_id, "$message");
        assert_eq!(projected.reactions[0].key, "👍");
    }
}
