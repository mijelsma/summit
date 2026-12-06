use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui_kit::Context;
use matrix_workspace_core::{MatrixSpace, Room, RoomKind};

use super::WorkspaceScreen;
use crate::design::components::{SidebarChannelRow, SidebarSpaces};

#[derive(Default)]
pub(super) struct SpaceNavigation {
    joined: Vec<MatrixSpace>,
    entries: Vec<SpaceEntry>,
    collapsed: HashSet<String>,
}

struct SpaceEntry {
    id: String,
    parent: Option<usize>,
    depth: usize,
    kind: SpaceEntryKind,
}

enum SpaceEntryKind {
    Space { name: String },
    Channel,
}

impl SpaceNavigation {
    pub(super) fn reconcile(&mut self, joined: Vec<MatrixSpace>) {
        let spaces: HashMap<_, _> = joined
            .iter()
            .map(|space| (space.id.as_str(), space))
            .collect();
        let children: HashSet<_> = joined
            .iter()
            .flat_map(|space| space.child_ids.iter().map(String::as_str))
            .collect();
        self.collapsed.retain(|id| spaces.contains_key(id.as_str()));
        self.entries.clear();

        // A Space can have multiple parents or be part of a cycle. Give each
        // Space one location while retaining every ordered link to a room.
        let mut visited = HashSet::new();
        let roots = joined
            .iter()
            .filter(|space| !children.contains(space.id.as_str()))
            .chain(&joined);
        for root in roots {
            let mut pending = vec![(root.id.as_str(), None::<usize>)];
            while let Some((id, parent)) = pending.pop() {
                let depth = parent.map_or(0, |index| self.entries[index].depth + 1);
                let kind = if let Some(space) = spaces.get(id) {
                    if !visited.insert(id) {
                        continue;
                    }
                    let index = self.entries.len();
                    pending.extend(
                        space
                            .child_ids
                            .iter()
                            .rev()
                            .map(|child| (child.as_str(), Some(index))),
                    );
                    SpaceEntryKind::Space {
                        name: space.name.clone(),
                    }
                } else {
                    SpaceEntryKind::Channel
                };
                self.entries.push(SpaceEntry {
                    id: id.into(),
                    parent,
                    depth,
                    kind,
                });
            }
        }
        self.joined = joined;
    }

    pub(super) fn reveal_room(&mut self, room: &Room) {
        if room.kind != RoomKind::Channel {
            return;
        }
        let mut first_path = None;
        for entry in self
            .entries
            .iter()
            .filter(|entry| matches!(entry.kind, SpaceEntryKind::Channel) && entry.id == room.id)
        {
            let hidden_by: Vec<_> = Self::ancestors(&self.entries, entry)
                .map(|parent| &parent.id)
                .filter(|id| self.collapsed.contains(*id))
                .collect();
            if hidden_by.is_empty() {
                return;
            }
            first_path.get_or_insert(hidden_by);
        }
        for id in first_path.into_iter().flatten() {
            self.collapsed.remove(id);
        }
    }

    fn ancestors<'a>(
        entries: &'a [SpaceEntry],
        entry: &SpaceEntry,
    ) -> impl Iterator<Item = &'a SpaceEntry> {
        std::iter::successors(entry.parent, |index| entries[*index].parent)
            .map(|index| &entries[index])
    }

    pub(super) fn channel_paths(&self) -> HashMap<&str, Vec<String>> {
        let mut paths: HashMap<&str, Vec<String>> = HashMap::new();
        for entry in &self.entries {
            if !matches!(entry.kind, SpaceEntryKind::Channel) {
                continue;
            }
            let mut names: Vec<_> = Self::ancestors(&self.entries, entry)
                .filter_map(|parent| match &parent.kind {
                    SpaceEntryKind::Space { name } => Some(name.as_str()),
                    SpaceEntryKind::Channel => None,
                })
                .collect();
            names.reverse();
            let path = names.join(" / ");
            let room_paths = paths.entry(&entry.id).or_default();
            if !room_paths.contains(&path) {
                room_paths.push(path);
            }
        }
        self.add_alternate_paths(&mut paths);
        paths
    }

    fn add_alternate_paths<'a>(&'a self, paths: &mut HashMap<&'a str, Vec<String>>) {
        const MAX_PATHS_PER_ROOM: usize = 32;
        const MAX_ALTERNATE_EDGES: usize = 25_000;
        const MAX_ALTERNATE_DEPTH: usize = 64;

        let spaces: HashMap<_, _> = self
            .joined
            .iter()
            .map(|space| (space.id.as_str(), space))
            .collect();
        let mut edges = 0;
        let mut seen_parents = HashSet::new();
        let has_shared_space = self.joined.iter().any(|space| {
            space
                .child_ids
                .iter()
                .any(|id| spaces.contains_key(id.as_str()) && !seen_parents.insert(id))
        });
        if !has_shared_space {
            return;
        }

        // The sidebar supplies at least one path to every listed channel.
        // Bound alternate exploration even when a server supplies a dense graph.
        for entry in self.entries.iter().filter(|entry| entry.parent.is_none()) {
            let root = spaces[entry.id.as_str()];
            let mut trail = vec![root];
            let mut stack = vec![root.child_ids.iter()];
            while let Some(children) = stack.last_mut() {
                let Some(child) = children.next() else {
                    stack.pop();
                    trail.pop();
                    continue;
                };
                edges += 1;
                if edges > MAX_ALTERNATE_EDGES {
                    return;
                }
                if let Some(&space) = spaces.get(child.as_str()) {
                    if trail.len() < MAX_ALTERNATE_DEPTH
                        && !trail.iter().any(|ancestor| ancestor.id == space.id)
                    {
                        trail.push(space);
                        stack.push(space.child_ids.iter());
                    }
                } else if let Some(room_paths) = paths.get_mut(child.as_str())
                    && room_paths.len() < MAX_PATHS_PER_ROOM
                {
                    let names: Vec<_> = trail.iter().map(|space| space.name.as_str()).collect();
                    let path = names.join(" / ");
                    if !room_paths.contains(&path) {
                        room_paths.push(path);
                    }
                }
            }
        }
    }

    fn toggle(&mut self, id: &str) {
        if self
            .entries
            .iter()
            .any(|entry| entry.id == id && matches!(entry.kind, SpaceEntryKind::Space { .. }))
            && !self.collapsed.remove(id)
        {
            self.collapsed.insert(id.to_owned());
        }
    }

    fn channel_rows(&self, rooms: &[Room]) -> Vec<SidebarChannelRow> {
        let channels: HashMap<_, _> = rooms
            .iter()
            .filter(|room| room.kind == RoomKind::Channel)
            .map(|room| (room.id.as_str(), room))
            .collect();
        let mut parents_with_children = HashSet::new();
        let mut grouped_channels = HashSet::new();
        for entry in &self.entries {
            match entry.kind {
                SpaceEntryKind::Space { .. } => {}
                SpaceEntryKind::Channel if channels.contains_key(entry.id.as_str()) => {
                    grouped_channels.insert(entry.id.as_str());
                }
                SpaceEntryKind::Channel => continue,
            }
            parents_with_children.extend(entry.parent);
        }

        let mut rows = Vec::new();
        let mut show_children = Vec::with_capacity(self.entries.len());
        for (index, entry) in self.entries.iter().enumerate() {
            let visible = entry.parent.is_none_or(|parent| show_children[parent]);
            let expanded = !self.collapsed.contains(&entry.id);
            show_children.push(visible && expanded);
            if !visible {
                continue;
            }
            match &entry.kind {
                SpaceEntryKind::Space { name } => {
                    rows.push(SidebarChannelRow::Space {
                        id: entry.id.clone(),
                        name: name.clone(),
                        depth: entry.depth,
                        expanded,
                    });
                    if expanded && !parents_with_children.contains(&index) {
                        rows.push(SidebarChannelRow::EmptySpace {
                            depth: entry.depth + 1,
                        });
                    }
                }
                SpaceEntryKind::Channel => {
                    if let Some(room) = channels.get(entry.id.as_str()) {
                        let parent = &self.entries[entry.parent.expect("a channel has a Space")].id;
                        rows.push(SidebarChannelRow::Channel {
                            room: (*room).clone(),
                            depth: entry.depth,
                            focus_scope: parent.clone(),
                        });
                    }
                }
            }
        }
        let ungrouped = rooms.iter().filter(|room| {
            room.kind == RoomKind::Channel && !grouped_channels.contains(room.id.as_str())
        });
        if ungrouped.clone().next().is_some() {
            rows.push(SidebarChannelRow::UngroupedHeading);
            rows.extend(ungrouped.cloned().map(SidebarChannelRow::ungrouped_channel));
        }
        rows
    }
}

impl WorkspaceScreen {
    pub(super) fn sidebar_spaces(&self, cx: &Context<Self>) -> Option<SidebarSpaces> {
        let navigation = &self.space_navigation;
        if navigation.entries.is_empty() || !self.can_show_conversations(cx) {
            return None;
        }
        let screen = cx.weak_entity();
        Some(SidebarSpaces {
            rows: navigation.channel_rows(self.workspace.rooms()),
            on_toggle: Rc::new(move |id, cx| {
                let _ = screen.update(cx, |screen, cx| {
                    if screen.can_show_conversations(cx) {
                        screen.space_navigation.toggle(id);
                        cx.notify();
                    }
                });
            }),
        })
    }
}
