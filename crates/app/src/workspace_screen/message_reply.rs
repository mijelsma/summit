use gpui_kit::{
    AnyElement, Context, Focusable, IntoElement, SharedString, Window,
    assets::IconName,
    component::button::{Button, ButtonVariants as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::Message;

use super::WorkspaceScreen;
use crate::design::{
    components::ReplyContext,
    tokens::{color::Palette, dimension, space},
};

impl WorkspaceScreen {
    pub(super) fn start_message_reply(
        &mut self,
        target: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        if live
            .history
            .message(&target)
            .is_none_or(Message::is_redacted)
        {
            return;
        }
        self.retain_timeline_bottom(cx);
        self.composer_reply_to = Some(target);
        self.persist_composer_draft(cx);
        self.focus_composer(window, cx);
    }

    pub(super) fn composer_reply_reference(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let target = self.composer_reply_to.as_deref()?;
        let history = &self.current_live_rooms(cx)?.history;
        Some(
            div()
                .flex()
                .min_w(px(0.))
                .items_center()
                .gap(px(space::SM))
                .p(px(space::SM))
                .border_b_1()
                .border_color(rgb(palette.border))
                .child(
                    div()
                        .min_w(px(0.))
                        .flex_1()
                        .child(ReplyContext::from_message(history.message(target)).render(palette)),
                )
                .child(
                    Button::new("cancel-reply-reference")
                        .ghost()
                        .compact()
                        .icon(IconName::X)
                        .accessibility_label("Remove reply reference")
                        .tooltip("Remove reply reference")
                        .on_click(cx.listener(|screen, _, window, cx| {
                            screen.retain_timeline_bottom(cx);
                            screen.composer_reply_to = None;
                            screen.persist_composer_draft(cx);
                            screen.focus_composer(window, cx);
                        })),
                )
                .into_any_element(),
        )
    }

    pub(super) fn message_reply_reference(
        &self,
        message: &Message,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let target = message.reply_to()?;
        let original = self.reply_target(target, cx).map(|(_, original)| original);
        let context = ReplyContext::from_message(original);
        if original.is_none_or(Message::is_redacted) {
            return Some(context.render(palette).into_any_element());
        }
        let target = target.to_owned();
        let id = SharedString::from(format!("reply-reference-{}", message.id));
        Some(
            Button::new(id)
                .ghost()
                .compact()
                .accessibility_label(format!("Jump to original message · {}", context.label()))
                .tooltip("Jump to original message")
                .min_w(px(0.))
                .w_full()
                .h(px(dimension::MESSAGE_REPLY_CONTEXT))
                .px(px(0.))
                .child(context.render(palette))
                .on_click(cx.listener(move |screen, _, window, cx| {
                    if let Some((index, original)) = screen.reply_target(&target, cx)
                        && !original.is_redacted()
                    {
                        screen.scroll_to_message(index);
                        if screen.live_rooms.is_some() {
                            screen.timeline_focus.focus(window, cx);
                        }
                        cx.notify();
                    }
                }))
                .into_any_element(),
        )
    }

    fn reply_target<'a>(&'a self, id: &str, cx: &'a Context<Self>) -> Option<(usize, &'a Message)> {
        let messages = if let Some(live) = self.current_live_rooms(cx) {
            live.history.messages()
        } else if self.connection.is_none() {
            &self.workspace.selected_room()?.messages
        } else {
            return None;
        };
        messages
            .iter()
            .enumerate()
            .find(|(_, message)| message.id == id)
    }

    pub(super) fn focus_composer(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}
