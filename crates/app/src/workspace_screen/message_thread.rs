use std::rc::Rc;

use gpui_kit::{
    App, Context, Entity, Focusable as _, IntoElement, Render, Role, ScrollHandle, Subscription,
    Task, TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::Button,
        input::{InputEvent, TextareaState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, ConversationDraft, Message, MessageReferenceError, MessageThreadFuture,
    MessageThreadPage, OutgoingText, ThreadReplyTarget,
};

use super::{WorkspaceScreen, live_rooms::LiveRooms, message_actions::MessageActionTarget};
use crate::{
    MessageExtras,
    design::{
        components::{
            ComposerPlacement, ComposerSubmission, MessageBodyFormat, MessageHeader,
            MessageRowAccessories, MessageRowStyle, composer, message_row,
        },
        tokens::{
            breakpoint,
            color::{self, Palette},
            space, typography,
        },
    },
};

const THREAD_DIALOG_WIDTH: f32 = 600.;

pub(super) struct MessageThread {
    workspace: WeakEntity<WorkspaceScreen>,
    target: MessageActionTarget,
    scope: Option<Subscription>,
    root: Option<Result<Message, MessageReferenceError>>,
    before: Option<String>,
    phase: ThreadPhase,
    editor: Entity<TextareaState>,
    _editor_events: Subscription,
    scroll: ScrollHandle,
}

enum ThreadPhase {
    Loading {
        _task: Task<()>,
        accepted: Option<Box<Message>>,
    },
    Ready {
        replies: Vec<Message>,
        older: Option<String>,
        missing_keys: bool,
    },
    Failed(MessageReferenceError),
    Closed,
}

impl WorkspaceScreen {
    pub(super) fn open_message_thread(
        &mut self,
        target: MessageActionTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !target.is_current(self, cx) || window.has_active_dialog(cx) {
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let request = live.source.load_message_thread(
            target.account.clone(),
            target.room_id.clone(),
            target.message_id.clone(),
            None,
        );
        let draft = live
            .delivery
            .thread_draft(&target.room_id, &target.message_id)
            .to_owned();
        let editor = cx.new(|cx| {
            let mut editor = TextareaState::new(window, cx)
                .placeholder("Reply in thread")
                .submit_on_enter(true)
                .rows(2);
            editor.set_value(draft, window, cx);
            editor
        });
        let focus = editor.read(cx).focus_handle(cx);
        let workspace = cx.entity();
        let thread = cx.new(|cx: &mut Context<MessageThread>| {
            let scope = cx.observe_in(&workspace, window, |thread, workspace, window, cx| {
                if thread.scope.is_some() && !thread.target.is_current(workspace.read(cx), cx) {
                    thread.close();
                    window.close_dialog(cx);
                } else {
                    cx.notify();
                }
            });
            let editor_events =
                cx.subscribe_in(
                    &editor,
                    window,
                    |thread, _, event, window, cx| match event {
                        InputEvent::PressEnter { shift: false, .. } => thread.submit(window, cx),
                        InputEvent::Change => thread.remember_draft(cx),
                        _ => {}
                    },
                );
            let mut thread = MessageThread {
                workspace: workspace.downgrade(),
                target,
                scope: Some(scope),
                root: None,
                before: None,
                phase: ThreadPhase::Closed,
                editor,
                _editor_events: editor_events,
                scroll: ScrollHandle::new(),
            };
            thread.load(request, None, window, cx);
            thread
        });
        self.active_thread = Some(thread.downgrade());
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = thread.clone();
            dialog
                .title("Thread")
                .width(px(THREAD_DIALOG_WIDTH))
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| closing.update(cx, |thread, _| thread.close()))
                .child(thread.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }
}

impl MessageThread {
    fn close(&mut self) {
        self.scope = None;
        self.phase = ThreadPhase::Closed;
        self.root = None;
    }

    fn load(
        &mut self,
        request: MessageThreadFuture,
        before: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.before = before;
        self.scroll = ScrollHandle::new();
        self.phase = ThreadPhase::Loading {
            accepted: None,
            _task: cx.spawn_in(window, async move |thread, cx| {
                let result = request.await;
                let _ = thread.update_in(cx, |thread, _, cx| {
                    if thread.scope.is_none()
                        || thread.workspace.upgrade().is_none_or(|workspace| {
                            !thread.target.is_current(workspace.read(cx), cx)
                        })
                    {
                        return;
                    }
                    thread.phase = match result {
                        Ok(MessageThreadPage {
                            root,
                            mut replies,
                            older,
                            missing_keys,
                        }) => {
                            if let Some(root) = root {
                                thread.root = Some(root);
                            }
                            if let ThreadPhase::Loading { accepted, .. } = &mut thread.phase
                                && let Some(message) = accepted.take()
                                && !replies.iter().any(|reply| reply.id == message.id)
                            {
                                replies.push(*message);
                            }
                            if thread.before.is_none() {
                                thread.scroll.scroll_to_bottom();
                            }
                            ThreadPhase::Ready {
                                replies,
                                older,
                                missing_keys,
                            }
                        }
                        Err(error) => ThreadPhase::Failed(error),
                    };
                    cx.notify();
                });
            }),
        };
        cx.notify();
    }

    fn scoped_live<'a>(&self, screen: &'a WorkspaceScreen, cx: &'a App) -> Option<&'a LiveRooms> {
        if self.scope.is_some() && self.target.is_current(screen, cx) {
            screen.current_live_rooms(cx)
        } else {
            None
        }
    }

    fn reply_target(&self) -> Option<ThreadReplyTarget> {
        let ThreadPhase::Ready { replies, .. } = &self.phase else {
            return None;
        };
        if self.before.is_some() || !self.root.as_ref().is_some_and(Result::is_ok) {
            return None;
        }
        Some(ThreadReplyTarget {
            root_id: self.target.message_id.clone(),
            latest_id: replies
                .last()
                .map_or_else(|| self.target.message_id.clone(), |reply| reply.id.clone()),
        })
    }

    fn remember_draft(&self, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let body = self.editor.read(cx).value().to_string();
        workspace.update(cx, |screen, cx| {
            if self.scoped_live(screen, cx).is_some()
                && let Some(live) = &mut screen.live_rooms
            {
                live.delivery.remember_thread_draft(
                    &self.target.room_id,
                    &self.target.message_id,
                    body,
                );
            }
        });
        cx.notify();
    }

    fn submit(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(thread) = self.reply_target() else {
            return;
        };
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let draft = ConversationDraft::new(self.editor.read(cx).value().to_string(), None);
        workspace.update(cx, |screen, cx| {
            if self.scoped_live(screen, cx).is_some() {
                screen.submit_text(self.target.room_id.clone(), draft, Some(thread), window, cx);
            }
        });
    }

    pub(super) fn accept_sent(
        &mut self,
        account: &AuthenticatedAccount,
        request: &OutgoingText,
        message: Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scope.is_none()
            || account != &self.target.account
            || request.room_id() != self.target.room_id
            || request
                .thread()
                .is_none_or(|thread| thread.root_id != self.target.message_id)
        {
            return;
        }
        if self.editor.read(cx).value().as_ref() == request.body() {
            self.editor
                .update(cx, |editor, cx| editor.set_value("", window, cx));
        }
        if self.before.is_none() {
            match &mut self.phase {
                ThreadPhase::Ready { replies, .. } => {
                    if !replies.iter().any(|reply| reply.id == message.id) {
                        replies.push(message);
                    }
                    self.scroll.scroll_to_bottom();
                }
                // A send may finish after the dialog is reopened and its page is loading.
                ThreadPhase::Loading { accepted, .. } => *accepted = Some(Box::new(message)),
                _ => {}
            }
        }
        cx.notify();
    }

    fn editor(&self, palette: Palette, cx: &Context<Self>) -> Option<impl IntoElement> {
        let workspace = self.workspace.upgrade()?;
        let live = self.scoped_live(workspace.read(cx), cx)?;
        let state = live
            .delivery
            .status(&self.target.room_id, Some(&self.target.message_id));
        let view = cx.weak_entity();
        Some(composer(
            self.editor.clone(),
            "Reply in thread".into(),
            ComposerPlacement::Dialog,
            palette,
            Some(ComposerSubmission {
                state,
                can_send: self.reply_target().is_some()
                    && !live.delivery.is_sending()
                    && !self.editor.read(cx).value().trim().is_empty(),
                file_button: None,
                file_error: None,
                draft_error: None,
                actions: Vec::new(),
                attachment: None,
                reply: None,
                typing: None,
                submit: Rc::new(move |window, cx| {
                    let _ = view.update(cx, |view, cx| view.submit(window, cx));
                }),
            }),
        ))
    }

    fn page_button(
        &self,
        id: &'static str,
        label: &'static str,
        before: Option<String>,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id).compact().label(label).on_click(cx.listener(
            move |thread, _, window, cx| {
                let Some(workspace) = thread.workspace.upgrade() else {
                    return;
                };
                let screen = workspace.read(cx);
                let Some(live) = screen.current_live_rooms(cx) else {
                    return;
                };
                if thread.target.is_current(screen, cx) {
                    let request = live.source.load_message_thread(
                        thread.target.account.clone(),
                        thread.target.room_id.clone(),
                        thread.target.message_id.clone(),
                        before.clone(),
                    );
                    thread.load(request, before.clone(), window, cx);
                }
            },
        ))
    }
}

impl Render for MessageThread {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let narrow = viewport.width < px(breakpoint::NARROW);
        let width = ((viewport.width - px(space::XL)).min(px(THREAD_DIALOG_WIDTH))
            - px(2. * space::LG))
        .max(px(1.));
        let row = |index, message: &Message| {
            message_row(
                index,
                message.clone(),
                MessageExtras::default(),
                MessageRowStyle {
                    narrow,
                    width,
                    palette,
                    format: MessageBodyFormat::Matrix,
                    header: MessageHeader::Full,
                },
                MessageRowAccessories::default(),
            )
        };
        let root = self.root.as_ref().map(|root| {
            div()
                .border_b_1()
                .border_color(rgb(palette.border))
                .pb(px(space::SM))
                .child(match root {
                    Ok(message) => row(0, message).into_any_element(),
                    Err(error) => thread_status(
                        "thread-root-status",
                        match error {
                            MessageReferenceError::Deleted => "The original message was deleted.",
                            MessageReferenceError::MissingKeys => {
                                "The original message could not be decrypted."
                            }
                            MessageReferenceError::RequestFailed => {
                                "The original message could not be loaded."
                            }
                            MessageReferenceError::Unavailable => {
                                "The original message is unavailable."
                            }
                        },
                    )
                    .into_any_element(),
                })
        });
        let mut replies = div()
            .id("thread-replies")
            .flex()
            .flex_col()
            .max_h((viewport.height * 0.8 - px(180.)).max(px(72.)))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(root);
        let mut controls = div().flex().flex_wrap().gap(px(space::SM));
        match &self.phase {
            ThreadPhase::Loading { .. } => {
                replies = replies.child(thread_status("thread-status", "Loading thread…"));
            }
            ThreadPhase::Ready {
                replies: page,
                older,
                missing_keys,
            } => {
                if *missing_keys {
                    replies = replies.child(thread_status(
                        "thread-status",
                        "Some replies could not be decrypted.",
                    ));
                } else if page.is_empty() {
                    let text = if self.before.is_some() || older.is_some() {
                        "No visible replies on this page."
                    } else {
                        "No thread replies yet."
                    };
                    replies = replies.child(thread_status("thread-status", text));
                }
                replies = replies.children(
                    page.iter()
                        .enumerate()
                        .map(|(index, message)| row(index + 1, message)),
                );
                if let Some(older) = older {
                    controls = controls.child(self.page_button(
                        "thread-older",
                        "Older replies",
                        Some(older.clone()),
                        cx,
                    ));
                }
                let retry_root = matches!(
                    self.root,
                    Some(Err(
                        MessageReferenceError::MissingKeys | MessageReferenceError::RequestFailed
                    ))
                );
                if *missing_keys || retry_root {
                    controls = controls.child(self.page_button(
                        "thread-retry",
                        "Retry",
                        if retry_root {
                            None
                        } else {
                            self.before.clone()
                        },
                        cx,
                    ));
                }
            }
            ThreadPhase::Failed(error) => {
                let text = match error {
                    MessageReferenceError::Unavailable => "This thread is unavailable.",
                    _ => "The thread could not be loaded.",
                };
                replies = replies.child(thread_status("thread-status", text));
                if *error == MessageReferenceError::RequestFailed {
                    controls = controls.child(self.page_button(
                        "thread-retry",
                        "Retry",
                        self.before.clone(),
                        cx,
                    ));
                }
            }
            ThreadPhase::Closed => {}
        }
        if self.before.is_some() && !matches!(self.phase, ThreadPhase::Loading { .. }) {
            controls =
                controls.child(self.page_button("thread-latest", "Latest replies", None, cx));
        }
        div()
            .id("message-thread")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .text_color(rgb(palette.text))
            .child(replies)
            .child(controls)
            .children(self.editor(palette, cx))
    }
}

fn thread_status(id: &'static str, text: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(text)
        .p(px(space::MD))
        .text_size(px(typography::BODY))
        .child(text)
}
