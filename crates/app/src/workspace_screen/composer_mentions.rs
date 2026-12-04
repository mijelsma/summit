use std::rc::Rc;

use gpui_kit::{
    Anchor, AnyElement, Context, ElementId, Entity, Focusable, Hsla, IntoElement, Render, Role,
    SharedString, Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _,
        button::{Button, ButtonVariants as _},
        input::{InlineToken, Input, InputContent, InputEvent, InputState},
        popover::Popover,
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{AuthenticatedAccount, MessageMention, RoomAccess, RoomMentionTargets};

use super::{WorkspaceScreen, live_rooms::LiveRooms};
use crate::design::tokens::{dimension, space, typography};

enum Participants {
    Loading { _task: Task<()> },
    Ready(RoomMentionTargets),
    Failed,
}

pub(super) struct ComposerMentionPicker {
    source: Rc<dyn RoomAccess>,
    account: AuthenticatedAccount,
    room_id: String,
    screen: WeakEntity<WorkspaceScreen>,
    query: Entity<InputState>,
    _query_changes: Subscription,
    participants: Participants,
}

impl ComposerMentionPicker {
    fn new(
        source: Rc<dyn RoomAccess>,
        account: AuthenticatedAccount,
        room_id: String,
        screen: WeakEntity<WorkspaceScreen>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Find someone"));
        let query_changes = cx.subscribe_in(&query, window, |_, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let mut picker = Self {
            source,
            account,
            room_id,
            screen,
            query,
            _query_changes: query_changes,
            participants: Participants::Failed,
        };
        picker.load(window, cx);
        picker
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let load = self
            .source
            .load_room_mention_targets(self.account.clone(), self.room_id.clone());
        let task = cx.spawn_in(window, async move |picker, cx| {
            let result = load.await;
            let _ = picker.update_in(cx, |picker, _, cx| {
                picker.participants = result.map_or(Participants::Failed, Participants::Ready);
                cx.notify();
            });
        });
        self.participants = Participants::Loading { _task: task };
        cx.notify();
    }

    fn choose(&self, source: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mention) = MessageMention::in_markdown(&source).pop() else {
            return;
        };
        let token = InlineToken::new(mention.target.identifier(), source).with_label(mention.label);
        let _ = self.screen.update(cx, |screen, cx| {
            if screen.active_account(cx) != Some(&self.account)
                || screen
                    .workspace
                    .selected_room()
                    .is_none_or(|room| room.id != self.room_id)
            {
                return;
            }
            screen.set_mention_picker(None, cx);
            screen.focus_composer(window, cx);
            screen.composer.update(cx, |composer, cx| {
                let _ = composer.replace_with_token(token, window, cx);
            });
        });
    }
}

impl Render for ComposerMentionPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = px(dimension::MENTION_PICKER_WIDTH)
            .min(window.viewport_size().width - px(2. * space::XL));
        let muted = cx.theme().muted_foreground;
        let status = |text| {
            div()
                .text_size(px(typography::META))
                .text_color(muted)
                .child(text)
        };
        let results = match &self.participants {
            Participants::Loading { .. } => status("Loading room members…").into_any_element(),
            Participants::Failed => div()
                .flex()
                .flex_col()
                .gap(px(space::SM))
                .child(status("Couldn’t load room members."))
                .child(
                    Button::new("retry-mention-members")
                        .compact()
                        .label("Retry")
                        .on_click(cx.listener(|picker, _, window, cx| picker.load(window, cx))),
                )
                .into_any_element(),
            Participants::Ready(targets) => {
                let query = self.query.read(cx).value().trim().to_lowercase();
                let peers: Vec<_> = targets
                    .members
                    .iter()
                    .filter(|member| {
                        member.label().to_lowercase().contains(&query)
                            || member.user_id().to_lowercase().contains(&query)
                    })
                    .take(24)
                    .collect();
                let offer_room = targets.can_mention_room
                    && ["@room", "everyone"]
                        .iter()
                        .any(|label| label.contains(&query));
                if peers.is_empty() && !offer_room {
                    status(if targets.members.is_empty() {
                        "No other joined members."
                    } else {
                        "No matching room members."
                    })
                    .into_any_element()
                } else {
                    div()
                        .id("mention-picker-results")
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_h(px(dimension::MENTION_PICKER_LIST_HEIGHT))
                        .overflow_y_scroll()
                        .when(offer_room, |list| {
                            list.child(
                                mention_choice(
                                    "mention-entire-room",
                                    "@room",
                                    "Notify everyone in this room",
                                    "Mention everyone in this room",
                                    muted,
                                )
                                .on_click(cx.listener(
                                    |picker, _, window, cx| {
                                        picker.choose(
                                            MessageMention::room_markdown(&picker.room_id),
                                            window,
                                            cx,
                                        )
                                    },
                                )),
                            )
                        })
                        .children(peers.into_iter().map(|member| {
                            let member = member.clone();
                            mention_choice(
                                SharedString::from(format!("mention-person-{}", member.user_id())),
                                member.label().to_owned(),
                                member.user_id().to_owned(),
                                format!("Mention {}, {}", member.label(), member.user_id()),
                                muted,
                            )
                            .on_click(cx.listener(
                                move |picker, _, window, cx| {
                                    picker.choose(
                                        MessageMention::user_markdown(&member),
                                        window,
                                        cx,
                                    )
                                },
                            ))
                        }))
                        .into_any_element()
                }
            }
        };
        div()
            .id("composer-mention-picker")
            .test_support()
            .role(Role::Group)
            .aria_label("Mention in this room")
            .w(width)
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(
                Input::new(&self.query)
                    .aria_label("Find room members")
                    .cleanable(true),
            )
            .child(results)
    }
}

fn mention_choice(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    accessibility_label: impl Into<SharedString>,
    muted: Hsla,
) -> Button {
    Button::new(id)
        .ghost()
        .w_full()
        .h(px(dimension::MENTION_PICKER_ROW_HEIGHT))
        .accessibility_label(accessibility_label)
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .min_w_0()
                .child(div().truncate().child(title.into()))
                .child(
                    div()
                        .truncate()
                        .text_size(px(typography::SECTION))
                        .text_color(muted)
                        .child(detail.into()),
                ),
        )
}

impl WorkspaceScreen {
    pub(super) fn refresh_composer_mentions(&self, cx: &mut Context<Self>) {
        self.composer.update(cx, |editor, cx| {
            let value = editor.value();
            if editor.tokens().is_empty() && !value.contains("](") {
                return;
            }
            // A line-level formatting operation can replace the bytes of a
            // chip. Rebuild annotations from the send parser for that change
            // as well as Undo/Redo, without adding a separate history entry.
            let _ = editor.set_tokens(mention_input_content(value.to_string()), cx);
        });
    }

    pub(super) fn composer_mention_trigger(
        &self,
        account: &AuthenticatedAccount,
        room_id: &str,
        live: &LiveRooms,
        cx: &Context<Self>,
    ) -> AnyElement {
        let account = account.clone();
        let room_id = room_id.to_owned();
        let screen = cx.weak_entity();
        let source = live.source.clone();
        Popover::new("composer-mentions")
            .anchor(Anchor::BottomLeft)
            .open(live.mention_picker.is_some())
            .on_open_change(move |open, window, cx| {
                let _ = screen.update(cx, |workspace, cx| {
                    if !open {
                        workspace.set_mention_picker(None, cx);
                        return;
                    }
                    if workspace.active_account(cx) != Some(&account)
                        || workspace
                            .workspace
                            .selected_room()
                            .is_none_or(|room| room.id != room_id)
                    {
                        return;
                    }
                    let picker = cx.new(|cx| {
                        ComposerMentionPicker::new(
                            source.clone(),
                            account.clone(),
                            room_id.clone(),
                            screen.clone(),
                            window,
                            cx,
                        )
                    });
                    let pending = picker.downgrade();
                    workspace.set_mention_picker(Some(picker), cx);
                    window.defer(cx, move |window, cx| {
                        if let Some(picker) = pending.upgrade() {
                            picker
                                .read(cx)
                                .query
                                .read(cx)
                                .focus_handle(cx)
                                .focus(window, cx);
                        }
                    });
                });
            })
            .trigger(
                Button::new("composer-mention")
                    .ghost()
                    .compact()
                    .label("@")
                    .accessibility_label("Add a mention")
                    .tooltip("Add a mention"),
            )
            .children(live.mention_picker.clone())
            .into_any_element()
    }

    fn set_mention_picker(
        &mut self,
        mention_picker: Option<Entity<ComposerMentionPicker>>,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = &mut self.live_rooms {
            live.mention_picker = mention_picker;
        }
        cx.notify();
    }
}

pub(super) fn mention_input_content(text: String) -> InputContent {
    let mentions = MessageMention::in_markdown(&text);
    let mut content = InputContent::new(text);
    for mention in mentions {
        let token = InlineToken::new(
            mention.target.identifier(),
            &content.text()[mention.range.clone()],
        )
        .with_label(mention.label);
        if let Ok(annotated) = content.clone().with_token(mention.range, token) {
            content = annotated;
        }
    }
    content
}
