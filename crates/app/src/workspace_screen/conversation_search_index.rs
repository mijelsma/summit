use std::collections::HashMap;

use matrix_workspace_core::{MemberAvatar, Room, RoomKind};

use crate::presentation::conversation_label;

pub(super) struct ConversationSearchIndex {
    choices: Vec<ConversationChoice>,
    matches: Vec<(usize, usize)>,
}

pub(super) struct ConversationChoice {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: RoomKind,
    pub(super) avatar: Option<MemberAvatar>,
    normalized_name: String,
    identifiers: String,
    locations: Vec<Location>,
}

struct Location {
    path: String,
    context: String,
}

impl ConversationSearchIndex {
    pub(super) fn new<'a>(
        rooms: impl Iterator<Item = &'a Room>,
        mut paths: HashMap<&str, Vec<String>>,
    ) -> Self {
        let rows: Vec<_> = rooms
            .map(|room| {
                let paths = match room.kind {
                    RoomKind::Channel => paths.remove(room.id.as_str()),
                    _ => None,
                }
                .unwrap_or_else(|| vec![String::new()]);
                (room, conversation_label(room), paths)
            })
            .collect();
        let mut names = HashMap::new();
        let mut aliases = HashMap::new();
        for (room, name, paths) in &rows {
            let places = names
                .entry(name.to_lowercase())
                .or_insert_with(HashMap::new);
            for path in paths {
                *places.entry(path.to_lowercase()).or_insert(0) += 1;
            }
            if let Some(alias) = room.canonical_alias() {
                *aliases.entry(alias).or_insert(0) += 1;
            }
        }
        let choices: Vec<_> = rows
            .into_iter()
            .map(|(room, name, paths)| {
                let occurrences = &names[&name.to_lowercase()];
                let identifier = room
                    .canonical_alias()
                    .filter(|alias| aliases.get(alias) == Some(&1))
                    .unwrap_or(&room.id);
                let locations = paths
                    .into_iter()
                    .map(|path| {
                        let normalized_path = path.to_lowercase();
                        let duplicate = occurrences[&normalized_path] > 1;
                        let context = match (path.is_empty(), duplicate) {
                            (true, true) => identifier.to_owned(),
                            (false, true) => format!("{path} · {identifier}"),
                            (_, false) => path,
                        };
                        Location {
                            path: normalized_path,
                            context,
                        }
                    })
                    .collect();
                ConversationChoice {
                    id: room.id.clone(),
                    name,
                    kind: room.kind,
                    avatar: room.direct_peer_avatar().cloned(),
                    normalized_name: room.name.to_lowercase(),
                    identifiers: format!(
                        "{} {}",
                        room.canonical_alias().unwrap_or_default(),
                        room.id
                    )
                    .to_lowercase(),
                    locations,
                }
            })
            .collect();
        let matches = (0..choices.len()).map(|index| (index, 0)).collect();
        Self { choices, matches }
    }

    pub(super) fn len(&self) -> usize {
        self.matches.len()
    }

    pub(super) fn has_choices(&self) -> bool {
        !self.choices.is_empty()
    }

    pub(super) fn result(&self, row: usize) -> Option<(&ConversationChoice, &str)> {
        let (choice, location) = *self.matches.get(row)?;
        let choice = &self.choices[choice];
        Some((choice, &choice.locations[location].context))
    }

    pub(super) fn filter(&mut self, query: &str) {
        let normalized = query.to_lowercase();
        let words: Vec<_> = normalized
            .split_whitespace()
            .map(|word| word.trim_matches(['#', '/', '›']))
            .filter(|word| !word.is_empty())
            .collect();
        self.matches = self
            .choices
            .iter()
            .enumerate()
            .filter_map(|(index, choice)| {
                let location = choice.locations.iter().position(|location| {
                    words.iter().all(|word| {
                        choice.normalized_name.contains(word)
                            || choice.identifiers.contains(word)
                            || location.path.contains(word)
                    })
                })?;
                Some((index, location))
            })
            .collect();
        let prefix = normalized.trim().trim_start_matches('#').trim();
        self.matches
            .sort_by_key(|(index, _)| !self.choices[*index].normalized_name.starts_with(prefix));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_all_space_paths_without_repeating_the_room() {
        let rooms = [
            Room::new("!ops:example.org", "Algemeen", "", 0, vec![]),
            Room::new("!prod:example.org", "Algemeen", "", 0, vec![]),
        ];
        let mut index = ConversationSearchIndex::new(
            rooms.iter(),
            HashMap::from([
                (
                    "!ops:example.org",
                    vec!["Operations / On-call".into(), "Support".into()],
                ),
                ("!prod:example.org", vec!["Product".into()]),
            ]),
        );
        assert_eq!(index.len(), 2);
        assert_eq!(index.result(0).unwrap().1, "Operations / On-call");
        assert_eq!(index.result(1).unwrap().1, "Product");
        for (query, expected) in [
            ("#algemeen support", "Support"),
            ("Operations / on-CALL algemeen", "Operations / On-call"),
        ] {
            index.filter(query);
            assert_eq!(index.len(), 1);
            let (room, path) = index.result(0).unwrap();
            assert_eq!(room.id, "!ops:example.org");
            assert_eq!(path, expected);
        }
        index.filter("product support algemeen");
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn falls_back_to_a_unique_alias_or_room_id_for_equal_paths() {
        let room = |id, alias: Option<&str>| {
            Room::new(id, "Algemeen", "", 0, vec![]).with_canonical_alias(alias.map(str::to_owned))
        };
        let rooms = [
            room("!one:example.org", Some("#product:example.org")),
            room("!two:example.org", None),
        ];
        let mut index = ConversationSearchIndex::new(rooms.iter(), HashMap::new());
        assert_eq!(index.result(0).unwrap().1, "#product:example.org");
        assert_eq!(index.result(1).unwrap().1, "!two:example.org");
        index.filter("#product:EXAMPLE.org");
        assert_eq!(index.len(), 1);
        assert_eq!(index.result(0).unwrap().0.id, "!one:example.org");
    }
}
