use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_kit::{Context, Focusable, Task, Window};
use matrix_workspace_core::{AuthenticatedAccount, RoomTypingUpdate};

use super::WorkspaceScreen;

const EDITOR_IDLE: Duration = Duration::from_secs(3);
// Matrix SDK refreshes its four-second notice after three seconds.
const TYPING_REFRESH: Duration = Duration::from_millis(3200);
const PEER_EXPIRY: Duration = Duration::from_secs(35);

#[derive(Default)]
pub(super) struct TypingPresence {
    editor: Option<EditorTyping>,
    peers: Option<PeerTyping>,
}

struct EditorTyping {
    active: Rc<Cell<bool>>,
    idle: Option<Task<()>>,
    _heartbeat: Task<()>,
}

struct PeerTyping {
    label: String,
    _expiry: Task<()>,
}

impl TypingPresence {
    pub(super) fn peer_label(&self) -> Option<&str> {
        self.peers.as_ref().map(|activity| activity.label.as_str())
    }

    pub(super) fn update_peers(
        &mut self,
        update: RoomTypingUpdate,
        account: &AuthenticatedAccount,
        window: &mut Window,
        cx: &mut Context<WorkspaceScreen>,
    ) -> bool {
        let label = match (
            update.participant_count,
            update.participant_labels.as_slice(),
        ) {
            (0, _) => None,
            (1, [name]) => Some(format!("{name} is typing…")),
            (2, [first, second]) => Some(format!("{first} and {second} are typing…")),
            (count, _) => Some(format!("{count} people are typing…")),
        };
        let changed = self.peer_label() != label.as_deref();
        self.peers = label.map(|label| {
            let account = account.clone();
            let room_id = update.room_id;
            let expiry = cx.spawn_in(window, async move |screen, cx| {
                cx.background_executor().timer(PEER_EXPIRY).await;
                let _ = screen.update_in(cx, |screen, _, cx| {
                    if screen.typing_scope_is_current(&account, &room_id, cx)
                        && let Some(live) = &mut screen.live_rooms
                    {
                        live.typing.peers = None;
                        cx.notify();
                    }
                });
            });
            PeerTyping {
                label,
                _expiry: expiry,
            }
        });
        changed
    }
}

impl WorkspaceScreen {
    pub(super) fn composer_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let composer = self.composer.read(cx);
        if composer.value().trim().is_empty()
            || !composer.focus_handle(cx).is_focused(window)
            || !window.is_window_active()
        {
            self.stop_editor_typing();
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        if live.sync_status.is_some() {
            return;
        }
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        let room_id = room.id.clone();
        let source = live.source.clone();
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        let editor = live.typing.editor.get_or_insert_with(|| {
            let active = Rc::new(Cell::new(true));
            let activity = active.clone();
            let heartbeat = cx.spawn_in(window, async move |screen, cx| {
                let timer = cx.background_executor().clone();
                loop {
                    let typing = activity.get();
                    // The adapter and SDK receive only ephemeral typing state.
                    let _ = source
                        .set_typing(account.clone(), room_id.clone(), typing)
                        .await;
                    if typing && activity.get() {
                        timer.timer(TYPING_REFRESH).await;
                    } else if !typing && !activity.get() {
                        break;
                    }
                }
                let _ = screen.update_in(cx, |screen, _, cx| {
                    if screen.typing_scope_is_current(&account, &room_id, cx)
                        && let Some(live) = &mut screen.live_rooms
                    {
                        live.typing.editor = None;
                    }
                });
            });
            EditorTyping {
                active,
                idle: None,
                _heartbeat: heartbeat,
            }
        });
        editor.active.set(true);
        let activity = editor.active.clone();
        let timeout = cx.background_executor().timer(EDITOR_IDLE);
        editor.idle = Some(cx.spawn(async move |_, _| {
            timeout.await;
            activity.set(false);
        }));
    }

    pub(super) fn stop_editor_typing(&mut self) {
        if let Some(editor) = self
            .live_rooms
            .as_mut()
            .and_then(|live| live.typing.editor.as_mut())
        {
            editor.idle = None;
            editor.active.set(false);
        }
    }

    fn typing_scope_is_current(
        &self,
        account: &AuthenticatedAccount,
        room_id: &str,
        cx: &Context<Self>,
    ) -> bool {
        self.active_account(cx) == Some(account)
            && self
                .workspace
                .selected_room()
                .is_some_and(|room| room.id == room_id)
    }
}
