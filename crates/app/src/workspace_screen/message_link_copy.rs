use gpui_kit::{
    AnyElement, App, ClipboardItem, Context, IntoElement, Task,
    assets::IconName,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    WorkspaceStatus,
    design::{
        components::status_banner,
        tokens::{color::Palette, space},
    },
};

#[derive(Default)]
pub(super) enum MessageLinkCopy {
    #[default]
    Idle,
    Copying {
        _task: Task<()>,
    },
    #[cfg(target_arch = "wasm32")]
    Ready {
        link: String,
        target: MessageActionTarget,
    },
    Copied,
    Failed(MessageActionTarget),
}

impl WorkspaceScreen {
    pub(super) fn copy_message_link(
        &mut self,
        target: MessageActionTarget,
        cx: &mut Context<Self>,
    ) {
        if !self.can_copy_message_link(&target, cx) {
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let request = live.source.message_permalink(
            target.account.clone(),
            target.room_id.clone(),
            target.message_id.clone(),
        );
        self.message_link_copy = MessageLinkCopy::Copying {
            _task: cx.spawn(async move |screen, cx| {
                let result = request.await;
                let _ = screen.update(cx, |screen, cx| {
                    screen.message_link_copy = if !screen.can_copy_message_link(&target, cx) {
                        MessageLinkCopy::Idle
                    } else {
                        match result {
                            #[cfg(target_arch = "wasm32")]
                            Ok(link) => MessageLinkCopy::Ready { link, target },
                            #[cfg(not(target_arch = "wasm32"))]
                            Ok(link) => {
                                cx.write_to_clipboard(ClipboardItem::new_string(link));
                                MessageLinkCopy::Copied
                            }
                            Err(_) => MessageLinkCopy::Failed(target),
                        }
                    };
                    cx.notify();
                });
            }),
        };
        cx.notify();
    }

    fn can_copy_message_link(&self, target: &MessageActionTarget, cx: &App) -> bool {
        target.is_current(self, cx)
            && target.message_id.starts_with('$')
            && self
                .current_live_rooms(cx)
                .and_then(|live| live.history.message(&target.message_id))
                .map_or_else(
                    || self.has_available_reference(&target.message_id, cx),
                    |message| !message.is_redacted(),
                )
    }

    pub(super) fn message_link_notice(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let dismiss = || {
            Button::new("dismiss-message-link-notice")
                .ghost()
                .compact()
                .icon(IconName::X)
                .accessibility_label("Dismiss message link status")
                .on_click(cx.listener(|screen, _, _, cx| {
                    screen.message_link_copy = MessageLinkCopy::Idle;
                    cx.notify();
                }))
        };
        let (status, action) = match &self.message_link_copy {
            MessageLinkCopy::Idle => return None,
            MessageLinkCopy::Copying { .. } => (WorkspaceStatus::CopyingMessageLink, None),
            #[cfg(target_arch = "wasm32")]
            MessageLinkCopy::Ready { target, .. } if !self.can_copy_message_link(target, cx) => {
                return None;
            }
            #[cfg(target_arch = "wasm32")]
            MessageLinkCopy::Ready { .. } => (
                WorkspaceStatus::MessageLinkReady,
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::XS))
                        .child(
                            Button::new("copy-prepared-message-link")
                                .compact()
                                .label("Copy link")
                                .on_click(cx.listener(|screen, _, _, cx| {
                                    // Clipboard writes in browsers need a direct input gesture.
                                    if let MessageLinkCopy::Ready { link, target } =
                                        &screen.message_link_copy
                                        && screen.can_copy_message_link(target, cx)
                                    {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            link.clone(),
                                        ));
                                        screen.message_link_copy = MessageLinkCopy::Copied;
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(dismiss())
                        .into_any_element(),
                ),
            ),
            MessageLinkCopy::Copied => (
                WorkspaceStatus::MessageLinkCopied,
                Some(dismiss().into_any_element()),
            ),
            MessageLinkCopy::Failed(target) => {
                let target = target.clone();
                let retry = self.can_copy_message_link(&target, cx).then(|| {
                    Button::new("retry-message-link")
                        .compact()
                        .label("Retry")
                        .on_click(cx.listener(move |screen, _, _, cx| {
                            screen.copy_message_link(target.clone(), cx)
                        }))
                });
                (
                    WorkspaceStatus::MessageLinkFailed,
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::XS))
                            .children(retry)
                            .child(dismiss())
                            .into_any_element(),
                    ),
                )
            }
        };
        Some(status_banner(status, palette, action).into_any_element())
    }
}
