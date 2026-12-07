use gpui_kit::{
    Context, FocusHandle, IntoElement, Render, Role, ScrollHandle, Subscription, Task,
    TestSupportExt as _, WeakEntity, Window,
    component::{ActiveTheme as _, WindowExt as _, button::Button},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{MessageContextFuture, MessageContextPage, MessageReferenceError};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    MessageExtras,
    design::{
        components::{
            MessageBodyFormat, MessageHeader, MessageRowAccessories, MessageRowStyle, message_row,
        },
        tokens::{breakpoint, color, radius, space, typography},
    },
};

const CONTEXT_WIDTH: f32 = 640.;

struct MessageContext {
    workspace: WeakEntity<WorkspaceScreen>,
    target: MessageActionTarget,
    scope: Option<Subscription>,
    phase: ContextPhase,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

enum ContextPhase {
    Loading { _task: Task<()> },
    Ready(MessageContextPage),
    Failed(MessageReferenceError),
    Closed,
}

impl WorkspaceScreen {
    pub(super) fn reveal_message_reference(
        &mut self,
        target: MessageActionTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !target.is_current(self, cx) || window.has_active_dialog(cx) {
            return;
        }
        if self
            .conversation_messages(cx)
            .iter()
            .any(|message| message.id == target.message_id && !message.is_redacted())
        {
            self.reveal_message(target.message_id, window, cx);
            return;
        }

        // A historical window is independent of the live cursor and composer draft.
        let request = context_request(self, &target, cx);
        let workspace = cx.entity();
        let focus = cx.focus_handle().tab_stop(true);
        let context = cx.new(|cx: &mut Context<MessageContext>| {
            let scope = cx.observe_in(&workspace, window, |context, workspace, window, cx| {
                if !context.target.is_current(workspace.read(cx), cx) {
                    context.close();
                    window.close_dialog(cx);
                } else {
                    cx.notify();
                }
            });
            let mut context = MessageContext {
                workspace: workspace.downgrade(),
                target,
                scope: Some(scope),
                phase: ContextPhase::Closed,
                focus: focus.clone(),
                scroll: ScrollHandle::new(),
            };
            context.load(request, window, cx);
            context
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = context.clone();
            dialog
                .title("Message context")
                .width(px(CONTEXT_WIDTH))
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| closing.update(cx, |context, _| context.close()))
                .child(context.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }
}

impl MessageContext {
    fn close(&mut self) {
        self.scope = None;
        self.phase = ContextPhase::Closed;
    }

    fn retry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let screen = workspace.read(cx);
        if self.scope.is_some() && self.target.is_current(screen, cx) {
            let request = context_request(screen, &self.target, cx);
            self.load(request, window, cx);
            self.focus.focus(window, cx);
        }
    }

    fn load(&mut self, request: MessageContextFuture, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll = ScrollHandle::new();
        self.phase = ContextPhase::Loading {
            _task: cx.spawn_in(window, async move |context, cx| {
                let result = request.await;
                let _ = context.update_in(cx, |context, _, cx| {
                    if context.scope.is_none()
                        || context.workspace.upgrade().is_none_or(|workspace| {
                            !context.target.is_current(workspace.read(cx), cx)
                        })
                    {
                        return;
                    }
                    context.phase = match result {
                        Ok(page) => {
                            if let Some(index) = page
                                .messages
                                .iter()
                                .position(|message| message.id == context.target.message_id)
                            {
                                context.scroll.scroll_to_top_of_item(index);
                            }
                            ContextPhase::Ready(page)
                        }
                        Err(error) => ContextPhase::Failed(error),
                    };
                    cx.notify();
                });
            }),
        };
        cx.notify();
    }
}

impl Render for MessageContext {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let row_width = ((viewport.width - px(space::XL)).min(px(CONTEXT_WIDTH))
            - px(2. * space::LG))
        .max(px(1.));
        let workspace = self.workspace.upgrade();
        let timeline = workspace
            .as_ref()
            .and_then(|workspace| workspace.read(cx).current_live_rooms(cx))
            .and_then(|live| live.history.timeline());
        let mut content = div()
            .id("message-context-content")
            .track_focus(&self.focus)
            .tab_stop(true)
            .text_color(rgb(palette.text))
            .text_size(px(typography::BODY))
            .on_key_down(
                cx.listener(|context, event: &gpui_kit::KeyDownEvent, window, cx| {
                    let scroll = &context.scroll;
                    let mut offset = scroll.offset();
                    let Some(y) = super::page_offset(
                        &event.keystroke.key,
                        offset.y,
                        scroll.bounds().size.height,
                        scroll.max_offset().y,
                    ) else {
                        return;
                    };
                    offset.y = y;
                    scroll.set_offset(offset);
                    window.prevent_default();
                    cx.stop_propagation();
                    window.refresh();
                }),
            );
        if timeline.is_some_and(|timeline| timeline.is_event_redacted(&self.target.message_id)) {
            return content.child(context_status("This message was deleted."));
        }
        match &self.phase {
            ContextPhase::Loading { .. } => {
                content = content.child(context_status("Loading message context…"));
            }
            ContextPhase::Failed(error) => {
                let status = match error {
                    MessageReferenceError::Unavailable => "This message is unavailable.",
                    MessageReferenceError::MissingKeys => "This message could not be decrypted.",
                    MessageReferenceError::Deleted => "This message was deleted.",
                    MessageReferenceError::RequestFailed => "Could not load message context.",
                };
                content = content.child(context_status(status));
                if matches!(
                    error,
                    MessageReferenceError::MissingKeys | MessageReferenceError::RequestFailed
                ) {
                    content = content.child(
                        Button::new("retry-message-context")
                            .compact()
                            .label("Retry")
                            .on_click(
                                cx.listener(|context, _, window, cx| context.retry(window, cx)),
                            ),
                    );
                }
            }
            ContextPhase::Ready(page) => {
                if page.missing_keys {
                    content = content.child(context_status(
                        "Some nearby messages could not be decrypted.",
                    ));
                }
                let rows = page.messages.iter().enumerate().map(|(index, message)| {
                    let message = match timeline {
                        Some(timeline) => timeline.reconcile_unloaded_message(message.clone()),
                        None => message.clone(),
                    };
                    let selected = message.id == self.target.message_id;
                    let id = if selected {
                        gpui_kit::ElementId::from("context-original-message")
                    } else {
                        ("context-message", index).into()
                    };
                    div()
                        .id(id)
                        .flex_shrink_0()
                        .when(selected, |row| {
                            row.role(Role::Group)
                                .aria_label("Original message")
                                .rounded(px(radius::MD))
                                .bg(rgb(palette.accent_soft))
                        })
                        .test_support()
                        .child(message_row(
                            index,
                            message,
                            MessageExtras::default(),
                            MessageRowStyle {
                                narrow: viewport.width < px(breakpoint::NARROW),
                                width: row_width,
                                palette,
                                format: MessageBodyFormat::Matrix,
                                header: MessageHeader::Full,
                            },
                            MessageRowAccessories::default(),
                        ))
                });
                content = content.child(
                    div()
                        .id("message-context-history")
                        .test_support()
                        .role(Role::Group)
                        .aria_label("Conversation history around the original message")
                        .flex()
                        .flex_col()
                        .max_h((viewport.height * 0.75 - px(100.)).max(px(72.)))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .children(rows),
                );
            }
            ContextPhase::Closed => {}
        }
        content
    }
}

fn context_request(
    workspace: &WorkspaceScreen,
    target: &MessageActionTarget,
    cx: &gpui_kit::App,
) -> MessageContextFuture {
    match workspace.current_live_rooms(cx) {
        Some(live) => live.source.load_message_context(
            target.account.clone(),
            target.room_id.clone(),
            target.message_id.clone(),
        ),
        None => Box::pin(async { Err(MessageReferenceError::Unavailable) }),
    }
}

fn context_status(text: &'static str) -> impl IntoElement {
    div()
        .id("message-context-status")
        .test_support()
        .role(Role::Status)
        .aria_label(text)
        .py(px(space::SM))
        .child(text)
}
