use std::rc::Rc;

use gpui_kit::component::{
    Disableable as _,
    button::{Button, ButtonVariants as _},
    input::{IndentInline, OutdentInline, Textarea, TextareaState},
};
use gpui_kit::{
    AnyElement, App, Entity, IntoElement, Role, TestSupportExt as _, Window, div, prelude::*, px,
    rgb,
};
use matrix_workspace_core::SendTextError;

use super::{
    composer_toolbar::{composer_toolbar, format_shortcut},
    emoji_trigger,
};
use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

#[derive(Clone, Copy)]
pub(crate) enum ComposerDelivery {
    Idle,
    Sending,
    Failed(SendTextError),
}

type SubmitMessage = Rc<dyn Fn(&mut Window, &mut App)>;

pub(crate) struct ComposerSubmission {
    pub(crate) state: ComposerDelivery,
    pub(crate) can_send: bool,
    pub(crate) file_button: Option<&'static str>,
    pub(crate) file_error: Option<&'static str>,
    pub(crate) draft_error: Option<&'static str>,
    pub(crate) actions: Vec<AnyElement>,
    pub(crate) attachment: Option<AnyElement>,
    pub(crate) reply: Option<AnyElement>,
    pub(crate) typing: Option<String>,
    pub(crate) submit: SubmitMessage,
}

pub(crate) enum ComposerPlacement {
    Conversation { narrow: bool },
    Dialog,
}

pub(crate) fn composer(
    state: Entity<TextareaState>,
    prompt: String,
    placement: ComposerPlacement,
    palette: Palette,
    submission: Option<ComposerSubmission>,
) -> impl IntoElement {
    let preview = submission.is_none();
    let delivery = submission
        .as_ref()
        .map_or(ComposerDelivery::Idle, |submission| submission.state);
    let file_error = submission
        .as_ref()
        .and_then(|submission| submission.file_error);
    let draft_error = submission
        .as_ref()
        .and_then(|submission| submission.draft_error);
    let file_button = submission
        .as_ref()
        .and_then(|submission| submission.file_button);
    let can_send = submission
        .as_ref()
        .is_some_and(|submission| submission.can_send);
    let (actions, attachment, reply, typing, submit) =
        submission.map_or((Vec::new(), None, None, None, None), |submission| {
            (
                submission.actions,
                submission.attachment,
                submission.reply,
                submission.typing,
                Some(submission.submit),
            )
        });
    let failure = match delivery {
        ComposerDelivery::Failed(error) => Some(match error {
            SendTextError::RoomUnavailable => {
                "This conversation is unavailable in the active session."
            }
            SendTextError::PermissionDenied => {
                "The homeserver denied this send. Your draft is still here."
            }
            SendTextError::ReplyUnavailable => {
                "The original message is unavailable. You can remove the reply reference and send your draft."
            }
            SendTextError::RequestFailed => {
                "The message could not be sent. Your draft is still here."
            }
        }),
        _ => None,
    };
    let label = file_button.unwrap_or(if matches!(delivery, ComposerDelivery::Sending) {
        "Sending…"
    } else {
        "Send"
    });
    let send = Button::new("composer-send")
        .primary()
        .compact()
        .disabled(!can_send)
        .label(label)
        .on_click(move |_, window, cx| {
            if let Some(submit) = &submit {
                submit(window, cx);
            }
        });
    let shortcut_editor = state.clone();
    let region = div()
        .id("composer-region")
        .min_h(px(dimension::COMPOSER_MIN));
    let region = match placement {
        ComposerPlacement::Conversation { narrow } => region
            .px(px(if narrow { space::LG } else { space::XXL }))
            .pt(px(space::SM))
            .pb(px(if narrow { space::MD } else { space::XL }))
            .bg(rgb(palette.surface)),
        ComposerPlacement::Dialog => region,
    };
    region
        .children(
            [
                ("composer-send-failed", file_error.or(failure)),
                ("composer-draft-storage-error", draft_error),
            ]
            .into_iter()
            .filter_map(|(id, notice)| {
                let text = notice?;
                Some(
                    div()
                        .id(id)
                        .test_support()
                        .role(Role::Status)
                        .aria_label(text)
                        .pb(px(space::XS))
                        .text_size(px(typography::SECTION))
                        .text_color(rgb(palette.danger))
                        .child(text),
                )
            }),
        )
        .child(
            div()
                .id("message-composer")
                .test_support()
                .capture_key_down(move |event, window, cx| {
                    format_shortcut(&shortcut_editor, event, window, cx);
                })
                // Plain GPUI textareas use these actions for indentation. The
                // message editor belongs to the workspace's tab order.
                .capture_action(|_: &IndentInline, window, cx| {
                    window.focus_next(cx);
                    cx.stop_propagation();
                })
                .capture_action(|_: &OutdentInline, window, cx| {
                    window.focus_prev(cx);
                    cx.stop_propagation();
                })
                .overflow_hidden()
                .rounded(px(radius::MD))
                .border_1()
                .border_color(rgb(palette.border_strong))
                .bg(rgb(palette.surface))
                .children(reply)
                .child(composer_toolbar(&state, palette))
                .child(
                    Textarea::new(&state)
                        .appearance(false)
                        .bordered(false)
                        .aria_label(prompt)
                        .w_full()
                        .h(px(48.)),
                )
                .children(attachment)
                .child(
                    div()
                        .h(px(40.))
                        .px(px(space::SM))
                        .flex()
                        .items_center()
                        .justify_between()
                        .border_t_1()
                        .border_color(rgb(palette.border))
                        .child(
                            div()
                                .min_w(px(0.))
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap(px(space::XS))
                                .children(actions)
                                .children(typing.map(|label| {
                                    div()
                                        .id("composer-typing-status")
                                        .test_support()
                                        .role(Role::Status)
                                        .aria_label(label.clone())
                                        .min_w(px(0.))
                                        .truncate()
                                        .text_size(px(typography::SECTION))
                                        .text_color(rgb(palette.text_muted))
                                        .child(label)
                                }))
                                .when(preview, |actions| {
                                    actions
                                        .child(Button::new("composer-add").compact().label("+"))
                                        .child(emoji_trigger().disabled(true))
                                }),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(space::SM))
                                .child(
                                    div()
                                        .text_size(px(typography::SECTION))
                                        .text_color(rgb(palette.text_muted))
                                        .child("Shift+Enter for new line"),
                                )
                                .child(send),
                        ),
                ),
        )
}
