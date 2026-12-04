use gpui_kit::{
    Anchor, AnyElement, Context, IntoElement, Pixels, SharedString, Task, Window,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
        popover::Popover,
    },
    prelude::*,
    px,
};
use matrix_workspace_core::{
    Message, OutgoingMessageRedaction, OutgoingReaction, ReactionError, RedactMessageError,
    RoomAccess, RoomTimeline,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    WorkspaceStatus,
    design::{
        components::{emoji_button, emoji_choices, reaction_pill, status_banner},
        tokens::color::Palette,
    },
};

#[derive(Default)]
pub(super) struct MessageReactions {
    pending: Option<PendingReaction>,
    failed: Option<(ReactionAttempt, ReactionError)>,
}

struct PendingReaction {
    attempt: ReactionAttempt,
    _task: Task<()>,
}

#[derive(Clone)]
struct ReactionAttempt {
    target: MessageActionTarget,
    key: String,
    operation: ReactionOperation,
}

#[derive(Clone)]
enum ReactionOperation {
    Add(OutgoingReaction),
    Remove(Vec<OutgoingMessageRedaction>),
}

impl MessageReactions {
    pub(super) fn interrupt(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.failed = Some((pending.attempt, ReactionError::RequestFailed));
        }
    }
}

impl ReactionAttempt {
    async fn execute(&self, source: &dyn RoomAccess) -> Result<RoomTimeline, ReactionError> {
        let account = &self.target.account;
        let mut update = RoomTimeline::default();
        match &self.operation {
            ReactionOperation::Add(request) => {
                update.reactions.push(
                    source
                        .send_reaction(account.clone(), request.clone())
                        .await?,
                );
            }
            ReactionOperation::Remove(requests) => {
                for request in requests {
                    source
                        .redact_message(account.clone(), request.clone())
                        .await
                        .map_err(|error| match error {
                            RedactMessageError::RoomUnavailable => ReactionError::RoomUnavailable,
                            RedactMessageError::MessageUnavailable => {
                                ReactionError::MessageUnavailable
                            }
                            RedactMessageError::PermissionDenied => ReactionError::PermissionDenied,
                            RedactMessageError::RequestFailed => ReactionError::RequestFailed,
                        })?;
                    update.redactions.push(request.target_id.clone());
                }
            }
        }
        Ok(update)
    }
}

impl WorkspaceScreen {
    pub(super) fn reaction_picker(
        &self,
        target: MessageActionTarget,
        size: Pixels,
        pending: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let screen = cx.weak_entity();
        let id = SharedString::from(format!(
            "reaction-picker-{}-{}-{}-{}",
            target.account.homeserver(),
            target.account.user_id(),
            target.room_id,
            target.message_id,
        ));
        let button = emoji_button(
            SharedString::from(format!("message-react-{}", target.message_id)),
            "React with emoji",
        )
        .w(size)
        .h(size)
        .disabled(pending);
        Popover::new(id)
            .anchor(Anchor::TopRight)
            .trigger(button)
            .content(move |_, _, cx| {
                let picker = cx.weak_entity();
                let screen = screen.clone();
                let target = target.clone();
                emoji_choices("reaction-choice", move |emoji, window, cx| {
                    let _ = picker.update(cx, |picker, cx| picker.dismiss(window, cx));
                    let _ = screen.update(cx, |screen, cx| {
                        screen.change_reaction(target.clone(), emoji, window, cx);
                    });
                })
            })
            .into_any_element()
    }

    pub(super) fn reaction_pending(&self, cx: &Context<Self>) -> bool {
        self.current_live_rooms(cx)
            .is_some_and(|live| live.reactions.pending.is_some())
    }

    pub(super) fn message_reaction_chips(
        &self,
        message: &Message,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(live) = self.current_live_rooms(cx) else {
            return Vec::new();
        };
        let Some(target) = self.message_action_target(message, cx) else {
            return Vec::new();
        };
        let Some(timeline) = live.history.timeline() else {
            return Vec::new();
        };
        timeline
            .reaction_summaries(&target.message_id, target.account.user_id())
            .into_iter()
            .map(|reaction| {
                let id =
                    SharedString::from(format!("reaction-{}-{}", target.message_id, reaction.key));
                let action = if reaction.selected {
                    "Remove your reaction"
                } else {
                    "Add your reaction"
                };
                let mut people = reaction.reactors[..reaction.reactors.len().min(3)].join(", ");
                let extra = reaction.count().saturating_sub(3);
                if extra != 0 {
                    people.push_str(&format!(" and {extra} more"));
                }
                let label = format!(
                    "{} · {} · {action} · {people}",
                    reaction.key,
                    reaction.count()
                );
                let display = format!("{} {}", reaction.key, reaction.count());
                let target = target.clone();
                Button::new(id)
                    .ghost()
                    .compact()
                    .px(px(0.))
                    .h(px(26.))
                    .disabled(live.reactions.pending.is_some())
                    .toggled(reaction.selected)
                    .accessibility_label(label)
                    .tooltip(people)
                    .child(reaction_pill(display, palette, reaction.selected))
                    .on_click(cx.listener(move |screen, _, window, cx| {
                        screen.change_reaction(target.clone(), &reaction.key, window, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn reaction_failure_banner(
        &self,
        room_id: &str,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let live = self.current_live_rooms(cx)?;
        let (attempt, error) = live.reactions.failed.as_ref()?;
        live.history
            .message(&attempt.target.message_id)
            .filter(|message| !message.is_redacted())?;
        if attempt.target.room_id != room_id {
            return None;
        }
        let kind = if *error == ReactionError::PermissionDenied {
            WorkspaceStatus::ReactionDenied
        } else {
            WorkspaceStatus::ReactionFailed
        };
        let retry = attempt.clone();
        Some(
            status_banner(
                kind,
                palette,
                Some(
                    Button::new("retry-reaction")
                        .compact()
                        .label("Retry")
                        .on_click(cx.listener(move |screen, _, window, cx| {
                            screen.submit_reaction(retry.clone(), window, cx)
                        }))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
        )
    }

    pub(super) fn change_reaction(
        &mut self,
        target: MessageActionTarget,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let Some(timeline) = live.history.timeline() else {
            return;
        };
        if !target.is_current(self, cx)
            || live
                .history
                .message(&target.message_id)
                .is_none_or(Message::is_redacted)
        {
            return;
        }
        let existing = timeline.reaction_ids(&target.message_id, key, target.account.user_id());
        let removing = !existing.is_empty();
        let retry = live
            .reactions
            .failed
            .as_ref()
            .map(|(attempt, _)| attempt)
            .filter(|attempt| {
                attempt.target.room_id == target.room_id
                    && attempt.target.message_id == target.message_id
                    && attempt.key == key
                    && removing == matches!(attempt.operation, ReactionOperation::Remove(_))
            });
        if let Some(retry) = retry {
            self.submit_reaction(retry.clone(), window, cx);
            return;
        }
        let operation = if removing {
            ReactionOperation::Remove(
                existing
                    .into_iter()
                    .map(|id| OutgoingMessageRedaction::new(target.room_id.clone(), id))
                    .collect(),
            )
        } else {
            let Some(request) = OutgoingReaction::new(
                target.room_id.clone(),
                target.message_id.clone(),
                key.to_owned(),
            ) else {
                return;
            };
            ReactionOperation::Add(request)
        };
        self.submit_reaction(
            ReactionAttempt {
                target,
                key: key.to_owned(),
                operation,
            },
            window,
            cx,
        );
    }

    fn submit_reaction(
        &mut self,
        attempt: ReactionAttempt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !attempt.target.is_current(self, cx)
            || self
                .current_live_rooms(cx)
                .and_then(|live| live.history.message(&attempt.target.message_id))
                .is_none_or(Message::is_redacted)
        {
            return;
        }
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if live.reactions.pending.is_some() {
            return;
        }
        live.reactions.failed = None;
        let source = live.source.clone();
        let pending = attempt.clone();
        let task = cx.spawn_in(window, async move |screen, cx| {
            let result = attempt.execute(source.as_ref()).await;
            let _ = screen.update_in(cx, |screen, _, cx| {
                if screen.active_account(cx) != Some(&attempt.target.account) {
                    return;
                }
                let selected = attempt.target.is_current(screen, cx);
                let follow_latest = screen.timeline_is_at_latest();
                let Some(live) = &mut screen.live_rooms else {
                    return;
                };
                if live.reactions.pending.take().is_none() {
                    return;
                }
                match result {
                    Ok(update) => {
                        if let Some(last) = live
                            .history
                            .record_update(&attempt.target.room_id, selected, update)
                            .and_then(|len| len.checked_sub(1))
                            && follow_latest
                        {
                            screen.scroll_to_message(last);
                        }
                    }
                    Err(error) => live.reactions.failed = Some((attempt, error)),
                }
                cx.notify();
            });
        });
        live.reactions.pending = Some(PendingReaction {
            attempt: pending,
            _task: task,
        });
        cx.notify();
    }
}
