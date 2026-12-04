use std::collections::BTreeSet;

use matrix_sdk::{
    Room,
    ruma::{
        EventId, OwnedUserId,
        events::{
            AnySyncEphemeralRoomEvent,
            receipt::{ReceiptThread, ReceiptType},
        },
        serde::Raw,
    },
};
use matrix_workspace_core::{Message, PublicReadReceipt, member_label};

use crate::message_authors::cached_member_display_name;

const CONVERSATION_SCOPES: [ReceiptThread; 2] = [ReceiptThread::Unthreaded, ReceiptThread::Main];

pub(crate) async fn history_receipts(room: &Room, messages: &[Message]) -> Vec<PublicReadReceipt> {
    if room.direct_targets().is_empty() {
        return Vec::new();
    }
    let mut readers = BTreeSet::new();
    for event_id in messages
        .iter()
        .filter_map(|row| EventId::parse(&row.id).ok())
    {
        for scope in &CONVERSATION_SCOPES {
            if let Ok(receipts) = room
                .load_event_receipts(ReceiptType::Read, scope, &event_id)
                .await
            {
                readers.extend(receipts.into_iter().map(|(reader, _)| reader));
            }
        }
    }
    current_receipts(room, readers).await
}

pub(crate) async fn sync_receipts(
    room: &Room,
    events: &[Raw<AnySyncEphemeralRoomEvent>],
) -> Vec<PublicReadReceipt> {
    if room.direct_targets().is_empty() {
        return Vec::new();
    }
    let readers = events
        .iter()
        .filter_map(|raw| match raw.deserialize().ok()? {
            AnySyncEphemeralRoomEvent::Receipt(event) => Some(event.content),
            _ => None,
        })
        .flatten()
        .filter_map(|(_, mut receipts)| receipts.remove(&ReceiptType::Read))
        .flatten()
        .filter(|(_, receipt)| CONVERSATION_SCOPES.contains(&receipt.thread))
        .map(|(reader, _)| reader)
        .collect();
    current_receipts(room, readers).await
}

async fn current_receipts(room: &Room, readers: BTreeSet<OwnedUserId>) -> Vec<PublicReadReceipt> {
    let mut projected = Vec::new();
    for reader in readers
        .into_iter()
        .filter(|reader| reader != room.own_user_id())
    {
        let mut positions = Vec::with_capacity(CONVERSATION_SCOPES.len());
        for scope in &CONVERSATION_SCOPES {
            if let Ok(Some(position)) = room
                .load_user_receipt(ReceiptType::Read, scope, &reader)
                .await
            {
                positions.push(position);
            }
        }
        // Element publishes main-timeline receipts. Other clients use the
        // unthreaded equivalent. Compare both stored positions so adding an
        // older page or switching another device never adds a second marker.
        let Some((event_id, receipt)) = positions.into_iter().max_by_key(|(_, receipt)| receipt.ts)
        else {
            continue;
        };
        let name = cached_member_display_name(room, reader.as_str()).await;
        projected.push(PublicReadReceipt {
            event_id: event_id.into(),
            reader_label: member_label(reader.as_str(), name.as_deref()),
            reader_id: reader.into(),
            timestamp_millis: receipt.ts.map(|ts| ts.0.into()),
        });
    }
    projected
}
