use std::{cell::RefCell, rc::Rc};

use gpui_kit::{App, ElementId, FocusHandle, ScrollHandle, Subscription, Window};

struct SidebarRowFocus {
    handle: FocusHandle,
    position: Rc<RefCell<(ScrollHandle, usize)>>,
    _reveal: Subscription,
}

pub(super) fn sidebar_row_focus(
    id: impl Into<ElementId>,
    scroll: ScrollHandle,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    let state = window.use_keyed_state(id, cx, |window, cx| {
        let handle = cx.focus_handle();
        let position = Rc::new(RefCell::new((scroll.clone(), index)));
        let current = position.clone();
        let reveal = window.on_focus_in(&handle, cx, move |window, cx| {
            let (scroll, index) = &*current.borrow();
            scroll.scroll_to_item(*index);
            // Reveal after drawing so layout can recompute the scroll range.
            window.defer(cx, |window, _| window.refresh());
        });
        SidebarRowFocus {
            handle,
            position,
            _reveal: reveal,
        }
    });
    let focus = state.read(cx);
    *focus.position.borrow_mut() = (scroll, index);
    focus.handle.clone()
}
