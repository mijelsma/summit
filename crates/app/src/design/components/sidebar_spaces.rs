use std::rc::Rc;

use gpui_kit::App;
use matrix_workspace_core::Room;

pub(super) type ToggleSpace = Rc<dyn Fn(&str, &mut App)>;

pub(crate) struct SidebarSpaces {
    pub(crate) rows: Vec<SidebarChannelRow>,
    pub(crate) on_toggle: ToggleSpace,
}

pub(crate) enum SidebarChannelRow {
    Space {
        id: String,
        name: String,
        depth: usize,
        expanded: bool,
    },
    Channel {
        room: Room,
        depth: usize,
        focus_scope: String,
    },
    EmptySpace {
        depth: usize,
    },
    UngroupedHeading,
}

impl SidebarChannelRow {
    pub(crate) fn ungrouped_channel(room: Room) -> Self {
        Self::Channel {
            room,
            depth: 0,
            focus_scope: String::new(),
        }
    }
}
