use std::{cell::RefCell, rc::Rc};

use gpui_kit::{AnyElement, FocusHandle, WeakFocusHandle};

pub(crate) struct SidebarDmFilter {
    pub(crate) toggle: AnyElement,
    pub(crate) unread_only: Option<UnreadDmSidebar>,
}

pub(crate) struct UnreadDmSidebar {
    pub(crate) clear: AnyElement,
    pub(crate) focus_rows: DmRowFocus,
}

#[derive(Clone, Default)]
pub(crate) struct DmRowFocus(Rc<RefCell<Vec<(String, WeakFocusHandle)>>>);

impl DmRowFocus {
    pub(crate) fn reset(&self) {
        self.0.borrow_mut().clear();
    }

    pub(crate) fn focused_room(&self, focus: &FocusHandle) -> Option<String> {
        self.0
            .borrow()
            .iter()
            .find_map(|(room, row)| (row == focus).then(|| room.clone()))
    }

    pub(super) fn register(&self, room: &str, focus: &FocusHandle) {
        self.0
            .borrow_mut()
            .push((room.to_owned(), focus.downgrade()));
    }
}
