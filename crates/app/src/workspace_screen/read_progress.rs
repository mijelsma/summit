use gpui_kit::{
    AnyElement, Context, IntoElement, Role, Task, TestSupportExt as _, Window,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{MarkRoomReadError, Room};

use super::WorkspaceScreen;
use crate::design::tokens::{color::Palette, dimension, space, typography};

#[derive(Default)]
pub(super) enum ReadProgress {
    #[default]
    Idle,
    Sending {
        _task: Task<()>,
    },
    Acknowledged(String),
    Failed(MarkRoomReadError),
}

impl WorkspaceScreen {
    pub(super) fn schedule_read_to_bottom(&self, window: &Window, cx: &Context<Self>) {
        if self.current_live_rooms(cx).is_none() {
            return;
        }
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let room_id = room.id.clone();
        let screen = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = screen.update(cx, |screen, cx| {
                if screen.active_account(cx) == Some(&account)
                    && screen
                        .workspace
                        .selected_room()
                        .is_some_and(|room| room.id == room_id)
                    && screen.timeline_is_at_latest()
                {
                    screen.mark_conversation_read(true, window, cx);
                }
            });
        });
    }

    fn mark_conversation_read(
        &mut self,
        automatic: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if (automatic && !window.is_window_active()) || self.narrow_navigation.is_open {
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let Some(last) = live.history.messages().last() else {
            return;
        };
        let progress = &live.read_progress;
        if room.read_state.unread_count == 0
            || matches!(progress, ReadProgress::Sending { .. })
            || matches!(progress, ReadProgress::Acknowledged(event) if event == &last.id)
            || (automatic && matches!(progress, ReadProgress::Failed(_)))
        {
            return;
        }
        let source = live.source.clone();
        let room_id = room.id.clone();
        let event_id = last.id.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = source
                .mark_room_read(account.clone(), room_id.clone(), event_id.clone())
                .await;
            let _ = screen.update_in(cx, |screen, _, cx| {
                if screen.active_account(cx) == Some(&account)
                    && screen
                        .workspace
                        .selected_room()
                        .is_some_and(|room| room.id == room_id)
                    && let Some(live) = &mut screen.live_rooms
                {
                    live.read_progress = result.map_or_else(ReadProgress::Failed, |()| {
                        ReadProgress::Acknowledged(event_id)
                    });
                    cx.notify();
                }
            });
        });
        if let Some(live) = &mut self.live_rooms {
            live.read_progress = ReadProgress::Sending { _task: task };
        }
        cx.notify();
    }

    pub(super) fn render_read_progress(
        &self,
        room: &Room,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let live = self.current_live_rooms(cx)?;
        let last = live.history.messages().last()?;
        if room.read_state.unread_count == 0 {
            return None;
        }
        let (status, action) = match &live.read_progress {
            ReadProgress::Sending { .. } => ("Marking messages as read…".into(), None),
            ReadProgress::Acknowledged(event) if event == &last.id => {
                ("Marked as read. Updating this conversation…".into(), None)
            }
            ReadProgress::Failed(error) => {
                let message = match error {
                    MarkRoomReadError::RoomUnavailable => "This conversation is unavailable.",
                    MarkRoomReadError::RequestFailed => "Could not mark messages as read.",
                };
                (message.into(), Some("Try again"))
            }
            _ => {
                let unread = room.read_state.unread_count;
                let noun = if unread == 1 { "message" } else { "messages" };
                (format!("{unread} unread {noun}"), Some("Mark as read"))
            }
        };
        Some(
            div()
                .id("conversation-read-status")
                .test_support()
                .role(Role::Status)
                .aria_label(status.clone())
                .min_h(px(dimension::READ_STATUS_HEIGHT))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(space::SM))
                .px(px(space::LG))
                .border_b_1()
                .border_color(rgb(palette.border))
                .text_size(px(typography::SECTION))
                .text_color(rgb(palette.text_muted))
                .child(status)
                .children(action.map(|label| {
                    Button::new("mark-conversation-read")
                        .compact()
                        .ghost()
                        .label(label)
                        .on_click(cx.listener(|screen, _, window, cx| {
                            screen.mark_conversation_read(false, window, cx);
                        }))
                }))
                .into_any_element(),
        )
    }
}
