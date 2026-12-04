use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, IntoElement, ObjectFit, Render, RenderImage, Role,
    Subscription, Task, TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, IndexPath, WindowExt as _,
        button::{Button, ButtonVariants as _},
        list::{List, ListDelegate, ListEvent, ListItem, ListState},
    },
    div, img,
    prelude::*,
    px,
};
use matrix_workspace_core::AuthenticatedAccount;

use super::{
    WorkspaceScreen,
    gif_catalogue::{CatalogueGif, GIFS},
};
use crate::{
    design::{
        components::select_first_search_result,
        tokens::{space, typography},
    },
    raster_image::AttachmentImage,
};

struct GifPicker {
    screen: WeakEntity<WorkspaceScreen>,
    account: AuthenticatedAccount,
    room_id: String,
    list: Entity<ListState<GifResults>>,
    scope: Option<Subscription>,
    _events: Subscription,
    previews: Option<Task<()>>,
    validation: Option<Task<()>>,
    error: Option<&'static str>,
}

struct GifResults {
    matching: Vec<usize>,
    previews: Option<Vec<Option<Arc<RenderImage>>>>,
}

impl WorkspaceScreen {
    pub(super) fn gif_picker_trigger(
        &self,
        account: &AuthenticatedAccount,
        room_id: &str,
        can_choose: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let account = account.clone();
        let room_id = room_id.to_owned();
        Button::new("composer-gif-picker")
            .ghost()
            .compact()
            .label("GIF")
            .accessibility_label("Find a GIF")
            .tooltip("Find a GIF")
            .disabled(!can_choose)
            .on_click(cx.listener(move |screen, _, window, cx| {
                if screen.is_selected_conversation(&account, &room_id, cx)
                    && screen
                        .current_live_rooms(cx)
                        .is_some_and(|live| live.attachments.can_choose())
                    && !window.has_active_dialog(cx)
                {
                    GifPicker::open(cx.entity(), account.clone(), room_id.clone(), window, cx);
                }
            }))
            .into_any_element()
    }
}

impl GifPicker {
    fn open(
        screen: Entity<WorkspaceScreen>,
        account: AuthenticatedAccount,
        room_id: String,
        window: &mut Window,
        cx: &mut App,
    ) {
        let form = cx.new(|cx: &mut Context<Self>| {
            let list = cx.new(|cx| {
                let results = GifResults {
                    matching: (0..GIFS.len()).collect(),
                    previews: None,
                };
                let mut state = ListState::new(results, window, cx).searchable(true);
                state.set_selected_index(Some(IndexPath::default()), window, cx);
                state
            });
            let events =
                cx.subscribe_in(
                    &list,
                    window,
                    |picker, list, event, window, cx| match event {
                        ListEvent::Confirm(index) => {
                            if let Some(gif) = list.read(cx).delegate().choice(index.row) {
                                picker.attach(gif, window, cx);
                            }
                        }
                        ListEvent::Cancel => window.close_dialog(cx),
                        ListEvent::Select(_) => cx.notify(),
                    },
                );
            let scope = cx.observe_in(&screen, window, |picker, screen, window, cx| {
                if picker.scope.is_some()
                    && !screen.read(cx).is_selected_conversation(
                        &picker.account,
                        &picker.room_id,
                        cx,
                    )
                {
                    window.close_dialog(cx);
                }
            });
            let background = cx.background_executor().clone();
            let previews = cx.spawn_in(window, async move |picker, cx| {
                let previews = background
                    .spawn(async {
                        GIFS.iter()
                            .map(|gif| AttachmentImage::Thumbnail.decode(gif.bytes).ok())
                            .collect()
                    })
                    .await;
                let _ = picker.update_in(cx, |picker, _, cx| {
                    picker.previews = None;
                    picker.list.update(cx, |list, cx| {
                        list.delegate_mut().previews = Some(previews);
                        cx.notify();
                    });
                    cx.notify();
                });
            });
            Self {
                screen: screen.downgrade(),
                account,
                room_id,
                list,
                scope: Some(scope),
                _events: events,
                previews: Some(previews),
                validation: None,
                error: None,
            }
        });
        let focus = form.read(cx).list.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = form.clone();
            dialog
                .title("Find a GIF")
                .width(px(450.))
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, window, cx| {
                    closing.update(cx, |picker, cx| picker.close(window, cx));
                })
                .child(form.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    fn attach(&mut self, gif: &'static CatalogueGif, window: &mut Window, cx: &mut Context<Self>) {
        if self.validation.is_some() {
            return;
        }
        self.error = None;
        let background = cx.background_executor().clone();
        self.validation = Some(cx.spawn_in(window, async move |picker, cx| {
            let valid =
                background
                    .spawn(async move {
                        gif.is_gif() && AttachmentImage::Preview.decode(gif.bytes).is_ok()
                    })
                    .await;
            let _ = picker.update_in(cx, |picker, window, cx| {
                picker.validation = None;
                if !valid {
                    picker.error = Some("This GIF could not be opened. Choose another GIF.");
                    cx.notify();
                    return;
                }
                let staged = picker
                    .screen
                    .update(cx, |screen, cx| {
                        screen.stage_composer_attachment(
                            &picker.account,
                            &picker.room_id,
                            gif.file_name,
                            gif.bytes.to_vec(),
                            cx,
                        )
                    })
                    .unwrap_or(false);
                if staged {
                    window.close_dialog(cx);
                } else {
                    picker.error = Some("This conversation cannot accept a GIF right now.");
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = None;
        self.previews = None;
        self.validation = None;
        let previews = self
            .list
            .update(cx, |list, _| list.delegate_mut().previews.take());
        for image in previews.into_iter().flatten().flatten() {
            cx.drop_image(image, Some(window));
        }
        let screen = self.screen.clone();
        let account = self.account.clone();
        let room_id = self.room_id.clone();
        window.defer(cx, move |window, cx| {
            let _ = screen.update(cx, |screen, cx| {
                if screen.is_selected_conversation(&account, &room_id, cx) {
                    screen.focus_composer(window, cx);
                }
            });
        });
    }
}

impl Render for GifPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.list.read(cx);
        let selected = list
            .selected_index()
            .and_then(|index| list.delegate().choice(index.row));
        div()
            .id("gif-picker")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(
                List::new(&self.list)
                    .search_placeholder("Search GIFs")
                    .max_h(window.viewport_size().height * 0.46),
            )
            .children(self.error.map(|error| {
                div()
                    .id("gif-picker-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(error)
                    .text_color(cx.theme().muted_foreground)
                    .child(error)
            }))
            .child(
                div().flex().justify_end().child(
                    Button::new("gif-picker-attach")
                        .primary()
                        .label(if self.validation.is_some() {
                            "Preparing GIF…"
                        } else {
                            "Attach GIF"
                        })
                        .disabled(self.validation.is_some() || selected.is_none())
                        .on_click(cx.listener(|picker, _, window, cx| {
                            let list = picker.list.read(cx);
                            if let Some(gif) = list
                                .selected_index()
                                .and_then(|index| list.delegate().choice(index.row))
                            {
                                picker.attach(gif, window, cx);
                            }
                        })),
                ),
            )
    }
}

impl GifResults {
    fn choice(&self, row: usize) -> Option<&'static CatalogueGif> {
        GIFS.get(*self.matching.get(row)?)
    }
}

impl ListDelegate for GifResults {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        self.matching = GIFS
            .iter()
            .enumerate()
            .filter_map(|(index, gif)| gif.matches(query).then_some(index))
            .collect();
        select_first_search_result(|results| !results.matching.is_empty(), window, cx)
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.matching.len()
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let asset_index = *self.matching.get(index.row)?;
        let gif = &GIFS[asset_index];
        let preview = self
            .previews
            .as_ref()
            .and_then(|previews| previews[asset_index].clone());
        Some(
            ListItem::new(("gif-result", asset_index))
                .h(px(48.))
                .accessibility_label(gif.name)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .gap(px(space::MD))
                        .children(preview.map(|image| {
                            img(image)
                                .id(format!("gif-preview-{}", gif.file_name))
                                .w(px(60.))
                                .h(px(38.))
                                .rounded_sm()
                                .object_fit(ObjectFit::Contain)
                                .test_support()
                        }))
                        .child(div().min_w_0().truncate().child(gif.name))
                        .when(
                            self.previews
                                .as_ref()
                                .is_some_and(|previews| previews[asset_index].is_none()),
                            |row| {
                                row.child(
                                    div()
                                        .text_size(px(typography::META))
                                        .text_color(cx.theme().muted_foreground)
                                        .child("Preview unavailable"),
                                )
                            },
                        ),
                ),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::SM))
            .p(px(space::SM))
            .child(
                div()
                    .id("gif-picker-empty")
                    .test_support()
                    .role(Role::Status)
                    .aria_label("No matching GIFs")
                    .child("No matching GIFs"),
            )
            .child(
                Button::new("gif-picker-clear-search")
                    .ghost()
                    .label("Clear search")
                    .on_click(cx.listener(|list, _, window, cx| {
                        list.set_query("", window, cx);
                        list.focus_handle(cx).focus(window, cx);
                    })),
            )
    }
}
