use std::collections::{BTreeMap, HashMap, HashSet};

use crate::{
    Message, MessageEdit, MessageReaction, PublicReadReceipt, ReactionSummary, RoomTimeline,
};

/// Loaded conversation rows and replacements whose original event has yet to arrive.
#[derive(Default)]
pub struct ConversationTimeline {
    messages: Vec<Message>,
    pending_edits: HashMap<String, Vec<MessageEdit>>,
    reactions: HashMap<String, Vec<MessageReaction>>,
    public_receipts: BTreeMap<String, PublicReadReceipt>,
    redacted_events: HashSet<String>,
    has_unavailable_encrypted_events: bool,
}

impl ConversationTimeline {
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn is_event_redacted(&self, event_id: &str) -> bool {
        self.redacted_events.contains(event_id)
    }

    /// Apply changes observed while this message was outside the loaded timeline.
    pub fn reconcile_unloaded_message(&self, mut message: Message) -> Message {
        let redacted = self.is_event_redacted(&message.id);
        let edits = self
            .pending_edits
            .get(&message.id)
            .into_iter()
            .flatten()
            .cloned();
        apply_message_state(&mut message, redacted, edits);
        message
    }

    pub fn has_unavailable_encrypted_events(&self) -> bool {
        self.has_unavailable_encrypted_events
    }

    pub fn has_reactions(&self, target: &str) -> bool {
        self.reactions.contains_key(target)
    }

    pub fn public_readers_by_event(&self) -> HashMap<&str, Vec<&str>> {
        let mut readers_by_event = HashMap::<_, Vec<_>>::new();
        // The canonical map is ordered by reader ID, which also orders each label list.
        for receipt in self.public_receipts.values() {
            readers_by_event
                .entry(receipt.event_id.as_str())
                .or_default()
                .push(receipt.reader_label.as_str());
        }
        readers_by_event
    }

    pub fn reaction_summaries(&self, target: &str, viewer: &str) -> Vec<ReactionSummary> {
        let Some(reactions) = self.reactions.get(target) else {
            return Vec::new();
        };
        let mut senders_by_key = BTreeMap::<&str, BTreeMap<&str, &str>>::new();
        for reaction in reactions {
            senders_by_key
                .entry(&reaction.key)
                .or_default()
                .insert(&reaction.sender, reaction.reactor_label());
        }
        senders_by_key
            .into_iter()
            .map(|(key, senders)| ReactionSummary {
                key: key.to_owned(),
                selected: senders.contains_key(viewer),
                reactors: senders.into_values().map(str::to_owned).collect(),
            })
            .collect()
    }

    pub fn reaction_ids(&self, target: &str, key: &str, sender: &str) -> Vec<String> {
        self.reactions_from(target, key, sender)
            .map(|reaction| reaction.event_id.clone())
            .collect()
    }

    pub fn has_reaction_from(&self, target: &str, key: &str, sender: &str) -> bool {
        self.reactions_from(target, key, sender).next().is_some()
    }

    fn reactions_from<'a>(
        &'a self,
        target: &str,
        key: &'a str,
        sender: &'a str,
    ) -> impl Iterator<Item = &'a MessageReaction> {
        self.reactions
            .get(target)
            .into_iter()
            .flatten()
            .filter(move |reaction| reaction.key == key && reaction.sender == sender)
    }

    pub fn append(&mut self, incoming: RoomTimeline) -> bool {
        let (messages, changed) = self.reconcile(incoming, false);
        let added = !messages.is_empty();
        self.messages.extend(messages);
        added || changed
    }

    pub fn prepend(&mut self, incoming: RoomTimeline) -> usize {
        let (mut messages, _) = self.reconcile(incoming, true);
        let added = messages.len();
        if added != 0 {
            messages.append(&mut self.messages);
            self.messages = messages;
        }
        added
    }

    pub fn apply_edit(&mut self, edit: MessageEdit) -> bool {
        if self.redacted_events.contains(&edit.target_id)
            || self.redacted_events.contains(&edit.event_id)
        {
            return false;
        }
        if let Some(message) = self
            .messages
            .iter_mut()
            .find(|message| message.id == edit.target_id)
        {
            return message.apply_edit(edit);
        }
        // The original establishes the author. Keep the candidate revisions
        // while it is unloaded so a later redaction can reveal the previous one.
        let edits = self
            .pending_edits
            .entry(edit.target_id.clone())
            .or_default();
        if !edits
            .iter()
            .any(|current| current.event_id == edit.event_id)
        {
            edits.push(edit);
        }
        false
    }

    pub fn apply_redaction(&mut self, target: String) -> bool {
        if !self.redacted_events.insert(target.clone()) {
            return false;
        }
        self.pending_edits.remove(&target);
        self.pending_edits.retain(|_, edits| {
            edits.retain(|edit| edit.event_id != target);
            !edits.is_empty()
        });
        let mut reactions_changed = self.reactions.remove(&target).is_some();
        self.reactions.retain(|_, reactions| {
            let before = reactions.len();
            reactions.retain(|reaction| reaction.event_id != target);
            reactions_changed |= reactions.len() != before;
            !reactions.is_empty()
        });
        if let Some(message) = self
            .messages
            .iter_mut()
            .find(|message| message.id == target)
        {
            return message.redact() || reactions_changed;
        }
        self.messages
            .iter_mut()
            .any(|message| message.redact_edit(&target))
            || reactions_changed
    }

    fn apply_reaction(&mut self, reaction: MessageReaction) -> bool {
        if self.redacted_events.contains(&reaction.target_id)
            || self.redacted_events.contains(&reaction.event_id)
        {
            return false;
        }
        let reactions = self
            .reactions
            .entry(reaction.target_id.clone())
            .or_default();
        if reactions
            .iter()
            .any(|current| current.event_id == reaction.event_id)
        {
            return false;
        }
        reactions.push(reaction);
        true
    }

    fn reconcile(&mut self, incoming: RoomTimeline, older_page: bool) -> (Vec<Message>, bool) {
        let mut changed =
            !self.has_unavailable_encrypted_events && incoming.has_unavailable_encrypted_events;
        self.has_unavailable_encrypted_events |= incoming.has_unavailable_encrypted_events;
        for target in incoming.redactions {
            changed |= self.apply_redaction(target);
        }
        for edit in incoming.edits {
            changed |= self.apply_edit(edit);
        }
        for reaction in incoming.reactions {
            changed |= self.apply_reaction(reaction);
        }
        for receipt in incoming.public_receipts {
            if self
                .public_receipts
                .get(&receipt.reader_id)
                .is_some_and(|current| {
                    current == &receipt
                        || older_page
                        || current
                            .timestamp_millis
                            .zip(receipt.timestamp_millis)
                            .is_some_and(|(current, incoming)| current > incoming)
                })
            {
                continue;
            }
            self.public_receipts
                .insert(receipt.reader_id.clone(), receipt);
            changed = true;
        }
        let mut messages = incoming.messages;
        if !messages.is_empty() {
            let existing_ids = self
                .messages
                .iter()
                .map(|message| message.id.as_str())
                .collect::<HashSet<_>>();
            let mut incoming_ids = HashSet::new();
            messages.retain(|message| {
                !existing_ids.contains(message.id.as_str())
                    && incoming_ids.insert(message.id.clone())
            });
        }
        for message in &mut messages {
            let redacted = self.is_event_redacted(&message.id);
            let edits = if redacted {
                None
            } else {
                self.pending_edits.remove(&message.id)
            };
            apply_message_state(message, redacted, edits.into_iter().flatten());
        }
        (messages, changed)
    }
}

fn apply_message_state(
    message: &mut Message,
    redacted: bool,
    edits: impl Iterator<Item = MessageEdit>,
) {
    if redacted {
        message.redact();
    } else {
        for edit in edits {
            message.apply_edit(edit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENDER: &str = "@alice:example.org";

    fn original() -> Message {
        Message::new("$original", SENDER, "09:12", "Original fixture message")
    }

    fn revision(event_id: &str, sender: &str, origin_millis: u64) -> MessageEdit {
        MessageEdit {
            event_id: event_id.into(),
            target_id: "$original".into(),
            sender: sender.into(),
            origin_millis,
            body: format!("Revision {event_id}"),
            formatted: None,
        }
    }

    #[test]
    fn keeps_only_the_latest_public_receipt_for_each_reader_when_loading_history() {
        let reader = "@bob:example.org";
        let page_with_receipt = |event_id: &str, timestamp| RoomTimeline {
            public_receipts: vec![PublicReadReceipt {
                event_id: event_id.into(),
                reader_id: reader.into(),
                reader_label: "Bob".into(),
                timestamp_millis: Some(timestamp),
            }],
            ..RoomTimeline::default()
        };
        let mut timeline = ConversationTimeline::default();
        assert!(timeline.append(page_with_receipt("$first", 1)));
        assert!(timeline.append(page_with_receipt("$second", 2)));
        assert!(!timeline.append(page_with_receipt("$second", 2)));
        assert!(!timeline.append(page_with_receipt("$first", 1)));
        timeline.prepend(page_with_receipt("$first", 1));

        let readers = timeline.public_readers_by_event();
        assert!(!readers.contains_key("$first"));
        assert_eq!(readers["$second"], ["Bob"]);
    }

    #[test]
    fn groups_readers_by_event_in_reader_id_order() {
        let mut timeline = ConversationTimeline::default();
        let receipts = [
            ("$first", "@bob:example.org", "Bob"),
            ("$second", "@carol:example.org", "Carol"),
            ("$first", "@alice:example.org", "Alice"),
        ];
        timeline.append(RoomTimeline {
            public_receipts: receipts
                .into_iter()
                .map(|(event_id, reader_id, reader_label)| PublicReadReceipt {
                    event_id: event_id.into(),
                    reader_id: reader_id.into(),
                    reader_label: reader_label.into(),
                    timestamp_millis: None,
                })
                .collect(),
            ..RoomTimeline::default()
        });

        let readers = timeline.public_readers_by_event();
        assert_eq!(readers["$first"], ["Alice", "Bob"]);
        assert_eq!(readers["$second"], ["Carol"]);
    }

    #[test]
    fn edits_apply_to_an_original_from_an_older_page_and_preserve_its_row() {
        let mut timeline = ConversationTimeline::default();
        let newer = Message::new("$later", SENDER, "09:15", "Another message");
        timeline.append(RoomTimeline {
            messages: vec![newer],
            edits: vec![
                revision("$abc", SENDER, 12),
                revision("$foreign", "@bob:example.org", 99),
                revision("$xyz", SENDER, 12),
                revision("$old", SENDER, 8),
            ],
            ..RoomTimeline::default()
        });
        assert_eq!(timeline.messages().len(), 1);
        assert_eq!(
            timeline.prepend(RoomTimeline {
                messages: vec![original()],
                ..RoomTimeline::default()
            }),
            1
        );
        let messages = timeline.messages();
        assert_eq!(messages[0].id, "$original");
        assert_eq!(messages[0].timestamp.full(), "09:12");
        assert_eq!(messages[0].body(), "Revision $xyz");
        assert!(messages[0].is_edited());
        assert_eq!(messages[1].id, "$later");
        assert!(!timeline.apply_edit(revision("$foreign", "@bob:example.org", 120)));
        assert!(!timeline.apply_edit(revision("$xyz", SENDER, 12)));
        assert!(timeline.apply_edit(revision("$new", SENDER, 14)));
        assert_eq!(timeline.messages()[0].body(), "Revision $new");
    }

    #[test]
    fn a_redaction_before_the_original_prevents_older_pages_from_showing_removed_content() {
        let mut timeline = ConversationTimeline::default();
        let edit = revision("$later-edit", SENDER, 2);
        timeline.append(RoomTimeline {
            edits: vec![edit.clone()],
            redactions: vec!["$original".into()],
            ..RoomTimeline::default()
        });
        let formatted = original().with_formatted_body(crate::FormattedMessageBody::from_html(
            "<p>Formatted original</p>",
        ));
        assert_eq!(
            timeline.prepend(RoomTimeline {
                messages: vec![formatted],
                edits: vec![edit],
                ..RoomTimeline::default()
            }),
            1
        );
        let message = &timeline.messages()[0];
        assert!(message.is_redacted());
        assert!(!message.is_edited());
        assert!(message.body().is_empty());
        assert!(message.formatted_body().is_none());
        assert!(!timeline.apply_edit(revision("$newer", SENDER, 3)));
    }

    #[test]
    fn redacting_the_latest_edit_reveals_the_previous_valid_revision() {
        let mut timeline = ConversationTimeline::default();
        timeline.append(RoomTimeline {
            messages: vec![original()],
            edits: vec![
                revision("$first", SENDER, 2),
                revision("$second", SENDER, 3),
            ],
            ..RoomTimeline::default()
        });
        assert_eq!(timeline.messages()[0].body(), "Revision $second");
        assert!(timeline.apply_redaction("$second".into()));
        assert_eq!(timeline.messages()[0].body(), "Revision $first");
        assert!(!timeline.apply_edit(revision("$second", SENDER, 3)));
        assert!(timeline.apply_redaction("$first".into()));
        assert_eq!(timeline.messages()[0].body(), "Original fixture message");
        assert!(timeline.apply_redaction("$original".into()));
        assert!(timeline.messages()[0].is_redacted());
        assert_eq!(timeline.messages()[0].id, "$original");
    }

    #[test]
    fn reactions_before_the_original_count_each_sender_and_respect_redactions() {
        let reaction = |event: &str, sender: &str| {
            MessageReaction::new(event.into(), "$original".into(), sender.into(), "👍".into())
                .unwrap()
        };
        let mut timeline = ConversationTimeline::default();
        let duplicate = reaction("$same", SENDER);
        let peer = "@bob:example.org";
        timeline.append(RoomTimeline {
            reactions: vec![
                duplicate.clone(),
                duplicate,
                reaction("$second-device", SENDER),
                reaction("$peer", peer),
            ],
            ..RoomTimeline::default()
        });
        assert_eq!(
            timeline.prepend(RoomTimeline {
                messages: vec![original()],
                ..RoomTimeline::default()
            }),
            1
        );
        assert_eq!(
            timeline.reaction_summaries("$original", SENDER),
            [ReactionSummary {
                key: "👍".into(),
                selected: true,
                reactors: vec!["alice".into(), "bob".into()],
            }]
        );
        assert_eq!(
            timeline.reaction_ids("$original", "👍", SENDER),
            ["$same", "$second-device"]
        );
        assert!(timeline.apply_redaction("$same".into()));
        assert_eq!(
            timeline.reaction_summaries("$original", SENDER)[0].count(),
            2
        );
        assert!(timeline.apply_redaction("$second-device".into()));
        assert_eq!(
            timeline.reaction_summaries("$original", SENDER),
            [ReactionSummary {
                key: "👍".into(),
                selected: false,
                reactors: vec!["bob".into()],
            }]
        );
        assert!(timeline.apply_redaction("$original".into()));
        assert!(!timeline.append(RoomTimeline {
            reactions: vec![reaction("$late", peer)],
            ..RoomTimeline::default()
        }));
        assert!(!timeline.has_reactions("$original"));
    }
}
