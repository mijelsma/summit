use gpui_kit::{App, FocusHandle, Window, px};

use crate::design::tokens::breakpoint;

pub(crate) struct NarrowNavigation {
    pub(crate) is_open: bool,
    pub(crate) trigger_focus: FocusHandle,
    pub(crate) back_focus: FocusHandle,
}

impl NarrowNavigation {
    pub(crate) fn new(cx: &App) -> Self {
        Self {
            is_open: false,
            trigger_focus: cx.focus_handle(),
            back_focus: cx.focus_handle(),
        }
    }

    pub(crate) fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut App) -> bool {
        let is_narrow = window.viewport_size().width < px(breakpoint::NARROW);
        if !is_narrow
            && (self.back_focus.is_focused(window) || self.trigger_focus.is_focused(window))
        {
            // These controls are removed from the desktop layout.
            window.blur(cx);
        }
        let open = open && is_narrow;
        if self.is_open == open {
            return false;
        }
        self.is_open = open;
        // The handles outlive the individual panes that attach them on render.
        if open {
            self.back_focus.focus(window, cx);
        } else if is_narrow {
            self.trigger_focus.focus(window, cx);
        }
        true
    }
}
