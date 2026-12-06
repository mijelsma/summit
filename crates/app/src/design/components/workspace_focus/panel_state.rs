use std::time::Duration;

use gpui_kit::{Context, FocusHandle, Subscription, Task, Window};

use crate::focus_mode::FocusMode;

#[derive(Clone, Copy)]
pub(super) enum HoverArea {
    Button,
    Panel,
}

pub(super) struct PanelState {
    pub(super) focus: FocusHandle,
    pub(super) visible: bool,
    pub(super) duration_open: bool,
    pub(super) button_hovered: bool,
    panel_hovered: bool,
    transition: Option<Task<()>>,
    _focus_session: Subscription,
}

impl PanelState {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let session = cx.observe_global::<FocusMode>(|panel, cx| {
            if !FocusMode::is_active(cx) {
                panel.dismiss(cx);
            }
        });
        Self {
            focus: cx.focus_handle(),
            visible: false,
            duration_open: false,
            button_hovered: false,
            panel_hovered: false,
            transition: None,
            _focus_session: session,
        }
    }

    pub(super) fn show_with_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transition = None;
        self.visible = true;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.transition = None;
        self.visible = false;
        self.duration_open = false;
        self.panel_hovered = false;
        cx.notify();
    }

    pub(super) fn toggle_clicked(&mut self, pointer: bool, cx: &mut Context<Self>) {
        self.dismiss(cx);
        if pointer {
            // The new Focus state should open its panel on the next hover,
            // not because the click left the pointer on the same button.
            self.button_hovered = true;
        }
    }

    pub(super) fn hover(
        &mut self,
        area: HoverArea,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = match area {
            HoverArea::Button => &mut self.button_hovered,
            HoverArea::Panel => &mut self.panel_hovered,
        };
        if *current != hovered {
            *current = hovered;
            if matches!(area, HoverArea::Button) {
                cx.notify();
            }
            self.update_after_delay(window, cx);
        }
    }

    pub(super) fn duration_changed(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.duration_open = open;
        self.update_after_delay(window, cx);
    }

    fn update_after_delay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transition = None;
        if !FocusMode::is_active(cx) || self.duration_open {
            return;
        }

        let hovered = self.button_hovered || self.panel_hovered;
        if hovered == self.visible {
            return;
        }

        // Give the pointer time to cross the gap between the button and panel.
        let delay = Duration::from_millis(if hovered { 350 } else { 250 });
        self.transition = Some(cx.spawn_in(window, async move |panel, cx| {
            cx.background_executor().timer(delay).await;
            let _ = panel.update_in(cx, |panel, window, cx| {
                if FocusMode::is_active(cx)
                    && (hovered || !panel.focus.contains_focused(window, cx))
                {
                    panel.visible = hovered;
                    cx.notify();
                }
            });
        }));
    }
}
