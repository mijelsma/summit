use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

use gpui_kit::{
    AnyElement, App, ClickEvent, Context, IntoElement, Role, Task, TestSupportExt as _,
    assets::IconName,
    component::{Disableable as _, button::Button},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{Room, RoomFavorite, RoomKind};

use super::WorkspaceScreen;
use crate::design::tokens::{color::Palette, space, typography};

#[derive(Default)]
pub(super) struct FavoriteChanges {
    rooms: HashMap<String, FavoriteChange>,
}

struct FavoriteChange {
    desired: bool,
    pending: Option<Task<()>>,
}

impl FavoriteChanges {
    pub(super) fn reconcile(&mut self, rooms: &[Room]) -> bool {
        let count = self.rooms.len();
        self.rooms.retain(|id, change| {
            rooms.iter().any(|room| {
                room.id == *id
                    && room.kind == RoomKind::Channel
                    && room.favorite.is_some() != change.desired
            })
        });
        count != self.rooms.len()
    }
}

impl WorkspaceScreen {
    pub(super) fn room_favorite_control(
        &self,
        room: &Room,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if room.kind != RoomKind::Channel || !self.can_edit_favorites(cx) {
            return None;
        }
        let is_favorite = room.favorite.is_some();
        let is_pending = self
            .favorite_change(room, cx)
            .is_some_and(|change| change.pending.is_some());
        let label = if is_favorite {
            "Unstar channel"
        } else {
            "Star channel"
        };
        let on_click = self.favorite_action(room, !is_favorite, cx);
        Some(
            Button::new("toggle-room-favorite")
                .compact()
                .flex_shrink_0()
                .icon(if is_favorite {
                    IconName::StarFill
                } else {
                    IconName::Star
                })
                .when(is_favorite, |button| button.text_color(rgb(palette.accent)))
                .accessibility_label(if is_pending {
                    "Saving starred channel"
                } else {
                    label
                })
                .tooltip(label)
                .toggled(is_favorite)
                .loading(is_pending)
                .disabled(is_pending)
                .on_click(on_click)
                .into_any_element(),
        )
    }

    pub(super) fn room_favorite_notice(
        &self,
        room: &Room,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let change = self.favorite_change(room, cx)?;
        if change.pending.is_some() {
            return None;
        }
        Some(
            div()
                .id("room-favorite-save-failed")
                .test_support()
                .role(Role::Alert)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(space::SM))
                .px(px(space::LG))
                .py(px(space::XS))
                .text_size(px(typography::META))
                .text_color(rgb(palette.text))
                .bg(rgb(palette.surface_subtle))
                .child(if change.desired {
                    "Couldn’t star this channel."
                } else {
                    "Couldn’t unstar this channel."
                })
                .child(
                    Button::new("retry-room-favorite")
                        .compact()
                        .label("Retry")
                        .on_click(self.favorite_action(room, change.desired, cx)),
                )
                .into_any_element(),
        )
    }

    fn can_edit_favorites(&self, cx: &App) -> bool {
        self.current_live_rooms(cx).is_some() || self.connection.is_none()
    }

    fn favorite_change(&self, room: &Room, cx: &App) -> Option<&FavoriteChange> {
        self.current_live_rooms(cx)?.favorites.rooms.get(&room.id)
    }

    fn favorite_action(
        &self,
        room: &Room,
        desired: bool,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut gpui_kit::Window, &mut App) + use<> {
        let account = self.active_account(cx).cloned();
        let room_id = room.id.clone();
        let screen = cx.weak_entity();
        move |_, _, cx| {
            let _ = screen.update(cx, |screen, cx| {
                if screen.is_selected_conversation(account.as_ref(), &room_id, cx) {
                    screen.change_room_favorite(&room_id, desired, cx);
                }
            });
        }
    }

    fn change_room_favorite(&mut self, room_id: &str, desired: bool, cx: &mut Context<Self>) {
        let Some(room) = self.workspace.selected_room() else {
            return;
        };
        if room.kind != RoomKind::Channel || room.favorite.is_some() == desired {
            return;
        }
        if self.connection.is_none() {
            self.workspace.update_room_favorites(BTreeMap::from([(
                room_id.to_owned(),
                desired.then(RoomFavorite::default),
            )]));
            cx.notify();
            return;
        }
        let Some(account) = self.active_account(cx).cloned() else {
            return;
        };
        let Some(live) = &mut self.live_rooms else {
            return;
        };
        if live
            .favorites
            .rooms
            .get(room_id)
            .is_some_and(|change| change.pending.is_some())
        {
            return;
        }
        let request = live
            .source
            .set_room_favorite(account.clone(), room_id.to_owned(), desired);
        let changed_room = room_id.to_owned();
        let pending = cx.spawn(async move |screen, cx| {
            if request.await.is_ok() {
                // The SDK updates its tag store via sync. Keep the confirmed
                // room state visible until that update arrives or times out.
                cx.background_executor()
                    .timer(Duration::from_secs(12))
                    .await;
            }
            let _ = screen.update(cx, |screen, cx| {
                if screen.active_account(cx) == Some(&account)
                    && let Some(live) = &mut screen.live_rooms
                    && let Some(change) = live.favorites.rooms.get_mut(&changed_room)
                {
                    change.pending = None;
                    cx.notify();
                }
            });
        });
        live.favorites.rooms.insert(
            room_id.to_owned(),
            FavoriteChange {
                desired,
                pending: Some(pending),
            },
        );
        cx.notify();
    }
}
