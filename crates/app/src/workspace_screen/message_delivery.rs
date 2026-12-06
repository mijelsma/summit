use std::{collections::HashMap, rc::Rc};

use gpui_kit::{Context, Task, Window};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationDraft, Message, NotificationSoundEvent, OutgoingText,
    SendTextError, ThreadReplyTarget, TypingIndicatorVisibility,
};

use super::WorkspaceScreen;
use crate::design::components::{ComposerDelivery, ComposerSubmission};
use crate::design::tokens::color::Palette;

#[derive(Default)]
pub(super) struct MessageDelivery {
    pending: Option<PendingSend>,
    failed: HashMap<TextDestination, (OutgoingText, SendTextError)>,
    thread_drafts: HashMap<TextDestination, String>,
}

#[derive(Eq, Hash, PartialEq)]
struct TextDestination {
    room_id: String,
    thread_root: Option<String>,
}

impl TextDestination {
    fn new(room_id: &str, thread_root: Option<&str>) -> Self {
        Self {
            room_id: room_id.to_owned(),
            thread_root: thread_root.map(str::to_owned),
        }
    }

    fn of(request: &OutgoingText) -> Self {
        Self::new(
            request.room_id(),
            request.thread().map(|thread| thread.root_id.as_str()),
        )
    }
}

struct PendingSend {
    request: OutgoingText,
    _task: Task<()>,
}

impl MessageDelivery {
    pub(super) fn is_sending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn interrupt(&mut self) {
        if let Some(pending) = self.pending.take() {
            // The server might have accepted a send whose reply was cancelled.
            // A retry must reuse the original Matrix transaction ID.
            self.failed.insert(
                TextDestination::of(&pending.request),
                (pending.request, SendTextError::RequestFailed),
            );
        }
    }

    pub(super) fn status(&self, room_id: &str, thread_root: Option<&str>) -> ComposerDelivery {
        let destination = TextDestination::new(room_id, thread_root);
        match &self.pending {
            Some(pending) if TextDestination::of(&pending.request) == destination => {
                ComposerDelivery::Sending
            }
            _ => self
                .failed
                .get(&destination)
                .map_or(ComposerDelivery::Idle, |(_, error)| {
                    ComposerDelivery::Failed(*error)
                }),
        }
    }

    pub(super) fn thread_draft(&self, room_id: &str, root_id: &str) -> &str {
        self.thread_drafts
            .get(&TextDestination::new(room_id, Some(root_id)))
            .map(String::as_str)
            .unwrap_or_default()
    }

    pub(super) fn remember_thread_draft(&mut self, room_id: &str, root_id: &str, body: String) {
        let destination = TextDestination::new(room_id, Some(root_id));
        if body.is_empty() {
            self.thread_drafts.remove(&destination);
        } else {
            self.thread_drafts.insert(destination, body);
        }
    }
}

impl WorkspaceScreen {
    pub(super) fn composer_draft(&self, cx: &Context<Self>) -> ConversationDraft {
        ConversationDraft::new(
            self.composer.read(cx).value().to_string(),
            self.composer_reply_to.clone(),
        )
    }

    pub(super) fn composer_submission(
        &self,
        room_id: &str,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<ComposerSubmission> {
        let live = self.current_live_rooms(cx)?;
        let delivery = &live.delivery;
        let state = delivery.status(room_id, None);
        let file_button = live.attachments.button_label();
        let can_send = !delivery.is_sending()
            && if file_button.is_some() {
                live.attachments.can_send()
            } else {
                !live.attachments.blocks_text() && !self.composer.read(cx).value().trim().is_empty()
            };
        let (attach, attachment) = self.attachment_control(&live.attachments, palette, cx);
        let screen = cx.entity();
        let account = self.active_account(cx)?;
        let mut actions = vec![attach];
        actions.extend(self.gif_picker_trigger(
            account,
            room_id,
            live.attachments.can_choose(),
            cx,
        ));
        actions.push(self.composer_emoji_picker(account, room_id, cx));
        actions.push(self.composer_mention_trigger(account, room_id, live, cx));
        Some(ComposerSubmission {
            state,
            can_send,
            file_button,
            file_error: live.attachments.error(),
            draft_error: self.draft_storage_error(cx),
            actions,
            attachment,
            reply: self.composer_reply_reference(palette, cx),
            typing: live
                .typing
                .peer_label()
                .filter(|_| {
                    self.typing_indicator.read(cx).preferences == TypingIndicatorVisibility::Show
                })
                .map(str::to_owned),
            submit: Rc::new(move |window, cx| {
                screen.update(cx, |screen, cx| {
                    if file_button.is_some() {
                        screen.submit_attachment(window, cx);
                    } else {
                        screen.send_composer(window, cx);
                    }
                })
            }),
        })
    }

    pub(super) fn send_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(room_id) = self.workspace.selected_room().map(|room| room.id.clone()) else {
            return;
        };
        if self
            .current_live_rooms(cx)
            .is_none_or(|live| live.attachments.blocks_text())
        {
            return;
        }
        let draft = self.composer_draft(cx);
        self.stop_editor_typing();
        self.submit_text(room_id, draft, None, window, cx);
    }

    pub(super) fn submit_text(
        &mut self,
        room_id: String,
        draft: ConversationDraft,
        thread: Option<ThreadReplyTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        if !self.is_selected_conversation(&account, &room_id, cx) {
            return;
        }
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if live.delivery.is_sending() {
            return;
        }
        let destination = TextDestination::new(
            &room_id,
            thread.as_ref().map(|thread| thread.root_id.as_str()),
        );
        let request = live
            .delivery
            .failed
            .get(&destination)
            .filter(|(request, _)| request.draft() == &draft)
            .map(|(request, _)| request.clone())
            .or_else(|| OutgoingText::for_destination(room_id, draft, thread));
        let Some(request) = request else { return };
        live.delivery.failed.remove(&destination);
        let source = live.source.clone();
        let pending_request = request.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = source.send_text(account.clone(), request.clone()).await;
            let _ = screen.update_in(cx, |screen, window, cx| {
                screen.finish_send(account, request, result, window, cx);
            });
        });
        live.delivery.pending = Some(PendingSend {
            request: pending_request,
            _task: task,
        });
        cx.notify();
    }

    pub(super) fn play_message_sent_sound(
        &self,
        account: &AuthenticatedAccount,
        cx: &Context<Self>,
    ) {
        if let Some(connection) = &self.connection {
            connection.read(cx).play_local_message_sound(
                account,
                NotificationSoundEvent::MessageSent,
                cx,
            );
        }
    }

    fn finish_send(
        &mut self,
        account: AuthenticatedAccount,
        request: OutgoingText,
        result: Result<Message, SendTextError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_account(cx) != Some(&account) {
            return;
        }
        let selected = self
            .workspace
            .selected_room()
            .is_some_and(|room| room.id == request.room_id());
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if live
            .delivery
            .pending
            .as_ref()
            .is_none_or(|pending| pending.request.transaction_id() != request.transaction_id())
        {
            return;
        }
        live.delivery.pending = None;
        match result {
            Ok(message) => {
                if let Some(thread) = request.thread() {
                    if live
                        .delivery
                        .thread_draft(request.room_id(), &thread.root_id)
                        == request.body()
                    {
                        live.delivery.remember_thread_draft(
                            request.room_id(),
                            &thread.root_id,
                            String::new(),
                        );
                    }
                    live.history
                        .record_sent(request.room_id(), selected, message.clone());
                    if selected && let Some(view) = &self.active_thread {
                        let _ = view.update(cx, |view, cx| {
                            view.accept_sent(&account, &request, message, window, cx)
                        });
                    }
                    self.play_message_sent_sound(&account, cx);
                    cx.notify();
                    return;
                }
                if let Some(last) = live
                    .history
                    .record_sent(request.room_id(), selected, message)
                {
                    self.scroll_to_message(last);
                }
                self.play_message_sent_sound(&account, cx);
                let cleared = if !selected {
                    self.drafts.clear_sent(request.room_id(), request.draft())
                } else if &self.composer_draft(cx) == request.draft() {
                    self.composer_reply_to = None;
                    self.composer
                        .update(cx, |state, cx| state.set_value("", window, cx));
                    true
                } else {
                    false
                };
                if cleared {
                    self.persist_sent_draft(account, request.room_id().to_owned(), cx);
                }
            }
            Err(error) => {
                live.delivery
                    .failed
                    .insert(TextDestination::of(&request), (request, error));
            }
        }
        cx.notify();
    }
}
