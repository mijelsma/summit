use gpui_kit::{
    AnyElement, Context, IntoElement, Role, Task, TestSupportExt as _,
    component::{
        Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};

use super::{WorkspaceScreen, message_actions::MessageActionTarget};
use crate::{
    WorkspaceStatus,
    design::{
        components::status_banner,
        tokens::{color::Palette, space, typography},
    },
};

#[derive(Default)]
pub(super) struct ConversationBookmarks {
    list: BookmarkList,
    write: BookmarkWrite,
}

#[derive(Default)]
enum BookmarkList {
    #[default]
    Idle,
    Loading {
        _task: Task<()>,
    },
    Ready(Vec<String>),
    Failed,
}

#[derive(Default)]
enum BookmarkWrite {
    #[default]
    Idle,
    Saving {
        _task: Task<()>,
    },
    Failed {
        target: MessageActionTarget,
        bookmarked: bool,
    },
}

impl ConversationBookmarks {
    pub(super) fn ids(&self) -> &[String] {
        match &self.list {
            BookmarkList::Ready(ids) => ids,
            _ => &[],
        }
    }

    pub(super) fn pending(&self) -> bool {
        matches!(self.write, BookmarkWrite::Saving { .. })
    }
}

impl WorkspaceScreen {
    pub(super) fn load_bookmarks(&mut self, cx: &mut Context<Self>) {
        if matches!(self.bookmarks.list, BookmarkList::Loading { .. }) || self.bookmarks.pending() {
            return;
        }
        let Some(store) = self.bookmark_store.clone() else {
            return;
        };
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(room_id) = self.workspace.selected_room().map(|room| room.id.clone()) else {
            return;
        };
        self.bookmarks.list = BookmarkList::Loading {
            _task: cx.spawn(async move |screen, cx| {
                let result = store.load_bookmarks(account.clone(), room_id.clone()).await;
                let _ = screen.update(cx, |screen, cx| {
                    if screen.is_selected_conversation(&account, &room_id, cx) {
                        screen.bookmarks.list =
                            result.map_or(BookmarkList::Failed, BookmarkList::Ready);
                        screen.refresh_message_references(cx);
                        cx.notify();
                    }
                });
            }),
        };
        cx.notify();
    }

    pub(super) fn bookmark_state(&self, event_id: &str) -> Option<bool> {
        let BookmarkList::Ready(ids) = &self.bookmarks.list else {
            return None;
        };
        event_id
            .starts_with('$')
            .then(|| ids.iter().any(|id| id == event_id))
    }

    pub(super) fn set_message_bookmarked(
        &mut self,
        target: MessageActionTarget,
        bookmarked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(store) = self.bookmark_store.clone() else {
            return;
        };
        if !target.is_current(self, cx)
            || self.bookmarks.pending()
            || self.bookmark_state(&target.message_id) != Some(!bookmarked)
        {
            return;
        }
        if bookmarked
            && !self.current_live_rooms(cx).is_some_and(|live| {
                live.history
                    .message(&target.message_id)
                    .is_some_and(|message| !message.is_redacted())
            })
        {
            return;
        }
        self.bookmarks.write = BookmarkWrite::Saving {
            _task: cx.spawn(async move |screen, cx| {
                let saved = store
                    .set_bookmark(
                        target.account.clone(),
                        target.room_id.clone(),
                        target.message_id.clone(),
                        bookmarked,
                    )
                    .await;
                // Re-read the collection after saving so changes to other
                // bookmarks from another window are incorporated as well.
                let list = if saved.is_ok() {
                    Some(
                        store
                            .load_bookmarks(target.account.clone(), target.room_id.clone())
                            .await,
                    )
                } else {
                    None
                };
                let _ = screen.update(cx, |screen, cx| {
                    if target.is_current(screen, cx) {
                        if let Some(list) = list {
                            screen.bookmarks.write = BookmarkWrite::Idle;
                            screen.bookmarks.list =
                                list.map_or(BookmarkList::Failed, BookmarkList::Ready);
                            screen.refresh_message_references(cx);
                        } else {
                            screen.bookmarks.write = BookmarkWrite::Failed { target, bookmarked };
                        }
                        cx.notify();
                    }
                });
            }),
        };
        cx.notify();
    }

    pub(super) fn remove_bookmark_button(
        &self,
        target: MessageActionTarget,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(format!("remove-bookmark:{}", target.message_id))
            .ghost()
            .compact()
            .label("Remove bookmark")
            .disabled(self.bookmarks.pending())
            .on_click(cx.listener(move |screen, _, _, cx| {
                screen.set_message_bookmarked(target.clone(), false, cx)
            }))
    }

    pub(super) fn render_bookmarks_status(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let (label, retry) = match &self.bookmarks.list {
            BookmarkList::Ready(_) => return None,
            BookmarkList::Failed => ("Couldn’t load bookmarks", true),
            BookmarkList::Idle | BookmarkList::Loading { .. } => ("Loading bookmarks…", false),
        };
        Some(
            div()
                .id("bookmark-list-status")
                .test_support()
                .role(Role::Status)
                .aria_label(label)
                .flex()
                .flex_1()
                .flex_col()
                .items_center()
                .gap(px(space::SM))
                .pt(px(space::XXL))
                .text_color(rgb(palette.text_muted))
                .text_size(px(typography::META))
                .child(label)
                .when(retry, |pane| {
                    pane.child(
                        Button::new("retry-bookmark-list")
                            .compact()
                            .label("Retry")
                            .on_click(cx.listener(|screen, _, _, cx| screen.load_bookmarks(cx))),
                    )
                })
                .into_any_element(),
        )
    }

    pub(super) fn bookmark_notice(
        &self,
        palette: Palette,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let BookmarkWrite::Failed { target, bookmarked } = &self.bookmarks.write else {
            return None;
        };
        let target = target.clone();
        let bookmarked = *bookmarked;
        let retry = Button::new("retry-bookmark")
            .compact()
            .label("Retry")
            .on_click(cx.listener(move |screen, _, _, cx| {
                screen.set_message_bookmarked(target.clone(), bookmarked, cx)
            }));
        let dismiss = Button::new("dismiss-bookmark-notice")
            .ghost()
            .compact()
            .label("Dismiss")
            .on_click(cx.listener(|screen, _, _, cx| {
                screen.bookmarks.write = BookmarkWrite::Idle;
                cx.notify();
            }));
        Some(
            status_banner(
                WorkspaceStatus::BookmarkSaveFailed,
                palette,
                Some(
                    div()
                        .flex()
                        .gap(px(space::XS))
                        .child(retry)
                        .child(dismiss)
                        .into_any_element(),
                ),
            )
            .into_any_element(),
        )
    }
}
