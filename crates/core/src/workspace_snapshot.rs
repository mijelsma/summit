use std::collections::{BTreeMap, HashMap};

use crate::{Room, RoomFavorite, RoomReadUpdate, SelectRoomError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceSnapshot {
    pub name: String,
    rooms: Vec<Room>,
    selected_room_id: Option<String>,
}

impl WorkspaceSnapshot {
    pub fn new(
        name: impl Into<String>,
        rooms: Vec<Room>,
        selected_room_id: Option<String>,
    ) -> Result<Self, SelectRoomError> {
        let workspace = Self {
            name: name.into(),
            rooms,
            selected_room_id,
        };

        if let Some(room_id) = workspace.selected_room_id.as_deref()
            && workspace.room(room_id).is_none()
        {
            return Err(SelectRoomError::UnknownRoom(room_id.to_owned()));
        }

        Ok(workspace)
    }

    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    pub fn replace_rooms(&mut self, rooms: Vec<Room>) {
        self.rooms = rooms;
        self.selected_room_id = None;
    }

    /// Replaces the directory and returns the previous selection if that room was removed.
    pub fn reconcile_rooms(&mut self, rooms: Vec<Room>) -> Option<String> {
        self.rooms = rooms;
        if self.selected_room().is_some() {
            None
        } else {
            self.selected_room_id.take()
        }
    }

    pub fn upsert_room(&mut self, room: Room) {
        if let Some(existing) = self
            .rooms
            .iter_mut()
            .find(|existing| existing.id == room.id)
        {
            *existing = room;
        } else {
            self.rooms.push(room);
        }
    }

    pub fn selected_room(&self) -> Option<&Room> {
        self.selected_room_id
            .as_deref()
            .and_then(|room_id| self.room(room_id))
    }

    pub fn select_room(&mut self, room_id: &str) -> Result<(), SelectRoomError> {
        if self.room(room_id).is_none() {
            return Err(SelectRoomError::UnknownRoom(room_id.to_owned()));
        }

        self.selected_room_id = Some(room_id.to_owned());
        Ok(())
    }

    pub fn total_unread_count(&self) -> u32 {
        self.rooms
            .iter()
            .map(|room| room.read_state.unread_count)
            .fold(0, u32::saturating_add)
    }

    pub fn update_room_read_states(&mut self, updates: Vec<RoomReadUpdate>) -> bool {
        if updates.is_empty() {
            return false;
        }
        let mut states: HashMap<_, _> = updates
            .into_iter()
            .map(|update| (update.room_id, update.state))
            .collect();
        let mut changed = false;
        for room in &mut self.rooms {
            if let Some(state) = states.remove(&room.id)
                && room.read_state != state
            {
                room.read_state = state;
                changed = true;
            }
        }
        changed
    }

    pub fn update_room_favorites(
        &mut self,
        updates: BTreeMap<String, Option<RoomFavorite>>,
    ) -> bool {
        if updates.is_empty() {
            return false;
        }
        let mut changed = false;
        for room in &mut self.rooms {
            if let Some(&favorite) = updates.get(&room.id)
                && room.favorite != favorite
            {
                room.favorite = favorite;
                changed = true;
            }
        }
        changed
    }

    pub fn update_room_pins(&mut self, mut updates: BTreeMap<String, Vec<String>>) -> bool {
        if updates.is_empty() {
            return false;
        }
        let mut changed = false;
        for room in &mut self.rooms {
            if let Some(pins) = updates.remove(&room.id) {
                changed |= room.set_pinned_event_ids(pins);
            }
        }
        changed
    }

    fn room(&self, room_id: &str) -> Option<&Room> {
        self.rooms.iter().find(|room| room.id == room_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: &str, unread_count: u32) -> Room {
        Room::new(id, id, "", unread_count, Vec::new())
    }

    #[test]
    fn selects_an_existing_room() {
        let mut workspace = WorkspaceSnapshot::new(
            "Example",
            vec![room("general", 2), room("design", 3)],
            Some("general".into()),
        )
        .expect("fixture should be valid");

        workspace
            .select_room("design")
            .expect("room should be selectable");

        assert_eq!(
            workspace.selected_room().map(|room| room.id.as_str()),
            Some("design")
        );
    }

    #[test]
    fn rejects_an_unknown_room_without_losing_the_selection() {
        let mut workspace =
            WorkspaceSnapshot::new("Example", vec![room("general", 0)], Some("general".into()))
                .expect("fixture should be valid");

        let result = workspace.select_room("missing");

        assert_eq!(result, Err(SelectRoomError::UnknownRoom("missing".into())));
        assert_eq!(
            workspace.selected_room().map(|room| room.id.as_str()),
            Some("general")
        );
    }

    #[test]
    fn adds_unread_counts_across_rooms() {
        let workspace =
            WorkspaceSnapshot::new("Example", vec![room("general", 2), room("design", 3)], None)
                .expect("fixture should be valid");

        assert_eq!(workspace.total_unread_count(), 5);
    }

    #[test]
    fn saturates_unread_counts_from_multiple_rooms() {
        let workspace = WorkspaceSnapshot::new(
            "Example",
            vec![room("general", u32::MAX), room("design", 1)],
            None,
        )
        .expect("fixture should be valid");

        assert_eq!(workspace.total_unread_count(), u32::MAX);
    }

    #[test]
    fn replacing_rooms_clears_the_previous_accounts_selection() {
        let mut workspace =
            WorkspaceSnapshot::new("Example", vec![room("general", 2)], Some("general".into()))
                .expect("fixture should be valid");

        workspace.replace_rooms(vec![room("general", 0)]);

        assert!(workspace.selected_room().is_none());
        assert_eq!(workspace.total_unread_count(), 0);
    }

    #[test]
    fn keeps_a_matching_selection_and_reports_its_removal_once() {
        let mut workspace =
            WorkspaceSnapshot::new("Example", vec![room("general", 2)], Some("general".into()))
                .expect("fixture should be valid");

        assert_eq!(workspace.reconcile_rooms(vec![room("general", 3)]), None);
        assert_eq!(
            workspace
                .selected_room()
                .map(|room| room.read_state.unread_count),
            Some(3)
        );

        assert_eq!(
            workspace
                .reconcile_rooms(vec![room("design", 0)])
                .as_deref(),
            Some("general")
        );
        assert!(workspace.selected_room().is_none());
        assert_eq!(workspace.reconcile_rooms(vec![room("general", 0)]), None);
        assert!(workspace.selected_room().is_none());
    }

    #[test]
    fn rejects_an_invalid_initial_selection() {
        let result =
            WorkspaceSnapshot::new("Example", vec![room("general", 0)], Some("missing".into()));

        assert_eq!(result, Err(SelectRoomError::UnknownRoom("missing".into())));
    }
}
