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
    preparation: Option<Task<()>>,
    error: Option<&'static str>,
}

struct GifResults {
    matching: Vec<usize>,
    previews: Option<Vec<Option<Arc<RenderImage>>>>,
    animation: Option<(&'static str, Arc<RenderImage>)>,
}

#[derive(Clone, Copy)]
enum GifAction {
    Play,
    Attach,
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
                    animation: None,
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
                                picker.prepare(gif, GifAction::Attach, window, cx);
                            }
                        }
                        ListEvent::Cancel => window.close_dialog(cx),
                        ListEvent::Select(_) => {
                            let selected = picker.selected_gif(cx).map(|gif| gif.file_name);
                            picker.list.update(cx, |list, cx| {
                                let results = list.delegate_mut();
                                if results
                                    .animation
                                    .as_ref()
                                    .is_some_and(|(file, _)| Some(*file) != selected)
                                {
                                    results.stop_animation(window, cx);
                                }
                            });
                            cx.notify();
                        }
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
                preparation: None,
                error: None,
            }
        });
        let focus = form.read(cx).list.read(cx).focus_handle(cx);
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = form.clone();
            dialog
                .title("Find a GIF")
                .width(px(490.))
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_close(move |_, window, cx| {
                    closing.update(cx, |picker, cx| picker.close(window, cx));
                })
                .child(form.clone())
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    fn selected_gif(&self, cx: &App) -> Option<&'static CatalogueGif> {
        let list = self.list.read(cx);
        list.selected_index()
            .and_then(|index| list.delegate().choice(index.row))
    }

    fn prepare(
        &mut self,
        gif: &'static CatalogueGif,
        action: GifAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preparation.is_some() {
            return;
        }
        self.error = None;
        if matches!(action, GifAction::Attach) && self.list.read(cx).delegate().is_playing(gif) {
            self.attach(gif, window, cx);
            return;
        }
        let background = cx.background_executor().clone();
        self.preparation = Some(cx.spawn_in(window, async move |picker, cx| {
            let image = background
                .spawn(async move {
                    if !gif.is_gif() {
                        return None;
                    }
                    AttachmentImage::Preview.decode(gif.bytes).ok()
                })
                .await;
            let _ = picker.update_in(cx, |picker, window, cx| {
                picker.preparation = None;
                if matches!(action, GifAction::Play)
                    && picker
                        .selected_gif(cx)
                        .is_none_or(|selected| selected.file_name != gif.file_name)
                {
                    cx.notify();
                    return;
                }
                let Some(image) = image else {
                    picker.error = Some("This GIF could not be opened. Choose another GIF.");
                    cx.notify();
                    return;
                };
                match action {
                    GifAction::Play => picker.list.update(cx, |list, cx| {
                        let results = list.delegate_mut();
                        results.stop_animation(window, cx);
                        results.animation = Some((gif.file_name, image));
                        cx.notify();
                    }),
                    GifAction::Attach => picker.attach(gif, window, cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn attach(&mut self, gif: &'static CatalogueGif, window: &mut Window, cx: &mut Context<Self>) {
        let staged = self
            .screen
            .update(cx, |screen, cx| {
                screen.stage_composer_attachment(
                    &self.account,
                    &self.room_id,
                    gif.file_name,
                    gif.bytes.to_vec(),
                    cx,
                )
            })
            .unwrap_or(false);
        if staged {
            window.close_dialog(cx);
        } else {
            self.error = Some("This conversation cannot accept a GIF right now.");
            cx.notify();
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scope = None;
        self.previews = None;
        self.preparation = None;
        let previews = self.list.update(cx, |list, cx| {
            let results = list.delegate_mut();
            results.stop_animation(window, cx);
            results.previews.take()
        });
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
        let selected = self.selected_gif(cx);
        let playing = selected.is_some_and(|gif| self.list.read(cx).delegate().is_playing(gif));
        let preparing = self.preparation.is_some();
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
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(space::SM))
                    .when(!cx.reduce_motion(), |footer| {
                        footer.child(
                            Button::new("gif-picker-play")
                                .ghost()
                                .label(if playing {
                                    "Stop preview"
                                } else {
                                    "Play preview"
                                })
                                .disabled(preparing || selected.is_none())
                                .on_click(cx.listener(move |picker, _, window, cx| {
                                    if playing {
                                        picker.list.update(cx, |list, cx| {
                                            list.delegate_mut().stop_animation(window, cx);
                                            cx.notify();
                                        });
                                        cx.notify();
                                    } else if let Some(gif) = picker.selected_gif(cx) {
                                        picker.prepare(gif, GifAction::Play, window, cx);
                                    }
                                })),
                        )
                    })
                    .child(
                        Button::new("gif-picker-attach")
                            .primary()
                            .label(if preparing {
                                "Preparing GIF…"
                            } else {
                                "Attach GIF"
                            })
                            .disabled(preparing || selected.is_none())
                            .on_click(cx.listener(|picker, _, window, cx| {
                                if let Some(gif) = picker.selected_gif(cx) {
                                    picker.prepare(gif, GifAction::Attach, window, cx);
                                }
                            })),
                    ),
            )
    }
}

impl GifResults {
    fn is_playing(&self, gif: &CatalogueGif) -> bool {
        self.animation
            .as_ref()
            .is_some_and(|(file, _)| *file == gif.file_name)
    }

    fn stop_animation(&mut self, window: &mut Window, cx: &mut App) {
        if let Some((_, image)) = self.animation.take() {
            cx.drop_image(image, Some(window));
        }
    }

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
        self.stop_animation(window, cx);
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
            .animation
            .as_ref()
            .filter(|(file, _)| *file == gif.file_name)
            .map(|(_, image)| image.clone())
            .or_else(|| {
                self.previews
                    .as_ref()
                    .and_then(|previews| previews[asset_index].clone())
            });
        Some(
            ListItem::new(("gif-result", asset_index))
                .h(px(72.))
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
                                .w(px(98.))
                                .h(px(62.))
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
