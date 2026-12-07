use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{App, ElementId, FocusHandle, ScrollHandle, Subscription, Window};

struct SidebarRowFocus {
    handle: FocusHandle,
    position: Rc<RefCell<(ScrollHandle, usize)>>,
    selected: Cell<bool>,
    _reveal: Subscription,
}

pub(super) fn sidebar_row_focus(
    id: impl Into<ElementId>,
    scroll: ScrollHandle,
    index: usize,
    selected: bool,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    let state = window.use_keyed_state(id, cx, |window, cx| {
        let handle = cx.focus_handle();
        let position = Rc::new(RefCell::new((scroll.clone(), index)));
        let current = position.clone();
        let reveal = window.on_focus_in(&handle, cx, move |window, cx| {
            let (scroll, index) = &*current.borrow();
            reveal_row(scroll, *index, window, cx);
        });
        SidebarRowFocus {
            handle,
            position,
            selected: Cell::new(false),
            _reveal: reveal,
        }
    });
    let focus = state.read(cx);
    *focus.position.borrow_mut() = (scroll.clone(), index);
    let was_selected = focus.selected.replace(selected);
    let handle = focus.handle.clone();
    if selected && !was_selected {
        // The finder can select a room while focus stays outside the sidebar.
        // Reveal only on the selection change so readers can still scroll away.
        reveal_row(&scroll, index, window, cx);
    }
    handle
}

fn reveal_row(scroll: &ScrollHandle, index: usize, window: &mut Window, cx: &mut App) {
    scroll.scroll_to_item(index);
    // Let layout finish updating the scroll range before refreshing the view.
    window.defer(cx, |window, _| window.refresh());
}
